//! Generates the bundled coin-icon table from `assets/coin-icons/`.
//!
//! Every `<ticker>.svg` or `<ticker>.png` becomes one `include_bytes!` row, so the app ships
//! its logos inside the binary: no asset path, file read or platform asset directory, and the
//! same bytes on desktop, iOS and Android. Dropping a file in the directory and rebuilding is
//! the whole update. `scripts/fetch-coin-icons.ps1` refills it from the upstream icon repos.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    println!("cargo:rustc-check-cfg=cfg(app_icon_resource)");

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

    windows_icon(&root);
}

/// Windows: embed `assets/app-icon/app-icon.ico` as the executable's icon resource, id 1.
///
/// Explorer's file icon reads it, and `src/icon.rs` gives it to the window's title bar, the
/// taskbar and Alt+Tab in place of the PNG, so launch decodes no image. `rc.exe` ships with the
/// Windows SDK; without it the build still links, `cfg(app_icon_resource)` stays off and the
/// window falls back to the bundled PNG.
fn windows_icon(root: &Path) {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = root.join("assets/app-icon/app-icon.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let script = out.join("app-icon.rc");
    let res = out.join("app-icon.res");
    if fs::copy(&ico, out.join("app-icon.ico")).is_err() {
        println!("cargo:warning=missing {}", ico.display());
        return;
    }
    fs::write(&script, "1 ICON \"app-icon.ico\"\n").expect("write the icon script");

    // The newest Windows SDK kit first, then whatever `rc.exe` the PATH has.
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };
    let mut compilers: Vec<PathBuf> = Vec::new();
    for base in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Ok(dir) = env::var(base) else { continue };
        let Ok(kits) = fs::read_dir(Path::new(&dir).join("Windows Kits/10/bin")) else { continue };
        for kit in kits.flatten() {
            let rc = kit.path().join(arch).join("rc.exe");
            if rc.is_file() {
                compilers.push(rc);
            }
        }
    }
    compilers.sort_by(|a, b| b.cmp(a));
    compilers.push(PathBuf::from("rc.exe"));

    let compiled = compilers.iter().any(|rc| {
        Command::new(rc)
            .current_dir(&out)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res)
            .arg(&script)
            .status()
            .is_ok_and(|status| status.success())
    });
    if !compiled {
        println!("cargo:warning=rc.exe could not compile the icon resource; the window uses the bundled PNG");
        return;
    }
    println!("cargo:rustc-link-arg={}", res.display());
    println!("cargo:rustc-cfg=app_icon_resource");
}