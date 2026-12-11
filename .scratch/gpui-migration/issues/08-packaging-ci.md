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
- [ ] cargo-packager is pinned to an exact version and run from the existing release workflow on ubuntu-22.04, macos-latest and windows-latest. Wired in `.github/workflows/release.yml` (`cargo install cargo-packager --version 0.11.8 --locked`); not yet run on CI.
- [ ] Outputs: .deb and AppImage on Linux, a signed .dmg/.app on macOS, and .msi or NSIS on Windows. No RPM. Partly done: `.deb` built locally with cargo-packager 0.11.8. AppImage is dropped from CI (see `release.yml` comment). macOS `.dmg` and Windows NSIS not built anywhere yet. Signing: the repo has no Apple signing secrets or env today, so the macOS output is unsigned unless `APPLE_*` env is added to the workflow.
- [x] Release tags and version sources stay as `AGENTS.md` describes; `tauri.conf.json` stays in the list until 09. The GPUI packaging reads the version from `src-tauri/Cargo.toml`; nothing else changed.
- [x] Linux build deps in CI and docs change from webkit2gtk to: fontconfig, wayland, xkbcommon (+ xkbcommon-x11), xcb, Vulkan loader, GTK 3, ayatana-appindicator and libdbus. webkit2gtk and librsvg stay only for the Tauri build, with comments. Package names checked with `apt-cache` on Ubuntu 26.04; not installed on the 22.04 runner.
- [ ] The packaging step succeeds on all three runners. Needs a CI run (not triggered).
- [x] Manual check: write a CHECK checklist under `## Manual check` for installing and launching each artifact on Linux, macOS and Windows. Leave the boxes for the maintainer to tick.
- [x] `cargo test` and `cargo clippy` pass; the Tauri binary and the GPUI binary both build. `cargo test --workspace` passes; `cargo clippy --workspace --all-targets -- -D warnings` passes (the Tauri 2.13 `icon_as_template` deprecation in `src-tauri/src/tray.rs` was replaced by `icon_templated`).

## Manual check

Install and launch each artifact from the release (or a local `cargo packager` run from `src-tauri/gpui`). The artifacts are the GPUI build (`somafm-gpui`); the Tauri artifacts are unchanged.

Linux (`.deb`, built as `somafm-gpui_<version>_amd64.deb`; package name `somafm`):
- [ ] `sudo apt install ./somafm-gpui_<version>_amd64.deb` installs with no unresolved dependencies (the `Depends` list is set by hand in `Packager.toml`).
- [ ] Launch `somafm-gpui` from the application menu or shell: window opens at 800×600 on the Player screen (the Grid comes with issue 04), and a Station plays.
- [ ] Tray icon and media keys work on the installed build (GNOME needs the AppIndicator extension).
- [ ] Launch works under both Wayland and X11 (`env -u WAYLAND_DISPLAY`).
- [ ] `sudo apt remove somafm` removes the app cleanly.

macOS (`.dmg`):
- [ ] Open the `.dmg` and drag the app to `/Applications`. Gatekeeper accepts it (signed and notarized; if it is not, record that here).
- [ ] Launch from `/Applications`: window opens and a Station plays.
- [ ] Tray icon appears and its menu works.

Windows (NSIS `-setup.exe`):
- [ ] Run the installer per-user with no admin prompt; SmartScreen is handled (record the prompt if shown).
- [ ] Launch from the Start menu: window opens and a Station plays.
- [ ] Uninstall from Settings removes the app.

Record the OS version, the artifact name and pass/fail per item under the checklist.
