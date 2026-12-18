# Trov

Instant desktop file search for the entire Linux machine, inspired by Voidtools *Everything* and built with Rust and Tauri.

Trov indexes your home folder first for instant startup results, scans the rest of your readable filesystem (`/`) and mounted drives in parallel, watches changes live with `inotify`, and lets you mount and index extra internal or external disks in one click.

## Screenshots

### Light mode
![Trov main window in light mode](docs/trov-main.png)

### Dark mode
![Trov main window in dark mode](docs/trov-dark.png)

## Why Trov?

| Tool | Live `inotify` | Whole-machine search | Preview & `content:` grep | Extra disk mount helper |
| --- | --- | --- | --- | --- |
| **Trov** | Yes | Yes (native `/`) | Yes | Yes (1-click via `udisksctl`) |
| `plocate` | No (daily timer) | Yes | No (CLI only) | No |
| `FSearch` | No (manual/timer) | Yes | No | No |
| `Tracker` / `Baloo` | Yes | Home only by default | Partial | No |

## Install on Linux (from GitHub Releases)

Most users do **not** need Rust or Node.js. Download the latest package from the **Releases** page on GitHub:

### Debian / Ubuntu / Linux Mint (`.deb`)

```bash
sudo apt install ./Trov_0.1.0_amd64.deb
```

### Universal Linux (`.AppImage`)

```bash
chmod +x Trov_*.AppImage
./Trov_*.AppImage
```

### Fedora / RHEL (`.rpm`)

```bash
sudo dnf install ./Trov-*.rpm
```

### User-local install from a built checkout (no `sudo`)

```bash
./packaging/linux/install.sh
```

Remove later with `./packaging/linux/uninstall.sh`.

## Query syntax & shortcuts

- **Filter tokens:** `ext:pdf,md` | `content:TODO` | `type:dir` | `size:>10mb` | `dm:today` | `path:projects` | `-node_modules` | `/^report_\d+/`
- **Shortcuts:** `Ctrl+L` or `/` focuses search | `Enter` opens file | `Ctrl+Enter` opens containing folder | `Alt+P` toggles preview inspector | `Ctrl+Shift+C` copies full path | `Delete` moves to Trash | `Ctrl+Alt+Space` toggles window.

## Extra HDDs & dual-boot drives

- Any partition already mounted at boot (`/mnt/...`, `/media/...`, `/run/media/...`) is indexed automatically.
- Any unmounted internal HDD or external USB partition shows up under **Settings -> Disks and partitions on this machine** with a one-click **Mount and index** button (`udisksctl`).

## Build from source

Prerequisites on Ubuntu / Debian:

```bash
sudo apt update && sudo apt install -y \
  libwebkit2gtk-4.1-dev \
  libssl-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  libxdo-dev
```

Install Rust (`rustup`) and Node.js 20+, then:

```bash
npm install
npm run tauri dev
```

Build a `.deb` package:

```bash
npm run tauri build -- --bundles deb
```

## Contributing & Security

- See [CONTRIBUTING.md](CONTRIBUTING.md) for development checks.
- See [SECURITY.md](SECURITY.md) for reporting vulnerabilities.

## License

MIT. Built and maintained by [Codenosys](https://codenosys.in).
