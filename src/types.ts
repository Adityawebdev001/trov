export interface SearchResultItem {
  path: string;
  name: string;
  parent: string;
  ext: string;
  size: number;
  modified: number;
  is_dir: boolean;
  source: "local" | "system";
}

export type ScopeId =
  | "all"
  | "home"
  | "documents"
  | "downloads"
  | "projects"
  | "system";

export interface SearchRequest {
  query: string;
  match_case: boolean;
  use_regex: boolean;
  scope: ScopeId;
  sort_by: "relevance" | "name" | "path" | "size" | "modified";
  sort_dir: "asc" | "desc";
  limit: number;
  offset: number;
}

export interface SearchResponse {
  items: SearchResultItem[];
  total_matches: number;
  indexed_count: number;
  elapsed_ms: number;
  system_note: string | null;
}

export interface IndexStatus {
  state: "scanning" | "watching" | "error";
  indexed_count: number;
  scan_phase: string;
  roots: string[];
  home_dir: string;
  watcher_active: boolean;
  last_scan_ms: number;
  shortcut: string;
  shortcut_bound: boolean;
  error: string | null;
}

export interface TrovConfig {
  roots: string[];
  excludes: string[];
  hide_to_tray: boolean;
  shortcut: string;
  include_hidden: boolean;
}

export interface MountedDrive {
  path: string;
  name: string;
  fstype: string;
}

export interface DiskPartition {
  device: string;
  name: string;
  label: string;
  fstype: string;
  size: number;
  mountpoint: string | null;
  mounted: boolean;
}

export interface PreviewPayload {
  kind: "text" | "image" | "directory" | "binary" | "error";
  content: string | null;
  data_url: string | null;
  mime: string | null;
  entries: string[] | null;
  size: number;
  modified: number;
  permissions: string | null;
  truncated: boolean;
  message: string | null;
}
