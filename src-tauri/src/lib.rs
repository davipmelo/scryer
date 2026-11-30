mod disk;
mod scan;
mod stats;
mod tree;

use scan::Progress;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{Manager, State};
use tree::{FileRow, Row, SelStats, SortKey, Tree, TypeRow};

#[derive(Default)]
struct AppData {
    tree: Option<Tree>,
    job: Option<Job>,
    /// Aumenta a cada varredura; uma varredura antiga que termina depois não sobrescreve a nova.
    generation: u64,
}

struct Job {
    path: String,
    progress: Arc<Progress>,
    started: Instant,
    finished: bool,
    cancelled: bool,
    error: Option<String>,
}

type AppState = Arc<Mutex<AppData>>;

fn with_tree<T>(state: &State<AppState>, f: impl FnOnce(&mut Tree) -> T) -> Result<T, String> {
    let mut data = state.lock().unwrap();
    data.tree.as_mut().map(f).ok_or_else(|| "Nenhuma varredura carregada".to_string())
}

// ---------- discos ----------

#[tauri::command]
fn volumes() -> Vec<disk::Volume> {
    disk::volumes()
}

// ---------- varredura ----------

#[tauri::command]
fn start_scan(path: String, state: State<AppState>) -> Result<(), String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("“{path}” não é uma pasta."));
    }
    let progress = Arc::new(Progress::default());
    let generation = {
        let mut data = state.lock().unwrap();
        if let Some(old) = &data.job {
            old.progress.cancel.store(true, Relaxed);
        }
        data.generation += 1;
        data.job = Some(Job {
            path: path.clone(),
            progress: progress.clone(),
            started: Instant::now(),
            finished: false,
            cancelled: false,
            error: None,
        });
        data.generation
    };

    let shared: AppState = state.inner().clone();
    std::thread::spawn(move || {
        let result = scan::scan(&root, &progress);
        let mut data = shared.lock().unwrap();
        if data.generation != generation {
            return;
        }
        let job = data.job.as_mut().unwrap();
        job.finished = true;
        match result {
            Ok(Some(tree)) => data.tree = Some(tree),
            Ok(None) => job.cancelled = true,
            Err(e) => job.error = Some(e),
        }
    });
    Ok(())
}

#[tauri::command]
fn cancel_scan(state: State<AppState>) {
    if let Some(job) = &state.lock().unwrap().job {
        job.progress.cancel.store(true, Relaxed);
    }
}

#[derive(Serialize)]
struct ProgressInfo {
    path: String,
    running: bool,
    cancelled: bool,
    error: Option<String>,
    files: u64,
    dirs: u64,
    bytes: u64,
    errors: u64,
    current: String,
    elapsed_ms: u64,
}

#[tauri::command]
fn scan_progress(state: State<AppState>) -> Option<ProgressInfo> {
    let data = state.lock().unwrap();
    let job = data.job.as_ref()?;
    let p = &job.progress;
    Some(ProgressInfo {
        path: job.path.clone(),
        running: !job.finished,
        cancelled: job.cancelled,
        error: job.error.clone(),
        files: p.files.load(Relaxed),
        dirs: p.dirs.load(Relaxed),
        bytes: p.bytes.load(Relaxed),
        errors: p.errors.load(Relaxed),
        current: p.current.lock().map(|c| c.clone()).unwrap_or_default(),
        elapsed_ms: job.started.elapsed().as_millis() as u64,
    })
}

// ---------- resultado ----------

#[derive(Serialize)]
struct Summary {
    path: String,
    name: String,
    size: u64,
    alloc: u64,
    files: u64,
    dirs: u64,
    errors: u64,
    elapsed_ms: u64,
    disk_total: u64,
    disk_free: u64,
    rows: u32,
}

#[tauri::command]
fn summary(state: State<AppState>) -> Option<Summary> {
    let data = state.lock().unwrap();
    let t = data.tree.as_ref()?;
    let r = t.root();
    let (disk_total, disk_free) = disk::space_for(&t.root_path);
    Some(Summary {
        path: t.root_path.to_string_lossy().into_owned(),
        name: r.name.to_string(),
        size: r.size,
        alloc: r.alloc,
        files: r.files,
        dirs: r.dirs,
        errors: t.errors,
        elapsed_ms: t.elapsed_ms,
        disk_total,
        disk_free,
        rows: t.row_count(),
    })
}

#[derive(Serialize)]
struct RowsPage {
    total: u32,
    rows: Vec<Row>,
}

