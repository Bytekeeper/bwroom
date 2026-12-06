//! Reads a remastered install folder that the user chose or dropped onto the page. The browser
//! hands over every file in it, and the reader takes only the pieces it needs.
use bw_formats::casc::Source;
use eframe::wasm_bindgen::{JsCast, JsValue, closure::Closure};
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen_futures::JsFuture;

/// Paths as the browser gives them, starting with the chosen folder's name.
pub type FolderFiles = Vec<(String, web_sys::File)>;

pub struct BrowserSource {
    files: HashMap<String, web_sys::File>,
}

impl BrowserSource {
    /// The install's files are named from the folder that holds `.build.info`, which can lie
    /// below the folder the user chose.
    pub fn new(files: FolderFiles) -> Result<BrowserSource, String> {
        let root = files
            .iter()
            .filter_map(|(path, _)| path.strip_suffix(".build.info"))
            .min_by_key(|root| root.len())
            .ok_or("This folder holds no remastered install: it has no .build.info.")?
            .to_string();
        let files = files
            .into_iter()
            .filter_map(|(path, file)| Some((path.strip_prefix(&root)?.to_string(), file)))
            .collect();
        Ok(BrowserSource { files })
    }
}

fn js_error(path: &str, e: JsValue) -> bw_formats::Error {
    bw_formats::Error(format!("{path}: {e:?}"))
}

impl Source for BrowserSource {
    fn names(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }

    async fn read(
        &self,
        path: &str,
        offset: u64,
        len: Option<usize>,
    ) -> bw_formats::Result<Vec<u8>> {
        let file = self
            .files
            .get(path)
            .ok_or_else(|| bw_formats::Error(format!("{path}: not in the folder")))?;
        let part = match len {
            Some(len) => file.slice_with_f64_and_f64(offset as f64, (offset + len as u64) as f64),
            None => file.slice_with_f64(offset as f64),
        }
        .map_err(|e| js_error(path, e))?;
        let buffer = JsFuture::from(part.array_buffer())
            .await
            .map_err(|e| js_error(path, e))?;
        Ok(js_sys::Uint8Array::new(&buffer).to_vec())
    }
}

/// Clicks a folder input; browsers allow that only shortly after the user clicked something.
pub fn choose(on_files: impl FnOnce(FolderFiles) + 'static) {
    let Some(input) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.create_element("input").ok())
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return;
    };
    input.set_type("file");
    input.set_webkitdirectory(true);
    let chosen = input.clone();
    let on_change = Closure::once_into_js(move || {
        let Some(list) = chosen.files() else {
            return;
        };
        let files = (0..list.length())
            .filter_map(|i| list.get(i))
            .map(|file| {
                let path = js_sys::Reflect::get(&file, &"webkitRelativePath".into())
                    .ok()
                    .and_then(|p| p.as_string())
                    .unwrap_or_else(|| file.name());
                (path, file)
            })
            .collect();
        on_files(files);
    });
    input.set_onchange(Some(on_change.unchecked_ref()));
    input.click();
}

/// Calls `on_files` when a folder is dropped onto the canvas. egui handles dropped files, but
/// not folders.
pub fn listen_for_drops(canvas: &web_sys::HtmlCanvasElement, on_files: Rc<dyn Fn(FolderFiles)>) {
    let on_drop = Closure::<dyn Fn(web_sys::DragEvent)>::new(move |event: web_sys::DragEvent| {
        let Some(transfer) = event.data_transfer() else {
            return;
        };
        // The entries must be taken during the event; the browser empties the list after it.
        let items = transfer.items();
        let folders: Vec<web_sys::FileSystemDirectoryEntry> = (0..items.length())
            .filter_map(|i| items.get(i))
            .filter_map(|item| item.webkit_get_as_entry().ok().flatten())
            .filter(|entry| entry.is_directory())
            .map(|entry| entry.unchecked_into())
            .collect();
        for folder in folders {
            let on_files = on_files.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let mut files = Vec::new();
                collect(folder, &mut files).await;
                on_files(files);
            });
        }
    });
    let _ = canvas.add_event_listener_with_callback("drop", on_drop.as_ref().unchecked_ref());
    on_drop.forget();
}

async fn collect(folder: web_sys::FileSystemDirectoryEntry, files: &mut FolderFiles) {
    let mut folders = vec![folder];
    while let Some(folder) = folders.pop() {
        let reader = folder.create_reader();
        // Each call returns some of the entries, and an empty list at the end.
        loop {
            let batch = js_sys::Promise::new(&mut |resolve, reject| {
                if reader
                    .read_entries_with_callback_and_callback(&resolve, &reject)
                    .is_err()
                {
                    let _ = reject.call0(&JsValue::NULL);
                }
            });
            let Ok(batch) = JsFuture::from(batch).await else {
                break;
            };
            let batch = js_sys::Array::from(&batch);
            if batch.length() == 0 {
                break;
            }
            for entry in batch.iter() {
                let entry: web_sys::FileSystemEntry = entry.unchecked_into();
                if entry.is_directory() {
                    folders.push(entry.unchecked_into());
                    continue;
                }
                let file_entry: web_sys::FileSystemFileEntry = entry.clone().unchecked_into();
                let file = js_sys::Promise::new(&mut |resolve, reject| {
                    file_entry.file_with_callback_and_callback(&resolve, &reject);
                });
                if let Ok(file) = JsFuture::from(file).await {
                    let path = entry.full_path();
                    files.push((
                        path.trim_start_matches('/').to_string(),
                        file.unchecked_into(),
                    ));
                }
            }
        }
    }
}
