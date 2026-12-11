// Menyamakan folder ekstensi TETAP (di data pengguna) dengan extension/ milik aplikasi. Port dari src/extsync.js.
// - Hanya berkas yang isinya berbeda yang ditulis (tulis ke .tmp lalu rename). - manifest.json ditulis PALING AKHIR.
// - Berkas di tujuan yang sudah tidak ada di sumber dihapus. extension/ itu datar (subfolder di sumber dilewati).
// Mengembalikan daftar yang berubah (awalan "-" = dihapus).
use std::fs;
use std::path::Path;

pub fn sync_dir(src: &Path, dst: &Path) -> Result<Vec<String>, String> {
    let mut files: Vec<String> = vec![];
    for e in fs::read_dir(src).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        if e.path().is_file() {
            files.push(e.file_name().to_string_lossy().to_string());
        }
    }
    if !files.iter().any(|f| f == "manifest.json") {
        return Err(format!("manifest.json tidak ada di {}", src.display()));
    }
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    let mut order: Vec<String> = files.iter().filter(|f| *f != "manifest.json").cloned().collect();
    order.push("manifest.json".into());
    let mut changed = vec![];
    for f in order {
        let (s, d) = (src.join(&f), dst.join(&f));
        let same = match (fs::read(&s), fs::read(&d)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        if same {
            continue;
        }
        let t = dst.join(format!("{}.tmp", f));
        fs::copy(&s, &t).map_err(|e| e.to_string())?;
        fs::rename(&t, &d).map_err(|e| e.to_string())?;
        changed.push(f);
    }
    if let Ok(rd) = fs::read_dir(dst) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !files.contains(&n) {
                let p = e.path();
                let ok = if p.is_dir() { fs::remove_dir_all(&p).is_ok() } else { fs::remove_file(&p).is_ok() };
                if ok {
                    changed.push(format!("-{}", n));
                }
            }
        }
    }
    Ok(changed)
}

/// Ganti hanya manifest milik pengirim lama. Chrome memakai manifest ini saat ekstensi dimuat ulang.
pub fn retire(dir: &Path) -> std::io::Result<()> {
    let path = dir.join("manifest.json");
    if !path.is_file() { return Ok(()); }
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    if manifest["name"] != "ChatStream Labs - Pengirim Chat" { return Ok(()); }
    let inert = serde_json::json!({
        "manifest_version": 3, "name": "ChatStream Labs - Nonaktif",
        "version": "1.2.1", "description": "Gunakan halaman resmi platform untuk kirim chat."
    });
    let temp = dir.join("manifest.json.tmp");
    fs::write(&temp, inert.to_string())?;
    fs::rename(temp, path)
}
