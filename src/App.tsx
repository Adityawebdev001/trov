import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
} from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  Archive,
  ArrowDown,
  ArrowUp,
  BookOpen,
  Check,
  ChevronDown,
  Code2,
  Compass,
  Copy,
  File as FileIcon,
  FileText,
  Folder,
  FolderOpen,
  HardDrive,
  HelpCircle,
  Image as ImageIcon,
  Moon,
  PanelRight,
  RefreshCw,
  Search,
  Settings,
  Sun,
  Terminal,
  Trash2,
  Video,
  X,
} from "lucide-react";

import type {
  DiskPartition,
  IndexStatus,
  PreviewPayload,
  ScopeId,
  SearchRequest,
  SearchResponse,
  SearchResultItem,
  TrovConfig,
} from "./types";
import { formatBytes, formatCount, formatTimestamp } from "./utils";

const ROW_HEIGHT = 36;
const OVERSCAN = 8;
const PAGE_SIZE = 300;

type CategoryId =
  | "all"
  | "folders"
  | "docs"
  | "code"
  | "images"
  | "media"
  | "archives";

const CATEGORY_FILTERS: Array<{
  id: CategoryId;
  label: string;
  token: string;
}> = [
  { id: "all", label: "All", token: "" },
  { id: "folders", label: "Folders", token: "type:dir" },
  {
    id: "docs",
    label: "Documents",
    token: "ext:pdf,doc,docx,odt,txt,md,csv,xlsx",
  },
  {
    id: "code",
    label: "Code",
    token: "ext:rs,ts,tsx,js,jsx,py,go,c,cpp,h,sh,json,toml,yaml",
  },
  {
    id: "images",
    label: "Images",
    token: "ext:png,jpg,jpeg,webp,svg,gif,bmp",
  },
  {
    id: "media",
    label: "Audio & video",
    token: "ext:mp4,mkv,webm,mov,mp3,flac,ogg,wav",
  },
  {
    id: "archives",
    label: "Archives",
    token: "ext:zip,tar,gz,xz,7z,rar,deb,appimage",
  },
];

const SCOPE_OPTIONS: Array<{ id: ScopeId; label: string }> = [
  { id: "all", label: "Everywhere" },
  { id: "home", label: "Home folder" },
  { id: "documents", label: "Documents" },
  { id: "downloads", label: "Downloads" },
  { id: "projects", label: "Projects" },
  { id: "system", label: "System files" },
];

const isTauriRuntime = (): boolean => isTauri();

const SAMPLE_ITEMS: SearchResultItem[] = [
  {
    path: "/home/user/Documents/linux-kernel-notes.md",
    name: "linux-kernel-notes.md",
    parent: "/home/user/Documents",
    ext: "md",
    size: 18420,
    modified: Math.floor(Date.now() / 1000) - 1800,
    is_dir: false,
    source: "local",
  },
  {
    path: "/home/user/projects/trov/Cargo.toml",
    name: "Cargo.toml",
    parent: "/home/user/projects/trov",
    ext: "toml",
    size: 948,
    modified: Math.floor(Date.now() / 1000) - 3200,
    is_dir: false,
    source: "local",
  },
  {
    path: "/etc/hosts",
    name: "hosts",
    parent: "/etc",
    ext: "",
    size: 242,
    modified: Math.floor(Date.now() / 1000) - 7200,
    is_dir: false,
    source: "system",
  },
  {
    path: "/home/user/Downloads/ubuntu-24.04-desktop.iso",
    name: "ubuntu-24.04-desktop.iso",
    parent: "/home/user/Downloads",
    ext: "iso",
    size: 5_920_000_000,
    modified: Math.floor(Date.now() / 1000) - 86400 * 3,
    is_dir: false,
    source: "local",
  },
  {
    path: "/home/user/projects/trov",
    name: "trov",
    parent: "/home/user/projects",
    ext: "",
    size: 0,
    modified: Math.floor(Date.now() / 1000) - 900,
    is_dir: true,
    source: "local",
  },
  {
    path: "/usr/bin/bash",
    name: "bash",
    parent: "/usr/bin",
    ext: "",
    size: 1_446_024,
    modified: Math.floor(Date.now() / 1000) - 86400 * 14,
    is_dir: false,
    source: "system",
  },
  {
    path: "/mnt/MediaDrive/backups/archive-2026.tar.gz",
    name: "archive-2026.tar.gz",
    parent: "/mnt/MediaDrive/backups",
    ext: "gz",
    size: 842_000_000,
    modified: Math.floor(Date.now() / 1000) - 86400 * 6,
    is_dir: false,
    source: "system",
  },
  {
    path: "/home/user/Pictures/desk-setup.png",
    name: "desk-setup.png",
    parent: "/home/user/Pictures",
    ext: "png",
    size: 2_310_400,
    modified: Math.floor(Date.now() / 1000) - 86400 * 2,
    is_dir: false,
    source: "local",
  },
  {
    path: "/home/user/projects/trov/README.md",
    name: "README.md",
    parent: "/home/user/projects/trov",
    ext: "md",
    size: 3_420,
    modified: Math.floor(Date.now() / 1000) - 420,
    is_dir: false,
    source: "local",
  },
  {
    path: "/etc/systemd/journald.conf",
    name: "journald.conf",
    parent: "/etc/systemd",
    ext: "conf",
    size: 1_284,
    modified: Math.floor(Date.now() / 1000) - 86400 * 30,
    is_dir: false,
    source: "system",
  },
  {
    path: "/home/user/Scripts/backup-sync.sh",
    name: "backup-sync.sh",
    parent: "/home/user/Scripts",
    ext: "sh",
    size: 2_190,
    modified: Math.floor(Date.now() / 1000) - 86400 * 5,
    is_dir: false,
    source: "local",
  },
];

function getUrlParam(key: string): string | null {
  if (typeof window === "undefined") return null;
  return new URLSearchParams(window.location.search).get(key);
}

function filterSampleItems(query: string, scope: ScopeId): SearchResultItem[] {
  const q = query.trim().toLowerCase();
  return SAMPLE_ITEMS.filter((item) => {
    if (scope === "home" && item.source === "system") return false;
    if (scope === "system" && item.source !== "system") return false;
    if (!q) return true;
    if (q.includes("type:dir")) return item.is_dir;
    return (
      item.name.toLowerCase().includes(q) ||
      item.path.toLowerCase().includes(q)
    );
  });
}

