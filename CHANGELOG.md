# Changelog

## 0.1.1 (2026-12-22)

- Smart `toggle_window` focus handling so pressing the global shortcut brings buried/minimized windows to the front instead of hiding them.
- Live global shortcut re-registration in `save_config` without restarting Trov.
- Fixed `open_folder` `dbus-send` exit-status fallback to `xdg-open`, `xterm -e` flag, and upfront file existence checks in `open_file` and `move_to_trash`.
- Case-insensitive query filter prefixes (`ext:`, `type:`, `size:`, `dm:`, `content:`, `path:`), `content:` highlight term extraction, and exact `system` scope boundary check.
- Atomic `config.json` writes, single `start_mount_monitor` thread guard, and modal keyboard isolation in the UI.
- Added frontend unit tests (`src/utils.test.ts`), `scripts/e2e_check.sh`, and isolated X11 E2E verification (`scripts/x11_e2e.sh`).

## 0.1.0 (2026-12-18)

- Two-phase whole-machine indexing (`$HOME` first via `rayon`, then readable `/` and mounted drives) with compact binary cache (`~/.cache/trov/index_v3.bin`).
- Live non-recursive `inotify` directory watching plus 4-second `/proc/self/mounts` hot-mount watcher and 1-click `udisksctl` mounting for unmounted partitions.
- Everything-inspired query parser (`ext:`, `content:`, `type:`, `size:`, `dm:`, `path:`, `-exclude`, `/regex/`).
- Virtualized result ledger, inline preview inspector with match highlighting, first-run guided tour, context menu, system tray, and global toggle shortcut (`Ctrl+Alt+Space`).
- Linux desktop entry, AppStream metadata, `.deb` and `.AppImage` bundling support, local installer script, and GitHub Actions CI/Release workflows.
