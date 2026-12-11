# GPUI native UI instead of Tauri + Svelte webview

We are replacing the Tauri shell and Svelte webview UI with a GPUI (Zed's Rust UI crate) UI, so the app is one Rust program with no webview runtime (no webkit2gtk on Linux) and no IPC layer between UI and engine. The audio engine, feed, settings and Liked tracks move to a UI-agnostic `core` crate; the GPUI binary ships next to Tauri until it reaches full parity, then Tauri and Svelte are deleted. Spec: `.scratch/gpui-migration/spec.md`.

## Considered Options

- **Stay on Tauri**: works and is mature, but keeps webkit2gtk and the two-language split we want to drop.
- **gpui-component on top of gpui**: rejected for now; the UI is small and it is a second fast-moving pre-1.0 dependency to keep in step.

## Consequences

- gpui is pre-1.0 and breaks its API between releases: it is pinned to an exact version and upgraded on purpose. It needs Rust 1.100+ (`trim_prefix`, `DropGuard`), pinned in `rust-toolchain.toml`.
- gpui has no tray: we use `tray-icon`, which on Linux needs its own GTK thread next to GPUI's loop (proven in a spike on Wayland).
- Things Tauri plugins gave us become our code: single instance, window state, the settings/Liked JSON store (kept byte-compatible with the existing files) and the opener.
- Tauri's bundler is replaced by cargo-packager; RPM packages are dropped.
- Screen-reader support relies on gpui's AccessKit integration, which must be verified under Orca before cutover.
