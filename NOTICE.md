# Third-Party Notices and Clean-Room Attribution

**StreamVault** is an independent clean-room Windows desktop application built with Tauri v2, React, TypeScript, Tailwind CSS, and Rust.

## Inspiration & MIT Attribution

StreamVault is inspired by [4gray/iptvnator](https://github.com/4gray/iptvnator) (MIT License, Copyright (c) 2019-2026 4gray). Compatible SQLite schema layouts, theme palette tokens, M3U/ClearKey/catch-up utilities, and governance patterns were adapted under the terms of the MIT License.

Per IPTVnator's `TRADEMARK.md`, StreamVault is not affiliated with, endorsed by, or distributed as IPTVnator, and uses its own product name (`StreamVault`), bundle identifier (`com.streamvault.app`), custom URI schemes (`streamvault-artwork://`, `svframe://`), and original icon artwork.

## Windows Media Runtime Components

- **libmpv (`libmpv-2.dll`)**: Pinned `zhongfly/mpv-winbuild` LGPL x86_64 build (dynamically linked at runtime; replaceable per LGPLv2.1+).
- **Mozilla CA Certificate Bundle (`cacert.pem`)**: Distributed from curl.se under MPL-2.0 for TLS verification in `libmpv-2.dll`.
- **Optional External Tools**: `N_m3u8DL-RE.exe` and `ffmpeg.exe` may be configured by the user or bundled separately according to their respective licenses.
