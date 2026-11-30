//! Varredura paralela de uma pasta. Cada subpasta vira uma tarefa no rayon; o resultado é uma árvore
//! temporária que depois é achatada em `Tree`.

use crate::disk::{AllocSizer, Tag};
use crate::tree::{Node, Tree, NO_PARENT};
use rayon::prelude::*;
use std::collections::{HashSet, VecDeque};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Instant, UNIX_EPOCH};

#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub bytes: AtomicU64,
    pub errors: AtomicU64,
    pub current: Mutex<String>,
    pub cancel: AtomicBool,
}

struct Ctx<'a> {
    progress: &'a Progress,
    sizer: AllocSizer,
    skip: Vec<PathBuf>,
    /// (dispositivo, inode) de arquivos com mais de um hard link, para contar cada um só uma vez.
    #[cfg_attr(not(unix), allow(dead_code))]
    seen_links: Mutex<HashSet<(u64, u64)>>,
}

struct Tmp {
    name: String,
    is_dir: bool,
    unreadable: bool,
    size: u64,
    alloc: u64,
    files: u64,
    dirs: u64,
    mtime: i64,
    created: i64,
    tags: Option<Box<[Tag]>>,
    children: Vec<Tmp>,
}

/// Dados da própria pasta que vêm de quem a encontrou (a pasta pai).
struct DirInfo {
    name: String,
    mtime: i64,
    created: i64,
    tags: Option<Box<[Tag]>>,
}

fn secs(t: std::io::Result<std::time::SystemTime>) -> i64 {
    t.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn mtime_of(md: &Metadata) -> i64 {
    secs(md.modified())
}

fn created_of(md: &Metadata) -> i64 {
    secs(md.created())
}

#[cfg(unix)]
fn is_duplicate_link(ctx: &Ctx, md: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    if md.nlink() <= 1 {
        return false;
    }
    !ctx.seen_links.lock().unwrap().insert((md.dev(), md.ino()))
}

#[cfg(not(unix))]
fn is_duplicate_link(_ctx: &Ctx, _md: &Metadata) -> bool {
    false
}

fn scan_dir(path: &Path, info: DirInfo, ctx: &Ctx) -> Tmp {
    let mut node = Tmp {
        name: info.name,
        is_dir: true,
        unreadable: false,
        size: 0,
        alloc: 0,
        files: 0,
        dirs: 0,
        mtime: info.mtime,
        created: info.created,
        tags: info.tags,
        children: Vec::new(),
    };
    if ctx.progress.cancel.load(Relaxed) {
        return node;
    }
    if let Ok(mut cur) = ctx.progress.current.try_lock() {
        cur.clear();
        cur.push_str(&path.to_string_lossy());
    }
    let rd = match fs::read_dir(path) {
        Ok(rd) => rd,
        Err(_) => {
            node.unreadable = true;
            ctx.progress.errors.fetch_add(1, Relaxed);
            return node;
        }
    };

    let mut subdirs: Vec<(PathBuf, DirInfo)> = Vec::new();
    let mut files_alloc = 0u64;
    for entry in rd {
        let Ok(entry) = entry else {
            ctx.progress.errors.fetch_add(1, Relaxed);
            continue;
        };
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            // atalhos não ocupam espaço de verdade e podem apontar para fora (ou criar laços)
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let md = match entry.metadata() {
            Ok(md) => md,
            Err(_) => {
                ctx.progress.errors.fetch_add(1, Relaxed);
                continue;
            }
        };
        let p = entry.path();
        if ft.is_dir() {
            if ctx.skip.iter().any(|s| s == &p) {
                continue;
            }
            let info = DirInfo { name, mtime: mtime_of(&md), created: created_of(&md), tags: crate::disk::tags(&p) };
            subdirs.push((p, info));
        } else {
            let dup = is_duplicate_link(ctx, &md);
            let alloc = if dup { 0 } else { ctx.sizer.alloc(&|| p.clone(), &md) };
            let size = md.len();
            files_alloc += alloc;
            node.children.push(Tmp {
                name,
                is_dir: false,
                unreadable: false,
                size,
                alloc,
                files: 0,
                dirs: 0,
                mtime: mtime_of(&md),
                created: created_of(&md),
                tags: crate::disk::tags(&p),
                children: Vec::new(),
            });
        }
    }
    let direct_files = node.children.len() as u64;
    ctx.progress.files.fetch_add(direct_files, Relaxed);
    ctx.progress.dirs.fetch_add(1, Relaxed);
    ctx.progress.bytes.fetch_add(files_alloc, Relaxed);

    let sub: Vec<Tmp> = subdirs
        .into_par_iter()
        .map(|(p, info)| scan_dir(&p, info, ctx))
        .collect();
    node.children.extend(sub);

    node.files = direct_files;
    for c in &node.children {
        node.size += c.size;
        node.alloc += c.alloc;
        node.mtime = node.mtime.max(c.mtime);
        if c.is_dir {
            node.files += c.files;
            node.dirs += c.dirs + 1;
        }
    }
    node
}

/// Varre `root` e devolve a árvore pronta, ou `None` se foi cancelada.
pub fn scan(root: &Path, progress: &Progress) -> Result<Option<Tree>, String> {
    let started = Instant::now();
    let md = fs::metadata(root).map_err(|e| format!("Não foi possível abrir {}: {e}", root.display()))?;
    if !md.is_dir() {
        return Err(format!("{} não é uma pasta", root.display()));
    }
    let ctx = Ctx {
        progress,
        sizer: AllocSizer::for_root(root),
        skip: crate::disk::skip_dirs(root),
        seen_links: Mutex::new(HashSet::new()),
    };
    let display_name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.to_string_lossy().into_owned());

    // pilha maior: pastas muito aninhadas viram recursão profunda
    let pool = rayon::ThreadPoolBuilder::new()
        .stack_size(32 * 1024 * 1024)
        .build()
        .map_err(|e| e.to_string())?;
    let info = DirInfo { name: display_name, mtime: mtime_of(&md), created: created_of(&md), tags: crate::disk::tags(root) };
    let tmp = pool.install(|| scan_dir(root, info, &ctx));

    if progress.cancel.load(Relaxed) {
        return Ok(None);
    }
    let mut tree = flatten(tmp, root.to_path_buf());
    tree.errors = progress.errors.load(Relaxed);
    tree.elapsed_ms = started.elapsed().as_millis() as u64;
    Ok(Some(tree))
}

