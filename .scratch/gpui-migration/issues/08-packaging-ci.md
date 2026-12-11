# 08 Packaging in CI on three OSes

Status: ready-for-agent
Blocked by: 02

## Goal
cargo-packager runs from the existing release workflow on all three OSes and produces the installers, and the Linux build deps change from webkit2gtk to the GPUI set. Covers user stories 38, 39, 40, 42.

## Spec sections
- [Implementation Decisions](../spec.md#implementation-decisions) (Packaging, Linux build deps, phase 8)
- [Testing Decisions](../spec.md#testing-decisions) (manual checks)
- [Further Notes](../spec.md#further-notes) (cargo-packager 0.11.8 pin)
- [User Stories](../spec.md#user-stories)

## Acceptance criteria
- [ ] cargo-packager is pinned to an exact version and run from the existing release workflow on ubuntu-22.04, macos-latest and windows-latest.
- [ ] Outputs: .deb and AppImage on Linux, a signed .dmg/.app on macOS, and .msi or NSIS on Windows. No RPM.
- [ ] Release tags and version sources stay as `AGENTS.md` describes; `tauri.conf.json` stays in the list until 09.
- [ ] Linux build deps in CI and docs change from webkit2gtk to: fontconfig, wayland, xkbcommon (+ xkbcommon-x11), xcb, Vulkan loader, GTK 3, ayatana-appindicator and libdbus.
- [ ] The packaging step succeeds on all three runners.
- [ ] Manual check: write a CHECK checklist under `## Manual check` for installing and launching each artifact on Linux, macOS and Windows. Leave the boxes for the maintainer to tick.
- [ ] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build.
