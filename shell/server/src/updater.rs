// Pemeriksa + pengunduh pembaruan lewat GitHub Releases. Port dari src/updater.js (dipanggil cangkang: `csl-server updater check|download ...`).
//   csl-server updater check <pemilik/repo> <versi-sekarang>
//   csl-server updater download <pemilik/repo> <berkas-tujuan> <tag-yang-disetujui> <sha256>
// Keluaran: satu JSON per baris di stdout. Repo harus PUBLIC. Pemasangan TIDAK dilakukan di sini.
// Keamanan: hanya aset *x64-setup.exe dari github.com; SHA-256 wajib cocok (digest aset, berkas .sha256, atau baris "SHA-256: ..." di catatan rilis), kalau tidak berkas dihapus.
// v1.1.16: pra-rilis TIDAK dibaca (diuji dulu); hanya rilis biasa non-draf.
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::signature::{UnparsedPublicKey, ED25519};
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Write;

const UA: &str = "ChatStreamLabs-updater";

fn out(v: Value) {
    let mut so = std::io::stdout().lock();
    let _ = writeln!(so, "{}", v);
    let _ = so.flush();
}
pub fn parts(v: &str) -> [i64; 3] {
    let re = Regex::new(r"^v?(\d+)(?:\.(\d+))?(?:\.(\d+))?").unwrap();
    match re.captures(v.trim()) {
        Some(m) => {
            let g = |i: usize| m.get(i).and_then(|x| x.as_str().parse::<i64>().ok()).unwrap_or(0);
            [g(1), g(2), g(3)]
        }
        None => [0, 0, 0],
    }
}
pub fn newer(a: &str, b: &str) -> bool {
    let (x, y) = (parts(a), parts(b));
    for i in 0..3 {
        if x[i] != y[i] {
            return x[i] > y[i];
        }
    }
    false
}

struct Rel {
    tag: String,
    version: String,
    name: String,
    url: String,
    sha256: String,
    sha_url: String,
    body_sha: String,
    signature: String,
    size: i64,
}

fn api_base() -> (String, bool) {
    #[cfg(feature = "legacy-fixtures")]
    if let Ok(url) = std::env::var("CSL_GH_API") {
        if url.starts_with("http://127.0.0.1:") {
            return (url, true);
        }
    }
    ("https://api.github.com".into(), false)
}

fn public_key() -> Result<Vec<u8>, String> {
    #[cfg(feature = "legacy-fixtures")]
    let encoded = std::env::var("CSL_TEST_UPDATE_KEY").unwrap_or_default();
    #[cfg(not(feature = "legacy-fixtures"))]
    let encoded = option_env!("CSL_UPDATE_PUBLIC_KEY").unwrap_or("");
    STANDARD.decode(encoded.trim()).ok().filter(|key| key.len() == 32)
        .ok_or_else(|| "Kunci verifikasi pembaruan belum disetel pada build ini.".into())
}

fn verify(rel: &Rel, hash: &str) -> Result<(), String> {
    let key = public_key()?;
    let signature = STANDARD.decode(&rel.signature).map_err(|_| "Format tanda tangan salah.")?;
    let payload = format!("ChatStream Labs Windows x64\n{}\n{}\n{}\n", rel.tag, rel.name, hash);
    UnparsedPublicKey::new(&ED25519, key).verify(payload.as_bytes(), &signature)
        .map_err(|_| "Tanda tangan rilis tidak sah. Pembaruan dibatalkan.".into())
}

