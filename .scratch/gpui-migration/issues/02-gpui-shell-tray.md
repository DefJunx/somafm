# 02 GPUI shell: window, tray, close-to-tray, single instance, media controls

Status: ready-for-agent
Blocked by: 01

## Goal
A new GPUI binary opens a window on `core` and provides the tray, close-to-tray, media keys and OS media controls, and single-instance bring-to-front. Covers user stories 1, 25, 26, 27, 28, 29, 37 (manual check), 42.

## Spec sections
- [Implementation Decisions](../spec.md#implementation-decisions) (GPUI, Tray, Single instance, phase 2)
- [Testing Decisions](../spec.md#testing-decisions) (manual checks)
- [Further Notes](../spec.md#further-notes) (spike result, GNOME tray note)

## Acceptance criteria
- [ ] `rust-toolchain.toml` pins `1.100.1`; no nightly and no `RUSTC_BOOTSTRAP`.
- [ ] Plain `gpui` (no gpui-component) pinned to an exact version; `tray-icon` 0.28 used; `gtk` version matches the one libappindicator pulls.
- [ ] Window opens at 800×600 default, minimum 480×520, resizable.
- [ ] Linux: a dedicated thread runs `gtk::init()`, builds the tray and runs `gtk::main()`. macOS/Windows: tray built on the main thread inside GPUI's run callback.
- [ ] Explicit-quit mode: closing the window hides it to the tray; the process and tray stay alive.
- [ ] Tray menu offers show/hide window, play/pause and quit. The play/pause entry shows Play or Pause to match the current state, both ways.
- [ ] Menu events are drained by a foreground task about every 50 ms, with idle CPU near 0.
- [ ] Media controls (souvlaki, in `core`) work for media keys and the OS controls (MPRIS, Now Playing, SMTC).
- [ ] Second launch signals the running instance to show its window and exits (same behaviour as 0.4.4).
- [ ] Manual check: write a CHECK checklist under `## Manual check` covering tray, close-to-tray, tray play/pause, media keys, OS media controls and single instance, on both Wayland and X11 (X11 needs `libxkbcommon-x11`). Leave the boxes for the maintainer to tick.
- [ ] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.
