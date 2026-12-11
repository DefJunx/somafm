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
- [x] `rust-toolchain.toml` pins `1.100.1`; no nightly and no `RUSTC_BOOTSTRAP`.
- [x] Plain `gpui` (no gpui-component) pinned to an exact version; `tray-icon` 0.28 used; `gtk` version matches the one libappindicator pulls.
- [ ] Window opens at 800×600 default, minimum 480×520, resizable. Not verified: the code sets these, but the window geometry was not looked at on screen.
- [x] Linux: a dedicated thread runs `gtk::init()`, builds the tray and runs `gtk::main()`. macOS/Windows: tray built on the main thread inside GPUI's run callback. Linux verified by launching; macOS/Windows only type-checked on Linux.
- [ ] Explicit-quit mode: closing the window hides it to the tray; the process and tray stay alive. Not verified interactively (see Manual check).
- [ ] Tray menu offers show/hide window, play/pause and quit. The play/pause entry shows Play or Pause to match the current state, both ways. Not verified interactively; the label logic is unit-tested.
- [ ] Menu events are drained by a foreground task about every 50 ms, with idle CPU near 0. Idle CPU not measured.
- [ ] Media controls (souvlaki, in `core`) work for media keys and the OS controls (MPRIS, Now Playing, SMTC). Not verified (see Manual check).
- [ ] Second launch signals the running instance to show its window and exits (same behaviour as 0.4.4). Exit verified (second launch exits in about 26 ms, status 0); the running instance showing its window is not verified (see Manual check).
- [x] Manual check: write a CHECK checklist under `## Manual check` covering tray, close-to-tray, tray play/pause, media keys, OS media controls and single instance, on both Wayland and X11 (X11 needs `libxkbcommon-x11`). Leave the boxes for the maintainer to tick.
- [x] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.

## Manual check

Run `somafm-gpui` from `src-tauri/target/debug/`. Both Wayland and X11 are built in (the `x11` feature needs `libxkbcommon-x11-dev` at build time). Force X11 with `env -u WAYLAND_DISPLAY`.

Wayland:
- [ ] Tray icon appears with the menu Hide, Play, Quit (GNOME needs the AppIndicator extension).
- [ ] Window opens at 800×600, resizable, minimum 480×520.
- [ ] Closing the window with its titlebar X hides it; the tray icon and process stay up; the menu entry reads Show.
- [ ] Tray Show reopens the window; the entry reads Hide again.
- [ ] Tray Play starts the last Station (Play becomes Pause); Pause stops it (Pause becomes Play). Both ways, with the window closed.
- [ ] Media keys (play/pause, stop) control playback with the window open and closed.
- [ ] OS media controls (MPRIS, e.g. `playerctl -p somafm`) show the Station and control playback.
- [ ] Second launch (run `somafm-gpui` again) exits at once and brings the running window to front.
- [ ] Tray Quit exits the process and removes the tray icon.

X11 (force with `env -u WAYLAND_DISPLAY`):
- [ ] Repeat every Wayland item.

Tauri interop (both builds installed):
- [ ] Launching `somafm-gpui` while the Tauri app runs brings the Tauri window forward and exits; the reverse also holds.

Windows:
- [ ] OS media controls (SMTC) still work after closing the window and reopening it from the tray (they are re-registered with each new window's handle).

Not checked on Linux: macOS and Windows (tray, media controls, single instance, window HWND for SMTC).

## Comments

Parity items not covered by this issue's acceptance criteria. Left for later issues or the cutover:
- Ctrl/Cmd+Q accelerator (the Tauri app menu's Quit) is not ported.
- Tray left-click toggling the window (Tauri's `TrayIconEvent::Click`) is not ported.
- Tray Favourites submenu and the now-playing line are not ported.
- macOS Dock reopen (Tauri's `RunEvent::Reopen`) is not ported.
- Single instance on macOS and Windows uses a local socket or named pipe, so it does not detect a running Tauri build. Tauri uses a named mutex and a window message on Windows. Linux D-Bus does interoperate with Tauri.
