//! Hybrid Windows libmpv-2.dll playback engines (NativeHwnd & WglOffscreen) for StreamVault.

extern "C" {
    fn mpv_client_api_version() -> std::ffi::c_ulong;
}

pub fn client_api_version() -> u32 {
    // SAFETY: mpv_client_api_version is a pure constant-returning C symbol in libmpv-2.dll.
    unsafe { mpv_client_api_version() as u32 }
}

pub fn crate_name() -> &'static str {
    "sv-mpv"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_against_libmpv_2_dll() {
        let ver = client_api_version();
        assert!(ver > 0, "expected non-zero libmpv API version, got {ver}");
    }
}
