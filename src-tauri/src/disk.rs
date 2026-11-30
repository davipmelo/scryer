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
