# 09 Delete Tauri and Svelte

Status: ready-for-agent
Blocked by: 07, 08

## Goal
Remove the Tauri shell and the Svelte UI once GPUI has reached parity, leaving one all-Rust program. Covers user stories 41 and 43.

## Spec sections
- [Implementation Decisions](../spec.md#implementation-decisions) (phase 9, Packaging)
- [Testing Decisions](../spec.md#testing-decisions) (`pnpm check` and Vitest stay until phase 9)
- [User Stories](../spec.md#user-stories)

## Acceptance criteria
- [ ] Gate: issue 07 is signed off (or its failures accepted) and issue 08 packaging works.
- [ ] The Tauri app and the Svelte/TypeScript app are removed, along with `pnpm check` and the Vitest suite.
- [ ] `tauri.conf.json` and `package.json` are gone, so the Cargo manifest version (and `Cargo.lock`) is the only version source and stays in step with the tag.
- [ ] The `AGENTS.md` versioning section lists only the Cargo version source.
- [ ] The release workflow runs without Tauri or pnpm steps.
- [ ] No Tauri or Svelte dependency remains in `Cargo.toml` or `Cargo.lock`.
- [ ] Stored data paths are unchanged (identifier `dev.defjunx.somafm`); no migration step is added.
- [ ] `cargo test` and `cargo clippy` pass; the GPUI binary builds.
