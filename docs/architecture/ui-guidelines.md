# StreamVault UI Guidelines ("The Quiet Projection Booth")

StreamVault's desktop UI is built with React 19, TypeScript, Tailwind CSS v4, Zustand, `@tanstack/react-virtual`, `lucide-react`, and `react-i18next`.

## Core Visual Invariants

1. **The One Voice Rule:** Selection blue (`--app-selection-color`) is the sole accent color in app chrome (replaced by `#ffd60a` in `high-contrast`). Never introduce decorative vertical left accent strips, side-border imitations, or competing accents.
2. **7 Theme Presets (`[data-theme="..."]`):**
   - Light mode: `light`, `cream`
   - Dark mode: `dark` (default), `mocha`, `night-owl`, `black-oled`, `high-contrast`
   - Components must read `--app-*` tokens (`src/styles/tokens.css`, `src/styles/themes.css`), never hardcoded hex literals or `prefers-color-scheme` media queries inside component CSS.
3. **Fixed Video Stage:** Video surfaces (`NativeHwnd`, `WglOffscreen`, `ShakaWeb`) and player overlays stay `#000000` with the fixed `--pc-*` light-on-dark palette regardless of app chrome theme.
4. **Contrast & Typography:** Maintain `>= 4.5:1` contrast for normal text and selected labels (`--app-selection-text-color` on tinted surfaces, `--app-selection-on-color` on solid fills). Use only font weights `400`, `500`, `600`, `700` and `--app-text-*` rem tokens (`11px` floor).
5. **Focus Visibility:** Keyboard focus uses `--app-focus-ring` (`2px` default, `3px` in `high-contrast`) via `:focus-visible`, while pointer clicks draw no focus ring (`src/styles/focus-ring.css`).

## Windows Shell & `NativeHwnd` Z-Order Safety

- Any modal, dialog, menu, or popover (`DialogShell`, `Menu`, context menus, popovers) that opens while a `NativeHwnd` embedded MPV session is active **must** call `mpvSetHidden(activeSessionId, true)` on mount/open and restore `mpvSetHidden(activeSessionId, false)` on close/unmount.
- Frameless window regions mark interactive controls with `app-region: no-drag` (`sv-no-drag`).

## Shared UI Kit Contracts (`src/components/ui/`)

- **`ChannelListItem`:** Supports `68px` regular rows (with EPG program metadata + 3-column timeline progress) and `52px` compact rows (EPG-off or dense views), favorite/catch-up/DVR badges, active selection styling without vertical left accent bars, and responsive fallback logos.
- **`CoverGridCard`:** Reads `--cover-grid-min-width` / `--cover-gap` (`small` / `medium` / `large`), supports optional `showCoverTitles` posters-only reveal on hover/focus, and renders watch resume progress bars.
- **`DialogShell` & `Menu`:** Manage `NativeHwnd` hiding via ref-counted/safe restoration, Escape handling, and focus management.
- **`StateView`, `Button`, `SegmentedControl`, `ToastHost`:** Token-driven, zero illustrations or glowing gradients on empty/error states.

## Localization (`en` / `vi`)

- Only English (`src/i18n/en.json`) and Vietnamese (`src/i18n/vi.json`) are supported.
- Both catalogs must maintain 100% leaf-key and `{{placeholder}}` parity, verified by `node tools/i18n/check-parity.mjs`.
