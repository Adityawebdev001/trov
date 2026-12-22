use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

use jwalk::WalkDir;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use rayon::prelude::*;
use tauri::{AppHandle, Emitter};

use crate::query::parse_query;
use crate::types::{
    DiskPartition, FileEntry, IndexStatus, MountedDrive, SearchRequest, SearchResponse,
    SearchResultItem, TrovConfig,
};

const MAX_WATCHED_DIRS: usize = 30_000;

pub struct IndexData {
    pub entries: Vec<FileEntry>,
    pub path_to_idx: HashMap<String, usize>,
    pub state: String,
    pub scan_phase: String,
    pub watcher_active: bool,
    pub last_scan_ms: u64,
    pub error: Option<String>,
    pub dirty: bool,
}

impl IndexData {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            path_to_idx: HashMap::new(),
            state: "scanning".to_string(),
            scan_phase: "Preparing index".to_string(),
            watcher_active: false,
            last_scan_ms: 0,
            error: None,
            dirty: false,
        }
    }

    fn rebuild_map(&mut self) {
        self.path_to_idx.clear();
        self.path_to_idx.reserve(self.entries.len());
        for (i, entry) in self.entries.iter().enumerate() {
            self.path_to_idx.insert(entry.path.clone(), i);
        }
    }

    pub fn upsert(&mut self, entry: FileEntry) {
        if let Some(&idx) = self.path_to_idx.get(&entry.path) {
            self.entries[idx] = entry;
        } else {
            let idx = self.entries.len();
            self.path_to_idx.insert(entry.path.clone(), idx);
            self.entries.push(entry);
        }
        self.dirty = true;
    }

    pub fn remove_path(&mut self, path: &str) {
        if let Some(idx) = self.path_to_idx.remove(path) {
            let last_idx = self.entries.len() - 1;
            if idx != last_idx {
                self.entries.swap_remove(idx);
                let moved_path = self.entries[idx].path.clone();
                self.path_to_idx.insert(moved_path, idx);
            } else {
                self.entries.pop();
            }
            self.dirty = true;
        }
    }
}

#[derive(Clone)]
pub struct AppEngine {
    pub index: Arc<RwLock<IndexData>>,
    pub config: Arc<RwLock<TrovConfig>>,
    pub shortcut_bound: Arc<RwLock<bool>>,
    pub home_dir: String,
    watcher_guard: Arc<RwLock<Option<RecommendedWatcher>>>,
    app_handle: Arc<RwLock<Option<AppHandle>>>,
    mount_monitor_started: Arc<AtomicBool>,
    persist_cache: bool,
}