function buildSamplePreview(item: SearchResultItem): PreviewPayload {
  return {
    kind: item.is_dir ? "directory" : "text",
    content: item.is_dir
      ? null
      : "# Linux Kernel & Filesystem Notes\n\n- inotify watches: non-recursive per directory\n- mount monitoring: /proc/self/mounts\n- block devices: /mnt/MediaDrive, /media/user\n\nTip: Use ext:md content:inotify to filter inside notes.",
    data_url: null,
    mime: null,
    entries: item.is_dir ? ["src/", "src-tauri/", "packaging/", "README.md"] : null,
    size: item.size,
    modified: item.modified,
    permissions: "644",
    truncated: false,
    message: null,
  };
}

function extractHighlightTerms(query: string): string[] {
  return query
    .split(/\s+/)
    .map((t) => t.trim().replace(/^"|"$/g, ""))
    .filter(
      (t) =>
        t.length >= 2 &&
        !t.startsWith("-") &&
        !t.startsWith("!") &&
        !t.startsWith("/") &&
        !t.includes(":")
    );
}

function renderHighlightedName(name: string, terms: string[]) {
  if (terms.length === 0) return name;
  const lower = name.toLowerCase();
  let bestStart = -1;
  let bestLen = 0;
  for (const term of terms) {
    const idx = lower.indexOf(term.toLowerCase());
    if (idx !== -1 && (bestStart === -1 || idx < bestStart)) {
      bestStart = idx;
      bestLen = term.length;
    }
  }
  if (bestStart === -1) return name;
  return (
    <>
      {name.slice(0, bestStart)}
      <mark className="match-hl">{name.slice(bestStart, bestStart + bestLen)}</mark>
      {name.slice(bestStart + bestLen)}
    </>
  );
}

function getEntryIcon(item: SearchResultItem) {
  if (item.is_dir) {
    return <Folder size={15} className="file-icon file-icon--dir" aria-hidden="true" />;
  }
  const cls =
    item.source === "system" ? "file-icon file-icon--sys" : "file-icon";
  if (["png", "jpg", "jpeg", "webp", "svg", "gif", "bmp"].includes(item.ext)) {
    return <ImageIcon size={15} className={cls} aria-hidden="true" />;
  }
  if (["mp4", "mkv", "webm", "mov", "mp3", "flac", "ogg", "wav"].includes(item.ext)) {
    return <Video size={15} className={cls} aria-hidden="true" />;
  }
  if (["zip", "tar", "gz", "xz", "7z", "rar", "deb", "appimage"].includes(item.ext)) {
    return <Archive size={15} className={cls} aria-hidden="true" />;
  }
  if (["rs", "ts", "tsx", "js", "jsx", "py", "go", "c", "cpp", "sh", "toml", "json"].includes(item.ext)) {
    return <Code2 size={15} className={cls} aria-hidden="true" />;
  }
  if (["pdf", "doc", "docx", "odt", "txt", "md", "csv"].includes(item.ext)) {
    return <FileText size={15} className={cls} aria-hidden="true" />;
  }
  return <FileIcon size={15} className={cls} aria-hidden="true" />;
}

