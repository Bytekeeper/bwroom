//! CASC, the archive format of the remastered game: file names lead to a content key through a
//! text root file, the content key to an encoding key, and that key to a place in a data file.
use crate::reader::{Error, Result, err};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const DATA_HEADER_SIZE: usize = 30;
const CONTENT_KEY_SIZE: usize = 16;
const DATA_DIR: &str = "Data/data/";

struct DataLocation {
    archive: u32,
    offset: u64,
    size: usize,
}

/// Where the install's files come from: the disk, or the files a browser page was given. Browsers
/// read files only asynchronously, so reading returns a future.
pub trait Source {
    /// Every file's path inside the install folder, with `/` between the parts.
    fn names(&self) -> Vec<String>;
    /// `len` None reads to the end of the file.
    fn read(
        &self,
        path: &str,
        offset: u64,
        len: Option<usize>,
    ) -> impl Future<Output = Result<Vec<u8>>>;
}

/// An install folder on the disk.
pub struct DirSource(pub PathBuf);

impl Source for DirSource {
    fn names(&self) -> Vec<String> {
        let mut names = Vec::new();
        let mut dirs = vec![self.0.clone()];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path);
                } else if let Ok(rel) = path.strip_prefix(&self.0) {
                    names.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        names
    }

    async fn read(&self, path: &str, offset: u64, len: Option<usize>) -> Result<Vec<u8>> {
        let full = self.0.join(path);
        let mut file = std::fs::File::open(&full).map_err(|e| io_error(&full, e))?;
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| io_error(&full, e))?;
        let mut data = Vec::new();
        match len {
            Some(len) => {
                data.resize(len, 0);
                file.read_exact(&mut data)
            }
            None => file.read_to_end(&mut data).map(|_| ()),
        }
        .map_err(|e| io_error(&full, e))?;
        Ok(data)
    }
}

/// Runs a future that never waits, such as reading through `DirSource`.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(v) => v,
        std::task::Poll::Pending => panic!("block_on: the future waited"),
    }
}

pub struct Casc {
    locations: HashMap<Vec<u8>, DataLocation>,
    index_key_size: usize,
    encoding: HashMap<[u8; CONTENT_KEY_SIZE], Vec<u8>>,
    /// Lowercase file name to content key, because the game's paths differ in case between versions.
    root: HashMap<String, [u8; CONTENT_KEY_SIZE]>,
}

fn io_error(path: &Path, e: std::io::Error) -> Error {
    Error(format!("{}: {e}", path.display()))
}

fn hex_key(text: &str) -> Result<Vec<u8>> {
    (0..text.len() / 2)
        .map(|i| {
            u8::from_str_radix(&text[2 * i..2 * i + 2], 16)
                .map_err(|_| Error(format!("bad key {text}")))
        })
        .collect()
}

/// Reads the newest index file of each of the 16 buckets.
async fn read_indices(
    source: &impl Source,
    names: &[String],
) -> Result<(HashMap<Vec<u8>, DataLocation>, usize)> {
    let mut newest: HashMap<String, String> = HashMap::new();
    for path in names {
        let Some(name) = path.strip_prefix(DATA_DIR) else {
            continue;
        };
        if name.len() == 14 && name.ends_with(".idx") {
            let bucket = name[..2].to_string();
            let current = newest.entry(bucket).or_insert_with(|| name.to_string());
            if name > current.as_str() {
                *current = name.to_string();
            }
        }
    }
    let mut locations = HashMap::new();
    let mut key_size = 0;
    for name in newest.values() {
        let d = source.read(&format!("{DATA_DIR}{name}"), 0, None).await?;
        if d.len() < 40 {
            return err(format!("{name}: index too short"));
        }
        let header_size = u32::from_le_bytes(d[0..4].try_into().unwrap()) as usize;
        let (size_bytes, offset_bytes, keys, offset_bits) =
            (d[12] as usize, d[13] as usize, d[14] as usize, d[15] as u32);
        key_size = keys;
        let start = (8 + header_size + 15) & !15;
        let table_size = u32::from_le_bytes(d[start..start + 4].try_into().unwrap()) as usize;
        let table = d
            .get(start + 8..start + 8 + table_size)
            .ok_or(Error(format!("{name}: bad table size")))?;
        for e in table.chunks_exact(keys + offset_bytes + size_bytes) {
            let packed = e[keys..keys + offset_bytes]
                .iter()
                .fold(0u64, |v, b| v << 8 | *b as u64);
            let size = e[keys + offset_bytes..]
                .iter()
                .rev()
                .fold(0usize, |v, b| v << 8 | *b as usize);
            locations.insert(
                e[..keys].to_vec(),
                DataLocation {
                    archive: (packed >> offset_bits) as u32,
                    offset: packed & ((1 << offset_bits) - 1),
                    size,
                },
            );
        }
    }
    Ok((locations, key_size))
}

