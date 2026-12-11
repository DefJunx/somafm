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
- [ ] The settings popover offers the same options as the current Svelte settings popover, backed by `core` settings.
- [ ] The Visualizer can be turned off in settings.
- [ ] On first run the Visualizer is off by default when the OS reduced-motion preference is set.
- [ ] The Fade setting turns Fades on start, stop and Station switch on or off.
- [ ] Window size and position are saved on change and restored on launch, replacing `tauri-plugin-window-state`.
- [ ] The first GPUI launch opens at the default size; Tauri's saved window state is not migrated.
- [ ] Every popover control has an accessible role, name and state.
- [ ] Headless `TestAppContext` tests cover the settings popover toggles and the Visualizer shown only while playing.
- [ ] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.
