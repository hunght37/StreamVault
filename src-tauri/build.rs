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
    println!("cargo:rerun-if-changed=resources/libmpv-2.dll");
    println!("cargo:rerun-if-changed=resources/cacert.pem");

    if let (Ok(manifest_dir), Ok(out_dir)) = (env::var("CARGO_MANIFEST_DIR"), env::var("OUT_DIR")) {
        let manifest_path = PathBuf::from(manifest_dir);
        let out_path = PathBuf::from(out_dir);
        if let Some(profile_dir) = find_profile_dir(&out_path) {
            let resources_dir = manifest_path.join("resources");
            for file in ["libmpv-2.dll", "cacert.pem"] {
                let src = resources_dir.join(file);
                if src.is_file() {
                    let _ = fs::copy(&src, profile_dir.join(file));
                }
            }
        }
    }

    tauri_build::build();
}
