//! A árvore varrida, guardada como um vetor de nós, e a "visão" (quais pastas estão abertas e em
//! que ordem), que vira uma lista de linhas para a interface pedir aos pedaços.

use serde::Serialize;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::PathBuf;

pub const NO_PARENT: u32 = u32::MAX;

pub struct Node {
    pub name: Box<str>,
    pub parent: u32,
    /// Os filhos são `kids[kid_start .. kid_start + kid_len]`.
    pub kid_start: u32,
    pub kid_len: u32,
    /// Tamanho do conteúdo dos arquivos.
    pub size: u64,
    /// Espaço realmente ocupado no disco.
    pub alloc: u64,
    /// Arquivos e pastas dentro (para pastas).
    pub files: u64,
    pub dirs: u64,
    /// Última modificação (para pastas, a mais recente de tudo o que tem dentro).
    pub mtime: i64,
    pub depth: u16,
    pub is_dir: bool,
    pub unreadable: bool,
    pub removed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Size,
    Name,
    Files,
    Modified,
}

impl SortKey {
    pub fn parse(s: &str) -> SortKey {
        match s {
            "name" => SortKey::Name,
            "files" => SortKey::Files,
            "modified" => SortKey::Modified,
            _ => SortKey::Size,
        }
    }
}

pub struct Tree {
    pub root_path: PathBuf,
    pub nodes: Vec<Node>,
    pub kids: Vec<u32>,
    pub errors: u64,
    pub elapsed_ms: u64,
    // visão
    expanded: Vec<bool>,
    rows: Vec<u32>,
    sort: SortKey,
    desc: bool,
}

#[derive(Serialize)]
pub struct Row {
    pub id: u32,
    pub parent: u32,
    pub name: String,
    pub depth: u16,
    pub is_dir: bool,
    pub has_kids: bool,
    pub expanded: bool,
    pub size: u64,
    pub alloc: u64,
    pub files: u64,
    pub dirs: u64,
    pub mtime: i64,
    /// Fração do espaço da pasta pai (0..1).
    pub pct: f64,
    pub unreadable: bool,
}

#[derive(Serialize)]
pub struct FileRow {
    pub id: u32,
    pub name: String,
    pub folder: String,
    pub size: u64,
    pub alloc: u64,
    pub mtime: i64,
}

#[derive(Serialize)]
pub struct TypeRow {
    pub ext: String,
    pub count: u64,
    pub size: u64,
    pub alloc: u64,
}

impl Tree {
    pub fn new(root_path: PathBuf, nodes: Vec<Node>, kids: Vec<u32>) -> Tree {
        let n = nodes.len();
        let mut t = Tree {
            root_path,
            nodes,
            kids,
            errors: 0,
            elapsed_ms: 0,
            expanded: vec![false; n],
            rows: Vec::new(),
            sort: SortKey::Size,
            desc: true,
        };
        t.sort_all();
        t.set_level(1);
        t
    }

    pub fn root(&self) -> &Node {
        &self.nodes[0]
    }

    fn kids_of(&self, id: u32) -> &[u32] {
        let n = &self.nodes[id as usize];
        &self.kids[n.kid_start as usize..(n.kid_start + n.kid_len) as usize]
    }

    // ---------- ordenação ----------

    pub fn set_sort(&mut self, key: SortKey, desc: bool) {
        self.sort = key;
        self.desc = desc;
        self.sort_all();
        self.rebuild_rows();
    }

