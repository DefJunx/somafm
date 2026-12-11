# Move from Tauri to Rust + GPUI spec

Status: ready-for-agent

Replace the Tauri shell and the Svelte webview UI with a native GPUI UI, keeping every user-visible feature. Terms (Station, Grid, Tile, Player screen, Active station, Now playing, Favourite, Mirror, Theme, Skeleton tile, Status badge, Station history, Liked track, Fade, Visualizer) follow `GLOSSARY.md`. Decision recorded in `docs/adr/0004-gpui-instead-of-tauri.md`; ADR 0001 (native Rust audio) and ADR 0003 (DSP in the decode loop) still hold unchanged.

## Problem Statement

The app is two programs in one: a Rust audio engine and a Svelte UI in a system webview. On Linux that webview is webkit2gtk, a large runtime dependency that the user has to have installed and that the app pays for in memory and startup time. Working on the app means working in two languages and two toolchains (Rust and Svelte/TypeScript) with an IPC layer of commands and events in between, which every feature has to cross twice.

## Solution

The app becomes a single all-Rust program. The audio engine, feed, settings, Liked tracks and Station history move into a UI-agnostic `core` crate. A new GPUI binary draws the same screens (Grid, Player screen, Liked view, NowPlayingBar, settings popover) with the same Theme, and talks to `core` directly instead of over IPC. The tray, close-to-tray, media keys, single-instance bring-to-front and saved window state work as they do today. Existing users keep their settings and Liked tracks across the upgrade. The Tauri binary keeps shipping until the GPUI one reaches full parity, then Tauri and Svelte are deleted.

## User Stories

1. As a listener, I want the app to start without a webview runtime, so that it launches fast and works on Linux without webkit2gtk.
2. As a listener, I want the Grid to show every Station as an image Tile, so that I can pick a Station the same way I do today.
3. As a listener, I want Skeleton tiles while Stations load, so that I know the Grid is coming.
4. As a listener, I want Station images loaded from SomaFM, so that Tiles look the same as before.
5. As a listener, I want hovering a Tile to reveal its play control, so that I can start a Station from the Grid.
6. As a listener, I want the Active station marked in the Grid, so that I can see what is playing.
7. As a listener, I want each Tile's Status badge to show playing, paused or error, so that I know a Station's state at a glance.
8. As a listener, I want to star a Station as a Favourite, so that I can find it quickly.
9. As a listener, I want the favourites-only filter, so that the Grid shows just my Favourites.
10. As a listener, I want to open the Player screen for a Station, so that I see its transport, volume and Now playing track.
11. As a listener, I want play and stop on the Player screen, so that I control playback.
12. As a listener, I want a volume control that is remembered between launches, so that I don't reset it every time.
13. As a listener, I want the Now playing track shown and updated as it changes, so that I know what I'm hearing.
14. As a listener, I want Station history under the Now playing track, so that I can see what played recently.
15. As a listener, I want "History unavailable" when the history fetch fails, so that the screen does not look broken.
16. As a listener, I want the Visualizer on the Player screen while a Station plays, so that the app shows the music moving.
17. As a listener, I want to turn the Visualizer off in settings, so that I can have a calmer screen.
18. As a listener with reduced motion set in my OS, I want the Visualizer off by default on first run, so that the app respects my preference.
19. As a listener, I want Fades on start, stop and Station switch, with the setting to turn them off, so that changes are not abrupt unless I choose.
20. As a listener, I want to heart the Now playing track and Station history rows, so that I can keep tracks I like.
21. As a listener, I want the Liked view listing my Liked tracks grouped as today, so that I can find them later.
22. As a listener, I want to remove a Liked track and undo the removal, so that a misclick is not permanent.
23. As a listener, I want the NowPlayingBar on other screens, so that I can see and control playback from anywhere.
24. As a listener, I want the settings popover with the same options, so that nothing I could configure goes away.
25. As a listener, I want closing the window to hide it to the tray while playback continues, so that the music keeps going.
26. As a listener, I want the tray menu to show/hide the window, play/pause and quit, so that I control the app without its window.
27. As a listener, I want the tray's play/pause entry to reflect the current state, so that the menu is not misleading.
28. As a listener, I want media keys and the OS media controls (MPRIS on Linux, Now Playing on macOS, SMTC on Windows) to work, so that I control playback from my keyboard and desktop.
29. As a listener, I want launching the app again to bring back the running instance, so that I never get two players.
30. As a listener, I want the window's size and position remembered, so that it opens where I left it.
31. As an existing user, I want my settings (volume, Favourites, last Station, toggles) kept after upgrading, so that the upgrade costs me nothing.
32. As an existing user, I want my Liked tracks kept after upgrading, so that I don't lose my list.
33. As a listener, I want the last played Station restored on launch (not auto-played), so that resuming is one click.
34. As a listener, I want a failing Mirror to fall back to another, so that playback survives one server going down.
35. As a screen-reader user, I want every control (Tiles, transport, volume, heart, settings, tray-opened window) to have a role, name and state, so that I can use the app with Orca, VoiceOver or Narrator.
36. As a keyboard user, I want to reach and operate every control with the keyboard, with visible focus, so that I don't need a mouse.
37. As a Linux user, I want the app to work under both Wayland and X11, so that my session type doesn't matter.
38. As a macOS user, I want a signed .dmg/.app, so that I can install it the usual way.
39. As a Windows user, I want an .msi or NSIS installer, so that I can install it the usual way.
40. As a Linux user, I want a .deb and an AppImage, so that I can install it on Debian-likes or run it anywhere.
41. As the maintainer, I want one language and one toolchain, so that features don't cross an IPC boundary.
42. As the maintainer, I want the GPUI and Rust versions pinned, so that a breaking gpui release never lands by accident.
43. As the maintainer, I want the Tauri app to keep working and shipping until GPUI reaches parity, so that I can stop the migration at any step without a broken release.

