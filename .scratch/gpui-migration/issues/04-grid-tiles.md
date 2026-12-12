# 04 Grid and Tiles: images, Favourites, Status badges, NowPlayingBar

Status: ready-for-agent
Blocked by: 03

## Goal
The Grid of image Tiles with Skeleton tiles, hover play control, Active station mark, Status badges, Favourites and the favourites-only filter, plus the NowPlayingBar on the other screens. Covers user stories 2, 3, 4, 5, 6, 7, 8, 9, 23.

## Spec sections
- [Implementation Decisions](../spec.md#implementation-decisions) (Station images, Accessibility, phase 4)
- [Testing Decisions](../spec.md#testing-decisions) (Seam 2)
- [User Stories](../spec.md#user-stories)

## Acceptance criteria
- [x] The Grid shows every Station as an image Tile.
- [x] Station images load with gpui `img()` from their SomaFM URLs, through an HTTP client registered with `with_http_client` that reuses the existing `reqwest` (rustls) stack.
- [x] Skeleton tiles show while Stations load.
- [x] Hovering a Tile reveals its play control.
- [x] The Active station is marked in the Grid.
- [x] Each Tile's Status badge shows playing, paused or error.
- [x] Favourites can be starred, and the favourites-only filter shows just the Favourites.
- [x] The NowPlayingBar is visible on the Grid and the other screens, with playback control.
- [x] Every Tile and the Favourite toggle have an AccessKit role, name and state.
- [x] Headless `TestAppContext` tests with a fake sink and fixture feed cover Grid filtering by Favourites and the Active station mark.
- [x] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.

## Notes

- Screens: a `Root` view shows the Grid or the Player screen above the NowPlayingBar. A "Stations" button goes back; the Grid stays alive under the Player so its filters survive. Genre chips and the "Can't reach SomaFM" empty state with Retry are ported for parity with the Svelte Grid.
- The Favourite star is on the Player screen (as in Svelte), not on Tiles.
- Station images load through `ReqwestClient` (`http.rs`), which runs reqwest on the core's tokio runtime. The art falls back to the Station name when an image fails.
- Tiles are `Role::Button` named "Play <title>" with `selected` marking the Active station; the badge is `Role::Status`.

Shortcuts:
- The Grid cannot tell "first fetch pending" from "first fetch failed" (the core only exposes `loaded`), so Skeleton tiles show for at most 10 s (`GIVE_UP`), then the empty state. The core could expose a `ready` flag later.
- Skeleton tiles are static: no shimmer, and not hidden from assistive tech.
- The tile play control reveals on pointer hover only, not on keyboard focus.
- Tile width comes from the window width; no scrollbar offset is applied (unchecked by eye).
- The NowPlayingBar has no heart (issue 05).