impl AppEngine {
    pub fn new() -> Self {
        let config = load_config();
        let home_dir = dirs::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "/home".to_string());
        Self {
            index: Arc::new(RwLock::new(IndexData::new())),
            config: Arc::new(RwLock::new(config)),
            shortcut_bound: Arc::new(RwLock::new(false)),
            home_dir,
            watcher_guard: Arc::new(RwLock::new(None)),
            app_handle: Arc::new(RwLock::new(None)),
            mount_monitor_started: Arc::new(AtomicBool::new(false)),
            persist_cache: true,
        }
    }

    pub fn set_app_handle(&self, handle: AppHandle) {
        if let Ok(mut guard) = self.app_handle.write() {
            *guard = Some(handle);
        }
    }

    fn emit_updated(&self) {
        if let Ok(guard) = self.app_handle.read() {
            if let Some(handle) = guard.as_ref() {
                let _ = handle.emit("trov://index-updated", ());
            }
        }
    }

    pub fn start(&self) {
        if let Some(cached) = load_cache() {
            if !cached.is_empty() {
                if let Ok(mut guard) = self.index.write() {
                    guard.entries = cached;
                    guard.rebuild_map();
                    guard.state = "watching".to_string();
                    guard.scan_phase = "Loaded cache".to_string();
                }
                self.emit_updated();
            }
        }

        let engine = self.clone();
        std::thread::spawn(move || {
            let dirs = engine.rescan_sync();
            engine.start_watcher(dirs);
            engine.start_mount_monitor();
        });

        let cache_engine = self.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(20));
            cache_engine.flush_cache_if_dirty();
        });
    }

    fn walk_parallel(
        root: &Path,
        excludes: &[String],
        include_hidden: bool,
        skip_abs: Option<&str>,
    ) -> (Vec<FileEntry>, Vec<PathBuf>) {
        if !root.exists() {
            return (Vec::new(), Vec::new());
        }

        let mut raw_paths: Vec<PathBuf> = Vec::with_capacity(16_384);
        let excludes_owned = excludes.to_vec();
        let skip_owned = skip_abs.map(|s| s.to_string());

        let walker = WalkDir::new(root)
            .skip_hidden(false)
            .follow_links(false)
            .process_read_dir(move |_depth, _path, _state, children| {
                children.retain(|res| match res {
                    Ok(dir_entry) => {
                        let name = dir_entry.file_name.to_string_lossy();
                        if !include_hidden && name.starts_with('.') {
                            return false;
                        }
                        let full = dir_entry.path();
                        if let Some(skip) = &skip_owned {
                            let s = full.to_string_lossy();
                            if s == *skip || s.starts_with(&format!("{skip}/")) {
                                return false;
                            }
                        }
                        !is_excluded(&full, &excludes_owned)
                    }
                    Err(_) => false,
                });
            });

        for entry_res in walker {
            let Ok(dir_entry) = entry_res else {
                continue;
            };
            let path = dir_entry.path();
            if path != root {
                raw_paths.push(path);
            }
        }

        let entries: Vec<FileEntry> = raw_paths
            .par_iter()
            .filter_map(|p| build_file_entry(p))
            .collect();

        let dirs: Vec<PathBuf> = entries
            .iter()
            .filter(|e| e.is_dir)
            .take(MAX_WATCHED_DIRS)
            .map(|e| PathBuf::from(&e.path))
            .collect();

        (entries, dirs)
    }

    pub fn rescan_sync(&self) -> Vec<PathBuf> {
        let cfg = self.config.read().map(|c| c.clone()).unwrap_or_default();
        if let Ok(mut guard) = self.index.write() {
            guard.state = "scanning".to_string();
            guard.scan_phase = "Scanning home folder".to_string();
            guard.error = None;
        }
        self.emit_updated();

        let started = Instant::now();
        let has_root_slash = cfg.roots.iter().any(|r| r.trim() == "/");
        let mut all_entries: Vec<FileEntry> = Vec::with_capacity(64_000);
        let mut priority_watch_dirs: Vec<PathBuf> = Vec::with_capacity(4_096);

        if has_root_slash {
            let home_path = Path::new(&self.home_dir);
            if home_path.exists() {
                priority_watch_dirs.push(home_path.to_path_buf());
                let (home_entries, home_dirs) =
                    Self::walk_parallel(home_path, &cfg.excludes, cfg.include_hidden, None);
                for d in home_dirs {
                    if priority_watch_dirs.len() < MAX_WATCHED_DIRS {
                        priority_watch_dirs.push(d);
                    }
                }
                all_entries.extend(home_entries);

                if let Ok(mut guard) = self.index.write() {
                    guard.entries = all_entries.clone();
                    guard.rebuild_map();
                    guard.scan_phase = "Scanning system and drives".to_string();
                }
                self.emit_updated();
            }

            let (sys_entries, sys_dirs) = Self::walk_parallel(
                Path::new("/"),
                &cfg.excludes,
                cfg.include_hidden,
                Some(&self.home_dir),
            );
            for d in sys_dirs {
                if should_watch_dir(&d, &self.home_dir)
                    && priority_watch_dirs.len() < MAX_WATCHED_DIRS
                {
                    priority_watch_dirs.push(d);
                }
            }
            all_entries.extend(sys_entries);

            let mut seen_paths: std::collections::HashSet<String> =
                all_entries.iter().map(|e| e.path.clone()).collect();
            for drive in read_mounted_drives(&self.home_dir, &cfg.excludes) {
                let mp = Path::new(&drive.path);
                if mp.exists() {
                    if !seen_paths.contains(&drive.path) {
                        if let Some(root_entry) = build_file_entry(mp) {
                            seen_paths.insert(root_entry.path.clone());
                            all_entries.push(root_entry);
                        }
                    }
                    let (drive_entries, drive_dirs) =
                        Self::walk_parallel(mp, &cfg.excludes, cfg.include_hidden, None);
                    for entry in drive_entries {
                        if seen_paths.insert(entry.path.clone()) {
                            all_entries.push(entry);
                        }
                    }
                    if priority_watch_dirs.len() < MAX_WATCHED_DIRS {
                        priority_watch_dirs.push(mp.to_path_buf());
                    }
                    for d in drive_dirs {
                        if priority_watch_dirs.len() < MAX_WATCHED_DIRS {
                            priority_watch_dirs.push(d);
                        }
                    }
                }
            }
        } else {
            for root in &cfg.roots {
                let root_path = Path::new(root);
                if root_path.exists() {
                    priority_watch_dirs.push(root_path.to_path_buf());
                }
                let (part_entries, part_dirs) =
                    Self::walk_parallel(root_path, &cfg.excludes, cfg.include_hidden, None);
                for d in part_dirs {
                    if priority_watch_dirs.len() < MAX_WATCHED_DIRS {
                        priority_watch_dirs.push(d);
                    }
                }
                all_entries.extend(part_entries);
            }
        }

        let elapsed = started.elapsed().as_millis() as u64;
        if let Ok(mut guard) = self.index.write() {
            guard.entries = all_entries;
            guard.rebuild_map();
            guard.last_scan_ms = elapsed;
            guard.state = "watching".to_string();
            guard.scan_phase = "Ready".to_string();
            guard.dirty = false;
        }
        self.emit_updated();

        if self.persist_cache {
            let snapshot = self
                .index
                .read()
                .map(|g| g.entries.clone())
                .unwrap_or_default();
            if !snapshot.is_empty() {
                let _ = save_cache(&snapshot);
            }
        }

        priority_watch_dirs
    }

    pub fn start_watcher(&self, dirs_to_watch: Vec<PathBuf>) {
        let (tx, rx) = std::sync::mpsc::channel::<notify::Result<Event>>();

        let watcher_res = notify::recommended_watcher(move |res| {
            let _ = tx.send(res);
        });

        let mut watcher = match watcher_res {
            Ok(w) => w,
            Err(e) => {
                if let Ok(mut guard) = self.index.write() {
                    guard.watcher_active = false;
                    guard.error = Some(format!("Watcher unavailable: {e}"));
                }
                return;
            }
        };

        let mut watched_count = 0usize;
        for dir in &dirs_to_watch {
            if watcher.watch(dir, RecursiveMode::NonRecursive).is_ok() {
                watched_count += 1;
            }
        }

        if let Ok(mut wg) = self.watcher_guard.write() {
            *wg = Some(watcher);
        }
        if let Ok(mut guard) = self.index.write() {
            guard.watcher_active = watched_count > 0;
        }
        self.emit_updated();

        let engine = self.clone();
        std::thread::spawn(move || {
            let mut last_emit = Instant::now();
            let mut pending_emit = false;
            loop {
                match rx.recv_timeout(Duration::from_millis(250)) {
                    Ok(Ok(event)) => {
                        engine.handle_fs_event(event);
                        pending_emit = true;
                        if last_emit.elapsed() >= Duration::from_millis(350) {
                            engine.emit_updated();
                            last_emit = Instant::now();
                            pending_emit = false;
                        }
                    }
                    Ok(Err(_)) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if pending_emit {
                            engine.emit_updated();
                            last_emit = Instant::now();
                            pending_emit = false;
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });
    }

    fn handle_fs_event(&self, event: Event) {
        let cfg = self.config.read().map(|c| c.clone()).unwrap_or_default();
        for path in event.paths {
            if is_excluded(&path, &cfg.excludes) {
                continue;
            }
            if !cfg.include_hidden {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with('.') {
                        continue;
                    }
                }
            }

            let path_str = path.to_string_lossy().to_string();
            match event.kind {
                EventKind::Remove(_) => {
                    if let Ok(mut guard) = self.index.write() {
                        guard.remove_path(&path_str);
                    }
                }
                _ => {
                    if path.exists() {
                        if let Some(entry) = build_file_entry(&path) {
                            if entry.is_dir {
                                if let Ok(mut wg) = self.watcher_guard.write() {
                                    if let Some(w) = wg.as_mut() {
                                        let _ = w.watch(&path, RecursiveMode::NonRecursive);
                                    }
                                }
                            }
                            if let Ok(mut guard) = self.index.write() {
                                guard.upsert(entry);
                            }
                        }
                    } else if let Ok(mut guard) = self.index.write() {
                        guard.remove_path(&path_str);
                    }
                }
            }
        }
    }

    fn flush_cache_if_dirty(&self) {
        if !self.persist_cache {
            return;
        }
        let snapshot = {
            let Ok(mut guard) = self.index.write() else {
                return;
            };
            if !guard.dirty || guard.entries.is_empty() {
                return;
            }
            guard.dirty = false;
            guard.entries.clone()
        };
        let _ = save_cache(&snapshot);
    }

    pub fn remove_from_index(&self, path: &str) {
        if let Ok(mut guard) = self.index.write() {
            guard.remove_path(path);
        }
        self.emit_updated();
    }

    pub fn mounted_drives(&self) -> Vec<MountedDrive> {
        let cfg = self.config.read().map(|c| c.clone()).unwrap_or_default();
        read_mounted_drives(&self.home_dir, &cfg.excludes)
    }

    pub fn list_disk_partitions(&self) -> Vec<DiskPartition> {
        let cfg = self.config.read().map(|c| c.clone()).unwrap_or_default();
        let mut out = read_lsblk_partitions(&self.home_dir);
        let mounted = read_mounted_drives(&self.home_dir, &cfg.excludes);
        for d in mounted {
            if !out.iter().any(|p| p.mountpoint.as_deref() == Some(d.path.as_str())) {
                out.push(DiskPartition {
                    device: d.path.clone(),
                    name: d.name.clone(),
                    label: d.name,
                    fstype: d.fstype,
                    size: 0,
                    mountpoint: Some(d.path),
                    mounted: true,
                });
            }
        }
        out
    }

    pub fn mount_and_index_disk(&self, device: &str) -> Result<String, String> {
        if !device.starts_with("/dev/") {
            return Err("Invalid block device path.".to_string());
        }
        let output = std::process::Command::new("udisksctl")
            .args(["mount", "-b", device, "--no-user-interaction"])
            .output()
            .map_err(|e| format!("Could not run udisksctl: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if err.is_empty() {
                format!("Could not mount {device}.")
            } else {
                err
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mount_path_str = stdout
            .rsplit_once(" at ")
            .map(|(_, s)| s.trim().trim_end_matches('.').to_string())
            .filter(|s| s.starts_with('/'));

        let cfg = self.config.read().map(|c| c.clone()).unwrap_or_default();
        if let Some(mp_str) = mount_path_str.clone() {
            let mp = Path::new(&mp_str);
            let (entries, dirs) =
                Self::walk_parallel(mp, &cfg.excludes, cfg.include_hidden, None);
            if let Ok(mut guard) = self.index.write() {
                if let Some(root_entry) = build_file_entry(mp) {
                    guard.upsert(root_entry);
                }
                for entry in entries {
                    guard.upsert(entry);
                }
            }
            if let Ok(mut wg) = self.watcher_guard.write() {
                if let Some(w) = wg.as_mut() {
                    let _ = w.watch(mp, RecursiveMode::NonRecursive);
                    for d in dirs.into_iter().take(5000) {
                        let _ = w.watch(&d, RecursiveMode::NonRecursive);
                    }
                }
            }
            self.emit_updated();
            Ok(mp_str)
        } else {
            let dirs = self.rescan_sync();
            self.start_watcher(dirs);
            Ok("Mounted and rescanned.".to_string())
        }
    }

    pub fn start_mount_monitor(&self) {
        if self
            .mount_monitor_started
            .swap(true, AtomicOrdering::SeqCst)
        {
            return;
        }
        use std::collections::HashSet;
        let mut known: HashSet<String> = self
            .mounted_drives()
            .into_iter()
            .map(|d| d.path)
            .collect();

        let engine = self.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(4));
            let cfg = engine.config.read().map(|c| c.clone()).unwrap_or_default();
            if !cfg.roots.iter().any(|r| r.trim() == "/") {
                continue;
            }
            let current: HashSet<String> = read_mounted_drives(&engine.home_dir, &cfg.excludes)
                .into_iter()
                .map(|d| d.path)
                .collect();

            for added in current.difference(&known) {
                let mount_path = Path::new(added);
                let (entries, dirs) =
                    Self::walk_parallel(mount_path, &cfg.excludes, cfg.include_hidden, None);
                if let Ok(mut guard) = engine.index.write() {
                    if let Some(root_entry) = build_file_entry(mount_path) {
                        guard.upsert(root_entry);
                    }
                    for entry in entries {
                        guard.upsert(entry);
                    }
                }
                if let Ok(mut wg) = engine.watcher_guard.write() {
                    if let Some(w) = wg.as_mut() {
                        let _ = w.watch(mount_path, RecursiveMode::NonRecursive);
                        for d in dirs.into_iter().take(5000) {
                            let _ = w.watch(&d, RecursiveMode::NonRecursive);
                        }
                    }
                }
                engine.emit_updated();
            }

            for removed in known.difference(&current) {
                let prefix = format!("{}/", removed.trim_end_matches('/'));
                if let Ok(mut guard) = engine.index.write() {
                    let to_remove: Vec<String> = guard
                        .entries
                        .iter()
                        .filter(|e| e.path == *removed || e.path.starts_with(&prefix))
                        .map(|e| e.path.clone())
                        .collect();
                    for p in to_remove {
                        guard.remove_path(&p);
                    }
                }
                engine.emit_updated();
            }

            known = current;
        });
    }

    pub fn status(&self) -> IndexStatus {
        let cfg = self.config.read().map(|c| c.clone()).unwrap_or_default();
        let bound = self.shortcut_bound.read().map(|b| *b).unwrap_or(false);
        let guard = self.index.read();
        match guard {
            Ok(g) => IndexStatus {
                state: g.state.clone(),
                indexed_count: g.entries.len(),
                scan_phase: g.scan_phase.clone(),
                roots: cfg.roots,
                home_dir: self.home_dir.clone(),
                watcher_active: g.watcher_active,
                last_scan_ms: g.last_scan_ms,
                shortcut: cfg.shortcut,
                shortcut_bound: bound,
                error: g.error.clone(),
            },
            Err(_) => IndexStatus {
                state: "error".to_string(),
                indexed_count: 0,
                scan_phase: "Error".to_string(),
                roots: cfg.roots,
                home_dir: self.home_dir.clone(),
                watcher_active: false,
                last_scan_ms: 0,
                shortcut: cfg.shortcut,
                shortcut_bound: bound,
                error: Some("Index lock unavailable.".to_string()),
            },
        }
    }

    pub async fn search(&self, req: SearchRequest) -> SearchResponse {
        let started = Instant::now();
        let parsed = parse_query(&req.query, req.match_case, req.use_regex);
        let limit = req.limit.clamp(1, 500);
        let offset = req.offset;

        let home_clean = self.home_dir.trim_end_matches('/');
        let scope_prefix: Option<String> = match req.scope.as_str() {
            "home" => Some(format!("{home_clean}/")),
            "documents" => Some(format!("{home_clean}/Documents/")),
            "downloads" => Some(format!("{home_clean}/Downloads/")),
            "projects" => Some(format!("{home_clean}/projects/")),
            _ => None,
        };
        let system_only = req.scope == "system";

        let (items, total_matches, indexed_count, note) = {
            let guard = self.index.read();
            let Ok(g) = guard else {
                return SearchResponse {
                    items: Vec::new(),
                    total_matches: 0,
                    indexed_count: 0,
                    elapsed_ms: 0.0,
                    system_note: Some("Index lock unavailable.".to_string()),
                };
            };

            let indexed_count = g.entries.len();
            let mut candidates: Vec<(&FileEntry, i64)> = g
                .entries
                .iter()
                .filter(|e| {
                    if system_only {
                        let home_prefix = format!("{home_clean}/");
                        return !e.path.starts_with(&home_prefix) && e.path != home_clean;
                    }
                    if let Some(prefix) = &scope_prefix {
                        return e.path.starts_with(prefix) || e.path == prefix.trim_end_matches('/');
                    }
                    true
                })
                .filter_map(|e| {
                    if parsed.is_empty() {
                        Some((e, e.modified))
                    } else {
                        parsed.match_score(e).map(|score| (e, score))
                    }
                })
                .collect();

            let mut note = None;
            if let Some(content_needle) = &parsed.content_needle {
                const MAX_CONTENT_CANDIDATES: usize = 3000;
                candidates.retain(|(e, _)| !e.is_dir && e.size > 0 && e.size <= 1_048_576);
                if candidates.len() > MAX_CONTENT_CANDIDATES {
                    candidates.truncate(MAX_CONTENT_CANDIDATES);
                    note = Some(
                        "Content search checked the first 3,000 matching files. Add path: or ext: to narrow further."
                            .to_string(),
                    );
                }
                let match_case = parsed.match_case;
                let matched_paths: Vec<(&FileEntry, i64)> = candidates
                    .into_par_iter()
                    .filter(|(e, _)| {
                        crate::query::ParsedQuery::matches_file_content(
                            &e.path,
                            content_needle,
                            match_case,
                        )
                    })
                    .collect();
                candidates = matched_paths;
            }

            let total = candidates.len();
            let desc = req.sort_dir.eq_ignore_ascii_case("desc");
            let cmp_fn = |a: &(&FileEntry, i64), b: &(&FileEntry, i64)| -> Ordering {
                match req.sort_by.as_str() {
                    "name" => {
                        let c = a.0.name().cmp(b.0.name());
                        if desc { c.reverse() } else { c }
                    }
                    "path" => {
                        let c = a.0.path.cmp(&b.0.path);
                        if desc { c.reverse() } else { c }
                    }
                    "size" => {
                        let c = a.0.size.cmp(&b.0.size);
                        if desc { c.reverse() } else { c }
                    }
                    "modified" => {
                        let c = a.0.modified.cmp(&b.0.modified);
                        if desc { c.reverse() } else { c }
                    }
                    _ => {
                        if parsed.is_empty() {
                            b.0.modified.cmp(&a.0.modified)
                        } else {
                            b.1.cmp(&a.1).then_with(|| a.0.name().cmp(b.0.name()))
                        }
                    }
                }
            };

            let needed = (offset + limit).min(total);
            if needed > 0 && needed < total {
                candidates.select_nth_unstable_by(needed - 1, cmp_fn);
                candidates[..needed].sort_unstable_by(cmp_fn);
            } else {
                candidates.sort_unstable_by(cmp_fn);
            }

            let items: Vec<SearchResultItem> = candidates
                .into_iter()
                .skip(offset)
                .take(limit)
                .map(|(e, _)| {
                    let mut dto = SearchResultItem::from(e);
                    if !e.path.starts_with(home_clean) {
                        dto.source = "system".to_string();
                    }
                    dto
                })
                .collect();

            (items, total, indexed_count, note)
        };

        let elapsed_ms = (started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;

        SearchResponse {
            items,
            total_matches,
            indexed_count,
            elapsed_ms,
            system_note: note,
        }
    }

    pub fn update_config(&self, next: TrovConfig) -> Result<(), String> {
        save_config(&next)?;
        if let Ok(mut guard) = self.config.write() {
            *guard = next;
        }
        let engine = self.clone();
        std::thread::spawn(move || {
            let dirs = engine.rescan_sync();
            engine.start_watcher(dirs);
            engine.start_mount_monitor();
        });
        Ok(())
    }
}

fn unescape_mount_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() {
            if let Ok(oct) = std::str::from_utf8(&bytes[i + 1..i + 4]) {
                if let Ok(val) = u8::from_str_radix(oct, 8) {
                    out.push(val as char);
                    i += 4;
                    continue;
                }
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn is_real_disk_fstype(fstype: &str) -> bool {
    if fstype.starts_with("fuse.") {
        return !matches!(
            fstype,
            "fuse.gvfsd-fuse" | "fuse.portal" | "fuse.lxcfs" | "fuse.docker" | "fuse.snapfuse"
        );
    }
    matches!(
        fstype,
        "ext4"
            | "ext3"
            | "ext2"
            | "btrfs"
            | "xfs"
            | "zfs"
            | "ntfs"
            | "ntfs3"
            | "fuseblk"
            | "fuse"
            | "exfat"
            | "vfat"
            | "f2fs"
            | "jfs"
            | "reiserfs"
            | "cifs"
            | "smb3"
            | "nfs"
            | "nfs4"
            | "sshfs"
            | "apfs"
            | "hfsplus"
    )
}

pub fn parse_mounts_text(content: &str, home_dir: &str, excludes: &[String]) -> Vec<MountedDrive> {
    let mut drives = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let home_clean = home_dir.trim_end_matches('/');

    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let Some(_dev) = parts.next() else { continue };
        let Some(raw_mp) = parts.next() else { continue };
        let Some(fstype) = parts.next() else { continue };

        if !is_real_disk_fstype(fstype) {
            continue;
        }
        let mp = unescape_mount_field(raw_mp);
        if mp == "/"
            || mp == home_clean
            || mp == "/boot"
            || mp.starts_with("/boot/")
            || mp.starts_with("/snap/")
            || mp == "/etc"
            || mp.starts_with("/etc/")
            || mp == "/usr"
            || mp.starts_with("/usr/")
            || mp == "/var"
            || mp.starts_with("/var/")
        {
            continue;
        }
        if is_excluded(Path::new(&mp), excludes) {
            continue;
        }
        if !seen.insert(mp.clone()) {
            continue;
        }
        let name = Path::new(&mp)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| mp.clone());
        drives.push(MountedDrive {
            path: mp,
            name,
            fstype: fstype.to_string(),
        });
    }
    drives
}

fn read_lsblk_partitions(home_dir: &str) -> Vec<DiskPartition> {
    let Ok(output) = std::process::Command::new("lsblk")
        .args(["-J", "-b", "-o", "NAME,LABEL,MOUNTPOINT,SIZE,FSTYPE,TYPE"])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(devices) = val.get("blockdevices").and_then(|v| v.as_array()) {
        collect_lsblk_nodes(devices, home_dir, &mut out);
    }
    out
}

fn collect_lsblk_nodes(
    nodes: &[serde_json::Value],
    home_dir: &str,
    out: &mut Vec<DiskPartition>,
) {
    let home_clean = home_dir.trim_end_matches('/');
    for node in nodes {
        let kind = node.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let name = node.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let mp = node
            .get("mountpoint")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let fstype = node
            .get("fstype")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let label = node
            .get("label")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let size = node
            .get("size")
            .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
            .unwrap_or(0);

        let skip_mount = matches!(
            mp.as_deref(),
            Some("/" | "/boot" | "/boot/efi" | "[SWAP]")
        ) || mp.as_deref() == Some(home_clean);

        if kind == "part"
            && !skip_mount
            && size >= 256 * 1024 * 1024
            && fstype != "swap"
            && fstype != "linux_raid_member"
        {
            let device = format!("/dev/{name}");
            let display = if !label.is_empty() {
                label.clone()
            } else if let Some(m) = &mp {
                Path::new(m)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| name.to_string())
            } else {
                name.to_string()
            };
            out.push(DiskPartition {
                device,
                name: display,
                label,
                fstype,
                size,
                mounted: mp.is_some(),
                mountpoint: mp,
            });
        }

        if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
            collect_lsblk_nodes(children, home_dir, out);
        }
    }
}

