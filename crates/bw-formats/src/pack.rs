//! A single file with the few game files the minimap preview needs, cut down to the parts it reads.
use crate::reader::{Reader, Result};
use std::collections::HashMap;

pub fn write_pack(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in files {
        out.extend_from_slice(&(name.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
    }
    out
}

pub(crate) fn read_pack(data: &[u8]) -> Result<HashMap<String, Vec<u8>>> {
    let r = &mut Reader::new(data);
    let mut files = HashMap::new();
    while r.left() > 0 {
        let name_len = r.u32()? as usize;
        let data_len = r.u32()? as usize;
        let name = String::from_utf8_lossy(r.bytes(name_len)?).into_owned();
        files.insert(name, r.bytes(data_len)?.to_vec());
    }
    Ok(files)
}
