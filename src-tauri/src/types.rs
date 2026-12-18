use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub name_offset: u32,
    pub size: u64,
    pub modified: i64,
    pub is_dir: bool,
}

impl FileEntry {
    pub fn from_parts(path: String, size: u64, modified: i64, is_dir: bool) -> Self {
        let name_offset = match path.rfind('/') {
            Some(pos) if pos + 1 <= path.len() => (pos + 1) as u32,
            _ => 0,
        };
        Self {
            path,
            name_offset,
            size,
            modified,
            is_dir,
        }
    }

    pub fn name(&self) -> &str {
        let idx = (self.name_offset as usize).min(self.path.len());
        &self.path[idx..]
    }

    pub fn parent(&self) -> &str {
        if self.name_offset <= 1 {
            "/"
        } else {
            let end = (self.name_offset as usize - 1).min(self.path.len());
            &self.path[..end]
        }
    }

    pub fn ext(&self) -> &str {
        if self.is_dir {
            return "";
        }
        let n = self.name();
        match n.rfind('.') {
            Some(dot) if dot > 0 && dot + 1 < n.len() => &n[dot + 1..],
            _ => "",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResultItem {
    pub path: String,
    pub name: String,
    pub parent: String,
    pub ext: String,
    pub size: u64,
    pub modified: i64,
    pub is_dir: bool,
    pub source: String,
}

impl From<&FileEntry> for SearchResultItem {
    fn from(entry: &FileEntry) -> Self {
        Self {
            path: entry.path.clone(),
            name: entry.name().to_string(),
            parent: entry.parent().to_string(),
            ext: entry.ext().to_ascii_lowercase(),
            size: entry.size,
            modified: entry.modified,
            is_dir: entry.is_dir,
            source: "local".to_string(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SearchRequest {
    pub query: String,
    pub match_case: bool,
    pub use_regex: bool,
    pub scope: String,
    pub sort_by: String,
    pub sort_dir: String,
    pub limit: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResponse {
    pub items: Vec<SearchResultItem>,
    pub total_matches: usize,
    pub indexed_count: usize,
    pub elapsed_ms: f64,
    pub system_note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IndexStatus {
    pub state: String,
    pub indexed_count: usize,
    pub scan_phase: String,
    pub roots: Vec<String>,
    pub home_dir: String,
    pub watcher_active: bool,
    pub last_scan_ms: u64,
    pub shortcut: String,
    pub shortcut_bound: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MountedDrive {
    pub path: String,
    pub name: String,
    pub fstype: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskPartition {
    pub device: String,
    pub name: String,
    pub label: String,
    pub fstype: String,
    pub size: u64,
    pub mountpoint: Option<String>,
    pub mounted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrovConfig {
    pub roots: Vec<String>,
    pub excludes: Vec<String>,
    pub hide_to_tray: bool,
    pub shortcut: String,
    pub include_hidden: bool,
}

impl Default for TrovConfig {
    fn default() -> Self {
        Self {
            roots: vec!["/".to_string()],
            excludes: vec![
                "/proc".to_string(),
                "/sys".to_string(),
                "/dev".to_string(),
                "/.sandbox".to_string(),
                "/lost+found".to_string(),
                "/var/cache".to_string(),
                "/var/lib/apt".to_string(),
                "/var/lib/docker".to_string(),
                ".cache".to_string(),
                ".cargo".to_string(),
                ".rustup".to_string(),
                ".npm".to_string(),
                ".nvm".to_string(),
                ".gradle".to_string(),
                ".local/share/Trash".to_string(),
                "node_modules".to_string(),
                ".git".to_string(),
                "__pycache__".to_string(),
                "target/debug".to_string(),
                "target/release".to_string(),
                "$RECYCLE.BIN".to_string(),
                "System Volume Information".to_string(),
            ],
            hide_to_tray: false,
            shortcut: "Ctrl+Alt+Space".to_string(),
            include_hidden: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviewPayload {
    pub kind: String,
    pub content: Option<String>,
    pub data_url: Option<String>,
    pub mime: Option<String>,
    pub entries: Option<Vec<String>>,
    pub size: u64,
    pub modified: i64,
    pub permissions: Option<String>,
    pub truncated: bool,
    pub message: Option<String>,
}
