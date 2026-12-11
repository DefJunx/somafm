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
- [ ] Look: the current Theme, layout and Schibsted Grotesk font are ported as closely as GPUI allows; no redesign. Not looked at on screen: the font is bundled and registered, but its rendering and the layout are unchecked; Station art waits for issue 04.
- [x] The Player screen opens for a Station and shows transport, volume and the Now playing track. The Now playing text itself is not exercised by a test (no ICY fixture).
- [x] Play and stop work through `core`.
- [x] The volume control is saved in settings and restored on the next launch.
- [ ] The Now playing track updates as `core`'s player state changes arrive. Wired (a core event re-reads the screen), but no test changes the track.
- [x] Station history appears under the Now playing track; when the history fetch fails it shows "History unavailable".
- [ ] Fades run on start, stop and Station switch (the setting to turn them off comes in 06). Left to core: its fade tests cover start and stop; switch and the audible result are not checked here.
- [x] The Visualizer is drawn from `core`'s band subscription only while a Station plays on the Player screen.
- [x] The last played Station is restored on launch as the selected Station, not auto-played.
- [x] Every control on this screen has an AccessKit role, name and state. Checked in the accessibility tree for Play, Mute, Volume, the title and the status.
- [x] Headless `TestAppContext` tests with a fake sink and fixture feed cover the Visualizer shown only while playing and the "History unavailable" state.
- [x] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build. Workspace clippy with `-D warnings` passes (the Tauri tray deprecation was fixed separately in `src/tray.rs`).

## Comments

Styling that gpui 0.3 cannot express, or expresses differently:
- Letter spacing (the 0.14em label on "STATION HISTORY" and the 0.1em status word) is not applied: gpui 0.3 has no letter-spacing style.
- Focus ring: gpui 0.3 has no outline, so focus is a 2px border in the Station hue, not a 2px outline at a 2px offset.
- Busy/disabled: gpui 0.3 has no AccessKit disabled or busy setter. While Connecting the button is named "Connecting", dimmed, and advertises no Click action (covered by `controls_expose_a_role_name_and_state`).
- Live bloom: a 4px box shadow at 35% of the Station hue on the live plate edge and the Visualizer. On the Visualizer it glows the whole box, not just the drawn bars.
- Retry is filled like Play; Stop and Connecting stay outlined.

Shortcuts (also marked in the code):
- History time is a fixed 24-hour HH:MM; Svelte uses the locale's format.
- Dragging the volume stops at the track edge: pointer moves reach only the track, so use `on_drag_move` to follow past it.

Not in this issue, left for the issues named:
- Station art (04: needs the HTTP client for `img()`); the Player shows the Station name in the art slot until then.
- Station rail and top bar (navigation, 04 and 05), the heart buttons (05), the Favourite star (04) and the settings popover (06).
- Status-dot pulse, the Connecting spinner and the Visualizer's flat line while paused are not ported; the Visualizer is shown only while Playing, as the acceptance criteria say.
- Volume steps are 0.05 with the arrow keys and screen-reader increments (the range input steps 0.01).
