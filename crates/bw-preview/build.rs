//! Embeds `preview.pack`. Without it the crate still compiles, so the rest of the workspace builds.
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=preview.pack");
    let pack = std::fs::read("preview.pack").unwrap_or_default();
    let out = std::env::var("OUT_DIR").unwrap();
    std::fs::write(Path::new(&out).join("preview.pack"), pack).unwrap();
}
