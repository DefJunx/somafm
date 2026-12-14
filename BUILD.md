# Build & Install Guide

This guide covers building and installing somafm on Linux (verified), macOS (unverified), and Windows (unverified).

## Prerequisites

- Rust stable (via [rustup](https://rustup.rs/))

## Linux

**Verified on:** Bazzite 44 KDE (immutable Fedora)

### 1. Set up build environment

The build requires the GPUI development libraries. Use a Fedora toolbox container to avoid modifying your host system:

```bash
toolbox create -c fedora-toolbox-44 -i quay.io/fedora-toolbox/fedora-toolbox:44
toolbox run -c fedora-toolbox-44 bash -lc '
sudo dnf install \
  fontconfig-devel \
  wayland-devel \
  libxkbcommon-devel \
  libxkbcommon-x11-devel \
  libxcb-devel \
  vulkan-loader-devel \
  gtk3-devel \
  libappindicator-gtk3-devel \
  dbus-devel \
  alsa-lib-devel \
  openssl-devel \
  gcc \
  gcc-c++ \
  make \
  pkgconf-pkg-config
'
```

Ensure `curl`, `wget`, and `file` are also available (usually pre-installed).

### 2. Build the application

```bash
toolbox run -c fedora-toolbox-44 bash -lc 'cargo build --release -p somafm-gpui --manifest-path src-tauri/Cargo.toml'
```

The binary will be at `src-tauri/target/release/somafm-gpui`; the install script installs it as `somafm`.

### 3. Install locally

Run the install script:

```bash
./scripts/install-linux.sh
```

This copies:
- Binary to `~/.local/bin/somafm`
- `.desktop` file to `~/.local/share/applications/somafm.desktop`
- Icon to `~/.local/share/icons/hicolor/128x128/apps/somafm.png`

Ensure `~/.local/bin` is in your `$PATH`. Then launch the app from your application menu or via:

```bash
somafm
```

### Runtime requirements

The host system must have these runtime libraries (installed once):

```bash
sudo dnf install fontconfig wayland-libs libxkbcommon libxcb vulkan-loader gtk3 libappindicator-gtk3 dbus-libs alsa-lib
```

**Tray on GNOME:** Stock GNOME requires the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/). KDE shows the tray natively.

## macOS (unverified)

### Build

```bash
cargo build --release -p somafm-gpui --manifest-path src-tauri/Cargo.toml
cargo install cargo-packager --version 0.11.8 --locked
cd src-tauri/gpui && cargo packager --release --formats dmg
```

The disk image will be in `src-tauri/target/packager/`. See `.github/workflows/release.yml` for the exact steps (the workflow also sets `version` and the `.exe` suffix in `Packager.toml` first).

### Install

Open the `.dmg` from `src-tauri/target/packager/` and drag `somafm.app` to Applications.

If the `.app` was copied from another machine, remove the quarantine flag:

```bash
xattr -dr com.apple.quarantine /Applications/somafm.app
```

**Notes:**
- The app is ad-hoc signed.
- The dock icon stays visible when the window is hidden.
- macOS may show a one-time security prompt on first launch.

## Windows (unverified)

### Build

```bash
cargo build --release -p somafm-gpui --manifest-path src-tauri/Cargo.toml
cargo install cargo-packager --version 0.11.8 --locked
cd src-tauri/gpui && cargo packager --release --formats nsis
```

The installer will be in `src-tauri/target/packager/` (`somafm_<version>_x64-setup.exe`). See `.github/workflows/release.yml` for the exact steps.

### Install

Run the installer:

```
somafm_<version>_x64-setup.exe
```

Install per-user (no admin rights required). Windows Defender SmartScreen may warn about an unrecognized app (unsigned installer); click "More info" → "Run anyway".

**Notes:**
- The installation is per-user only.
- Launch from the Start menu or via `somafm.exe` from the installation directory.

## Development

Run the app from a debug build:

```bash
# On Linux, inside the toolbox:
toolbox run -c fedora-toolbox-44 bash -lc 'cargo run -p somafm-gpui --manifest-path src-tauri/Cargo.toml'

# On macOS/Windows:
cargo run -p somafm-gpui --manifest-path src-tauri/Cargo.toml
```

## Verification

Run the checks (format, lint, tests):

```bash
cargo fmt --all --check --manifest-path src-tauri/Cargo.toml
cargo clippy --workspace --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --workspace --manifest-path src-tauri/Cargo.toml
```

On Linux, run the same commands inside the toolbox: `toolbox run -c fedora-toolbox-44 bash -lc '…'`.

## Troubleshooting

- **Build fails on Linux:** Ensure you are inside the toolbox and all dependencies are installed.
- **App won't start:** Check that `~/.local/bin` is in your `$PATH`: `echo $PATH | grep .local/bin`.
- **Tray icon missing on GNOME:** Install the AppIndicator extension (link above).
- **Settings not found after reinstall:** Settings are stored under the bundle identifier `dev.defjunx.somafm` and persist across reinstalls.