fn read_mounted_drives(home_dir: &str, excludes: &[String]) -> Vec<MountedDrive> {
    let Ok(raw) = fs::read_to_string("/proc/self/mounts") else {
        return Vec::new();
    };
    parse_mounts_text(&raw, home_dir, excludes)
}

fn should_watch_dir(path: &Path, home_dir: &str) -> bool {
    let s = path.to_string_lossy();
    s.starts_with(home_dir)
        || s.starts_with("/mnt")
        || s.starts_with("/media")
        || s.starts_with("/run/media")
        || s.starts_with("/etc")
        || s.starts_with("/opt")
}

fn is_excluded(path: &Path, excludes: &[String]) -> bool {
    let s = path.to_string_lossy();
    if s == "/proc"
        || s.starts_with("/proc/")
        || s == "/sys"
        || s.starts_with("/sys/")
        || s == "/dev"
        || s.starts_with("/dev/")
    {
        return true;
    }
    if (s == "/run" || s.starts_with("/run/"))
        && !(s == "/run" || s == "/run/media" || s.starts_with("/run/media/"))
    {
        return true;
    }

    for raw in excludes {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('/') {
            let abs = trimmed.trim_end_matches('/');
            if s == abs || s.starts_with(&format!("{abs}/")) {
                return true;
            }
        } else {
            let ex = trimmed.trim_matches('/');
            if !ex.contains('/') {
                if path.components().any(|c| c.as_os_str().to_string_lossy() == ex) {
                    return true;
                }
            } else {
                let needle = format!("/{ex}");
                if s.ends_with(&needle) || s.contains(&format!("{needle}/")) {
                    return true;
                }
            }
        }
    }
    false
}

