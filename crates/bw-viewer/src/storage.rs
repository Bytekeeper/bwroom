//! Keeps the game's files in the browser's cache storage, so they are given only once.
use eframe::wasm_bindgen::{JsCast, JsValue};
use std::collections::HashMap;
use wasm_bindgen_futures::JsFuture;

const CACHE: &str = "bwroom-game-files";

/// Cache entries are named by address; a folder of their own keeps them apart from the page's files.
fn key(name: &str) -> String {
    format!("game-files/{name}")
}

async fn cache() -> Result<web_sys::Cache, JsValue> {
    let caches = web_sys::window().ok_or(JsValue::NULL)?.caches()?;
    JsFuture::from(caches.open(CACHE)).await?.dyn_into()
}

/// The stored file, or None if it was never stored or the browser has no cache storage.
pub async fn load(name: &str) -> Option<Vec<u8>> {
    let cache = cache().await.ok()?;
    let found = JsFuture::from(cache.match_with_str(&key(name)))
        .await
        .ok()?;
    let response: web_sys::Response = found.dyn_into().ok()?;
    let buffer = JsFuture::from(response.array_buffer().ok()?).await.ok()?;
    Some(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// Takes a copy outside the program's memory, which can move while the browser stores it.
pub async fn save(name: &str, bytes: js_sys::Uint8Array) {
    let result: Result<(), JsValue> = async {
        let cache = cache().await?;
        let response = web_sys::Response::new_with_opt_buffer_source(Some(&bytes))?;
        JsFuture::from(cache.put_with_str(&key(name), &response)).await?;
        // Without this the browser may delete the files when the disk runs low.
        let storage = web_sys::window()
            .ok_or(JsValue::NULL)?
            .navigator()
            .storage();
        JsFuture::from(storage.persist()?).await?;
        Ok(())
    }
    .await;
    if let Err(e) = result {
        web_sys::console::warn_2(&format!("bw-viewer: cannot store {name}:").into(), &e);
    }
}

pub async fn forget() {
    if let Some(caches) = web_sys::window().and_then(|w| w.caches().ok()) {
        let _ = JsFuture::from(caches.delete(CACHE)).await;
    }
}

const REMASTERED: &str = "remastered.bundle";

/// The files copied out of a remastered install, kept as one entry: name and data, each after
/// its length.
/// Builds the bundle at once, so the files can move on while the browser stores it.
pub fn save_remastered(files: &HashMap<String, Vec<u8>>) -> impl Future<Output = ()> + use<> {
    let mut bundle = Vec::new();
    for (name, data) in files {
        for part in [name.as_bytes(), data] {
            bundle.extend_from_slice(&(part.len() as u32).to_le_bytes());
            bundle.extend_from_slice(part);
        }
    }
    let copy = js_sys::Uint8Array::from(&bundle[..]);
    async move { save(REMASTERED, copy).await }
}

pub async fn load_remastered() -> Option<HashMap<String, Vec<u8>>> {
    let bundle = load(REMASTERED).await?;
    let mut files = HashMap::new();
    let mut rest = &bundle[..];
    let mut part = || {
        let len = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let data = rest.get(4..4 + len)?.to_vec();
        rest = &rest[4 + len..];
        Some(data)
    };
    while let Some(name) = part() {
        files.insert(String::from_utf8(name).ok()?, part()?);
    }
    Some(files)
}
