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
- [ ] A heart toggle appears on the Now playing track, on each Station history row and in the NowPlayingBar. It is filled when (Station id, raw) is liked, and absent when there is no current track.
- [ ] The current track's raw is the Now playing raw; a history row's raw is "artist - title".
- [ ] Clicking a heart toggles the Liked track through `core`; no other track can be liked.
- [ ] Hearts on the Now playing track and a history row dedupe to one Liked track when raw matches.
- [ ] The Liked view lists Liked tracks grouped as today.
- [ ] A Liked track can be removed and the removal can be undone.
- [ ] Search links on Liked tracks open through the OS opener.
- [ ] Each heart has an accessible name and a pressed/filled state.
- [ ] Headless `TestAppContext` tests cover heart toggling and dedupe, Liked remove/undo and grouping.
- [ ] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.
