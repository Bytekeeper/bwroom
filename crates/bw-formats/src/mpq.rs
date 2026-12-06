//! MPQ, the game's archive format.
use crate::compress::{adpcm, huffman, implode};
use crate::reader::{Error, Reader, Result, err};
use std::path::Path;

const FLAG_IMPLODE: u32 = 0x100;
const FLAG_COMPRESS: u32 = 0x200;
const FLAG_ENCRYPTED: u32 = 0x10000;
const FLAG_KEY_ADJUSTED: u32 = 0x20000;

const COMPRESSION_HUFFMAN: u8 = 1;
const COMPRESSION_IMPLODE: u8 = 8;
const COMPRESSION_ADPCM_MONO: u8 = 0x40;
const COMPRESSION_ADPCM_STEREO: u8 = 0x80;

struct HashEntry {
    hash1: u32,
    hash2: u32,
    block_index: u32,
}

struct BlockEntry {
    data_offset: u32,
    compressed_size: u32,
    size: u32,
    flags: u32,
}

pub struct Archive {
    data: Vec<u8>,
    crypt: Vec<u32>,
    sector_size: usize,
    hashes: Vec<HashEntry>,
    blocks: Vec<BlockEntry>,
}

fn make_crypt_table() -> Vec<u32> {
    let mut table = vec![0u32; 256 * 5];
    let mut n: u32 = 0x100001;
    let mut next = || {
        n = (n * 125 + 3) % 0x2aaaab;
        n & 0xffff
    };
    for i in 0..256 {
        for i2 in 0..5 {
            let high = next() << 16;
            table[256 * i2 + i] = high | next();
        }
    }
    table
}

fn string_hash(s: &[u8], n: usize, crypt: &[u32]) -> u32 {
    let mut r: u32 = 0x7FED7FED;
    let mut add_n: u32 = 0xeeeeeeee;
    for &c in s {
        let c = if c == b'/' {
            b'\\'
        } else {
            c.to_ascii_uppercase()
        };
        r = r.wrapping_add(add_n) ^ crypt[256 * n + c as usize];
        add_n = add_n
            .wrapping_mul(33)
            .wrapping_add(c as u32)
            .wrapping_add(r)
            .wrapping_add(3);
    }
    r
}

/// Decrypts whole 4-byte words. A shorter tail is stored unencrypted.
fn decrypt(data: &[u8], mut key: u32, crypt: &[u32]) -> Vec<u8> {
    let mut out = data.to_vec();
    let mut add_n: u32 = 0xeeeeeeee;
    for word in out.as_chunks_mut::<4>().0 {
        let d = u32::from_le_bytes(*word);
        add_n = add_n.wrapping_add(crypt[(key & 0xff) as usize + 1024]);
        let plain = d ^ key.wrapping_add(add_n);
        add_n = add_n.wrapping_mul(33).wrapping_add(plain).wrapping_add(3);
        key = ((!key << 21).wrapping_add(0x11111111)) | key >> 11;
        word.copy_from_slice(&plain.to_le_bytes());
    }
    out
}