    fn sort_all(&mut self) {
        let nodes = &self.nodes;
        let key = self.sort;
        let desc = self.desc;
        let cmp = |a: &u32, b: &u32| -> Ordering {
            let (x, y) = (&nodes[*a as usize], &nodes[*b as usize]);
            let ord = match key {
                SortKey::Size => x.alloc.cmp(&y.alloc).then(x.size.cmp(&y.size)),
                SortKey::Files => x.files.cmp(&y.files).then(x.alloc.cmp(&y.alloc)),
                SortKey::Modified => x.mtime.cmp(&y.mtime),
                SortKey::Name => {
                    // pastas antes dos arquivos, nome sem diferenciar maiúsculas
                    return y.is_dir.cmp(&x.is_dir).then_with(|| {
                        let o = cmp_name(&x.name, &y.name);
                        if desc { o.reverse() } else { o }
                    });
                }
            };
            let ord = if desc { ord.reverse() } else { ord };
            ord.then_with(|| cmp_name(&x.name, &y.name))
        };
        for i in 0..nodes.len() {
            let n = &nodes[i];
            if n.kid_len > 1 {
                let s = n.kid_start as usize;
                self.kids[s..s + n.kid_len as usize].sort_unstable_by(cmp);
            }
        }
    }

    // ---------- pastas abertas / linhas visíveis ----------

    fn rebuild_rows(&mut self) {
        self.rows.clear();
        let mut stack = vec![0u32];
        while let Some(id) = stack.pop() {
            self.rows.push(id);
            if self.expanded[id as usize] {
                let n = &self.nodes[id as usize];
                let s = n.kid_start as usize;
                for &k in self.kids[s..s + n.kid_len as usize].iter().rev() {
                    stack.push(k);
                }
            }
        }
    }

    pub fn row_count(&self) -> u32 {
        self.rows.len() as u32
    }

    /// Abre todas as pastas até `level` níveis abaixo da raiz (0 = tudo).
    pub fn set_level(&mut self, level: u16) {
        let level = if level == 0 { u16::MAX } else { level };
        for (i, n) in self.nodes.iter().enumerate() {
            self.expanded[i] = n.is_dir && n.depth < level;
        }
        self.expanded[0] = true;
        self.rebuild_rows();
    }

    pub fn toggle(&mut self, id: u32, open: Option<bool>) {
        if let Some(e) = self.expanded.get_mut(id as usize) {
            *e = open.unwrap_or(!*e);
            self.rebuild_rows();
        }
    }

    /// Abre todas as pastas acima de `id` e devolve a posição da linha.
    pub fn reveal(&mut self, id: u32) -> Option<u32> {
        let mut p = self.nodes.get(id as usize)?.parent;
        while p != NO_PARENT {
            self.expanded[p as usize] = true;
            p = self.nodes[p as usize].parent;
        }
        self.rebuild_rows();
        self.index_of(id)
    }

    pub fn index_of(&self, id: u32) -> Option<u32> {
        self.rows.iter().position(|&r| r == id).map(|p| p as u32)
    }

    pub fn rows(&self, start: u32, count: u32) -> Vec<Row> {
        let start = (start as usize).min(self.rows.len());
        let end = (start + count as usize).min(self.rows.len());
        self.rows[start..end]
            .iter()
            .map(|&id| {
                let n = &self.nodes[id as usize];
                let parent_alloc = if n.parent == NO_PARENT {
                    n.alloc
                } else {
                    self.nodes[n.parent as usize].alloc
                };
                Row {
                    id,
                    parent: n.parent,
                    name: if id == 0 { self.root_path.to_string_lossy().into_owned() } else { n.name.to_string() },
                    depth: n.depth,
                    is_dir: n.is_dir,
                    has_kids: n.kid_len > 0,
                    expanded: self.expanded[id as usize],
                    size: n.size,
                    alloc: n.alloc,
                    files: n.files,
                    dirs: n.dirs,
                    mtime: n.mtime,
                    pct: if parent_alloc > 0 { n.alloc as f64 / parent_alloc as f64 } else { 0.0 },
                    unreadable: n.unreadable,
                }
            })
            .collect()
    }

    // ---------- caminhos ----------

    pub fn path_of(&self, id: u32) -> Option<PathBuf> {
        let mut parts = Vec::new();
        let mut cur = id;
        while cur != 0 {
            let n = self.nodes.get(cur as usize)?;
            parts.push(&*n.name);
            cur = n.parent;
        }
        let mut p = self.root_path.clone();
        for part in parts.iter().rev() {
            p.push(part);
        }
        Some(p)
    }

