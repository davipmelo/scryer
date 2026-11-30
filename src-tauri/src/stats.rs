//! Números para a aba Estatísticas, calculados numa passada só pela árvore.

use crate::tree::{ext_of, Tree, NO_PARENT};
use serde::Serialize;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Default, Clone)]
pub struct Bucket {
    pub label: String,
    pub count: u64,
    pub alloc: u64,
}

#[derive(Serialize)]
pub struct NamedItem {
    pub id: u32,
    pub name: String,
    pub is_dir: bool,
    pub alloc: u64,
    pub color: u8,
}

#[derive(Serialize)]
pub struct Stats {
    pub alloc: u64,
    pub size: u64,
    pub files: u64,
    pub dirs: u64,
    pub avg_file: u64,
    pub median_file: u64,
    pub largest_file: Option<NamedItem>,
    pub max_depth: u16,
    pub empty_dirs: u64,
    pub empty_files: u64,
    pub tagged: u64,
    pub errors: u64,
    /// Itens direto dentro da pasta varrida, os maiores (com "Outros" no fim).
    pub top_items: Vec<NamedItem>,
    pub top_rest: u64,
    pub categories: Vec<Bucket>,
    pub size_buckets: Vec<Bucket>,
    pub age_buckets: Vec<Bucket>,
    pub years: Vec<Bucket>,
    pub extensions: Vec<Bucket>,
    /// Por cor de tag (1..7): itens com a cor e espaço (sem contar duas vezes o que está dentro de outro item com a mesma cor).
    pub tags: Vec<Bucket>,
}