export default function App() {
  const browserPreview = !isTauriRuntime();
  const initialQuery = browserPreview ? (getUrlParam("q") ?? "") : "";
  const initialSamples = browserPreview ? filterSampleItems(initialQuery, "all") : [];

  const [rawQuery, setRawQuery] = useState(initialQuery);
  const [category, setCategory] = useState<CategoryId>("all");
  const [scope, setScope] = useState<ScopeId>("all");
  const [matchCase, setMatchCase] = useState(false);
  const [useRegex, setUseRegex] = useState(false);
  const [sortBy, setSortBy] = useState<SearchRequest["sort_by"]>("relevance");
  const [sortDir, setSortDir] = useState<SearchRequest["sort_dir"]>("asc");
  const [limit, setLimit] = useState(PAGE_SIZE);

  const [results, setResults] = useState<SearchResultItem[]>(initialSamples);
  const [totalMatches, setTotalMatches] = useState(initialSamples.length);
  const [elapsedMs, setElapsedMs] = useState(browserPreview ? 1.2 : 0);
  const [systemNote, setSystemNote] = useState<string | null>(null);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [loadingInitial, setLoadingInitial] = useState(!browserPreview);

  const [status, setStatus] = useState<IndexStatus>(() =>
    browserPreview
      ? {
          state: "watching",
          indexed_count: SAMPLE_ITEMS.length,
          scan_phase: "Ready",
          roots: ["/"],
          home_dir: "/home/user",
          watcher_active: true,
          last_scan_ms: 14,
          shortcut: "Ctrl+Alt+Space",
          shortcut_bound: true,
          error: null,
        }
      : {
          state: "scanning",
          indexed_count: 0,
          scan_phase: "Scanning home folder",
          roots: ["/"],
          home_dir: "/home",
          watcher_active: false,
          last_scan_ms: 0,
          shortcut: "Ctrl+Alt+Space",
          shortcut_bound: false,
          error: null,
        }
  );

  const [selectedIndex, setSelectedIndex] = useState(0);
  const [showPreview, setShowPreview] = useState(true);
  const [preview, setPreview] = useState<PreviewPayload | null>(() =>
    browserPreview && initialSamples[0] ? buildSamplePreview(initialSamples[0]) : null
  );
  const [previewLoading, setPreviewLoading] = useState(false);
  const [copiedNote, setCopiedNote] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    item: SearchResultItem;
  } | null>(null);

  const [mode, setMode] = useState<"light" | "dark">(() => {
    if (typeof window !== "undefined") {
      const paramMode = new URLSearchParams(window.location.search).get("mode");
      if (paramMode === "dark" || paramMode === "light") {
        document.documentElement.dataset.mode = paramMode;
        return paramMode;
      }
    }
    if (typeof document !== "undefined" && document.documentElement.dataset.mode === "dark") {
      return "dark";
    }
    if (
      typeof window !== "undefined" &&
      window.matchMedia &&
      window.matchMedia("(prefers-color-scheme: dark)").matches &&
      document.documentElement.dataset.mode !== "light"
    ) {
      return "dark";
    }
    return "light";
  });

  const [config, setConfig] = useState<TrovConfig | null>(null);
  const [diskPartitions, setDiskPartitions] = useState<DiskPartition[]>([]);
  const [mountingDevice, setMountingDevice] = useState<string | null>(null);
  const [scopeOpen, setScopeOpen] = useState(false);
  const [tourStep, setTourStep] = useState(0);
  const [rootsDraft, setRootsDraft] = useState("/");
  const [excludesDraft, setExcludesDraft] = useState("");
  const [hideToTrayDraft, setHideToTrayDraft] = useState(false);
  const [includeHiddenDraft, setIncludeHiddenDraft] = useState(true);

  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(500);

  const searchInputRef = useRef<HTMLInputElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const settingsDialogRef = useRef<HTMLDialogElement>(null);
  const syntaxDialogRef = useRef<HTMLDialogElement>(null);
  const tourDialogRef = useRef<HTMLDialogElement>(null);

  const effectiveQuery = useMemo(() => {
    const cat = CATEGORY_FILTERS.find((c) => c.id === category);
    const parts = [cat?.token ?? "", rawQuery.trim()].filter(Boolean);
    return parts.join(" ");
  }, [category, rawQuery]);

  const highlightTerms = useMemo(
    () => extractHighlightTerms(rawQuery),
    [rawQuery]
  );

  const selectedItem = results[selectedIndex] ?? null;

  const toggleMode = useCallback(() => {
    setMode((prev) => {
      const next = prev === "light" ? "dark" : "light";
      document.documentElement.dataset.mode = next;
      try {
        localStorage.setItem("trov-mode", next);
      } catch {
        // Ignore storage restrictions
      }
      return next;
    });
  }, []);

  const refreshStatus = useCallback(async () => {
    if (!isTauriRuntime()) {
      setStatus({
        state: "watching",
        indexed_count: SAMPLE_ITEMS.length,
        scan_phase: "Ready",
        roots: ["/"],
        home_dir: "/home/user",
        watcher_active: true,
        last_scan_ms: 14,
        shortcut: "Ctrl+Alt+Space",
        shortcut_bound: true,
        error: null,
      });
      return;
    }
    try {
      const next = await invoke<IndexStatus>("get_status");
      setStatus(next);
    } catch (err) {
      setActionError(String(err));
    }
  }, []);

  const runSearch = useCallback(async () => {
    if (!isTauriRuntime()) {
      const filtered = filterSampleItems(effectiveQuery, scope);
      setResults(filtered);
      setTotalMatches(filtered.length);
      setElapsedMs(1.2);
      setLoadingInitial(false);
      return;
    }

    const req: SearchRequest = {
      query: effectiveQuery,
      match_case: matchCase,
      use_regex: useRegex,
      scope,
      sort_by: sortBy,
      sort_dir: sortDir,
      limit,
      offset: 0,
    };

    try {
      const res = await invoke<SearchResponse>("search_files", { request: req });
      setResults(res.items);
      setTotalMatches(res.total_matches);
      setElapsedMs(res.elapsed_ms);
      setSystemNote(res.system_note);
      setSearchError(null);
      setLoadingInitial(false);
      setSelectedIndex((prev) =>
        res.items.length === 0 ? 0 : Math.min(prev, res.items.length - 1)
      );
    } catch (err) {
      setSearchError(String(err));
      setLoadingInitial(false);
    }
  }, [effectiveQuery, matchCase, useRegex, scope, sortBy, sortDir, limit]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void runSearch();
    }, 35);
    return () => window.clearTimeout(timer);
  }, [runSearch]);

  useEffect(() => {
    void refreshStatus();
    const interval = window.setInterval(() => {
      void refreshStatus();
    }, 1500);
    return () => window.clearInterval(interval);
  }, [refreshStatus]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | null = null;
    listen("trov://index-updated", () => {
      void refreshStatus();
      void runSearch();
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [refreshStatus, runSearch]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const updateSize = () => setViewportHeight(el.clientHeight || 500);
    updateSize();
    const observer = new ResizeObserver(updateSize);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!showPreview || !selectedItem) {
      setPreview(null);
      return;
    }
    if (!isTauriRuntime()) {
      setPreview(buildSamplePreview(selectedItem));
      return;
    }

    let cancelled = false;
    setPreviewLoading(true);
    invoke<PreviewPayload>("preview_file_item", { path: selectedItem.path })
      .then((payload) => {
        if (!cancelled) {
          setPreview(payload);
          setPreviewLoading(false);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setPreview({
            kind: "error",
            content: null,
            data_url: null,
            mime: null,
            entries: null,
            size: selectedItem.size,
            modified: selectedItem.modified,
            permissions: null,
            truncated: false,
            message: String(err),
          });
          setPreviewLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [selectedItem, showPreview]);

  const handleOpenFile = useCallback(async (item: SearchResultItem) => {
    if (!isTauriRuntime()) return;
    try {
      await invoke("open_file_item", { path: item.path });
      setActionError(null);
    } catch (err) {
      setActionError(String(err));
    }
  }, []);

  const handleOpenFolder = useCallback(async (item: SearchResultItem) => {
    if (!isTauriRuntime()) return;
    try {
      await invoke("open_containing_folder", { path: item.path });
      setActionError(null);
    } catch (err) {
      setActionError(String(err));
    }
  }, []);

  const handleOpenTerminal = useCallback(async (item: SearchResultItem) => {
    if (!isTauriRuntime()) return;
    try {
      await invoke("open_in_terminal", { path: item.path });
      setActionError(null);
    } catch (err) {
      setActionError(String(err));
    }
  }, []);

  const handleTrashItem = useCallback(
    async (item: SearchResultItem) => {
      if (!isTauriRuntime()) return;
      try {
        await invoke("trash_file_item", { path: item.path });
        setActionError(null);
        void runSearch();
      } catch (err) {
        setActionError(String(err));
      }
    },
    [runSearch]
  );

  const handleCopyText = useCallback(async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedNote(label);
      window.setTimeout(() => setCopiedNote(null), 1600);
    } catch (err) {
      setActionError(`Clipboard unavailable: ${String(err)}`);
    }
  }, []);

  useEffect(() => {
    const closeMenus = () => {
      setContextMenu(null);
      setScopeOpen(false);
    };
    window.addEventListener("click", closeMenus);
    return () => window.removeEventListener("click", closeMenus);
  }, []);

  useEffect(() => {
    try {
      const skipTour =
        new URLSearchParams(window.location.search).get("skipTour") === "1";
      if (!skipTour && !localStorage.getItem("trov-tour-done")) {
        tourDialogRef.current?.showModal();
      }
    } catch {
      // Ignore storage restrictions
    }
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const anyDialogOpen =
        settingsDialogRef.current?.open ||
        syntaxDialogRef.current?.open ||
        tourDialogRef.current?.open;

      if (e.key === "Escape") {
        if (scopeOpen) {
          setScopeOpen(false);
          return;
        }
        if (contextMenu) {
          setContextMenu(null);
          return;
        }
        if (
          !anyDialogOpen &&
          rawQuery &&
          document.activeElement === searchInputRef.current
        ) {
          setRawQuery("");
          return;
        }
      }

      if (
        anyDialogOpen ||
        document.activeElement?.tagName.toLowerCase() === "textarea"
      ) {
        return;
      }

      if (
        (e.ctrlKey && e.key.toLowerCase() === "l") ||
        (e.key === "/" && document.activeElement !== searchInputRef.current)
      ) {
        const tag = (document.activeElement?.tagName || "").toLowerCase();
        if (e.key === "/" && (tag === "input" || tag === "textarea")) {
          return;
        }
        e.preventDefault();
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
        return;
      }

      if (e.altKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        setShowPreview((v) => !v);
        return;
      }

      if (e.key === "ArrowDown" && results.length > 0) {
        e.preventDefault();
        setSelectedIndex((idx) => {
          const next = Math.min(results.length - 1, idx + 1);
          const container = scrollRef.current;
          if (container) {
            const top = next * ROW_HEIGHT;
            const bottom = top + ROW_HEIGHT;
            if (bottom > container.scrollTop + container.clientHeight) {
              container.scrollTop = bottom - container.clientHeight;
            }
          }
          return next;
        });
      } else if (e.key === "ArrowUp" && results.length > 0) {
        e.preventDefault();
        setSelectedIndex((idx) => {
          const next = Math.max(0, idx - 1);
          const container = scrollRef.current;
          if (container) {
            const top = next * ROW_HEIGHT;
            if (top < container.scrollTop) {
              container.scrollTop = top;
            }
          }
          return next;
        });
      } else if (e.key === "Enter" && selectedItem) {
        if (e.ctrlKey || e.metaKey) {
          e.preventDefault();
          void handleOpenFolder(selectedItem);
        } else if (
          document.activeElement === searchInputRef.current ||
          document.activeElement === document.body
        ) {
          e.preventDefault();
          void handleOpenFile(selectedItem);
        }
      } else if (
        e.ctrlKey &&
        e.shiftKey &&
        e.key.toLowerCase() === "c" &&
        selectedItem
      ) {
        e.preventDefault();
        void handleCopyText(selectedItem.path, "Copied path");
      } else if (
        e.key === "Delete" &&
        selectedItem &&
        document.activeElement !== searchInputRef.current
      ) {
        e.preventDefault();
        void handleTrashItem(selectedItem);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    contextMenu,
    scopeOpen,
    rawQuery,
    results.length,
    selectedItem,
    handleOpenFile,
    handleOpenFolder,
    handleCopyText,
    handleTrashItem,
  ]);

  const handleSort = (column: SearchRequest["sort_by"]) => {
    if (sortBy === column) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortBy(column);
      setSortDir(column === "size" || column === "modified" ? "desc" : "asc");
    }
  };

  const openSettings = async () => {
    if (isTauriRuntime()) {
      try {
        const [cfg, parts] = await Promise.all([
          invoke<TrovConfig>("get_config"),
          invoke<DiskPartition[]>("get_disk_partitions"),
        ]);
        setConfig(cfg);
        setDiskPartitions(parts);
        setRootsDraft(cfg.roots.join("\n"));
        setExcludesDraft(cfg.excludes.join("\n"));
        setHideToTrayDraft(cfg.hide_to_tray);
        setIncludeHiddenDraft(cfg.include_hidden);
      } catch (err) {
        setActionError(String(err));
      }
    } else {
      setDiskPartitions([
        {
          device: "/dev/sdc1",
          name: "Data HDD",
          label: "Data HDD",
          fstype: "ntfs",
          size: 444_000_000_000,
          mountpoint: null,
          mounted: false,
        },
      ]);
      setRootsDraft("/");
      setExcludesDraft("/proc\n/sys\n/dev\nnode_modules\n.cache");
    }
    settingsDialogRef.current?.showModal();
  };

  const handleMountDisk = async (device: string) => {
    if (!isTauriRuntime()) return;
    setMountingDevice(device);
    try {
      const mountPoint = await invoke<string>("mount_disk_partition", { device });
      const parts = await invoke<DiskPartition[]>("get_disk_partitions");
      setDiskPartitions(parts);
      setActionError(null);
      void refreshStatus();
      void runSearch();
      setCopiedNote(`Indexed ${mountPoint}`);
      window.setTimeout(() => setCopiedNote(null), 2400);
    } catch (err) {
      setActionError(String(err));
    } finally {
      setMountingDevice(null);
    }
  };

  const finishTour = () => {
    try {
      localStorage.setItem("trov-tour-done", "1");
    } catch {
      // Ignore storage restrictions
    }
    tourDialogRef.current?.close();
  };

  const saveSettings = async () => {
    const nextRoots = rootsDraft
      .split("\n")
      .map((s) => s.trim())
      .filter(Boolean);
    const next: TrovConfig = {
      roots: nextRoots.length > 0 ? nextRoots : ["/"],
      excludes: excludesDraft
        .split("\n")
        .map((s) => s.trim())
        .filter(Boolean),
      hide_to_tray: hideToTrayDraft,
      shortcut: config?.shortcut || status.shortcut,
      include_hidden: includeHiddenDraft,
    };
    if (isTauriRuntime()) {
      try {
        await invoke("save_config", { config: next });
        setConfig(next);
        settingsDialogRef.current?.close();
        void refreshStatus();
      } catch (err) {
        setActionError(String(err));
      }
    } else {
      settingsDialogRef.current?.close();
    }
  };

  const handleRescan = async () => {
    if (!isTauriRuntime()) return;
    try {
      await invoke("trigger_rescan");
      void refreshStatus();
    } catch (err) {
      setActionError(String(err));
    }
  };

  const insertToken = (token: string) => {
    setRawQuery((prev) => {
      if (prev.includes(token)) {
        return prev.replace(token, "").replace(/\s+/g, " ").trim();
      }
      return prev ? `${prev.trim()} ${token}` : token;
    });
    searchInputRef.current?.focus();
  };

  const handleRowContextMenu = (
    e: ReactMouseEvent<HTMLDivElement>,
    item: SearchResultItem,
    index: number
  ) => {
    e.preventDefault();
    setSelectedIndex(index);
    const menuWidth = 220;
    const menuHeight = 235;
    const x = Math.min(e.clientX, window.innerWidth - menuWidth - 8);
    const y = Math.min(e.clientY, window.innerHeight - menuHeight - 8);
    setContextMenu({ x, y, item });
  };

  const totalHeight = results.length * ROW_HEIGHT;
  const startIdx = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const endIdx = Math.min(
    results.length,
    Math.ceil((scrollTop + viewportHeight) / ROW_HEIGHT) + OVERSCAN
  );
  const visibleRows = results.slice(startIdx, endIdx);

  const onLedgerScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    setScrollTop(el.scrollTop);
    if (
      el.scrollTop + el.clientHeight >= el.scrollHeight - 240 &&
      results.length < totalMatches &&
      limit < totalMatches
    ) {
      setLimit((prev) => Math.min(totalMatches, prev + PAGE_SIZE));
    }
  };

  const renderSortIcon = (col: SearchRequest["sort_by"]) => {
    if (sortBy !== col) return null;
    return sortDir === "asc" ? (
      <ArrowUp size={12} aria-hidden="true" />
    ) : (
      <ArrowDown size={12} aria-hidden="true" />
    );
  };

  return (
    <div className="trov-shell">
      <header className="topbar">
        <div className="brand-mark">
          <span className="brand-glyph" aria-hidden="true">
            T
          </span>
          <span className="brand-name">Trov</span>
        </div>

        <div className="search-box">
          <Search size={16} className="search-icon" aria-hidden="true" />
          <input
            ref={searchInputRef}
            type="search"
            className="search-input"
            aria-label="Search files and folders across your machine"
            placeholder="Type any filename, or filter with ext:pdf size:>10mb content:TODO"
            value={rawQuery}
            onChange={(e) => {
              setLimit(PAGE_SIZE);
              setRawQuery(e.target.value);
            }}
            autoFocus
          />
          {rawQuery ? (
            <button
              type="button"
              className="search-clear"
              aria-label="Clear search query"
              onClick={() => {
                setRawQuery("");
                searchInputRef.current?.focus();
              }}
            >
              <X size={14} aria-hidden="true" />
            </button>
          ) : null}
        </div>

        <div className="toolbar-actions">
          <div className="scope-wrap" onClick={(e) => e.stopPropagation()}>
            <button
              type="button"
              className="key-btn"
              aria-haspopup="listbox"
              aria-expanded={scopeOpen}
              aria-label="Search location scope"
              onClick={() => setScopeOpen((v) => !v)}
            >
              {SCOPE_OPTIONS.find((o) => o.id === scope)?.label || "Everywhere"}
              <ChevronDown size={13} aria-hidden="true" />
            </button>
            {scopeOpen ? (
              <ul className="scope-menu" role="listbox" aria-label="Scope">
                {SCOPE_OPTIONS.map((opt) => (
                  <li key={opt.id}>
                    <button
                      type="button"
                      className="scope-option"
                      role="option"
                      aria-selected={scope === opt.id}
                      onClick={() => {
                        setLimit(PAGE_SIZE);
                        setScope(opt.id);
                        setScopeOpen(false);
                      }}
                    >
                      <span>{opt.label}</span>
                      {scope === opt.id ? (
                        <Check size={13} aria-hidden="true" />
                      ) : null}
                    </button>
                  </li>
                ))}
              </ul>
            ) : null}
          </div>
          <button
            type="button"
            className="key-btn"
            aria-pressed={matchCase}
            title="Match exact uppercase and lowercase letters"
            onClick={() => setMatchCase((v) => !v)}
          >
            Aa
          </button>
          <button
            type="button"
            className="key-btn"
            aria-pressed={useRegex}
            title="Treat terms as regular expressions"
            onClick={() => setUseRegex((v) => !v)}
          >
            .*
          </button>
          <button
            type="button"
            className="key-btn key-btn--icon"
            aria-pressed={showPreview}
            aria-label="Toggle preview inspector"
            title="Toggle inspector pane (Alt+P)"
            onClick={() => setShowPreview((v) => !v)}
          >
            <PanelRight size={15} aria-hidden="true" />
          </button>
          <button
            type="button"
            className="key-btn key-btn--icon"
            aria-label="Rebuild file index"
            title="Rebuild index"
            disabled={status.state === "scanning"}
            onClick={() => void handleRescan()}
          >
            <RefreshCw size={15} aria-hidden="true" />
          </button>
          <button
            type="button"
            className="key-btn key-btn--icon"
            aria-label={
              mode === "dark"
                ? "Switch to light appearance"
                : "Switch to dark appearance"
            }
            title="Switch light or dark theme"
            onClick={toggleMode}
          >
            {mode === "dark" ? (
              <Sun size={15} aria-hidden="true" />
            ) : (
              <Moon size={15} aria-hidden="true" />
            )}
          </button>
          <button
            type="button"
            className="key-btn key-btn--icon"
            aria-label="Indexed folders and preferences"
            title="Indexed folders and preferences"
            onClick={() => void openSettings()}
          >
            <Settings size={15} aria-hidden="true" />
          </button>
        </div>
      </header>

      <nav className="filter-strip" aria-label="Quick file type filters">
        <div className="filter-group">
          {CATEGORY_FILTERS.map((cat) => (
            <button
              key={cat.id}
              type="button"
              className="chip-btn"
              aria-pressed={category === cat.id}
              onClick={() => {
                setLimit(PAGE_SIZE);
                setCategory(cat.id);
              }}
            >
              {cat.label}
            </button>
          ))}
          <button
            type="button"
            className="chip-btn"
            aria-pressed={rawQuery.includes("size:>10mb")}
            onClick={() => insertToken("size:>10mb")}
          >
            Larger than 10 MB
          </button>
          <button
            type="button"
            className="chip-btn"
            aria-pressed={rawQuery.includes("dm:today")}
            onClick={() => insertToken("dm:today")}
          >
            Modified today
          </button>
        </div>

        <div className="filter-group">
          <button
            type="button"
            className="chip-btn syntax-trigger"
            onClick={() => {
              setTourStep(0);
              tourDialogRef.current?.showModal();
            }}
          >
            <Compass size={14} aria-hidden="true" />
            Quick tour
          </button>
          <button
            type="button"
            className="chip-btn syntax-trigger"
            onClick={() => syntaxDialogRef.current?.showModal()}
          >
            <HelpCircle size={14} aria-hidden="true" />
            Query syntax
          </button>
        </div>
      </nav>

      {actionError || searchError || systemNote ? (
        <div className="feedback-banner" role="alert">
          <span>{actionError || searchError || systemNote}</span>
          <button
            type="button"
            className="key-btn"
            onClick={() => {
              setActionError(null);
              setSearchError(null);
              setSystemNote(null);
            }}
          >
            Dismiss
          </button>
        </div>
      ) : null}

      <main
        className={`workbench ${showPreview ? "workbench--with-preview" : ""}`}
      >
        <section className="ledger-pane" aria-label="Search results">
          <div className="ledger-header" role="row">
            <button
              type="button"
              className="col-head"
              onClick={() => handleSort("name")}
            >
              Name {renderSortIcon("name")}
            </button>
            <button
              type="button"
              className="col-head"
              onClick={() => handleSort("path")}
            >
              Folder {renderSortIcon("path")}
            </button>
            <button
              type="button"
              className="col-head col-head--right"
              onClick={() => handleSort("size")}
            >
              Size {renderSortIcon("size")}
            </button>
            <button
              type="button"
              className="col-head col-head--right"
              onClick={() => handleSort("modified")}
            >
              Modified {renderSortIcon("modified")}
            </button>
          </div>

          <div
            ref={scrollRef}
            className="ledger-scroll"
            onScroll={onLedgerScroll}
          >
            {loadingInitial ||
            (status.state === "scanning" && results.length === 0) ? (
              <div className="state-panel" aria-label="Scanning files">
                <h2>{status.scan_phase || "Scanning your files"}</h2>
                <p>
                  Trov indexes your home folder first so results appear right
                  away, then finishes system folders in the background.
                </p>
              </div>
            ) : results.length === 0 ? (
              <div className="state-panel">
                <h2>No files match this query</h2>
                <p>
                  {scope !== "all"
                    ? "Try switching location scope to Everywhere, or shorten your search keywords."
                    : "Try shorter keywords, remove a filter token, or check spelling."}
                </p>
                <div className="toolbar-actions">
                  {(rawQuery || category !== "all") && (
                    <button
                      type="button"
                      className="key-btn key-btn--primary"
                      onClick={() => {
                        setRawQuery("");
                        setCategory("all");
                      }}
                    >
                      Clear search filters
                    </button>
                  )}
                  {scope !== "all" && (
                    <button
                      type="button"
                      className="key-btn"
                      onClick={() => setScope("all")}
                    >
                      Search everywhere
                    </button>
                  )}
                </div>
              </div>
            ) : (
              <div
                className="ledger-spacer"
                style={{ height: `${totalHeight}px` }}
              >
                {visibleRows.map((item, idx) => {
                  const realIndex = startIdx + idx;
                  const isSelected = realIndex === selectedIndex;
                  return (
                    <div
                      key={item.path}
                      role="row"
                      aria-selected={isSelected}
                      className={`ledger-row ${isSelected ? "ledger-row--selected" : ""}`}
                      style={{ top: `${realIndex * ROW_HEIGHT}px` }}
                      onClick={() => setSelectedIndex(realIndex)}
                      onDoubleClick={() => void handleOpenFile(item)}
                      onContextMenu={(e) =>
                        handleRowContextMenu(e, item, realIndex)
                      }
                    >
                      <div className="cell cell-name" title={item.name}>
                        {getEntryIcon(item)}
                        <span className="cell-text">
                          {renderHighlightedName(item.name, highlightTerms)}
                        </span>
                        {item.source === "system" ? (
                          <span className="source-pill">system</span>
                        ) : null}
                      </div>
                      <div className="cell cell-path" title={item.parent}>
                        {item.parent}
                      </div>
                      <div className="cell cell-num">
                        {formatBytes(item.size, item.is_dir)}
                      </div>
                      <div className="cell cell-num">
                        {formatTimestamp(item.modified)}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </section>

        {showPreview ? (
          <aside className="inspector-pane" aria-label="Selected item inspector">
            {selectedItem ? (
              <>
                <div className="inspector-head">
                  <span className="inspector-title" title={selectedItem.name}>
                    {selectedItem.name}
                  </span>
                  <button
                    type="button"
                    className="key-btn key-btn--icon"
                    aria-label="Close inspector"
                    onClick={() => setShowPreview(false)}
                  >
                    <X size={14} aria-hidden="true" />
                  </button>
                </div>

                <div className="inspector-actions">
                  <button
                    type="button"
                    className="key-btn key-btn--primary"
                    onClick={() => void handleOpenFile(selectedItem)}
                  >
                    Open
                  </button>
                  <button
                    type="button"
                    className="key-btn"
                    onClick={() => void handleOpenFolder(selectedItem)}
                  >
                    <FolderOpen size={14} aria-hidden="true" />
                    Folder
                  </button>
                  <button
                    type="button"
                    className="key-btn"
                    onClick={() => void handleOpenTerminal(selectedItem)}
                  >
                    <Terminal size={14} aria-hidden="true" />
                    Terminal
                  </button>
                  <button
                    type="button"
                    className="key-btn"
                    onClick={() =>
                      void handleCopyText(selectedItem.path, "Copied path")
                    }
                  >
                    <Copy size={14} aria-hidden="true" />
                    {copiedNote || "Copy path"}
                  </button>
                </div>

                <dl className="inspector-meta">
                  <dt>Location</dt>
                  <dd>{selectedItem.path}</dd>
                  <dt>Size</dt>
                  <dd>
                    {selectedItem.is_dir
                      ? "Directory"
                      : `${formatBytes(selectedItem.size, false)} (${formatCount(selectedItem.size)} B)`}
                  </dd>
                  <dt>Modified</dt>
                  <dd>{formatTimestamp(selectedItem.modified)}</dd>
                  {preview?.permissions ? (
                    <>
                      <dt>Mode</dt>
                      <dd>{preview.permissions}</dd>
                    </>
                  ) : null}
                </dl>

                <div className="inspector-body">
                  {previewLoading ? (
                    <p className="field-hint">Loading file preview…</p>
                  ) : preview?.kind === "image" && preview.data_url ? (
                    <img
                      src={preview.data_url}
                      alt={selectedItem.name}
                      className="preview-image"
                    />
                  ) : preview?.kind === "text" && preview.content !== null ? (
                    <pre className="preview-code">{preview.content}</pre>
                  ) : preview?.kind === "directory" && preview.entries ? (
                    <ul className="preview-dir-list">
                      {preview.entries.length === 0 ? (
                        <li>Empty directory</li>
                      ) : (
                        preview.entries.map((child) => (
                          <li key={child}>{child}</li>
                        ))
                      )}
                    </ul>
                  ) : (
                    <p className="field-hint">
                      {preview?.message || "Select an item to preview its contents."}
                    </p>
                  )}
                </div>
              </>
            ) : (
              <div className="state-panel">
                <h2>Nothing selected</h2>
                <p>
                  Select a file or folder from the ledger to view metadata and
                  contents.
                </p>
              </div>
            )}
          </aside>
        ) : null}
      </main>

      <footer className="statusbar">
        <div className="status-left">
          <span className="status-item" role="status">
            {status.state === "scanning" ? (
              <span className="status-scan">
                {status.scan_phase || "Scanning folders"}…
              </span>
            ) : (
              <span className="status-live">
                <Activity
                  size={13}
                  style={{
                    display: "inline",
                    verticalAlign: "-2px",
                    marginRight: "4px",
                  }}
                  aria-hidden="true"
                />
                {status.watcher_active ? "Watching live" : "Index ready"}
              </span>
            )}
          </span>
          <span className="status-item">
            <span className="num-mono">{formatCount(status.indexed_count)}</span>{" "}
            indexed
          </span>
          <span className="status-item">
            <span className="num-mono">{formatCount(totalMatches)}</span>{" "}
            matches
          </span>
          <span className="status-item">
            <span className="num-mono">{elapsedMs.toFixed(1)} ms</span>
          </span>
        </div>

        <div className="status-right">
          <span className="status-item">
            Toggle window: <span className="num-mono">{status.shortcut}</span>
          </span>
          <span className="status-item">
            Open: <span className="num-mono">Enter</span>
          </span>
        </div>
      </footer>

      {contextMenu ? (
        <div
          className="context-menu"
          style={{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }}
          role="menu"
          onClick={(e) => e.stopPropagation()}
        >
          <button
            type="button"
            className="context-item"
            role="menuitem"
            onClick={() => {
              const item = contextMenu.item;
              setContextMenu(null);
              void handleOpenFile(item);
            }}
          >
            <span className="context-item-left">
              <BookOpen size={14} aria-hidden="true" />
              Open
            </span>
            <span className="context-kbd">Enter</span>
          </button>
          <button
            type="button"
            className="context-item"
            role="menuitem"
            onClick={() => {
              const item = contextMenu.item;
              setContextMenu(null);
              void handleOpenFolder(item);
            }}
          >
            <span className="context-item-left">
              <FolderOpen size={14} aria-hidden="true" />
              Open containing folder
            </span>
            <span className="context-kbd">Ctrl+Enter</span>
          </button>
          <button
            type="button"
            className="context-item"
            role="menuitem"
            onClick={() => {
              const item = contextMenu.item;
              setContextMenu(null);
              void handleOpenTerminal(item);
            }}
          >
            <span className="context-item-left">
              <Terminal size={14} aria-hidden="true" />
              Open terminal here
            </span>
          </button>
          <button
            type="button"
            className="context-item"
            role="menuitem"
            onClick={() => {
              const item = contextMenu.item;
              setContextMenu(null);
              void handleCopyText(item.path, "Copied path");
            }}
          >
            <span className="context-item-left">
              <Copy size={14} aria-hidden="true" />
              Copy full path
            </span>
            <span className="context-kbd">Ctrl+Shift+C</span>
          </button>
          <button
            type="button"
            className="context-item"
            role="menuitem"
            onClick={() => {
              const item = contextMenu.item;
              setContextMenu(null);
              void handleCopyText(item.name, "Copied name");
            }}
          >
            <span className="context-item-left">
              <Copy size={14} aria-hidden="true" />
              Copy filename
            </span>
          </button>
          <button
            type="button"
            className="context-item context-item--danger"
            role="menuitem"
            onClick={() => {
              const item = contextMenu.item;
              setContextMenu(null);
              void handleTrashItem(item);
            }}
          >
            <span className="context-item-left">
              <Trash2 size={14} aria-hidden="true" />
              Move to Trash
            </span>
            <span className="context-kbd">Del</span>
          </button>
        </div>
      ) : null}

      <dialog ref={settingsDialogRef} className="trov-dialog">
        <div className="dialog-head">
          <h2>Indexed folders and preferences</h2>
          <button
            type="button"
            className="key-btn key-btn--icon"
            aria-label="Close preferences"
            onClick={() => settingsDialogRef.current?.close()}
          >
            <X size={15} aria-hidden="true" />
          </button>
        </div>
        <div className="dialog-body">
          <div className="field-group">
            <span className="field-label">Quick folder presets</span>
            <div className="preset-row">
              <button
                type="button"
                className="key-btn"
                aria-pressed={rootsDraft.trim() === "/"}
                onClick={() => setRootsDraft("/")}
              >
                Entire computer (/)
              </button>
              <button
                type="button"
                className="key-btn"
                aria-pressed={rootsDraft.trim() === status.home_dir}
                onClick={() => setRootsDraft(status.home_dir)}
              >
                Home folder only
              </button>
            </div>
          </div>

          <div className="field-group">
            <span className="field-label">Disks and partitions on this machine</span>
            {diskPartitions.length === 0 ? (
              <span className="field-hint">
                No extra disk partitions detected. Any mounted drive under /mnt,
                /media, or /run/media is indexed automatically.
              </span>
            ) : (
              <div className="disk-list">
                {diskPartitions.map((part) => (
                  <div key={part.device} className="disk-row">
                    <div className="disk-info">
                      <span className="disk-name">
                        <HardDrive
                          size={13}
                          style={{
                            display: "inline",
                            verticalAlign: "-2px",
                            marginRight: "6px",
                          }}
                          aria-hidden="true"
                        />
                        {part.name}
                      </span>
                      <span className="disk-meta">
                        {part.device}
                        {part.fstype ? ` · ${part.fstype}` : ""}
                        {part.size > 0
                          ? ` · ${formatBytes(part.size, false)}`
                          : ""}
                        {part.mountpoint ? ` · ${part.mountpoint}` : " · not mounted"}
                      </span>
                    </div>
                    {part.mounted && part.mountpoint ? (
                      <button
                        type="button"
                        className="key-btn"
                        onClick={() => {
                          const mp = part.mountpoint!;
                          settingsDialogRef.current?.close();
                          setScope("all");
                          setRawQuery(`path:"${mp}"`);
                        }}
                      >
                        Search disk
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="key-btn key-btn--primary"
                        disabled={mountingDevice === part.device}
                        onClick={() => void handleMountDisk(part.device)}
                      >
                        {mountingDevice === part.device
                          ? "Mounting…"
                          : "Mount and index"}
                      </button>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="field-group">
            <label className="field-label" htmlFor="trov-roots">
              Folders to index (one folder path per line)
            </label>
            <textarea
              id="trov-roots"
              className="field-textarea"
              rows={3}
              value={rootsDraft}
              onChange={(e) => setRootsDraft(e.target.value)}
            />
            <span className="field-hint">
              A single slash (/) means the entire computer. You can also list
              specific drives such as /mnt/data.
            </span>
          </div>

          <div className="field-group">
            <label className="field-label" htmlFor="trov-excludes">
              Skipped folders and patterns (one per line)
            </label>
            <textarea
              id="trov-excludes"
              className="field-textarea"
              rows={4}
              value={excludesDraft}
              onChange={(e) => setExcludesDraft(e.target.value)}
            />
            <span className="field-hint">
              Skip heavy cache or build directories such as node_modules, .cache,
              or /var/lib/docker.
            </span>
          </div>

          <label className="field-checkbox">
            <input
              type="checkbox"
              checked={includeHiddenDraft}
              onChange={(e) => setIncludeHiddenDraft(e.target.checked)}
            />
            Include dotfiles and hidden directories
          </label>

          <label className="field-checkbox">
            <input
              type="checkbox"
              checked={hideToTrayDraft}
              onChange={(e) => setHideToTrayDraft(e.target.checked)}
            />
            Keep Trov running in the system tray when closed
          </label>
        </div>
        <div className="dialog-foot">
          <button
            type="button"
            className="key-btn"
            onClick={() => settingsDialogRef.current?.close()}
          >
            Cancel
          </button>
          <button
            type="button"
            className="key-btn key-btn--primary"
            onClick={() => void saveSettings()}
          >
            Save and reindex
          </button>
        </div>
      </dialog>

      <dialog ref={syntaxDialogRef} className="trov-dialog">
        <div className="dialog-head">
          <h2>Query syntax</h2>
          <button
            type="button"
            className="key-btn key-btn--icon"
            aria-label="Close query syntax"
            onClick={() => syntaxDialogRef.current?.close()}
          >
            <X size={15} aria-hidden="true" />
          </button>
        </div>
        <div className="dialog-body">
          <table className="syntax-table">
            <thead>
              <tr>
                <th>Filter</th>
                <th>Example</th>
                <th>Meaning</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td>Extensions</td>
                <td className="syntax-token">ext:pdf,md</td>
                <td>Files ending with pdf or md</td>
              </tr>
              <tr>
                <td>Inside file text</td>
                <td className="syntax-token">content:TODO</td>
                <td>Search text inside matching files up to 1 MB</td>
              </tr>
              <tr>
                <td>Item type</td>
                <td className="syntax-token">type:dir</td>
                <td>Only folders (or type:file)</td>
              </tr>
              <tr>
                <td>File size</td>
                <td className="syntax-token">size:&gt;10mb</td>
                <td>Supports &gt;, &gt;=, &lt;, &lt;=, empty</td>
              </tr>
              <tr>
                <td>Modified date</td>
                <td className="syntax-token">dm:today</td>
                <td>today, yesterday, 7d, 30d, 12h</td>
              </tr>
              <tr>
                <td>Path match</td>
                <td className="syntax-token">path:projects</td>
                <td>Restrict matches to folder path</td>
              </tr>
              <tr>
                <td>Exclude term</td>
                <td className="syntax-token">-node_modules</td>
                <td>Omit matching paths</td>
              </tr>
              <tr>
                <td>Regular expression</td>
                <td className="syntax-token">/^report_\d+/</td>
                <td>Inline regex enclosed in slashes</td>
              </tr>
            </tbody>
          </table>
        </div>
        <div className="dialog-foot">
          <button
            type="button"
            className="key-btn key-btn--primary"
            onClick={() => syntaxDialogRef.current?.close()}
          >
            Close
          </button>
        </div>
      </dialog>

      <dialog ref={tourDialogRef} className="trov-dialog">
        <div className="dialog-head">
          <h2>
            {tourStep === 0
              ? "Welcome to Trov"
              : tourStep === 1
                ? "Filter by extension, size, or content"
                : "Extra disks and keyboard shortcuts"}
          </h2>
          <button
            type="button"
            className="key-btn key-btn--icon"
            aria-label="Close guided tour"
            onClick={finishTour}
          >
            <X size={15} aria-hidden="true" />
          </button>
        </div>
        <div className="dialog-body">
          <div className="tour-progress" aria-hidden="true">
            <span className={`tour-pip ${tourStep >= 0 ? "tour-pip--active" : ""}`} />
            <span className={`tour-pip ${tourStep >= 1 ? "tour-pip--active" : ""}`} />
            <span className={`tour-pip ${tourStep >= 2 ? "tour-pip--active" : ""}`} />
          </div>

          {tourStep === 0 ? (
            <div className="tour-body">
              <p>
                Trov indexes your readable Linux files across the whole machine
                (home folder first so results appear right away) and updates
                live as files change.
              </p>
              <p>
                Use the top search bar to find any file by name, and use the
                location menu beside it to switch between Everywhere, Home
                folder, Documents, Downloads, or System files.
              </p>
            </div>
          ) : tourStep === 1 ? (
            <div className="tour-body">
              <p>
                Combine plain words with power filters directly in the search
                bar. Click any example below to try it live:
              </p>
              <div className="preset-row">
                <button
                  type="button"
                  className="key-btn"
                  onClick={() => {
                    setRawQuery("ext:pdf");
                    finishTour();
                  }}
                >
                  ext:pdf (PDF files)
                </button>
                <button
                  type="button"
                  className="key-btn"
                  onClick={() => {
                    setRawQuery("size:>10mb");
                    finishTour();
                  }}
                >
                  size:&gt;10mb (Large files)
                </button>
                <button
                  type="button"
                  className="key-btn"
                  onClick={() => {
                    setRawQuery("dm:today");
                    finishTour();
                  }}
                >
                  dm:today (Modified today)
                </button>
                <button
                  type="button"
                  className="key-btn"
                  onClick={() => {
                    setRawQuery("ext:md content:Trov");
                    finishTour();
                  }}
                >
                  content:Trov (Inside text)
                </button>
              </div>
            </div>
          ) : (
            <div className="tour-body">
              <p>
                Have an extra internal HDD or USB drive? Open Settings (gear
                icon) to see all mounted and unmounted partitions on your
                machine. You can mount and index any partition in one click.
              </p>
              <p>
                Shortcuts: Enter opens the selected file, Ctrl+Enter opens its
                folder, Alt+P toggles the preview inspector, Delete moves to
                Trash, and Ctrl+Alt+Space toggles the window.
              </p>
            </div>
          )}
        </div>
        <div className="dialog-foot">
          <button type="button" className="key-btn" onClick={finishTour}>
            Skip tour
          </button>
          {tourStep > 0 ? (
            <button
              type="button"
              className="key-btn"
              onClick={() => setTourStep((s) => Math.max(0, s - 1))}
            >
              Back
            </button>
          ) : null}
          {tourStep < 2 ? (
            <button
              type="button"
              className="key-btn key-btn--primary"
              onClick={() => setTourStep((s) => Math.min(2, s + 1))}
            >
              Next
            </button>
          ) : (
            <button
              type="button"
              className="key-btn key-btn--primary"
              onClick={finishTour}
            >
              Start searching
            </button>
          )}
        </div>
      </dialog>
    </div>
  );
}
