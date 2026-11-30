//! A árvore varrida, guardada como um vetor de nós, e a "visão" (quais pastas estão abertas e em
//! que ordem), que vira uma lista de linhas para a interface pedir aos pedaços.

use crate::disk::Tag;
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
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
    /// Data de criação do próprio item.
    pub created: i64,
    /// Tags do Finder (só no macOS).
    pub tags: Option<Box<[Tag]>>,
    /// Cores das tags do próprio item (bit 1..7) e de tudo o que tem dentro dele.
    pub tagmask: u8,
    pub submask: u8,
    /// Cor da pasta no Finder: a da última tag com cor (0 = nenhuma).
    pub color: u8,
    pub depth: u16,
    pub is_dir: bool,
    pub unreadable: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Size,
    Name,
    Files,
    Modified,
    Tag,
}

impl SortKey {
    pub fn parse(s: &str) -> SortKey {
        match s {
            "name" => SortKey::Name,
            "files" => SortKey::Files,
            "modified" => SortKey::Modified,
            "tag" => SortKey::Tag,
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
    /// Filtro por cor de tag (bits 1..7; 0 = sem filtro).
    filter: u8,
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
    pub tags: Vec<Tag>,
}

#[derive(Serialize)]
pub struct FileRow {
    pub id: u32,
    pub name: String,
    pub folder: String,
    pub size: u64,
    pub alloc: u64,
    pub mtime: i64,
    pub tags: Vec<Tag>,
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
            filter: 0,
        };
        // cores de tag de cada subárvore: os filhos vêm depois dos pais no vetor
        for i in (0..n).rev() {
            let (m, p) = (t.nodes[i].tagmask | t.nodes[i].submask, t.nodes[i].parent);
            t.nodes[i].submask = m;
            if p != NO_PARENT {
                t.nodes[p as usize].submask |= m;
            }
        }
        t.sort_all();
        t.set_level(1);
        t
    }

    pub fn root(&self) -> &Node {
        &self.nodes[0]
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
                SortKey::Tag => {
                    // ordem das cores do Finder; itens sem tag sempre no fim
                    let (rx, ry) = (TAG_RANK[x.color as usize], TAG_RANK[y.color as usize]);
                    if (rx == 99) != (ry == 99) {
                        return rx.cmp(&ry);
                    }
                    let o = if desc { ry.cmp(&rx) } else { rx.cmp(&ry) };
                    return o.then(y.alloc.cmp(&x.alloc)).then_with(|| cmp_name(&x.name, &y.name));
                }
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
        let f = self.filter;
        // com filtro: só aparece o que tem a cor (ou tem algo com a cor dentro), e tudo dentro de um item que tem a cor
        let mut stack = vec![(0u32, f == 0)];
        while let Some((id, show_all)) = stack.pop() {
            self.rows.push(id);
            if self.expanded[id as usize] {
                let n = &self.nodes[id as usize];
                let inside = show_all || n.tagmask & f != 0;
                let s = n.kid_start as usize;
                for &k in self.kids[s..s + n.kid_len as usize].iter().rev() {
                    if inside || self.nodes[k as usize].submask & f != 0 {
                        stack.push((k, inside));
                    }
                }
            }
        }
    }

    /// Filtra por cores de tag. Abre o caminho até cada item com a cor; os itens com a cor ficam fechados.
    pub fn set_filter(&mut self, mask: u8) {
        self.filter = mask & 0b1111_1110;
        if self.filter == 0 {
            self.set_level(1);
            return;
        }
        let f = self.filter;
        for (i, n) in self.nodes.iter().enumerate() {
            self.expanded[i] = n.is_dir && n.tagmask & f == 0 && n.submask & f != 0;
        }
        self.expanded[0] = true;
        self.rebuild_rows();
    }

    /// Abre ou fecha a pasta e tudo dentro dela (Option/Alt + clique na setinha).
    pub fn toggle_deep(&mut self, id: u32, open: bool) {
        if (id as usize) >= self.nodes.len() {
            return;
        }
        let mut stack = vec![id];
        while let Some(x) = stack.pop() {
            let n = &self.nodes[x as usize];
            if n.is_dir {
                self.expanded[x as usize] = open;
                let s = n.kid_start as usize;
                stack.extend_from_slice(&self.kids[s..s + n.kid_len as usize]);
            }
        }
        self.rebuild_rows();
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
                    tags: tags_of(n),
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

    pub fn largest_files(&self, limit: usize, ext: Option<&str>, tags: u8) -> Vec<FileRow> {
        let ext = ext.map(|e| e.to_lowercase());
        let mut ids: Vec<u32> = (0..self.nodes.len() as u32)
            .filter(|&i| {
                let n = &self.nodes[i as usize];
                !n.is_dir && (tags == 0 || n.tagmask & tags != 0) && ext.as_deref().map_or(true, |e| ext_of(&n.name) == e)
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
                    tags: tags_of(n),
                }
            })
            .collect()
    }

