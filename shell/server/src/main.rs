// csl-server: server lokal + konektor ChatStream Labs dalam Rust (pengganti node + sidecar.js + server.js + stats.js + platforms.js + updater.js).
//   csl-server                      -> mode server (dijalankan cangkang Tauri; protokol stdin/stdout lihat bridge.rs); semua konektor di dalamnya, tanpa Node
//   csl-server updater check|download ... -> pemeriksa pembaruan (lihat updater.rs)
// Lingkungan: CG_DATA = folder data pengguna, CSL_APP_DIR = folder app/ (index.html, ctl.html, galert.html, *.png), CSL_EXT_SRC = folder extension/ aplikasi.
const PUBLIC_BUILD: bool = !cfg!(feature = "legacy-fixtures");
mod official;
mod bridge;
mod conn;
mod ext;
mod extsync;
mod http;
mod platforms;
mod server;
mod stats;
mod pb;
mod targets;
mod tiktok;
mod tt_schema;
mod updater;
mod util;
mod yt;
#[cfg(test)]
mod tests;

use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};

fn bind_local(p: u16) -> std::io::Result<(std::net::TcpListener, Option<std::net::TcpListener>)> {
    // Seperti Node: dengarkan IPv4 dan IPv6 (localhost bisa menunjuk ke keduanya)
    let l4 = std::net::TcpListener::bind(("127.0.0.1", p))?;
    l4.set_nonblocking(true)?;
    let l6 = (|| -> std::io::Result<std::net::TcpListener> {
        use socket2::{Domain, Socket, Type};
        let sock = Socket::new(Domain::IPV6, Type::STREAM, None)?;
        sock.set_only_v6(true)?;
        sock.bind(&std::net::SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, p)).into())?;
        sock.listen(1024)?;
        sock.set_nonblocking(true)?;
        Ok(std::net::TcpListener::from(sock))
    })()
    .ok();
    Ok((l4, l6))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("tokio");
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    if args.first().map(|s| s.as_str()) == Some("updater") {
        rt.block_on(updater::run(&args[1..]));
        return;
    }
    let ready_fallback = !args.iter().any(|arg| arg == "--manual-ready");
    rt.block_on(run(ready_fallback));
}

async fn run(ready_fallback: bool) {
    let base: PathBuf = std::env::var("CG_DATA").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default();
    let appdir: PathBuf = std::env::var("CSL_APP_DIR").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| if exe_dir.join("app").is_dir() { exe_dir.join("app") } else { exe_dir.clone() });
    let _ = std::fs::create_dir_all(&base);
    let bridge = bridge::Bridge::new();
    let srv = server::Srv::new(base.clone(), appdir, bridge.clone());

    // Folder ekstensi Chrome tetap di data pengguna disamakan dengan extension/ milik aplikasi.
    if PUBLIC_BUILD && std::env::var_os("CG_DATA").is_some() {
        if let Err(e) = extsync::retire(&base.join("extension")) {
            eprintln!("Gagal menonaktifkan manifest ekstensi lama: {e}");
        }
    }
    if let (false, Ok(src), true) = (PUBLIC_BUILD, std::env::var("CSL_EXT_SRC"), std::env::var("CG_DATA").is_ok()) {
        match extsync::sync_dir(std::path::Path::new(&src), &base.join("extension")) {
            Ok(ch) => {
                srv.st.lock().unwrap().ext_src_ok = true;
                if !ch.is_empty() {
                    eprintln!("ekstensi: diperbarui ({})", ch.join(", "));
                }
            }
            Err(e) => eprintln!("ekstensi: gagal menyalin: {}", e),
        }
    }

    // dengarkan port: coba port yang diminta, lalu 10 port berikutnya
    let want = srv.st.lock().unwrap().port;
    let mut bound = None;
    for p in want..=want.saturating_add(10) {
        match bind_local(p) {
            Ok(l) => {
                bound = Some((p, l));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => continue,
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
    }
    let Some((port, (l4, l6))) = bound else {
        eprintln!("Port 3000 sampai 3010 sedang dipakai program lain. Tutup program itu lalu buka ulang ChatStream Labs.");
        std::process::exit(1);
    };
    srv.st.lock().unwrap().port = port;
    let app = http::router(srv.clone());
    {
        let l = tokio::net::TcpListener::from_std(l4).unwrap();
        let a = app.clone();
        tokio::spawn(async move {
            let _ = axum::serve(l, a.into_make_service_with_connect_info::<std::net::SocketAddr>()).await;
        });
    }
    if let Some(l6) = l6 {
        let l = tokio::net::TcpListener::from_std(l6).unwrap();
        let a = app.clone();
        tokio::spawn(async move {
            let _ = axum::serve(l, a.into_make_service_with_connect_info::<std::net::SocketAddr>()).await;
        });
    }
    eprintln!("ChatStream Labs jalan di http://localhost:{}", port);
    bridge.out(serde_json::json!({"t": "ready", "port": port}));

    // sambung otomatis (kalau diaktifkan) 12 dtk setelah siap, kecuali Dashboard sudah memanggil /ready
    if ready_fallback {
        let s = srv.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(12)).await;
            s.auto_start();
        });
    }
    // sampel penonton tiap 15 dtk
    {
        let s = srv.clone();
        tokio::spawn(async move {
            let mut t = tokio::time::interval(Duration::from_secs(15));
            t.tick().await;
            loop {
                t.tick().await;
                let v = { let st = s.st.lock().unwrap(); server::Srv::viewers_tuple(&st) };
                s.stats_do(|st| st.tick(v[0], v[1], v[2], v[3]));
                s.sync_since();
            }
        });
    }

    fn bye(s: &server::S) -> ! {
        let mut child = s.preview.lock().unwrap();
        if let Some(mut child) = child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        s.st.lock().unwrap().stats.save();
        std::process::exit(0);
    }

    // perintah dari cangkang (stdin, satu JSON per baris). stdin tertutup (cangkang mati) = simpan data lalu keluar.
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
        if !m.is_object() {
            continue;
        }
        let t = m.get("t").and_then(|x| x.as_str()).unwrap_or("");
        match t {
            "reply" => {
                if let Some(id) = m.get("id").and_then(|x| x.as_u64()) {
                    bridge.reply(id, m.get("value").cloned());
                }
            }
            "state" => {
                if let Some(d) = m.get("dash").filter(|x| x.is_object()) {
                    srv.st.lock().unwrap().dash = d.clone();
                }
            }
            "ver" => srv.st.lock().unwrap().app_ver = util::vstr(m.get("v")),
            "cmd" => {
                if let Some(n) = m.get("name").and_then(|x| x.as_str()) {
                    srv.cmd(n);
                }
            }
            "setGlobal" => {
                if let Some(o) = m.get("obj").filter(|x| x.is_object()) {
                    srv.set_global(o);
                }
            }
            "endSession" => srv.stats_do(|st| st.end()),
            "quit" => bye(&srv),
            _ => {}
        }
    }
    bye(&srv);
}