fn build_file_entry(path: &Path) -> Option<FileEntry> {
    let meta = fs::symlink_metadata(path).ok()?;
    let is_dir = meta.is_dir();
    let size = if is_dir { 0 } else { meta.len() };
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let path_str = path.to_string_lossy().to_string();
    Some(FileEntry::from_parts(path_str, size, modified, is_dir))
}

fn cache_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("trov")
        .join("index_v3.bin")
}

fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("trov")
        .join("config.json")
}

fn load_cache() -> Option<Vec<FileEntry>> {
    let p = cache_path();
    let file = File::open(p).ok()?;
    let reader = BufReader::new(file);
    bincode::deserialize_from(reader).ok()
}

fn save_cache(entries: &[FileEntry]) -> Result<(), String> {
    let p = cache_path();
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("bin.tmp");
    let file = File::create(&tmp).map_err(|e| e.to_string())?;
    let writer = BufWriter::new(file);
    bincode::serialize_into(writer, entries).map_err(|e| e.to_string())?;
    fs::rename(tmp, p).map_err(|e| e.to_string())
}

fn load_config() -> TrovConfig {
    let p = config_path();
    if let Ok(raw) = fs::read_to_string(p) {
        if let Ok(cfg) = serde_json::from_str::<TrovConfig>(&raw) {
            return cfg;
        }
    }
    TrovConfig::default()
}