    pub fn file_types(&self) -> Vec<TypeRow> {
        let mut map: HashMap<String, TypeRow> = HashMap::new();
        for n in &self.nodes {
            if n.is_dir {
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

    // ---------- seleção ----------

    /// Ids das linhas visíveis de `start` até `end` (para seleção com Shift e "selecionar tudo").
    pub fn ids_in_range(&self, start: u32, end: u32) -> Vec<u32> {
        let end = (end as usize).min(self.rows.len());
        let start = (start as usize).min(end);
        self.rows[start..end].to_vec()
    }

    /// Soma os itens selecionados. Um item que está dentro de outra pasta selecionada é ignorado,
    /// para não contar o mesmo espaço duas vezes.
    pub fn selection_stats(&self, ids: &[u32]) -> SelStats {
        let set: HashSet<u32> = ids.iter().copied().filter(|&i| (i as usize) < self.nodes.len()).collect();
        let inside_selected = |id: u32| {
            let mut p = self.nodes[id as usize].parent;
            while p != NO_PARENT {
                if set.contains(&p) {
                    return true;
                }
                p = self.nodes[p as usize].parent;
            }
            false
        };
        let mut st = SelStats::default();
        let mut keep: Vec<u32> = set.iter().copied().filter(|&id| !inside_selected(id)).collect();
        keep.sort_unstable();
        let mut largest: Option<u32> = None;
        let mut oldest: Option<u32> = None;
        for &id in &keep {
            let n = &self.nodes[id as usize];
            st.count += 1;
            st.alloc += n.alloc;
            st.size += n.size;
            if n.is_dir {
                st.sel_dirs += 1;
                st.files += n.files;
                st.dirs += n.dirs;
            } else {
                st.sel_files += 1;
                st.files += 1;
            }
            if largest.map_or(true, |l| n.alloc > self.nodes[l as usize].alloc) {
                largest = Some(id);
            }
            if n.mtime > 0 && oldest.map_or(true, |o| n.mtime < self.nodes[o as usize].mtime) {
                oldest = Some(id);
            }
        }
        let root = self.root().alloc;
        st.pct_total = if root > 0 { st.alloc as f64 / root as f64 } else { 0.0 };
        if keep.len() > 1 {
            st.largest = largest.map(|id| self.brief(id));
            st.oldest = oldest.map(|id| self.brief(id));
        }
        if keep.len() == 1 {
            let id = keep[0];
            let n = &self.nodes[id as usize];
            let parent_alloc = if n.parent == NO_PARENT { n.alloc } else { self.nodes[n.parent as usize].alloc };
            st.item = Some(ItemDetail {
                id,
                name: if id == 0 { self.root_path.to_string_lossy().into_owned() } else { n.name.to_string() },
                path: self.path_of(id).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
                is_dir: n.is_dir,
                ext: if n.is_dir { String::new() } else { ext_of(&n.name) },
                mtime: n.mtime,
                created: n.created,
                pct_parent: if parent_alloc > 0 { n.alloc as f64 / parent_alloc as f64 } else { 0.0 },
                tags: tags_of(n),
                unreadable: n.unreadable,
            });
        }
        st
    }

    fn brief(&self, id: u32) -> Brief {
        let n = &self.nodes[id as usize];
        Brief { name: n.name.to_string(), alloc: n.alloc, mtime: n.mtime }
    }
}

#[derive(Serialize, Default)]
pub struct SelStats {
    /// Itens contados (sem os que estão dentro de outra pasta selecionada).
    pub count: u32,
    pub sel_dirs: u32,
    pub sel_files: u32,
    pub alloc: u64,
    pub size: u64,
    /// Arquivos e pastas dentro da seleção (um arquivo selecionado conta como 1 arquivo).
    pub files: u64,
    pub dirs: u64,
    pub pct_total: f64,
    pub largest: Option<Brief>,
    pub oldest: Option<Brief>,
    /// Detalhes quando é um item só.
    pub item: Option<ItemDetail>,
}

#[derive(Serialize)]
pub struct Brief {
    pub name: String,
    pub alloc: u64,
    pub mtime: i64,
}

#[derive(Serialize)]
pub struct ItemDetail {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub ext: String,
    pub mtime: i64,
    pub created: i64,
    pub pct_parent: f64,
    pub tags: Vec<Tag>,
    pub unreadable: bool,
}

/// Posição de cada cor na ordem do Finder (vermelho, laranja, amarelo, verde, azul, roxo, cinza); 99 = sem tag.
const TAG_RANK: [u8; 8] = [99, 6, 3, 5, 4, 2, 0, 1];

pub fn tag_mask(tags: Option<&[Tag]>) -> u8 {
    tags.unwrap_or(&[]).iter().filter(|t| t.color > 0).fold(0, |m, t| m | 1 << t.color)
}

pub fn tag_color(tags: Option<&[Tag]>) -> u8 {
    tags.unwrap_or(&[]).iter().rev().find(|t| t.color > 0).map_or(0, |t| t.color)
}

fn tags_of(n: &Node) -> Vec<Tag> {
    n.tags.as_deref().map(<[Tag]>::to_vec).unwrap_or_default()
}

/// Extensão em minúsculas (vazia se não tiver).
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
