use base64::Engine;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::UNIX_EPOCH;

use crate::types::PreviewPayload;

pub fn open_file(path: &str) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map_err(|e| format!("Could not open file with xdg-open: {e}"))?;
    Ok(())
}

pub fn move_to_trash(path: &str) -> Result<(), String> {
    let status = Command::new("gio")
        .args(["trash", path])
        .status()
        .map_err(|e| format!("Could not move item to Trash via gio: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("gio trash returned a non-zero exit status.".to_string())
    }
}

pub fn open_folder(path: &str) -> Result<(), String> {
    let target = Path::new(path);
    let uri = format!("file://{path}");
    let dbus_res = Command::new("dbus-send")
        .args([
            "--session",
            "--dest=org.freedesktop.FileManager1",
            "--type=method_call",
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1.ShowItems",
            &format!("array:string:{uri}"),
            "string:",
        ])
        .spawn();

    if dbus_res.is_ok() {
        return Ok(());
    }

    let dir = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or(Path::new("/"))
    };
    Command::new("xdg-open")
        .arg(dir)
        .spawn()
        .map_err(|e| format!("Could not open folder: {e}"))?;
    Ok(())
}

pub fn open_terminal(path: &str) -> Result<(), String> {
    let target = Path::new(path);
    let dir = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or(Path::new("/"))
    };
    let dir_str = dir.to_string_lossy().to_string();

    let candidates: [(&str, &[&str]); 9] = [
        ("x-terminal-emulator", &["--working-directory"]),
        ("gnome-terminal", &["--working-directory"]),
        ("konsole", &["--workdir"]),
        ("xfce4-terminal", &["--working-directory"]),
        ("kitty", &["--directory"]),
        ("alacritty", &["--working-directory"]),
        ("wezterm", &["start", "--cwd"]),
        ("tilix", &["--working-directory"]),
        ("xterm", &["-e"]),
    ];

    for (bin, args) in candidates {
        if which_exists(bin) {
            let mut cmd = Command::new(bin);
            if bin == "xterm" {
                cmd.current_dir(&dir_str).args(["sh", "-c", "exec $SHELL"]);
            } else {
                cmd.args(args).arg(&dir_str);
            }
            if cmd.spawn().is_ok() {
                return Ok(());
            }
        }
    }

    Err("No supported terminal emulator found in PATH.".to_string())
}

fn which_exists(bin: &str) -> bool {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            if dir.join(bin).is_file() {
                return true;
            }
        }
    }
    false
}

pub fn read_preview(path: &str) -> PreviewPayload {
    let target = Path::new(path);
    let meta = match fs::symlink_metadata(target) {
        Ok(m) => m,
        Err(e) => {
            return PreviewPayload {
                kind: "error".to_string(),
                content: None,
                data_url: None,
                mime: None,
                entries: None,
                size: 0,
                modified: 0,
                permissions: None,
                truncated: false,
                message: Some(format!("Cannot inspect file: {e}")),
            }
        }
    };

    let size = meta.len();
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mode = meta.permissions().mode() & 0o777;
    let permissions = Some(format!("{mode:03o}"));

    if meta.is_dir() {
        let mut entries = Vec::new();
        if let Ok(rd) = fs::read_dir(target) {
            for item in rd.flatten().take(40) {
                let mut name = item.file_name().to_string_lossy().to_string();
                if item.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    name.push('/');
                }
                entries.push(name);
            }
            entries.sort_by_key(|a| a.to_ascii_lowercase());
        }
        return PreviewPayload {
            kind: "directory".to_string(),
            content: None,
            data_url: None,
            mime: None,
            entries: Some(entries),
            size,
            modified,
            permissions,
            truncated: false,
            message: None,
        };
    }

    let ext = target
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    let image_mime = match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "svg" => Some("image/svg+xml"),
        "bmp" => Some("image/bmp"),
        _ => None,
    };

    if let Some(mime) = image_mime {
        if size <= 4 * 1024 * 1024 {
            if let Ok(bytes) = fs::read(target) {
                let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
                return PreviewPayload {
                    kind: "image".to_string(),
                    content: None,
                    data_url: Some(format!("data:{mime};base64,{encoded}")),
                    mime: Some(mime.to_string()),
                    entries: None,
                    size,
                    modified,
                    permissions,
                    truncated: false,
                    message: None,
                };
            }
        }
        return PreviewPayload {
            kind: "binary".to_string(),
            content: None,
            data_url: None,
            mime: Some(mime.to_string()),
            entries: None,
            size,
            modified,
            permissions,
            truncated: false,
            message: Some("Image exceeds 4 MB inline preview cap.".to_string()),
        };
    }

    const MAX_TEXT_BYTES: usize = 32 * 1024;
    let file = match fs::File::open(target) {
        Ok(f) => f,
        Err(e) => {
            return PreviewPayload {
                kind: "error".to_string(),
                content: None,
                data_url: None,
                mime: None,
                entries: None,
                size,
                modified,
                permissions,
                truncated: false,
                message: Some(format!("Cannot read file: {e}")),
            }
        }
    };

    use std::io::Read;
    let mut buf = Vec::with_capacity(MAX_TEXT_BYTES.min(size as usize + 1));
    let mut limited = file.take((MAX_TEXT_BYTES + 1) as u64);
    if let Err(e) = limited.read_to_end(&mut buf) {
        return PreviewPayload {
            kind: "error".to_string(),
            content: None,
            data_url: None,
            mime: None,
            entries: None,
            size,
            modified,
            permissions,
            truncated: false,
            message: Some(format!("Read error: {e}")),
        };
    }

    let truncated = buf.len() > MAX_TEXT_BYTES;
    if truncated {
        buf.truncate(MAX_TEXT_BYTES);
    }

    if buf.iter().take(4096).any(|b| *b == 0) {
        return PreviewPayload {
            kind: "binary".to_string(),
            content: None,
            data_url: None,
            mime: None,
            entries: None,
            size,
            modified,
            permissions,
            truncated: false,
            message: Some("Binary file preview is not available.".to_string()),
        };
    }

    let text = String::from_utf8_lossy(&buf).to_string();
    PreviewPayload {
        kind: "text".to_string(),
        content: Some(text),
        data_url: None,
        mime: None,
        entries: None,
        size,
        modified,
        permissions,
        truncated,
        message: None,
    }
}