fn save_config(cfg: &TrovConfig) -> Result<(), String> {
    let p = config_path();
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incremental_upsert_and_remove_keeps_map_consistent() {
        let mut data = IndexData::new();
        let e1 = FileEntry::from_parts("/tmp/a.txt".to_string(), 10, 100, false);
        let e2 = FileEntry::from_parts("/tmp/b.md".to_string(), 20, 200, false);
        data.upsert(e1);
        data.upsert(e2);
        assert_eq!(data.entries.len(), 2);

        data.remove_path("/tmp/a.txt");
        assert_eq!(data.entries.len(), 1);
        assert_eq!(data.path_to_idx.get("/tmp/b.md"), Some(&0));
        assert!(!data.path_to_idx.contains_key("/tmp/a.txt"));
    }

    #[test]
    fn scans_and_searches_directory_and_content() {
        let tmp = std::env::temp_dir().join(format!("trov_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("nested")).unwrap();
        fs::create_dir_all(tmp.join("node_modules/pkg")).unwrap();
        fs::write(tmp.join("report_2026.pdf"), b"pdf-bytes").unwrap();
        fs::write(tmp.join("nested/notes.md"), b"hello linux trov world").unwrap();
        fs::write(tmp.join("node_modules/pkg/ignored.pdf"), b"skip").unwrap();

        let mut engine = AppEngine::new();
        engine.persist_cache = false;
        if let Ok(mut cfg) = engine.config.write() {
            cfg.roots = vec![tmp.to_string_lossy().to_string()];
            cfg.excludes = vec!["node_modules".to_string()];
        }
        let dirs = engine.rescan_sync();
        assert!(!dirs.iter().any(|d| d.to_string_lossy().contains("node_modules")));

        let rt = tokio::runtime::Runtime::new().unwrap();
        let res = rt.block_on(engine.search(SearchRequest {
            query: "ext:pdf report".to_string(),
            match_case: false,
            use_regex: false,
            scope: "all".to_string(),
            sort_by: "relevance".to_string(),
            sort_dir: "asc".to_string(),
            limit: 50,
            offset: 0,
        }));
        assert_eq!(res.total_matches, 1);
        assert_eq!(res.items[0].name, "report_2026.pdf");

        let content_res = rt.block_on(engine.search(SearchRequest {
            query: "ext:md content:trov".to_string(),
            match_case: false,
            use_regex: false,
            scope: "all".to_string(),
            sort_by: "relevance".to_string(),
            sort_dir: "asc".to_string(),
            limit: 50,
            offset: 0,
        }));
        assert_eq!(content_res.total_matches, 1);
        assert_eq!(content_res.items[0].name, "notes.md");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn excludes_virtual_kernel_filesystems() {
        let ex = TrovConfig::default().excludes;
        assert!(is_excluded(Path::new("/proc/1/status"), &ex));
        assert!(is_excluded(Path::new("/sys/class/net"), &ex));
        assert!(is_excluded(Path::new("/dev/null"), &ex));
        assert!(is_excluded(Path::new("/run/user/1000"), &ex));
        assert!(!is_excluded(Path::new("/run/media/user/usb"), &ex));
        assert!(!is_excluded(Path::new("/usr/bin/bash"), &ex));
        assert!(!is_excluded(Path::new("/etc/hosts"), &ex));
    }

    #[test]
    fn parses_extra_mounted_hdd_and_usb_drives() {
        let sample = "\
/dev/nvme0n1p2 / ext4 rw,relatime 0 0
/dev/nvme0n1p1 /boot/efi vfat rw,relatime 0 0
/dev/sda1 /mnt/Media\\040HDD ntfs3 rw,relatime 0 0
/dev/sdb1 /media/user/BackupDrive ext4 rw,relatime 0 0
/dev/sdc1 /run/media/user/USB exfat rw,relatime 0 0
tmpfs /tmp tmpfs rw 0 0
";
        let ex = TrovConfig::default().excludes;
        let drives = parse_mounts_text(sample, "/home/user", &ex);
        assert_eq!(drives.len(), 3);
        assert_eq!(drives[0].path, "/mnt/Media HDD");
        assert_eq!(drives[0].name, "Media HDD");
        assert_eq!(drives[1].path, "/media/user/BackupDrive");
        assert_eq!(drives[2].path, "/run/media/user/USB");
    }

    #[test]
    fn system_scope_excludes_only_exact_home_dir() {
        let mut engine = AppEngine::new();
        engine.persist_cache = false;
        engine.home_dir = "/home/user".to_string();
        if let Ok(mut guard) = engine.index.write() {
            guard.upsert(FileEntry::from_parts("/home/user/doc.txt".to_string(), 10, 100, false));
            guard.upsert(FileEntry::from_parts("/home/user2/doc.txt".to_string(), 10, 100, false));
            guard.upsert(FileEntry::from_parts("/etc/hosts".to_string(), 10, 100, false));
        }
        let rt = tokio::runtime::Runtime::new().unwrap();
        let sys_res = rt.block_on(engine.search(SearchRequest {
            query: "".to_string(),
            match_case: false,
            use_regex: false,
            scope: "system".to_string(),
            sort_by: "relevance".to_string(),
            sort_dir: "asc".to_string(),
            limit: 50,
            offset: 0,
        }));
        let paths: Vec<String> = sys_res.items.into_iter().map(|i| i.path).collect();
        assert!(!paths.contains(&"/home/user/doc.txt".to_string()));
        assert!(paths.contains(&"/home/user2/doc.txt".to_string()));
        assert!(paths.contains(&"/etc/hosts".to_string()));
    }
}
