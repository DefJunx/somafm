# 05 Liked view and hearts

Status: ready-for-agent
Blocked by: 04

## Goal
Hearts on the current track, history rows and NowPlayingBar, plus the Liked view with grouping, remove and undo, and external search links. Covers user stories 20, 21, 22.

## Spec sections
- [Implementation Decisions](../spec.md#implementation-decisions) (External links, Accessibility, phase 5)
- [Testing Decisions](../spec.md#testing-decisions) (Seam 2)
- [User Stories](../spec.md#user-stories)

## Acceptance criteria
- [x] A heart toggle appears on the Now playing track, on each Station history row and in the NowPlayingBar. It is filled when (Station id, raw) is liked, and absent when there is no current track.
- [x] The current track's raw is the Now playing raw; a history row's raw is "artist - title".
- [x] Clicking a heart toggles the Liked track through `core`; no other track can be liked.
- [x] Hearts on the Now playing track and a history row dedupe to one Liked track when raw matches.
- [x] The Liked view lists Liked tracks grouped as today. Grouping is tested; the on-screen look is not checked by eye.
- [x] A Liked track can be removed and the removal can be undone.
- [x] Search links on Liked tracks open through the OS opener. Verified with a recording opener; the real `open` call was not run (it would launch a browser).
- [x] Each heart has an accessible name and a pressed/filled state.
- [x] Headless `TestAppContext` tests cover heart toggling and dedupe, Liked remove/undo and grouping.
- [x] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.

## Notes

- Screens: a nav row above every screen (`Stations`, `Liked`) replaces the old Back button, as the Svelte TopBar does. Where you are, the entry is an outlined label; elsewhere it is a button (`Stations` keeps the "back" id). Liked replaces the Player screen (Visualizer off); Back and "Browse stations" return to the Grid.
- Hearts: `parts::heart_button` is a `Role::Button` named "Like <artist – title>" / "Unlike ...", with a toggled state (the Svelte `aria-pressed`), filled sodium when liked. They sit on the Now playing track and the NowPlayingBar (only when there is a current track) and on every Station history row (always, as in Svelte). A liked history row also carries the doubled 1px sodium line at its left edge (5px in when it is the live row), per DESIGN.md. The Now playing raw is the core's; a history row's raw is the core's `HistoryEntry.raw` ("artist - title" through `icy::now_playing`). Likes go through `Core::toggle_like`, so the same (Station, raw) is one Liked track whichever heart is used. Hearts reread `list_liked` after each toggle, and the Player screen tells the Root (`PlayerEvent`) so the bar agrees at once, without waiting for the core's event.
- Logic is ported with tests mirroring the Svelte ones: `tracks.rs` (split, display text, URL-encoded search links) and `liked_groups.rs` (Today, Yesterday, This week, month; midnight-based; future dates are today). Grouping is generic over the time zone so tests run in UTC; the app uses `Local`.
- Liked view: rows have the Station art (plays the Station), title and artist, Station name (plays), a heart mark, the time (HH:MM in recent groups, "d Mon" otherwise), then Copy, the three search links, and Remove. Removing shows a "Removed <title>" toast with Undo for 5 s; undo restores through `restore_liked` with the original time. External links open through the `open` crate (`open::that_detached`), behind an injectable `Opener` so tests record URLs.
- Tests: heart toggle and dedupe, no heart without a track (`player.rs`); the bar heart, Liked navigation and Browse (`root.rs`); empty state, listing, remove/undo, undo timing, search links and play (`liked.rs`). The fixtures have no ICY stream, so those tests set the Now playing track by hand.

Shortcuts:
- Parity gap, left for later: no filter box on the Liked view (Svelte `filterLiked`, with its "No liked tracks match" empty state and "Clear filter" button). gpui 0.3 has no text input. Not in the acceptance criteria.
- Row actions are always visible, as in Svelte's narrow layout, not revealed on hover or focus-within.
- The row time is a fixed 24-hour HH:MM, and the month heading uses English names (chrono), where Svelte uses the locale.
- The toast is a status node that is not announced as a live region (gpui 0.3 has no live setter); "Copied" has no live announcement either, only the button's name changes.
- Stale Liked rows are not animated out (no collapse transition).
- The history row's liked emphasis is the brighter text and the filled heart; Svelte's extra left mark is not drawn.
- Not looked at on screen: layout and look are unchecked by eye.
- While here, two Windows-only clippy lints that failed `-D warnings` on this toolchain were silenced with `#[allow]` (`gpui/src/main.rs`, `src/lib.rs`).
