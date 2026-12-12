# 06 Settings popover and window state

Status: ready-for-agent
Blocked by: 04

## Goal
The settings popover with the same options as today, the Visualizer and Fade toggles with their defaults, and saved window size and position. Covers user stories 17, 18, 19, 24, 30.

## Spec sections
- [Implementation Decisions](../spec.md#implementation-decisions) (Window state, phase 6)
- [Testing Decisions](../spec.md#testing-decisions) (Seam 2)
- [Out of Scope](../spec.md#out-of-scope) (no migration of Tauri's saved window state)
- [User Stories](../spec.md#user-stories)

## Acceptance criteria
- [x] The settings popover offers the same options as the current Svelte settings popover, backed by `core` settings.
- [x] The Visualizer can be turned off in settings.
- [~] On first run the Visualizer is off by default when the OS reduced-motion preference is set.
- [~] The Fade setting turns Fades on start, stop and Station switch on or off.
- [~] Window size and position are saved on change and restored on launch, replacing `tauri-plugin-window-state`.
- [x] The first GPUI launch opens at the default size; Tauri's saved window state is not migrated.
- [x] Every popover control has an accessible role, name and state.
- [x] Headless `TestAppContext` tests cover the settings popover toggles and the Visualizer shown only while playing.
- [x] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.

`[~]` means built and tested as far as headless allows, with something unverified (see Notes).

## Notes

- Popover: `settings_menu.rs`, an entity holding the gear and the popover, at the right of the nav row (the Svelte TopBar spot), above every screen. Same two options as `SettingsPopover.svelte`: "Fade audio" and "Show visualizer", read from and written to `core` (`settings()`, `set_fade_audio`, `set_show_visualizer`). The menu emits `SettingsChanged`; the Root re-reads the core so the Player screen follows at once (the Visualizer has the extra condition "only while playing"). The popover stays open while toggling.
- Accessibility: the gear is a Button named "Settings" with an expanded state; the popover is a Dialog named "Settings"; each option is a CheckBox with a name and a toggled state. Opening focuses the first option, Escape closes and returns focus to the gear, a press outside closes (a press on the gear is its own toggle, so the gear's bounds are tracked to tell them apart).
- Reduced motion: `os.rs` `prefers_reduced_motion()` runs once in `main` right after `Core::new`, only when the core says the settings file is a first-run one (`Core::first_run_armed`), so normal launches never shell out; it goes to `core.apply_reduced_motion_default` (the core applies it only to a first-run file, as in Tauri). Windows reads SPI_GETCLIENTAREAANIMATION through `windows-sys` (new target dependency, already in the lock tree); macOS runs `defaults read com.apple.universalaccess reduceMotion`; Linux runs `gsettings get org.gnome.desktop.interface enable-animations` (GNOME only; other desktops read false). Only the output parsing is tested; the real OS calls were not exercised against a changed preference.
- Window state: pure logic in `core/src/window_state.rs` (`window-state.json` in the config dir, plain JSON, logical px): `load`, `save` (atomic; never saves a minimised window's parked position or non-finite values) and `place` (default 800x600 centred when nothing saved or the file is invalid; raised to the 480x520 minimum; shrunk to the biggest display; centred, same size, when too little of it is on any display). Tauri's `.window-state.json` is a different file and never read. The shell (`main.rs`) applies `place` at open and saves the rectangle 500 ms after the last move or resize (`observe_window_bounds`).
- Tests: core `window_state` (11); `settings_menu` (open/close, Escape and focus, press outside, toggles and core write-back); `root` (gear on every screen, toggles reach the core); `player` (the Visualizer setting decides whether a playing Station shows it, alongside the existing only-while-playing test).

Shortcuts and unverified:
- Not looked at on screen, and the window state was not run by hand: restoring and saving on a real window (move, resize, relaunch) is covered only by the core logic tests and a clean build.
- A maximised or fullscreen window saves its restore bounds and reopens as a normal window.
- The latest rectangle is kept in `window_state::Pending` and flushed synchronously when the window closes (close-to-tray), when the tray hides it, and on Quit, so a quick quit keeps the last move. The flush logic is tested in core; the shell wiring was not run by hand.
- DPI and mixed-monitor coordinate handling (scale factors, negative origins on a monitor left of the primary) is unverified: values are gpui logical pixels as reported.
- Fade: the core already gates Fades on `fade_audio`; the GPUI side only flips the setting. No new Fade test here.
- No `aria-haspopup` equivalent in gpui 0.3; the gear carries expanded only. The popover is not a focus trap.
- The brand label of the Svelte TopBar is not ported.