/// Categorias de arquivo, na ordem em que aparecem no gráfico ("Outros" sempre por último).
const CATEGORIES: [(&str, &[&str]); 7] = [
    ("Vídeos", &["mp4", "mov", "m4v", "mkv", "avi", "wmv", "mxf", "mts", "m2ts", "braw", "r3d", "crm", "webm", "flv", "mpg", "mpeg", "3gp", "insv", "lrv", "hevc", "vob"]),
    ("Fotos RAW", &["cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2", "dng", "pef", "srw", "x3f", "3fr", "iiq", "erf", "kdc", "mrw", "rwl", "gpr"]),
    ("Imagens", &["jpg", "jpeg", "png", "heic", "heif", "tif", "tiff", "psd", "psb", "gif", "webp", "bmp", "svg", "ai", "eps", "avif", "jxl", "exr", "xmp"]),
    ("Áudio", &["mp3", "wav", "aac", "m4a", "flac", "aif", "aiff", "ogg", "opus", "wma", "caf"]),
    ("Documentos", &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "rtf", "pages", "numbers", "key", "md", "csv", "odt", "ods", "indd", "epub"]),
    ("Compactados", &["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "dmg", "iso", "img", "pkg", "zst", "tgz"]),
    ("Apps, jogos e sistema", &["app", "exe", "dll", "dylib", "so", "msi", "sys", "bin", "dat", "db", "sqlite", "pak", "vpk", "bsa", "ba2", "ucas", "utoc", "assets", "bundle", "jar", "cab", "lrcat", "lrdata", "cache", "log", "tmp"]),
];

const SIZE_LIMITS: [(u64, &str); 7] = [
    (1 << 20, "até 1 MB"),
    (10 << 20, "1–10 MB"),
    (100 << 20, "10–100 MB"),
    (1 << 30, "100 MB–1 GB"),
    (10 << 30, "1–10 GB"),
    (100 << 30, "10–100 GB"),
    (u64::MAX, "mais de 100 GB"),
];

const DAY: i64 = 86_400;
const AGE_LIMITS: [(i64, &str); 6] = [
    (30 * DAY, "último mês"),
    (182 * DAY, "1–6 meses"),
    (365 * DAY, "6–12 meses"),
    (2 * 365 * DAY, "1–2 anos"),
    (5 * 365 * DAY, "2–5 anos"),
    (i64::MAX, "mais de 5 anos"),
];

/// Ano (calendário civil, UTC) de um instante em segundos.
fn year_of(secs: i64) -> i32 {
    let days = secs.div_euclid(DAY);
    // algoritmo de Howard Hinnant (days_from_civil invertido)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as i32
}

pub fn compute(t: &Tree) -> Stats {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let mut cat_of: HashMap<&str, usize> = HashMap::new();
    for (i, (_, exts)) in CATEGORIES.iter().enumerate() {
        for e in *exts {
            cat_of.insert(e, i);
        }
    }

    let mut categories: Vec<Bucket> = CATEGORIES.iter().map(|(n, _)| Bucket { label: n.to_string(), ..Default::default() }).collect();
    categories.push(Bucket { label: "Outros".into(), ..Default::default() });
    let mut size_buckets: Vec<Bucket> = SIZE_LIMITS.iter().map(|(_, l)| Bucket { label: l.to_string(), ..Default::default() }).collect();
    let mut age_buckets: Vec<Bucket> = AGE_LIMITS.iter().map(|(_, l)| Bucket { label: l.to_string(), ..Default::default() }).collect();
    let mut years: HashMap<i32, Bucket> = HashMap::new();
    let mut exts: HashMap<String, Bucket> = HashMap::new();
    let mut tags: Vec<Bucket> = (0..8).map(|c| Bucket { label: c.to_string(), ..Default::default() }).collect();
    // cores de tag dos ancestrais de cada nó (para não contar duas vezes o espaço por tag)
    let mut anc: Vec<u8> = vec![0; t.nodes.len()];

    let mut file_sizes: Vec<u64> = Vec::new();
    let (mut max_depth, mut empty_dirs, mut empty_files, mut tagged) = (0u16, 0u64, 0u64, 0u64);
    let mut largest: Option<u32> = None;

    for (i, n) in t.nodes.iter().enumerate() {
        if n.parent != NO_PARENT {
            let p = &t.nodes[n.parent as usize];
            anc[i] = anc[n.parent as usize] | p.tagmask;
        }
        if n.tagmask != 0 {
            tagged += 1;
            for c in 1..8u8 {
                if n.tagmask & (1 << c) != 0 {
                    tags[c as usize].count += 1;
                    if anc[i] & (1 << c) == 0 {
                        tags[c as usize].alloc += n.alloc;
                    }
                }
            }
        }
        max_depth = max_depth.max(n.depth);
        if n.is_dir {
            if n.kid_len == 0 && i != 0 {
                empty_dirs += 1;
            }
            continue;
        }
        file_sizes.push(n.alloc);
        if n.size == 0 {
            empty_files += 1;
        }
        if largest.map_or(true, |l| n.alloc > t.nodes[l as usize].alloc) {
            largest = Some(i as u32);
        }
        let e = ext_of(&n.name);
        let c = cat_of.get(e.as_str()).copied().unwrap_or(CATEGORIES.len());
        add(&mut categories[c], n.alloc);
        let s = SIZE_LIMITS.iter().position(|(lim, _)| n.alloc < *lim).unwrap_or(SIZE_LIMITS.len() - 1);
        add(&mut size_buckets[s], n.alloc);
        if n.mtime > 0 {
            let age = (now - n.mtime).max(0);
            let a = AGE_LIMITS.iter().position(|(lim, _)| age < *lim).unwrap_or(AGE_LIMITS.len() - 1);
            add(&mut age_buckets[a], n.alloc);
            let y = year_of(n.mtime);
            add(years.entry(y).or_insert_with(|| Bucket { label: y.to_string(), ..Default::default() }), n.alloc);
        }
        let label = if e.is_empty() { String::new() } else { e };
        add(exts.entry(label.clone()).or_insert_with(|| Bucket { label, ..Default::default() }), n.alloc);
    }

    let files = file_sizes.len() as u64;
    let median_file = if file_sizes.is_empty() {
        0
    } else {
        let mid = file_sizes.len() / 2;
        *file_sizes.select_nth_unstable(mid).1
    };
    let root = t.root();

    // itens da raiz
    let s = root.kid_start as usize;
    let mut kids: Vec<u32> = t.kids[s..s + root.kid_len as usize].to_vec();
    kids.sort_unstable_by(|a, b| t.nodes[*b as usize].alloc.cmp(&t.nodes[*a as usize].alloc));
    let top_items: Vec<NamedItem> = kids.iter().take(10).map(|&id| named(t, id)).collect();
    let top_rest = kids.iter().skip(10).map(|&id| t.nodes[id as usize].alloc).sum();

    // anos: do mais antigo ao mais novo; anos muito antigos juntos em "antes de"
    let mut ys: Vec<(i32, Bucket)> = years.into_iter().collect();
    ys.sort_unstable_by_key(|(y, _)| *y);
    if ys.len() > 16 {
        let cut = ys.len() - 15;
        let first_kept = ys[cut].0;
        let mut older = Bucket { label: format!("antes de {first_kept}"), ..Default::default() };
        for (_, b) in ys.drain(..cut) {
            older.count += b.count;
            older.alloc += b.alloc;
        }
        ys.insert(0, (0, older));
    }

    let mut extensions: Vec<Bucket> = exts.into_values().collect();
    extensions.sort_unstable_by(|a, b| b.alloc.cmp(&a.alloc));
    extensions.truncate(10);

    Stats {
        alloc: root.alloc,
        size: root.size,
        files,
        dirs: root.dirs,
        avg_file: if files > 0 { root.alloc / files } else { 0 },
        median_file,
        largest_file: largest.map(|id| named(t, id)),
        max_depth,
        empty_dirs,
        empty_files,
        tagged,
        errors: t.errors,
        top_items,
        top_rest,
        categories,
        size_buckets,
        age_buckets,
        years: ys.into_iter().map(|(_, b)| b).collect(),
        extensions,
        tags,
    }
}

fn add(b: &mut Bucket, alloc: u64) {
    b.count += 1;
    b.alloc += alloc;
}

fn named(t: &Tree, id: u32) -> NamedItem {
    let n = &t.nodes[id as usize];
    NamedItem { id, name: n.name.to_string(), is_dir: n.is_dir, alloc: n.alloc, color: n.color }
}

#[cfg(test)]
mod tests {
    #[test]
    fn years() {
        assert_eq!(super::year_of(0), 1970);
        assert_eq!(super::year_of(1_704_067_200), 2024); // 2024-01-01
        assert_eq!(super::year_of(1_704_067_199), 2023);
        assert_eq!(super::year_of(951_782_400), 2000); // 2000-02-29
    }
}