#[tauri::command]
fn rows(start: u32, count: u32, state: State<AppState>) -> Result<RowsPage, String> {
    with_tree(&state, |t| RowsPage { total: t.row_count(), rows: t.rows(start, count) })
}

#[tauri::command]
fn toggle(id: u32, open: Option<bool>, state: State<AppState>) -> Result<u32, String> {
    with_tree(&state, |t| {
        t.toggle(id, open);
        t.row_count()
    })
}

#[tauri::command]
fn set_level(level: u16, state: State<AppState>) -> Result<u32, String> {
    with_tree(&state, |t| {
        t.set_level(level);
        t.row_count()
    })
}

#[tauri::command]
fn set_sort(key: String, desc: bool, state: State<AppState>) -> Result<u32, String> {
    with_tree(&state, |t| {
        t.set_sort(SortKey::parse(&key), desc);
        t.row_count()
    })
}

#[tauri::command]
fn reveal_in_tree(id: u32, state: State<AppState>) -> Result<Option<u32>, String> {
    with_tree(&state, |t| t.reveal(id))
}

#[tauri::command]
fn index_of(id: u32, state: State<AppState>) -> Result<Option<u32>, String> {
    with_tree(&state, |t| t.index_of(id))
}

#[tauri::command]
fn largest_files(limit: usize, ext: Option<String>, tags: Option<u8>, state: State<AppState>) -> Result<Vec<FileRow>, String> {
    with_tree(&state, |t| t.largest_files(limit, ext.as_deref(), tags.unwrap_or(0)))
}

#[tauri::command]
fn file_types(state: State<AppState>) -> Result<Vec<TypeRow>, String> {
    with_tree(&state, |t| t.file_types())
}

// ---------- ações ----------

fn path_for(state: &State<AppState>, id: u32) -> Result<PathBuf, String> {
    with_tree(state, |t| t.path_of(id))?.ok_or_else(|| "Item não encontrado".to_string())
}

#[tauri::command]
fn node_path(id: u32, state: State<AppState>) -> Result<String, String> {
    Ok(path_for(&state, id)?.to_string_lossy().into_owned())
}

#[tauri::command]
fn reveal(id: u32, state: State<AppState>) -> Result<(), String> {
    let p = path_for(&state, id)?;
    tauri_plugin_opener::reveal_item_in_dir(&p).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_item(id: u32, state: State<AppState>) -> Result<(), String> {
    let p = path_for(&state, id)?;
    tauri_plugin_opener::open_path(p.to_string_lossy().as_ref(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_tag_filter(mask: u8, state: State<AppState>) -> Result<u32, String> {
    with_tree(&state, |t| {
        t.set_filter(mask);
        t.row_count()
    })
}

#[tauri::command]
fn toggle_deep(id: u32, open: bool, state: State<AppState>) -> Result<u32, String> {
    with_tree(&state, |t| {
        t.toggle_deep(id, open);
        t.row_count()
    })
}

#[tauri::command]
fn scan_stats(state: State<AppState>) -> Result<stats::Stats, String> {
    with_tree(&state, |t| stats::compute(t))
}

#[tauri::command]
fn selection_stats(ids: Vec<u32>, state: State<AppState>) -> Result<SelStats, String> {
    with_tree(&state, |t| t.selection_stats(&ids))
}

#[tauri::command]
fn ids_in_range(start: u32, end: u32, state: State<AppState>) -> Result<Vec<u32>, String> {
    with_tree(&state, |t| t.ids_in_range(start, end))
}

#[tauri::command]
fn paths_of(ids: Vec<u32>, state: State<AppState>) -> Result<Vec<String>, String> {
    with_tree(&state, |t| {
        ids.iter()
            .filter_map(|&id| t.path_of(id))
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    })
}

// ---------- Acesso Total ao Disco ----------

#[tauri::command]
fn full_disk_access() -> bool {
    disk::has_full_disk_access()
}

#[tauri::command]
fn open_full_disk_access_settings() -> Result<(), String> {
    tauri_plugin_opener::open_url(
        "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
        None::<&str>,
    )
    .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            app.manage::<AppState>(Arc::new(Mutex::new(AppData::default())));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            volumes,
            start_scan,
            cancel_scan,
            scan_progress,
            summary,
            rows,
            toggle,
            set_level,
            set_sort,
            reveal_in_tree,
            index_of,
            largest_files,
            file_types,
            node_path,
            reveal,
            open_item,
            selection_stats,
            set_tag_filter,
            toggle_deep,
            scan_stats,
            ids_in_range,
            paths_of,
            full_disk_access,
            open_full_disk_access_settings,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Scryer");
}
