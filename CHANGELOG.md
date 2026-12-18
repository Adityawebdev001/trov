# Changelog

## 0.1.0 (2026-12-18)

- Two-phase whole-machine indexing (`$HOME` first via `rayon`, then readable `/` and mounted drives) with compact binary cache (`~/.cache/trov/index_v3.bin`).
- Live non-recursive `inotify` directory watching plus 4-second `/proc/self/mounts` hot-mount watcher and 1-click `udisksctl` mounting for unmounted partitions.
- Everything-inspired query parser (`ext:`, `content:`, `type:`, `size:`, `dm:`, `path:`, `-exclude`, `/regex/`).
- Virtualized result ledger, inline preview inspector with match highlighting, first-run guided tour, context menu, system tray, and global toggle shortcut (`Ctrl+Alt+Space`).
- Linux desktop entry, AppStream metadata, `.deb`/`.AppImage`/`.rpm` bundling support, local installer script, and GitHub Actions CI/Release workflows.