/// BLTE: the container for a stored file, as one or more blocks, each raw or zlib-compressed.
pub fn decode_blte(b: &[u8]) -> Result<Vec<u8>> {
    if b.len() < 8 || &b[..4] != b"BLTE" {
        return err("not a BLTE file");
    }
    let header_size = u32::from_be_bytes(b[4..8].try_into().unwrap()) as usize;
    let mut blocks = Vec::new();
    let mut pos = 8;
    if header_size == 0 {
        blocks.push(b.len() - 8);
    } else {
        let count = (b[9] as usize) << 16 | (b[10] as usize) << 8 | b[11] as usize;
        for i in 0..count {
            let at = 12 + 24 * i;
            blocks.push(u32::from_be_bytes(b[at..at + 4].try_into().unwrap()) as usize);
        }
        pos = header_size;
    }
    let mut out = Vec::new();
    for size in blocks {
        let block = b
            .get(pos..pos + size)
            .ok_or(Error("BLTE block past the end".into()))?;
        pos += size;
        match block.first() {
            Some(b'N') => out.extend_from_slice(&block[1..]),
            Some(b'Z') => out.extend(
                miniz_oxide::inflate::decompress_to_vec_zlib(&block[1..])
                    .map_err(|e| Error(format!("BLTE: bad zlib data: {e:?}")))?,
            ),
            other => return err(format!("BLTE: unsupported block type {other:?}")),
        }
    }
    Ok(out)
}

impl Casc {
    /// Opens the install folder that holds `.build.info` and `Data`.
    pub fn open(install_dir: impl AsRef<Path>) -> Result<(Casc, DirSource)> {
        let source = DirSource(install_dir.as_ref().to_path_buf());
        let casc = block_on(Casc::open_source(&source))?;
        Ok((casc, source))
    }

    pub async fn open_source(source: &impl Source) -> Result<Casc> {
        let names = source.names();
        let info = source.read(".build.info", 0, None).await?;
        let info = String::from_utf8_lossy(&info);
        let mut lines = info.lines();
        let (Some(header), Some(row)) = (lines.next(), lines.next()) else {
            return err(".build.info is too short");
        };
        let build_key = header
            .split('|')
            .zip(row.split('|'))
            .find(|(name, _)| name.starts_with("Build Key"))
            .ok_or(Error(".build.info has no build key".into()))?
            .1;
        let config_path = format!(
            "Data/config/{}/{}/{build_key}",
            &build_key[..2],
            &build_key[2..4]
        );
        let config = source.read(&config_path, 0, None).await?;
        let config = String::from_utf8_lossy(&config);
        let value = |name: &str| -> Result<Vec<&str>> {
            config
                .lines()
                .find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == name))
                .map(|(_, v)| v.split_whitespace().collect())
                .ok_or(Error(format!("build config has no {name}")))
        };
        let root_key = hex_key(value("root")?[0])?;
        let encoding_values = value("encoding")?;
        let encoding_key = hex_key(
            encoding_values
                .get(1)
                .ok_or(Error("no encoding key".into()))?,
        )?;

        let (locations, index_key_size) = read_indices(source, &names).await?;
        let mut casc = Casc {
            locations,
            index_key_size,
            encoding: HashMap::new(),
            root: HashMap::new(),
        };
        let encoding = casc.read_encoded(source, &encoding_key).await?;
        casc.encoding = parse_encoding(&encoding)?;
        let root_key: [u8; CONTENT_KEY_SIZE] = root_key
            .try_into()
            .map_err(|_| Error("bad root key".into()))?;
        let root = casc.read_content(source, &root_key).await?;
        for line in String::from_utf8_lossy(&root).lines() {
            if let Some((name, key)) = line.rsplit_once('|')
                && let Ok(Ok(key)) = hex_key(key).map(<[u8; CONTENT_KEY_SIZE]>::try_from)
            {
                casc.root.insert(name.to_ascii_lowercase(), key);
            }
        }
        Ok(casc)
    }

    async fn read_encoded(&self, source: &impl Source, key: &[u8]) -> Result<Vec<u8>> {
        let short = &key[..self.index_key_size.min(key.len())];
        let loc = self
            .locations
            .get(short)
            .ok_or(Error("CASC: key not in the local index".into()))?;
        let path = format!("{DATA_DIR}data.{:03}", loc.archive);
        let stored = source.read(&path, loc.offset, Some(loc.size)).await?;
        decode_blte(
            stored
                .get(DATA_HEADER_SIZE..)
                .ok_or(Error("CASC: entry too short".into()))?,
        )
    }

    async fn read_content(
        &self,
        source: &impl Source,
        key: &[u8; CONTENT_KEY_SIZE],
    ) -> Result<Vec<u8>> {
        let encoded = self
            .encoding
            .get(key)
            .ok_or(Error("CASC: content key not found".into()))?;
        self.read_encoded(source, encoded).await
    }

    /// Lower-case names of every stored file.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.root.keys().map(|k| k.as_str())
    }

    pub async fn read(&self, source: &impl Source, name: &str) -> Result<Vec<u8>> {
        let key = self
            .root
            .get(&name.to_ascii_lowercase())
            .ok_or(Error(format!("{name}: file not found")))?;
        self.read_content(source, key).await
    }
}

