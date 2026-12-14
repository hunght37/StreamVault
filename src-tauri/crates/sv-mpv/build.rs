use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn find_profile_dir(out_dir: &Path) -> Option<PathBuf> {
    let mut cur = Some(out_dir);
    while let Some(dir) = cur {
        if dir.file_name().and_then(|n| n.to_str()) == Some("build") {
            return dir.parent().map(PathBuf::from);
        }
        cur = dir.parent();
    }
    None
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .ancestors()
        .nth(3)
        .expect("repo root from sv-mpv crate")
        .to_path_buf();

    let vendor_dir = repo_root.join("vendor").join("mpv-dev").join("64");
    let resources_dir = repo_root.join("src-tauri").join("resources");

    println!(
        "cargo:rerun-if-changed={}",
        vendor_dir.join("mpv.lib").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        resources_dir.join("libmpv-2.dll").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        resources_dir.join("cacert.pem").display()
    );

    if vendor_dir.join("mpv.lib").is_file() {
        println!("cargo:rustc-link-search=native={}", vendor_dir.display());
        println!("cargo:rustc-link-lib=mpv");
    }

    if let Ok(out_dir) = env::var("OUT_DIR") {
        let out_path = PathBuf::from(out_dir);
        if let Some(profile_dir) = find_profile_dir(&out_path) {
            let deps_dir = profile_dir.join("deps");
            let _ = fs::create_dir_all(&deps_dir);

            for file in ["libmpv-2.dll", "cacert.pem"] {
                let src = resources_dir.join(file);
                if src.is_file() {
                    let _ = fs::copy(&src, profile_dir.join(file));
                    let _ = fs::copy(&src, deps_dir.join(file));
                }
            }
        }
    }
}
