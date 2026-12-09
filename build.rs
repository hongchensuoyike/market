//! Generates the bundled coin-icon table from `assets/coin-icons/`.
//!
//! Every `<ticker>.svg` or `<ticker>.png` becomes one `include_bytes!` row, so the app ships
//! its logos inside the binary: no asset path, file read or platform asset directory, and the
//! same bytes on desktop, iOS and Android. Dropping a file in the directory and rebuilding is
//! the whole update. `scripts/fetch-coin-icons.ps1` refills it from the upstream icon repos.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let dir = root.join("assets/coin-icons");
    println!("cargo:rerun-if-changed={}", dir.display());

    // (ticker, file name, is_svg): lowercase stem, original file, and the format rank.
    let mut assets: Vec<(String, String, bool)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let is_svg = match path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase).as_deref() {
                Some("svg") => true,
                Some("png") => false,
                _ => continue,
            };
            let (Some(name), Some(stem)) = (
                path.file_name().and_then(|name| name.to_str()),
                path.file_stem().and_then(|stem| stem.to_str()),
            ) else {
                continue;
            };
            let stem = stem.to_ascii_lowercase();
            if stem.is_empty() {
                continue;
            }
            assets.push((stem, name.to_owned(), is_svg));
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }

    // One file per ticker: the SVG wins over a PNG of the same ticker.
    assets.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.cmp(&a.2)));
    assets.dedup_by(|a, b| a.0 == b.0);

    let mut generated = String::from(
        "/// Bundled coin art, sorted by lowercase ticker: (ticker, bytes, is_svg).\n\
         static COIN_ASSETS: &[(&str, &[u8], bool)] = &[\n",
    );
    for (ticker, file, is_svg) in &assets {
        let relative = format!("/assets/coin-icons/{file}");
        generated.push_str(&format!(
            "    ({ticker:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {relative:?})), {is_svg}),\n"
        ));
    }
    generated.push_str("];\n");

    let out = Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("coin_assets.rs");
    fs::write(out, generated).expect("write the generated coin asset table");
}