/// Transforma a árvore temporária em um vetor (em largura), de modo que os filhos de cada pasta
/// fiquem em posições seguidas.
fn flatten(root: Tmp, root_path: PathBuf) -> Tree {
    let mut nodes: Vec<Node> = Vec::new();
    let mut queue: VecDeque<(Tmp, u32, u16, bool)> = VecDeque::new();
    queue.push_back((root, NO_PARENT, 0, false));
    while let Some((t, parent, depth, first)) = queue.pop_front() {
        let id = nodes.len() as u32;
        if first {
            nodes[parent as usize].kid_start = id;
        }
        let kid_len = t.children.len() as u32;
        nodes.push(Node {
            name: t.name.into_boxed_str(),
            parent,
            kid_start: 0,
            kid_len,
            size: t.size,
            alloc: t.alloc,
            files: t.files,
            dirs: t.dirs,
            mtime: t.mtime,
            created: t.created,
            tagmask: crate::tree::tag_mask(t.tags.as_deref()),
            submask: 0,
            color: crate::tree::tag_color(t.tags.as_deref()),
            tags: t.tags,
            depth,
            is_dir: t.is_dir,
            unreadable: t.unreadable,
        });
        for (i, c) in t.children.into_iter().enumerate() {
            queue.push_back((c, id, depth.saturating_add(1), i == 0));
        }
    }
    let kids = (0..nodes.len() as u32).collect();
    Tree::new(root_path, nodes, kids)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, bytes: usize) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![7u8; bytes]).unwrap();
    }

    #[test]
    fn scan_sum_sort_level_remove() {
        let base = std::env::temp_dir().join(format!("scryer-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        write(&base.join("grande/a.bin"), 300_000);
        write(&base.join("grande/sub/b.bin"), 200_000);
        write(&base.join("pequena/c.txt"), 10_000);
        write(&base.join("solto.raw"), 50_000);
        fs::create_dir_all(base.join("vazia")).unwrap();

        let progress = Progress::default();
        let mut t = scan(&base, &progress).unwrap().unwrap();
        let root = t.root();
        assert_eq!(root.files, 4);
        assert_eq!(root.dirs, 4); // grande, grande/sub, pequena, vazia
        assert_eq!(root.size, 560_000);
        assert!(root.alloc >= 560_000);

        // nível 1: raiz + 4 filhos, o maior primeiro
        assert_eq!(t.row_count(), 5);
        let rows = t.rows(0, 10);
        assert_eq!(rows[1].name, "grande");
        assert_eq!(rows.last().unwrap().name, "vazia");

        // tudo aberto
        t.set_level(0);
        assert_eq!(t.row_count(), 9);

        // nome, crescente: pastas primeiro
        t.set_sort(crate::tree::SortKey::Name, false);
        let names: Vec<String> = t.rows(1, 4).into_iter().map(|r| r.name).collect();
        assert_eq!(names[0], "grande");

        // maiores arquivos e tipos
        let big = t.largest_files(2, None, 0);
        assert_eq!(big[0].name, "a.bin");
        assert_eq!(big.len(), 2);
        assert_eq!(t.file_types()[0].ext, "bin");

        // caminho e estatísticas da seleção (pasta + arquivo dentro dela não conta duas vezes)
        let all = t.rows(0, 20);
        let id_grande = all.iter().find(|r| r.name == "grande").unwrap().id;
        let id_a = all.iter().find(|r| r.name == "a.bin").unwrap().id;
        let id_solto = all.iter().find(|r| r.name == "solto.raw").unwrap().id;
        assert_eq!(t.path_of(id_grande).unwrap(), base.join("grande"));
        let st = t.selection_stats(&[id_grande, id_a, id_solto]);
        assert_eq!(st.count, 2);
        assert_eq!(st.size, 550_000);
        assert_eq!(st.files, 3);
        assert_eq!(t.ids_in_range(0, 3).len(), 3);

        // estatísticas
        let st = crate::stats::compute(&t);
        assert_eq!(st.files, 4);
        assert_eq!(st.empty_dirs, 1);
        assert_eq!(st.top_items[0].name, "grande");
        assert_eq!(st.extensions[0].label, "bin");
        assert_eq!(st.categories.iter().map(|c| c.count).sum::<u64>(), 4);

        fs::remove_dir_all(&base).unwrap();
    }
}