fn parse_encoding(d: &[u8]) -> Result<HashMap<[u8; CONTENT_KEY_SIZE], Vec<u8>>> {
    if d.len() < 22 || &d[..2] != b"EN" {
        return err("not an encoding file");
    }
    let (content_size, encoded_size) = (d[3] as usize, d[4] as usize);
    if content_size != CONTENT_KEY_SIZE {
        return err("encoding file has an unexpected key size");
    }
    let page_size = u16::from_be_bytes([d[5], d[6]]) as usize * 1024;
    let page_count = u32::from_be_bytes(d[9..13].try_into().unwrap()) as usize;
    let spec_size = u32::from_be_bytes(d[18..22].try_into().unwrap()) as usize;
    let pages = 22 + spec_size + page_count * (content_size + 16);
    let mut map = HashMap::new();
    for page in 0..page_count {
        let start = pages + page * page_size;
        let body = d
            .get(start..start + page_size)
            .ok_or(Error("encoding page past the end".into()))?;
        let mut p = 0;
        // A page ends early with a zero count, because entries do not fill it exactly.
        while p + 6 + content_size + encoded_size <= body.len() && body[p] != 0 {
            let n = body[p] as usize;
            let content: [u8; CONTENT_KEY_SIZE] =
                body[p + 6..p + 6 + content_size].try_into().unwrap();
            map.insert(
                content,
                body[p + 6 + content_size..p + 6 + content_size + encoded_size].to_vec(),
            );
            p += 6 + content_size + encoded_size * n;
        }
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::decode_blte;

    #[test]
    fn a_single_raw_blte_block_decodes() {
        let mut b = b"BLTE\0\0\0\0N".to_vec();
        b.extend_from_slice(b"hello");
        assert_eq!(decode_blte(&b).unwrap(), b"hello");
    }

    #[test]
    fn several_blte_blocks_join_in_order() {
        let mut b = b"BLTE".to_vec();
        let header = 12 + 2 * 24;
        b.extend_from_slice(&(header as u32).to_be_bytes());
        b.extend_from_slice(&[0x0f, 0, 0, 2]);
        for size in [3u32, 2] {
            b.extend_from_slice(&size.to_be_bytes());
            b.extend_from_slice(&[0; 20]);
        }
        b.extend_from_slice(b"Nab");
        b.extend_from_slice(b"Nc");
        assert_eq!(decode_blte(&b).unwrap(), b"abc");
    }

    #[test]
    fn an_unknown_blte_block_type_is_an_error() {
        assert!(decode_blte(b"BLTE\0\0\0\0Ex").is_err());
    }
}
