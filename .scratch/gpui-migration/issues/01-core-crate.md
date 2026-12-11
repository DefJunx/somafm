# 01 Core crate and plain-JSON persistence

Status: ready-for-agent
Blocked by: none

## Goal
Move the audio engine, feed, settings, Liked tracks, Station history and media controls into a UI-agnostic `core` crate, with the Tauri app still working on top of it. Covers user stories 31, 32, 33, 34, 41, 43.

## Spec sections
- [Implementation Decisions](../spec.md#implementation-decisions) (phase 1, `core` crate, Persistence without tauri-plugin-store)
- [Testing Decisions](../spec.md#testing-decisions) (Seam 1)
- [User Stories](../spec.md#user-stories)

## Acceptance criteria
- [x] `core` has no Tauri or GPUI dependency and owns the player (reducer, shell, decode, ICY, PLS/Mirror, Fade, spectrum), feed, settings, Liked tracks, Station history and media controls.
- [x] `core`'s public interface exposes the operations the Tauri commands expose today, plus subscriptions for player state changes and Visualizer bands.
- [x] The Tauri app keeps working on `core`: Tauri commands become one-line wrappers and the app behaves as before.
- [x] A plain-JSON `Persist` file backend reads and writes `settings.json` (app config dir), `liked-tracks.json` (app data dir) and `channels.json` (app cache dir), resolved from identifier `dev.defjunx.somafm` exactly as Tauri resolves them.
- [x] Same keys, same `schemaVersion`, same lenient-load and `.bak` rules; unknown keys are preserved. No data migration step.
- [x] A test proves the plain-JSON backend reads files written by the `tauri-plugin-store` backend, keeps unknown keys, and recovers from `.bak`.
- [x] Existing player, decode/Fade/spectrum, ICY/PLS/Mirror, feed, settings and Liked tests move into `core` with their modules, in spirit unchanged; no test asserts on private fields.
- [x] `cargo test` and `cargo clippy` pass; the Tauri binary builds. (The GPUI binary does not exist yet.)