impl Archive {
    pub fn open(path: impl AsRef<Path>) -> Result<Archive> {
        let path = path.as_ref();
        let data = std::fs::read(path).map_err(|e| Error(format!("{}: {e}", path.display())))?;
        Archive::from_bytes(data)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Archive> {
        let crypt = make_crypt_table();
        let mut r = Reader::new(&data);
        if r.u32()? != 0x1a51504d {
            return err("not an MPQ archive");
        }
        r.u32()?;
        r.u32()?;
        r.u16()?;
        let sector_size = 512usize << r.u16()?;
        let hash_offset = r.u32()? as usize;
        let block_offset = r.u32()? as usize;
        // Protected maps set high bits here, which the game's 32-bit size calculation drops.
        let hash_count = (r.u32()? & 0x0fff_ffff) as usize;
        let block_count = (r.u32()? & 0x0fff_ffff) as usize;

        let table = |offset: usize, count: usize, name: &[u8]| -> Result<Vec<u8>> {
            let bytes = data
                .get(offset..offset + count * 16)
                .ok_or(Error("MPQ table goes past the end of the file".into()))?;
            Ok(decrypt(bytes, string_hash(name, 3, &crypt), &crypt))
        };
        let hash_bytes = table(hash_offset, hash_count, b"(hash table)")?;
        let block_bytes = table(block_offset, block_count, b"(block table)")?;

        let mut r = Reader::new(&hash_bytes);
        let mut hashes = Vec::with_capacity(hash_count);
        for _ in 0..hash_count {
            let (hash1, hash2) = (r.u32()?, r.u32()?);
            r.u32()?; // language and platform
            hashes.push(HashEntry {
                hash1,
                hash2,
                block_index: r.u32()?,
            });
        }
        let mut r = Reader::new(&block_bytes);
        let mut blocks = Vec::with_capacity(block_count);
        for _ in 0..block_count {
            blocks.push(BlockEntry {
                data_offset: r.u32()?,
                compressed_size: r.u32()?,
                size: r.u32()?,
                flags: r.u32()?,
            });
        }
        Ok(Archive {
            data,
            crypt,
            sector_size,
            hashes,
            blocks,
        })
    }

    fn find(&self, name: &str) -> Option<&HashEntry> {
        if self.hashes.is_empty() {
            return None;
        }
        let name = name.as_bytes();
        let start = string_hash(name, 0, &self.crypt) as usize % self.hashes.len();
        let (hash1, hash2) = (
            string_hash(name, 1, &self.crypt),
            string_hash(name, 2, &self.crypt),
        );
        for i in 0..self.hashes.len() {
            let entry = &self.hashes[(start + i) % self.hashes.len()];
            if entry.block_index == 0xffffffff {
                return None;
            }
            if entry.hash1 == hash1 && entry.hash2 == hash2 {
                return Some(entry);
            }
        }
        None
    }

    pub fn contains(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        let fail = |what: &str| Error(format!("mpq: {name}: {what}"));
        let hash = self.find(name).ok_or_else(|| fail("no such file"))?;
        let block = self
            .blocks
            .get(hash.block_index as usize)
            .ok_or_else(|| fail("bad block index"))?;
        if block.flags & (FLAG_IMPLODE | FLAG_COMPRESS) == 0 {
            return Err(fail("file is not compressed"));
        }

        let base_name = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let mut key = string_hash(base_name.as_bytes(), 3, &self.crypt);
        if block.flags & FLAG_KEY_ADJUSTED != 0 {
            key = key.wrapping_add(block.data_offset) ^ block.size;
        }
        let encrypted = block.flags & FLAG_ENCRYPTED != 0;

        let size = block.size as usize;
        let sector_count = size.div_ceil(self.sector_size);
        let file = self
            .data
            .get(block.data_offset as usize..)
            .ok_or_else(|| fail("bad data offset"))?;
        let table_size = 4 * (sector_count + 1);
        let table = file
            .get(..table_size)
            .ok_or_else(|| fail("sector table past the end"))?;
        let table = if encrypted {
            decrypt(table, key.wrapping_sub(1), &self.crypt)
        } else {
            table.to_vec()
        };
        let mut r = Reader::new(&table);
        let mut offsets = Vec::with_capacity(sector_count + 1);
        for _ in 0..=sector_count {
            let offset = r.u32()?;
            offsets.push(offset as usize);
            if offset == block.compressed_size {
                break;
            }
        }

        let mut out = vec![0u8; size];
        for sector in 0..offsets.len().saturating_sub(1) {
            let raw = file
                .get(offsets[sector]..offsets[sector + 1])
                .ok_or_else(|| fail("bad sector"))?;
            let decrypted;
            let raw = if encrypted {
                decrypted = decrypt(raw, key.wrapping_add(sector as u32), &self.crypt);
                &decrypted[..]
            } else {
                raw
            };
            let start = sector * self.sector_size;
            let end = (start + self.sector_size).min(size);
            read_sector(raw, block.flags, &mut out[start..end]).map_err(|e| fail(&e.0))?;
        }
        Ok(out)
    }
}

fn read_sector(raw: &[u8], flags: u32, out: &mut [u8]) -> Result<()> {
    if raw.len() == out.len() {
        out.copy_from_slice(raw);
        return Ok(());
    }
    if flags & FLAG_COMPRESS == 0 {
        return implode(raw, out);
    }
    let (&methods, input) = raw.split_first().ok_or(Error("empty sector".into()))?;
    if methods == COMPRESSION_IMPLODE {
        return implode(input, out);
    }
    let mut left = methods;
    let mut current = input.to_vec();
    let capacity = out.len();
    if left & COMPRESSION_HUFFMAN != 0 {
        left &= !COMPRESSION_HUFFMAN;
        current = huffman(&current, capacity)?;
    }
    if left & COMPRESSION_ADPCM_MONO != 0 {
        left &= !COMPRESSION_ADPCM_MONO;
        current = adpcm(&current, capacity, 1)?;
    }
    if left & COMPRESSION_ADPCM_STEREO != 0 {
        left &= !COMPRESSION_ADPCM_STEREO;
        current = adpcm(&current, capacity, 2)?;
    }
    if left != 0 {
        return err(format!("unsupported compression methods {methods:#x}"));
    }
    let n = current.len().min(capacity);
    out[..n].copy_from_slice(&current[..n]);
    Ok(())
}

#[cfg(test)]
mod table_size_tests {
    use super::*;

    #[test]
    fn high_bits_of_a_table_size_are_ignored() {
        let mut data = Vec::new();
        data.extend_from_slice(&0x1a51504du32.to_le_bytes());
        data.extend_from_slice(&32u32.to_le_bytes());
        data.extend_from_slice(&48u32.to_le_bytes());
        data.extend_from_slice(&[0, 0, 3, 0]);
        data.extend_from_slice(&32u32.to_le_bytes());
        data.extend_from_slice(&32u32.to_le_bytes());
        data.extend_from_slice(&0x1000_0001u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&[0; 16]);
        assert_eq!(Archive::from_bytes(data).unwrap().hashes.len(), 1);
    }
}
