# Contributing to Trov

Thank you for helping improve Trov for Linux users.

## Local development

Prerequisites on Ubuntu / Debian:

```bash
sudo apt update && sudo apt install -y \
  libwebkit2gtk-4.1-dev \
  libssl-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  libxdo-dev
```

Install Rust via `rustup` and Node.js 20+, then:

```bash
npm install
npm run tauri dev
```

## Checks before opening a pull request

```bash
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
desktop-file-validate packaging/linux/in.codenosys.trov.desktop
appstreamcli validate --no-net packaging/linux/in.codenosys.trov.metainfo.xml
```

## Project layout

- `src/` -- React + TypeScript UI and tokenized stylesheet (`src/styles/`).
- `src-tauri/src/indexer.rs` -- Two-phase parallel traversal (`rayon`), binary cache (`index_v3.bin`), non-recursive `inotify` watcher, `/proc/self/mounts` hot-mount monitor, and `lsblk`/`udisksctl` disk helper.
- `src-tauri/src/query.rs` -- Filter parser (`ext:`, `content:`, `type:`, `size:`, `dm:`, `path:`, regex, negations) and scoring.
- `src-tauri/src/actions.rs` -- Desktop file opening, D-Bus file manager highlight, terminal launch, trash (`gio trash`), and file preview.
- `packaging/linux/` -- `.desktop`, AppStream metainfo, and user-local install/uninstall scripts.
