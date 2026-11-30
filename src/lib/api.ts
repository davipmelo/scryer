// Chamadas para o lado Rust (src-tauri/src/lib.rs).
import { invoke } from "@tauri-apps/api/core";

export interface Tag {
  name: string;
  /** 0 sem cor, 1 cinza, 2 verde, 3 roxo, 4 azul, 5 amarelo, 6 vermelho, 7 laranja */
  color: number;
}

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
  tags: Tag[];
}

export interface FileRow {
  id: number;
  name: string;
  folder: string;
  size: number;
  alloc: number;
  mtime: number;
  tags: Tag[];
}

export interface TypeRow {
  ext: string;
  count: number;
  size: number;
  alloc: number;
}

export interface Brief {
  name: string;
  alloc: number;
  mtime: number;
}

export interface ItemDetail {
  id: number;
  name: string;
  path: string;
  is_dir: boolean;
  ext: string;
  mtime: number;
  created: number;
  pct_parent: number;
  tags: Tag[];
  unreadable: boolean;
}

export interface SelStats {
  count: number;
  sel_dirs: number;
  sel_files: number;
  alloc: number;
  size: number;
  files: number;
  dirs: number;
  pct_total: number;
  largest: Brief | null;
  oldest: Brief | null;
  item: ItemDetail | null;
}

export interface Bucket {
  label: string;
  count: number;
  alloc: number;
}

export interface NamedItem {
  id: number;
  name: string;
  is_dir: boolean;
  alloc: number;
  color: number;
}

export interface Stats {
  alloc: number;
  size: number;
  files: number;
  dirs: number;
  avg_file: number;
  median_file: number;
  largest_file: NamedItem | null;
  max_depth: number;
  empty_dirs: number;
  empty_files: number;
  tagged: number;
  errors: number;
  top_items: NamedItem[];
  top_rest: number;
  categories: Bucket[];
  size_buckets: Bucket[];
  age_buckets: Bucket[];
  years: Bucket[];
  extensions: Bucket[];
  /** índice = cor da tag (1..7) */
  tags: Bucket[];
}

export type SortKey = "size" | "name" | "files" | "modified" | "tag";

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
  largestFiles: (limit: number, ext: string | null, tags: number) =>
    invoke<FileRow[]>("largest_files", { limit, ext, tags }),
  setTagFilter: (mask: number) => invoke<number>("set_tag_filter", { mask }),
  toggleDeep: (id: number, open: boolean) => invoke<number>("toggle_deep", { id, open }),
  scanStats: () => invoke<Stats>("scan_stats"),
  fileTypes: () => invoke<TypeRow[]>("file_types"),
  nodePath: (id: number) => invoke<string>("node_path", { id }),
  reveal: (id: number) => invoke<void>("reveal", { id }),
  openItem: (id: number) => invoke<void>("open_item", { id }),
  selectionStats: (ids: number[]) => invoke<SelStats>("selection_stats", { ids }),
  idsInRange: (start: number, end: number) => invoke<number[]>("ids_in_range", { start, end }),
  pathsOf: (ids: number[]) => invoke<string[]>("paths_of", { ids }),
  fullDiskAccess: () => invoke<boolean>("full_disk_access"),
  openFullDiskAccessSettings: () => invoke<void>("open_full_disk_access_settings"),
};