fn ok_url(u: &str, test: bool) -> bool {
    test || u.starts_with("https://github.com/")
}
fn s_of(v: Option<&Value>) -> String {
    v.and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn pick(j: &Value, test: bool) -> Option<Rel> {
    let assets = j.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let re_exe = Regex::new(r"(?i)x64-setup\.exe$").unwrap();
    let exe = assets.iter().find(|a| re_exe.is_match(&s_of(a.get("name"))) && ok_url(&s_of(a.get("browser_download_url")), test))?;
    let exe_name = s_of(exe.get("name"));
    let sha = assets.iter().find(|a| s_of(a.get("name")).to_lowercase() == format!("{}.sha256", exe_name.to_lowercase()) && ok_url(&s_of(a.get("browser_download_url")), test));
    let re_dg = Regex::new(r"(?i)^sha256:([0-9a-f]{64})$").unwrap();
    let re_bd = Regex::new(r"(?i)sha-?256[^0-9a-f]{0,12}([0-9a-f]{64})").unwrap();
    let dg = re_dg.captures(&s_of(exe.get("digest"))).map(|c| c[1].to_lowercase()).unwrap_or_default();
    let bd = re_bd.captures(&s_of(j.get("body"))).map(|c| c[1].to_lowercase()).unwrap_or_default();
    let tag = s_of(j.get("tag_name"));
    if !Regex::new(r"^v[0-9]+\.[0-9]+\.[0-9]+$").unwrap().is_match(&tag)
        || exe_name != format!("ChatStream-Labs_{}_x64-setup.exe", &tag[1..]) {
        return None;
    }
    let body = s_of(j.get("body"));
    let signature = body.lines().find_map(|line| line.strip_prefix("CSL-Ed25519: ")).unwrap_or("").trim().to_owned();
    Some(Rel {
        signature,
        version: Regex::new(r"(?i)^v").unwrap().replace(&tag, "").to_string(),
        tag,
        name: exe_name,
        url: s_of(exe.get("browser_download_url")),
        sha256: dg,
        sha_url: sha.map(|a| s_of(a.get("browser_download_url"))).unwrap_or_default(),
        body_sha: bd,
        size: exe.get("size").and_then(|x| x.as_i64()).unwrap_or(0),
    })
}

async fn latest(c: &reqwest::Client, repo: &str) -> Result<Option<Rel>, String> {
    if !Regex::new(r"^[\w.-]+/[\w.-]+$").unwrap().is_match(repo) {
        return Err("repo tidak sah".into());
    }
    let (api, test) = api_base();
    let r = c
        .get(format!("{}/repos/{}/releases?per_page=15", api, repo))
        .header("User-Agent", UA)
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if r.status().as_u16() == 404 {
        return Ok(None);
    }
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    let j: Value = r.json().await.map_err(|e| e.to_string())?;
    let mut best: Option<Rel> = None;
    for x in j.as_array().cloned().unwrap_or_default() {
        // draf DAN pra-rilis dilewati; pembaruan baru muncul setelah rilis dijadikan rilis biasa
        if x.get("draft").and_then(|d| d.as_bool()).unwrap_or(false) || x.get("prerelease").and_then(|d| d.as_bool()).unwrap_or(false) || s_of(x.get("tag_name")).is_empty() {
            continue;
        }
        if let Some(r) = pick(&x, test) {
            if best.as_ref().map(|b| newer(&r.tag, &b.tag)).unwrap_or(true) {
                best = Some(r);
            }
        }
    }
    // Push rutin bisa memenuhi halaman pertama dengan pra-rilis.
    if best.is_none() && j.as_array().is_some_and(|items| items.len() >= 15) {
        let stable = c.get(format!("{}/repos/{}/releases/latest", api, repo))
            .header("User-Agent", UA)
            .header("Accept", "application/vnd.github+json")
            .timeout(std::time::Duration::from_secs(15))
            .send().await.map_err(|e| e.to_string())?;
        if stable.status().as_u16() != 404 {
            let release: Value = stable.error_for_status().map_err(|e| e.to_string())?
                .json().await.map_err(|e| e.to_string())?;
            if release["prerelease"] == false && release["draft"] == false {
                best = pick(&release, test);
            }
        }
    }
    Ok(best)
}

async fn expected_sha(c: &reqwest::Client, rel: &Rel) -> String {
    if !rel.sha256.is_empty() {
        return rel.sha256.clone();
    }
    if !rel.sha_url.is_empty() {
        if let Ok(r) = c.get(&rel.sha_url).header("User-Agent", UA).timeout(std::time::Duration::from_secs(15)).send().await {
            if r.status().is_success() {
                if let Ok(t) = r.text().await {
                    let t: String = t.chars().take(200).collect();
                    if let Some(m) = Regex::new(r"(?i)^\s*([0-9a-f]{64})").unwrap().captures(&t) {
                        return m[1].to_lowercase();
                    }
                }
            }
        }
    }
    rel.body_sha.clone()
}

async fn check(c: &reqwest::Client, repo: &str, cur: &str) {
    match latest(c, repo).await {
        Ok(Some(rel)) if newer(&rel.tag, cur) => {
            let hash = expected_sha(c, &rel).await;
            if let Err(error) = verify(&rel, &hash) {
                return out(json!({"status":"error","error":error}));
            }
            out(json!({"status":"available", "tag":rel.tag, "version":rel.version, "name":rel.name, "size":rel.size, "sha256":hash}));
        },
        Ok(_) => out(json!({"status": "none"})),
        Err(e) => out(json!({"status": "error", "error": e})),
    }
}

async fn download(c: &reqwest::Client, repo: &str, dest: &str, tag: &str, approved_hash: &str) {
    let rel = match latest(c, repo).await {
        Ok(Some(r)) => r,
        Ok(None) => return out(json!({"status": "error", "error": "rilis tidak ditemukan"})),
        Err(e) => return out(json!({"status": "error", "error": e})),
    };
    let want = expected_sha(c, &rel).await;
    if want.is_empty() {
        return out(json!({"status": "error", "error": "rilis tidak punya checksum SHA-256, dibatalkan demi keamanan"}));
    }
    if !newer(&rel.tag, env!("CARGO_PKG_VERSION")) || rel.tag != tag || want != approved_hash {
        return out(json!({"status":"error","error":"Versi atau checksum berubah. Periksa ulang pembaruan."}));
    }
    if let Err(error) = verify(&rel, &want) {
        return out(json!({"status":"error","error":error}));
    }
    let mut r = match c.get(&rel.url).header("User-Agent", UA).timeout(std::time::Duration::from_secs(600)).send().await {
        Ok(r) => r,
        Err(e) => return out(json!({"status": "error", "error": e.to_string()})),
    };
    if !r.status().is_success() {
        return out(json!({"status": "error", "error": format!("gagal mengunduh (HTTP {})", r.status().as_u16())}));
    }
    let total = r.content_length().map(|x| x as i64).filter(|x| *x > 0).unwrap_or(rel.size);
    const MAX: i64 = 400 * 1024 * 1024;
    let part = format!("{}.part", dest);
    let mut h = Sha256::new();
    let mut f = match std::fs::OpenOptions::new().create_new(true).write(true).open(&part) {
        Ok(f) => f,
        Err(e) => return out(json!({"status": "error", "error": e.to_string()})),
    };
    let (mut got, mut last) = (0i64, -1i64);
    loop {
        match r.chunk().await {
            Ok(Some(ch)) => {
                got += ch.len() as i64;
                if got > MAX {
                    drop(f);
                    let _ = std::fs::remove_file(&part);
                    return out(json!({"status": "error", "error": "berkas terlalu besar"}));
                }
                h.update(&ch);
                if let Err(e) = f.write_all(&ch) {
                    drop(f);
                    let _ = std::fs::remove_file(&part);
                    return out(json!({"status": "error", "error": e.to_string()}));
                }
                if total > 0 {
                    let p = (got * 100 / total).min(99);
                    if p != last {
                        last = p;
                        out(json!({"p": p}));
                    }
                }
            }
            Ok(None) => break,
            Err(e) => {
                drop(f);
                let _ = std::fs::remove_file(&part);
                return out(json!({"status": "error", "error": e.to_string()}));
            }
        }
    }
    drop(f);
    if got < 64 * 1024 {
        let _ = std::fs::remove_file(&part);
        return out(json!({"status": "error", "error": "berkas terlalu kecil"}));
    }
    let hex: String = h.finalize().iter().map(|b| format!("{:02x}", b)).collect();
    if hex != want {
        let _ = std::fs::remove_file(&part);
        return out(json!({"status": "error", "error": "checksum tidak cocok, berkas ditolak"}));
    }
    if let Err(e) = std::fs::rename(&part, dest) {
        let _ = std::fs::remove_file(&part);
        return out(json!({"status": "error", "error": e.to_string()}));
    }
    out(json!({"p": 100}));
    out(json!({"status": "done", "path": dest, "tag": rel.tag}));
}

pub async fn run(args: &[String]) {
    let c = reqwest::Client::builder().redirect(reqwest::redirect::Policy::limited(10)).build().unwrap();
    let mode = args.first().map(|s| s.as_str()).unwrap_or("");
    let a = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let b = args.get(2).map(|s| s.as_str()).unwrap_or("");
    match mode {
        "check" => check(&c, a, b).await,
        "download" => download(&c, a, b, args.get(3).map(String::as_str).unwrap_or(""), args.get(4).map(String::as_str).unwrap_or("")).await,
        _ => out(json!({"status": "error", "error": "perintah tidak dikenal"})),
    }
}