## Implementation Decisions

- **Phasing (in this order):** (1) split out `core` with Tauri still working on it; (2) GPUI shell: window, tray, close-to-tray, single-instance, media controls; (3) Player screen with play/stop, volume, Now playing, Station history, Visualizer; (4) Grid and Tiles with images, Favourites, Status badges; (5) Liked view and hearts; (6) settings popover and window state; (7) screen-reader check under Orca (VoiceOver and Narrator when available); (8) cargo-packager in CI on all three OSes, can start any time after (2); (9) delete Tauri and Svelte. Each phase leaves both binaries building.
- **`core` crate** owns the player (reducer, shell, decode, ICY, PLS/Mirror, Fade, spectrum/Visualizer), the feed, settings, Liked tracks, Station history and media controls (souvlaki). It has no Tauri or GPUI dependency. Its public interface is the operations the Tauri commands expose today (get/refresh Stations, player state, play, stop, set volume, settings toggles, Favourites, Station history, list/toggle/remove/restore Liked tracks) plus subscriptions for the two pushed streams (player state changes, Visualizer bands). Both UIs are thin adapters over that interface; the Tauri commands become one-line wrappers.
- **Persistence without `tauri-plugin-store`:** `core` keeps the existing `Persist` seam and gets a plain-JSON file backend. It reads and writes the same files in the same places: `settings.json` in the app config dir, `liked-tracks.json` in the app data dir, `channels.json` in the app cache dir, all resolved from the identifier `dev.defjunx.somafm` exactly as Tauri resolves them. Same keys, same `schemaVersion`, same lenient-load and `.bak` rules, unknown keys preserved. No data migration step: the files are already plain JSON.
- **GPUI:** plain `gpui` (no gpui-component), pinned to an exact version and upgraded on purpose one bump per commit. Toolchain pinned with `rust-toolchain.toml` to `1.100.1`; gpui 0.3.0/main needs `str::trim_prefix` and `std::mem::DropGuard`, which are stable from 1.100. No nightly, no `RUSTC_BOOTSTRAP`.
- **Look:** port the current Theme, layout and the Schibsted Grotesk font as closely as GPUI allows. No redesign.
- **Station images:** loaded with gpui's `img()` from their SomaFM URLs, with an HTTP client registered on the app (`with_http_client`), reusing the existing `reqwest` (rustls) stack.
- **Tray (proven by the spike):** `tray-icon` (0.28, muda menus). On Linux a dedicated thread runs `gtk::init()`, builds the tray and runs `gtk::main()`; on macOS/Windows the tray is built on the main thread inside GPUI's run callback. Menu events reach GPUI through a foreground task that drains `MenuEvent::receiver()` every ~50 ms (idle CPU measured at 0). Label updates (Play vs Pause) go the other way, posted to the GTK thread on Linux. The app runs in explicit-quit mode so closing the window leaves the process and tray alive. The `gtk` crate version must match the one `libappindicator` pulls (0.18 conflicted, 0.19 worked). Spike shape, trimmed:

  ```rust
  // from the spike: Linux tray thread + GPUI-side event drain
  #[cfg(target_os = "linux")]
  std::thread::spawn(|| { gtk::init().unwrap(); let _tray = build_tray(); gtk::main(); });

  cx.spawn(async move |cx| loop {
      while let Ok(ev) = MenuEvent::receiver().try_recv() { /* update GPUI state */ }
      cx.background_executor().timer(Duration::from_millis(50)).await;
  }).detach();
  ```
