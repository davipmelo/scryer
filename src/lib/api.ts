// Chamadas para o lado Rust (src-tauri/src/lib.rs).
import { invoke } from "@tauri-apps/api/core";

export interface Volume {
  name: string;
  path: string;
  total: number;
  free: number;
  removable: boolean;
  kind: "disk" | "home";
}

export interface Progress {
  path: string;
  running: boolean;
  cancelled: boolean;
  error: string | null;
  files: number;
  dirs: number;
  bytes: number;
  errors: number;
  current: string;
  elapsed_ms: number;
}

export interface Summary {
  path: string;
  name: string;
  size: number;
  alloc: number;
  files: number;
  dirs: number;
  errors: number;
  elapsed_ms: number;
  disk_total: number;
  disk_free: number;
  rows: number;
}

export interface Row {
  id: number;
  parent: number;
  name: string;
  depth: number;
  is_dir: boolean;
  has_kids: boolean;
  expanded: boolean;
  size: number;
  alloc: number;
  files: number;
  dirs: number;
  mtime: number;
  pct: number;
  unreadable: boolean;
}

export interface FileRow {
  id: number;
  name: string;
  folder: string;
  size: number;
  alloc: number;
  mtime: number;
}

export interface TypeRow {
  ext: string;
  count: number;
  size: number;
  alloc: number;
}

export type SortKey = "size" | "name" | "files" | "modified";

export const api = {
  volumes: () => invoke<Volume[]>("volumes"),
  startScan: (path: string) => invoke<void>("start_scan", { path }),
  cancelScan: () => invoke<void>("cancel_scan"),
  progress: () => invoke<Progress | null>("scan_progress"),
  summary: () => invoke<Summary | null>("summary"),
  rows: (start: number, count: number) => invoke<{ total: number; rows: Row[] }>("rows", { start, count }),
  toggle: (id: number, open?: boolean) => invoke<number>("toggle", { id, open }),
  setLevel: (level: number) => invoke<number>("set_level", { level }),
  setSort: (key: SortKey, desc: boolean) => invoke<number>("set_sort", { key, desc }),
  revealInTree: (id: number) => invoke<number | null>("reveal_in_tree", { id }),
  indexOf: (id: number) => invoke<number | null>("index_of", { id }),
  largestFiles: (limit: number, ext?: string | null) => invoke<FileRow[]>("largest_files", { limit, ext: ext ?? null }),
  fileTypes: () => invoke<TypeRow[]>("file_types"),
  nodePath: (id: number) => invoke<string>("node_path", { id }),
  reveal: (id: number) => invoke<void>("reveal", { id }),
  openItem: (id: number) => invoke<void>("open_item", { id }),
  trash: (ids: number[]) => invoke<{ removed: number; failed: string[] }>("trash", { ids }),
};
