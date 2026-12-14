# somafm

An unofficial desktop player for [SomaFM](https://somafm.com), the listener-supported internet radio service. Built with Rust and [GPUI](https://www.gpui.rs).

> **Disclaimer:** This is an independent project. It is not affiliated with, endorsed by, or sponsored by SomaFM. SomaFM is a listener-supported, commercial-free service, so please consider [supporting them](https://somafm.com).

## Features

- Station grid showing every SomaFM channel, with a player screen for the selected station
- Now-playing track information
- Favourite stations
- Automatic reconnect when a stream drops, with fallback between a station's mirror servers
- System tray with a now-playing label, play/stop toggle, favourites and Show/Hide
- Closing the window hides it to the tray and playback continues; quit from the tray menu or with Cmd/Ctrl+Q
- Media keys and OS now-playing overlay via [souvlaki](https://crates.io/crates/souvlaki) (MPRIS on Linux, SMTC on Windows, MPNowPlaying on macOS)
- Native Rust audio pipeline (HTTP, Symphonia MP3 decoding, rodio output); see [ADR 0001](docs/adr/0001-native-rust-audio.md)
- Persistent settings and window state

## Platform support

| Platform | Status |
| --- | --- |
| Linux | Build and install verified (Bazzite 44 KDE) |
| macOS | Build scripts provided, unverified |
| Windows | Build scripts provided, unverified |

Platform notes:

- **Linux:** the tray uses AppIndicator, which is menu-only (no click events), so use Show/Hide in the tray menu. KDE shows the tray natively; stock GNOME needs the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/).
- **macOS:** the dock icon stays visible while the window is hidden; clicking it reopens the window.
- **Windows:** the tray icon appears in the notification area.

## Install

Prebuilt binaries for Linux, macOS and Windows are on the [releases page](https://github.com/DefJunx/somafm/releases); see [Verifying downloads](#verifying-downloads) to check them. Or build from source: full, platform-specific instructions (including the Linux toolbox build environment, runtime libraries and troubleshooting) are in [BUILD.md](BUILD.md).

| Platform | Build | Install |
| --- | --- | --- |
| Linux | `cargo build --release -p somafm-gpui --manifest-path src-tauri/Cargo.toml` (inside the toolbox, see [BUILD.md](BUILD.md)) | `./scripts/install-linux.sh` (installs to `~/.local`) |
| macOS | `cargo packager --release --formats dmg` from `src-tauri/gpui` | Open the generated `.dmg` |
| Windows | `cargo packager --release --formats nsis` from `src-tauri/gpui` | Run the generated NSIS installer |

## Verifying downloads

Each [release](https://github.com/DefJunx/somafm/releases) includes a `SHA256SUMS` file and a build provenance attestation for every artifact. To check a download:

1. Download the artifact and `SHA256SUMS` from the same release into one folder.
2. Check the checksum:

   ```bash
   sha256sum -c SHA256SUMS         # Linux
   shasum -a 256 -c SHA256SUMS     # macOS
   ```

   On Windows, run `Get-FileHash somafm-windows-x64-setup.exe -Algorithm SHA256` and compare the hash with the matching line in `SHA256SUMS`.

3. Verify the attestation with the [GitHub CLI](https://cli.github.com/):

   ```bash
   gh attestation verify somafm-linux-x86_64.tar.gz --repo DefJunx/somafm
   ```

A successful attestation check proves the file was built by this repository's release workflow from a specific commit. Attestations exist only for releases from 0.1.1 onwards; 0.1.0 has none.

## Build from source

Prerequisites: Rust stable ([rustup](https://rustup.rs/)). On Linux you also need the GPUI development libraries (fontconfig, Wayland, xkbcommon, xcb, Vulkan loader, GTK 3, ayatana-appindicator, libdbus); see [BUILD.md](BUILD.md).

```bash
cargo run -p somafm-gpui --manifest-path src-tauri/Cargo.toml
cargo fmt --all --check --manifest-path src-tauri/Cargo.toml
cargo clippy --workspace --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --workspace --manifest-path src-tauri/Cargo.toml
```

## Tech stack

- **UI:** [GPUI](https://www.gpui.rs), with a tray icon via tray-icon
- **Core:** Rust (edition 2024), tokio, reqwest (rustls), Symphonia, rodio, souvlaki

## Project structure

```
src-tauri/core/    UI-agnostic core crate: player/, feed, settings, liked, history, media_controls, store
src-tauri/gpui/    GPUI app: window, screens, tray, single instance
scripts/           install-linux.sh
docs/adr/          Architecture decision records
GLOSSARY.md        Domain terms (Station, Grid, Mirror, ...)
BUILD.md           Build and install guide
```

## Contributing

Issues and pull requests are welcome. Before opening a PR, run the checks in [BUILD.md](BUILD.md#verification) and make sure they pass. Domain terms used in code and discussion are defined in [GLOSSARY.md](GLOSSARY.md); design decisions are recorded in [docs/adr](docs/adr).

## License

Released under the [MIT License](LICENSE). You are free to use, modify and distribute this software, provided the copyright notice and license text are retained (attribution to DefJunx).

## Acknowledgements

All stations and stream content belong to [SomaFM](https://somafm.com). If you enjoy the music, please [support them](https://somafm.com).
