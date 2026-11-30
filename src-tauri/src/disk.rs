//! Coisas que dependem do sistema: espaço realmente ocupado por um arquivo e a lista de discos.

use serde::Serialize;
use std::fs::Metadata;
use std::path::{Path, PathBuf};

/// Calcula o espaço que um arquivo ocupa de verdade no disco (não só o tamanho do conteúdo).
pub struct AllocSizer {
    #[cfg(windows)]
    cluster: u64,
}

impl AllocSizer {
    pub fn for_root(_root: &Path) -> Self {
        AllocSizer {
            #[cfg(windows)]
            cluster: win::cluster_size(_root),
        }
    }

    /// Espaço alocado. No macOS vem direto dos blocos do arquivo (funciona com arquivos esparsos,
    /// clones do APFS contam inteiros, arquivos só na nuvem do iCloud contam 0).
    #[cfg(unix)]
    pub fn alloc(&self, _path: &dyn Fn() -> PathBuf, md: &Metadata) -> u64 {
        use std::os::unix::fs::MetadataExt;
        md.blocks() * 512
    }

    /// No Windows: tamanho arredondado para o cluster. Arquivos comprimidos, esparsos ou que estão só
    /// na nuvem (OneDrive) perguntam ao sistema quanto ocupam de fato.
    #[cfg(windows)]
    pub fn alloc(&self, path: &dyn Fn() -> PathBuf, md: &Metadata) -> u64 {
        use std::os::windows::fs::MetadataExt;
        const COMPRESSED: u32 = 0x800;
        const SPARSE: u32 = 0x200;
        const OFFLINE: u32 = 0x1000;
        const RECALL_ON_OPEN: u32 = 0x40000;
        const RECALL_ON_DATA_ACCESS: u32 = 0x400000;
        let attrs = md.file_attributes();
        let mut size = md.len();
        if attrs & (COMPRESSED | SPARSE | OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0 {
            if let Some(s) = win::compressed_size(&path()) {
                size = s;
            }
        }
        round_up(size, self.cluster)
    }

    #[cfg(not(any(unix, windows)))]
    pub fn alloc(&self, _path: &dyn Fn() -> PathBuf, md: &Metadata) -> u64 {
        md.len()
    }
}

#[cfg(windows)]
fn round_up(v: u64, unit: u64) -> u64 {
    if unit == 0 {
        v
    } else {
        v.div_ceil(unit) * unit
    }
}

#[cfg(windows)]
mod win {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Storage::FileSystem::{
        GetCompressedFileSizeW, GetDiskFreeSpaceW, GetVolumePathNameW,
    };

