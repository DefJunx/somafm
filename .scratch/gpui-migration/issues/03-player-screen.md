# 03 Player screen: transport, volume, Now playing, history, Visualizer

Status: ready-for-agent
Blocked by: 02

## Goal
The Player screen for a Station, with play/stop, a remembered volume, the Now playing track, Station history, and the Visualizer, all on the ported Theme. Covers user stories 10, 11, 12, 13, 14, 15, 16, 19, 33.

## Spec sections
- [Implementation Decisions](../spec.md#implementation-decisions) (Look, phase 3)
- [Testing Decisions](../spec.md#testing-decisions) (Seam 2)
- [User Stories](../spec.md#user-stories)

## Acceptance criteria
- [ ] Look: the current Theme, layout and Schibsted Grotesk font are ported as closely as GPUI allows; no redesign.
- [ ] The Player screen opens for a Station and shows transport, volume and the Now playing track.
- [ ] Play and stop work through `core`.
- [ ] The volume control is saved in settings and restored on the next launch.
- [ ] The Now playing track updates as `core`'s player state changes arrive.
- [ ] Station history appears under the Now playing track; when the history fetch fails it shows "History unavailable".
- [ ] Fades run on start, stop and Station switch (the setting to turn them off comes in 06).
- [ ] The Visualizer is drawn from `core`'s band subscription only while a Station plays on the Player screen.
- [ ] The last played Station is restored on launch as the selected Station, not auto-played.
- [ ] Every control on this screen has an AccessKit role, name and state.
- [ ] Headless `TestAppContext` tests with a fake sink and fixture feed cover the Visualizer shown only while playing and the "History unavailable" state.
- [ ] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.
