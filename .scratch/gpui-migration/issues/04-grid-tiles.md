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
- [ ] The Grid shows every Station as an image Tile.
- [ ] Station images load with gpui `img()` from their SomaFM URLs, through an HTTP client registered with `with_http_client` that reuses the existing `reqwest` (rustls) stack.
- [ ] Skeleton tiles show while Stations load.
- [ ] Hovering a Tile reveals its play control.
- [ ] The Active station is marked in the Grid.
- [ ] Each Tile's Status badge shows playing, paused or error.
- [ ] Favourites can be starred, and the favourites-only filter shows just the Favourites.
- [ ] The NowPlayingBar is visible on the Grid and the other screens, with playback control.
- [ ] Every Tile and the Favourite toggle have an AccessKit role, name and state.
- [ ] Headless `TestAppContext` tests with a fake sink and fixture feed cover Grid filtering by Favourites and the Active station mark.
- [ ] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.