    fn wide(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    pub fn cluster_size(path: &Path) -> u64 {
        let w = wide(path);
        let mut vol = [0u16; 1024];
        unsafe {
            if GetVolumePathNameW(w.as_ptr(), vol.as_mut_ptr(), vol.len() as u32) == 0 {
                return 4096;
            }
            let (mut spc, mut bps, mut free, mut total) = (0u32, 0u32, 0u32, 0u32);
            if GetDiskFreeSpaceW(vol.as_ptr(), &mut spc, &mut bps, &mut free, &mut total) == 0 {
                return 4096;
            }
            (spc as u64 * bps as u64).max(512)
        }
    }

    pub fn compressed_size(path: &Path) -> Option<u64> {
        let w = wide(path);
        let mut high = 0u32;
        unsafe {
            let low = GetCompressedFileSizeW(w.as_ptr(), &mut high);
            if low == u32::MAX && GetLastError() != 0 {
                return None;
            }
            Some(((high as u64) << 32) | low as u64)
        }
    }
}

/// Pastas que não devem ser varridas a partir de uma raiz (para não contar a mesma coisa duas vezes).
pub fn skip_dirs(root: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(target_os = "macos") && root == Path::new("/") {
        // No macOS, /Users, /Applications etc. já são a mesma coisa que /System/Volumes/Data/...
        // e /Volumes tem os outros discos conectados.
        v.push(PathBuf::from("/System/Volumes/Data"));
        v.push(PathBuf::from("/Volumes"));
        v.push(PathBuf::from("/dev"));
    }
    v
}

#[derive(Serialize, Clone)]
pub struct Volume {
    pub name: String,
    pub path: String,
    pub total: u64,
    pub free: u64,
    pub removable: bool,
    pub kind: &'static str, // "disk" | "home"
}

pub fn volumes() -> Vec<Volume> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut out: Vec<Volume> = Vec::new();
    for d in disks.list() {
        let mount = d.mount_point().to_string_lossy().into_owned();
        if cfg!(target_os = "macos") && mount.starts_with("/System/Volumes") {
            continue;
        }
        if d.total_space() == 0 || out.iter().any(|v| v.path == mount) {
            continue;
        }
        let mut name = d.name().to_string_lossy().into_owned();
        if cfg!(target_os = "macos") {
            if mount == "/" {
                name = "Macintosh HD".into();
            } else if let Some(base) = Path::new(&mount).file_name() {
                name = base.to_string_lossy().into_owned();
            }
        } else if cfg!(windows) {
            let letter = mount.trim_end_matches('\\');
            name = if name.is_empty() { format!("Disco ({letter})") } else { format!("{name} ({letter})") };
        }
        if name.is_empty() {
            name = mount.clone();
        }
        out.push(Volume {
            name,
            path: mount,
            total: d.total_space(),
            free: d.available_space(),
            removable: d.is_removable(),
            kind: "disk",
        });
    }
    out.sort_by(|a, b| a.removable.cmp(&b.removable).then(a.path.cmp(&b.path)));
    if let Some(home) = home_dir() {
        let (total, free) = space_for(&home);
        out.push(Volume {
            name: "Sua pasta pessoal".into(),
            path: home.to_string_lossy().into_owned(),
            total,
            free,
            removable: false,
            kind: "home",
        });
    }
    out
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Tamanho total e espaço livre do disco onde está `path` (o ponto de montagem mais específico).
pub fn space_for(path: &Path) -> (u64, u64) {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut best: Option<(usize, u64, u64)> = None;
    for d in disks.list() {
        let mp = d.mount_point();
        if path.starts_with(mp) {
            let len = mp.as_os_str().len();
            if best.map_or(true, |(l, _, _)| len > l) {
                best = Some((len, d.total_space(), d.available_space()));
            }
        }
    }
    best.map(|(_, t, f)| (t, f)).unwrap_or((0, 0))
}

// ---------- tags do Finder ----------

/// Uma tag do Finder: nome e cor (0 = sem cor, 1 cinza, 2 verde, 3 roxo, 4 azul, 5 amarelo, 6 vermelho, 7 laranja).
#[derive(Serialize, Clone)]
pub struct Tag {
    pub name: String,
    pub color: u8,
}

/// Tags de um arquivo ou pasta, na ordem em que foram aplicadas (a última define a cor da pasta no Finder).
#[cfg(target_os = "macos")]
pub fn tags(path: &Path) -> Option<Box<[Tag]>> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c = CString::new(path.as_os_str().as_bytes()).ok()?;
    let attr = c"com.apple.metadata:_kMDItemUserTags";
    let mut buf = vec![0u8; 512];
    let mut n = unsafe {
        libc::getxattr(c.as_ptr(), attr.as_ptr(), buf.as_mut_ptr().cast(), buf.len(), 0, libc::XATTR_NOFOLLOW)
    };
    if n < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ERANGE) {
        // lista de tags grande: pergunta o tamanho e lê de novo
        let need = unsafe { libc::getxattr(c.as_ptr(), attr.as_ptr(), std::ptr::null_mut(), 0, 0, libc::XATTR_NOFOLLOW) };
        if need <= 0 {
            return None;
        }
        buf.resize(need as usize, 0);
        n = unsafe {
            libc::getxattr(c.as_ptr(), attr.as_ptr(), buf.as_mut_ptr().cast(), buf.len(), 0, libc::XATTR_NOFOLLOW)
        };
    }
    if n <= 0 {
        return None;
    }
    let list: Vec<String> = plist::from_bytes(&buf[..n as usize]).ok()?;
    let tags: Vec<Tag> = list
        .into_iter()
        .map(|s| match s.rsplit_once('\n') {
            Some((name, c)) => Tag { name: name.to_string(), color: c.trim().parse().unwrap_or(0).min(7) },
            None => Tag { name: s, color: 0 },
        })
        .collect();
    if tags.is_empty() {
        None
    } else {
        Some(tags.into_boxed_slice())
    }
}

#[cfg(not(target_os = "macos"))]
pub fn tags(_path: &Path) -> Option<Box<[Tag]>> {
    None
}

// ---------- Acesso Total ao Disco (macOS) ----------

/// Sem Acesso Total ao Disco o macOS não deixa ler o banco de permissões do sistema; é o jeito
/// padrão de saber se o acesso foi dado (sem disparar nenhum pedido).
#[cfg(target_os = "macos")]
pub fn has_full_disk_access() -> bool {
    if std::fs::File::open("/Library/Application Support/com.apple.TCC/TCC.db").is_ok() {
        return true;
    }
    home_dir().is_some_and(|h| std::fs::read_dir(h.join("Library/Safari")).is_ok())
}

#[cfg(not(target_os = "macos"))]
pub fn has_full_disk_access() -> bool {
    true
}