- **Single instance:** a replacement for `tauri-plugin-single-instance` that, on second launch, signals the running instance to show its window and exits (same behaviour as 0.4.4).
- **Window state:** size and position saved on change and restored on launch, replacing `tauri-plugin-window-state`. Default 800×600, minimum 480×520, resizable, as today.
- **External links** (search links on Liked tracks) open through the OS opener, replacing `tauri-plugin-opener`.
- **Accessibility:** every interactive element gets an AccessKit role, name and state through gpui's accessibility API, matching the aria roles/names the Svelte views have today.
- **Packaging:** cargo-packager, pinned exactly, run from the existing release workflow (ubuntu-22.04, macos-latest, windows-latest). Outputs: .deb, AppImage, .dmg/.app, .msi or NSIS. RPM is dropped. Release tags and version sources stay as `AGENTS.md` describes, minus `tauri.conf.json` once Tauri is deleted.
- **Linux build deps** in CI and docs change from webkit2gtk to: fontconfig, wayland, xkbcommon (+ xkbcommon-x11), xcb, Vulkan loader, GTK 3 and ayatana-appindicator (for the tray), libdbus (souvlaki).

## Testing Decisions

- A good test drives behaviour through a public interface and checks what a user or caller would observe; it never asserts on private fields, render internals or pixel layout.
- **Seam 1, `core`'s public interface:** the existing Rust tests move with their modules unchanged in spirit: player reducer and shell tests, decode/Fade/spectrum tests with the `NullSink` and synthetic tone fixture, ICY/PLS/Mirror tests, feed tests with the channels fixture and a local server, settings and Liked tests over a temp dir. New tests cover the plain-JSON `Persist` backend reading files written by the `tauri-plugin-store` backend (same keys, unknown keys kept, `.bak` recovery).
- **Seam 2, GPUI views via gpui's `TestAppContext`:** headless, against `core` with a fake sink and fixture feed. Covers the behaviours today's Svelte view tests cover: Grid filtering by Favourites and the Active station mark, heart toggling and dedupe between the Now playing track and history rows, Liked remove/undo and grouping, settings popover toggles, Visualizer shown only while playing on the Player screen. Prior art: the Vitest view tests (`views.test.ts`, `liked.test.ts`, `history-likes.test.ts`, `settings-popover.test.ts`, `visualizer.test.ts`) define the cases to port.
- Tray, media keys, single instance, Wayland/X11, screen readers and installers are checked by hand per platform with a written checklist (like the spike's `CHECK.md`), not automated.
- `cargo test` and `cargo clippy` gate every phase; `pnpm check` and Vitest stay until phase 9 deletes the Svelte app.

## Out of Scope

- Any redesign or new feature; this is a port.
- AAC / HE-AAC streams (ADR 0001 still applies: MP3 only).
- RPM packages.
- An auto-updater.
- Migrating Tauri's saved window size/position: the first GPUI launch opens at the default size.
- gpui-component or any other widget library.
- Mobile or web targets.

## Further Notes

- Spike result (2026-12-11, Linux/Wayland, manually checked): GPUI + `tray-icon` window, tray menu, close-to-tray, reopen with state kept and clean quit all work. Untested: X11 (needs `libxkbcommon-x11` dev package), macOS and Windows; these are parity checks in phases 2 and 8.
- gpui is pre-1.0 and its releases can break the API. Pinning plus deliberate one-bump-per-commit upgrades keeps that cost visible.
- cargo-packager's last release is 0.11.8 (2025-11); unreleased main renames installer files, so pin and read the changelog before any bump.
- GNOME needs the AppIndicator shell extension for any tray icon to show; this is unchanged from Tauri.
- Screen-reader support in GPUI exists (AccessKit) but its quality under Orca and Narrator is unverified; phase 7 can block cutover.