    // ---------- outras visões ----------

    pub fn largest_files(&self, limit: usize, ext: Option<&str>) -> Vec<FileRow> {
        let ext = ext.map(|e| e.to_lowercase());
        let mut ids: Vec<u32> = (0..self.nodes.len() as u32)
            .filter(|&i| {
                let n = &self.nodes[i as usize];
                !n.is_dir && !n.removed && ext.as_deref().map_or(true, |e| ext_of(&n.name) == e)
            })
            .collect();
        let by_size = |a: &u32, b: &u32| {
            let (x, y) = (&self.nodes[*a as usize], &self.nodes[*b as usize]);
            y.alloc.cmp(&x.alloc).then(y.size.cmp(&x.size))
        };
        if ids.len() > limit {
            ids.select_nth_unstable_by(limit, by_size);
            ids.truncate(limit);
        }
        ids.sort_unstable_by(by_size);
        ids.into_iter()
            .map(|id| {
                let n = &self.nodes[id as usize];
                FileRow {
                    id,
                    name: n.name.to_string(),
                    folder: self.path_of(n.parent).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
                    size: n.size,
                    alloc: n.alloc,
                    mtime: n.mtime,
                }
            })
            .collect()
    }

    pub fn file_types(&self) -> Vec<TypeRow> {
        let mut map: HashMap<String, TypeRow> = HashMap::new();
        for n in &self.nodes {
            if n.is_dir || n.removed {
                continue;
            }
            let e = ext_of(&n.name);
            let row = map.entry(e.clone()).or_insert(TypeRow { ext: e, count: 0, size: 0, alloc: 0 });
            row.count += 1;
            row.size += n.size;
            row.alloc += n.alloc;
        }
        let mut v: Vec<TypeRow> = map.into_values().collect();
        v.sort_unstable_by(|a, b| b.alloc.cmp(&a.alloc).then(b.count.cmp(&a.count)));
        v
    }

    // ---------- remover (depois de mandar para a lixeira) ----------

    pub fn remove(&mut self, id: u32) {
        if id == 0 || self.nodes.get(id as usize).map_or(true, |n| n.removed) {
            return;
        }
        let (alloc, size, files, dirs, parent) = {
            let n = &self.nodes[id as usize];
            if n.is_dir {
                (n.alloc, n.size, n.files, n.dirs + 1, n.parent)
            } else {
                (n.alloc, n.size, 1, 0, n.parent)
            }
        };
        // tira o nó da lista de filhos do pai
        {
            let p = &self.nodes[parent as usize];
            let s = p.kid_start as usize;
            let e = s + p.kid_len as usize;
            if let Some(pos) = self.kids[s..e].iter().position(|&k| k == id) {
                self.kids[s + pos..e].rotate_left(1);
                self.nodes[parent as usize].kid_len -= 1;
            }
        }
        // desconta dos ancestrais
        let mut cur = parent;
        while cur != NO_PARENT {
            let n = &mut self.nodes[cur as usize];
            n.alloc = n.alloc.saturating_sub(alloc);
            n.size = n.size.saturating_sub(size);
            n.files = n.files.saturating_sub(files);
            n.dirs = n.dirs.saturating_sub(dirs);
            cur = n.parent;
        }
        // marca o nó e tudo dentro dele
        let mut stack = vec![id];
        while let Some(x) = stack.pop() {
            self.nodes[x as usize].removed = true;
            stack.extend_from_slice(self.kids_of(x));
        }
        self.rebuild_rows();
    }
}

pub fn ext_of(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && ext.len() <= 12 && !ext.contains(' ') => {
            ext.to_lowercase()
        }
        _ => String::new(),
    }
}

fn cmp_name(a: &str, b: &str) -> Ordering {
    let mut x = a.chars().flat_map(char::to_lowercase);
    let mut y = b.chars().flat_map(char::to_lowercase);
    loop {
        match (x.next(), y.next()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c != d => return c.cmp(&d),
            _ => {}
        }
    }
}
