---
name: streamvault-ui-design
description: Use when building React 19 UI components, Tailwind v4 themes, virtualized lists, keyboard shortcuts, PlayerStage, or en/vi translations.
---

# StreamVault UI Design & Frontend Conventions

The frontend lives in `src/` using React 19, TypeScript, Tailwind CSS v4 (`vite.config.ts`, `tsconfig.json`), Zustand, `@tanstack/react-virtual`, `lucide-react`, `react-i18next`, and lazy-loaded `shaka-player`.

## Quiet Projection Booth Visual Rules

- Support all 7 theme presets (`light`, `dark`, `cream`, `mocha`, `night-owl`, `black-oled`, `high-contrast`) using CSS custom properties.
- Keep selection blue as the sole chrome accent; avoid decorative vertical accent strips and never theme the video stage itself.
- Maintain >= 4.5:1 text contrast across all presets and preserve clear keyboard focus rings.
- Keep channel list rows consistent (68px regular / 52px compact) and virtualize large Live/EPG/VOD lists with `@tanstack/react-virtual`.

## Windows Shell, NativeHwnd Safety & i18n

- Render a frameless Windows titlebar with explicit drag/no-drag regions, `TitleBarControls`, `F11` fullscreen, Back button/Alt+Left/mouse-back navigation, `Ctrl+K` Command Palette, and `?` shortcuts dialog.
- Any modal, menu, or popover opening over `NativeHwnd` video must invoke `mpv_set_hidden(activeSessionId, true)` on open and restore `false` on close.
- Route playback cleanly in `PlayerStage`: ClearKey/DASH `.mpd` -> `ShakaWeb`, Multiview (2-4 streams) or Canvas Overlay -> `WglOffscreen`, default 1-stream -> `NativeHwnd`.
- Maintain strict 100% key and placeholder parity between `en` and `vi` i18n catalogs only (no extra languages or PWA/macOS/Linux copy).
