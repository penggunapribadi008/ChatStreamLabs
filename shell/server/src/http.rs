// Rute HTTP server lokal. Port dari bagian http.createServer di src/server.js: alamat, isi balasan, dan perilakunya SAMA.
use crate::conn;
use crate::ext;
use crate::server::*;
use crate::targets::*;
use crate::util::*;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{header, Method, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::Stream;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

pub fn router(s: S) -> Router {
    let router = Router::new();
    let router = if crate::PUBLIC_BUILD { router } else { router.route("/ext", get(ext::ext_ws)) };
    router.fallback(handler).with_state(s)
}

fn plain(code: StatusCode, t: &'static str) -> Response {
    // seperti res.end('...') milik Node: tanpa header Content-Type
    let mut r = Response::new(Body::from(t));
    *r.status_mut() = code;
    r
}
fn ok() -> Response {
    plain(StatusCode::OK, "ok")
}
fn jr(v: Value) -> Response {
    (StatusCode::OK, [(header::CONTENT_TYPE, "application/json")], v.to_string()).into_response()
}
fn jr_nostore(v: Value) -> Response {
    (StatusCode::OK, [(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "no-store")], v.to_string()).into_response()
}
fn not_found() -> Response {
    plain(StatusCode::NOT_FOUND, "")
}
/// isi POST: kosong = {}; JSON rusak = None
fn parse(b: &Bytes) -> Option<Value> {
    if b.is_empty() {
        return Some(json!({}));
    }
    serde_json::from_slice(b).ok()
}
fn g<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k)
}

struct Sse {
    rx: tokio::sync::mpsc::UnboundedReceiver<String>,
    s: S,
    id: u64,
}
impl Stream for Sse {
    type Item = Result<Bytes, Infallible>;
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx).map(|o| o.map(|s| Ok(Bytes::from(s))))
    }
}
impl Drop for Sse {
    fn drop(&mut self) {
        let id = self.id;
        self.s.hub.lock().unwrap().clients.retain(|(i, _)| *i != id);
    }
}

fn events(s: &S) -> Response {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let id;
    {
        let _gate = s.gate.lock().unwrap();
        s.flush_pend();
        let init = {
            let st = s.st.lock().unwrap();
            let history: Vec<Value> = st.history.iter().filter(|m| is_en_st(&st, &vstr(m.get("p")))).cloned().collect();
            let c = |k: &str| st.cfg.get(k).cloned().unwrap_or(json!(""));
            let avoid: Vec<Value> = AVOID.iter().map(|(p, n)| json!({"port": p, "name": n})).collect();
            let mut event = json!({"type": "init", "data": {"history": history, "settings": display_settings(s,&st.settings),
                "cfg": {"enabled": st.cfg.get("enabled").cloned().unwrap_or(json!({})), "youtube": c("youtube"), "tiktok": c("tiktok"), "twitch": if truthy(st.cfg.get("twitch")) { c("twitch") } else { json!("") },
                    "kick": if truthy(st.cfg.get("kick")) { c("kick") } else { json!("") }, "kickRoom": if truthy(st.cfg.get("kickRoom")) { c("kickRoom") } else { json!("") }, "port": st.port,
                    "wanted": num_or(st.cfg.get("port"), 3000.0) as i64, "avoid": avoid},
                "status": st.status, "viewers": st.viewers, "likes": {"tiktok": st.likes_tt.map(num).unwrap_or(Value::Null)}, "since": st.stats.since()}});
            let level = crate::official::interaction::snapshot(s, &st.yt_live);
            if !level.is_null() {
                event["data"]["level"] = level;
            }
            event
        };
        let _ = tx.send(format!("data: {}\n\n", init));
        let mut h = s.hub.lock().unwrap();
        h.next += 1;
        id = h.next;
        h.clients.push((id, tx));
    }
    let body = Body::from_stream(Sse { rx, s: s.clone(), id });
    Response::builder().status(200).header(header::CONTENT_TYPE, "text/event-stream").header(header::CACHE_CONTROL, "no-cache").header(header::CONNECTION, "keep-alive").body(body).unwrap()
}

async fn handler(State(s): State<S>, req: Request<Body>) -> Response {
    let (parts, body) = req.into_parts();
    let path = parts.uri.path().to_string();
    let q: HashMap<String, String> = url::form_urlencoded::parse(parts.uri.query().unwrap_or("").as_bytes()).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    if crate::PUBLIC_BUILD {
        let port = s.st.lock().unwrap().port;
        let host = parts.headers.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
        if ![format!("localhost:{port}"), format!("127.0.0.1:{port}"), format!("[::1]:{port}")].iter().any(|h| h == host) {
            return plain(StatusCode::FORBIDDEN, "Alamat lokal tidak sesuai");
        }
        if parts.method == Method::POST && parts.headers.get("x-csl-session").and_then(|v| v.to_str().ok()) != Some(s.control_token.as_str()) {
            return plain(StatusCode::FORBIDDEN, "Muat ulang halaman aplikasi");
        }
        if parts.method == Method::GET && path == "/official/start-google" {
            let Some(url) = q.get("key").and_then(|key| crate::official::take_launch(&s, key)) else {
                return plain(StatusCode::GONE, "Login kedaluwarsa. Mulai lagi dari CSL.");
            };
            return (StatusCode::SEE_OTHER, [(header::LOCATION,url.as_str()),
                (header::CACHE_CONTROL,"no-store"),(header::REFERRER_POLICY,"no-referrer")]).into_response();
        }
        if parts.method == Method::GET && path.starts_with("/official/callback/") {
            let name=path.trim_start_matches("/official/callback/");
            let result=crate::official::callback(&s,name,&q).await;
            // Keep OAuth parameters out of the final address bar, even on failure.
            let location = if result.is_ok() { "/official/accepted" } else { "/official/rejected" };
            return (StatusCode::SEE_OTHER, [(header::LOCATION,location),
                (header::CACHE_CONTROL,"no-store"),(header::REFERRER_POLICY,"no-referrer")]).into_response();
        }
        if parts.method == Method::GET && matches!(path.as_str(), "/official/google" | "/official/accepted" | "/official/rejected") {
            let (title, hint, script) = if path == "/official/google" {
                ("Hubungkan YouTube", r#"<button id="go">Lanjutkan dengan Google</button>"#,
                 r#"<script>
const key=location.hash.slice(1);
history.replaceState(null,'',location.pathname);
function launch(){
  if(!/^[a-zA-Z0-9_-]{43}$/.test(key)){location.replace('/official/rejected');return true}
  const tab=window.open('about:blank','_blank');
  if(!tab)return false;
  tab.opener=null;
  tab.location.replace('/official/start-google?key='+key);
  window.close();
  return true;
}
document.getElementById('go').onclick=()=>{
  if(!launch())location.replace('/official/start-google?key='+key);
};
launch();
</script>"#)
            } else if path == "/official/accepted" {
                ("Izin diterima", "Kembali ke Chat Dock. Kalau tab masih terbuka, tekan <kbd>Ctrl + W</kbd>.",
                 "<script>window.close()</script>")
            } else {
                ("Izin belum berhasil", "Lihat pesan di Dashboard → Koneksi → Kirim dari Chat Dock.", "")
            };
            // Static copy only. No account, auth parameters or third-party assets.
            let html = format!(r#"<!doctype html><html lang="id"><meta charset="utf-8">
<title>{title} · ChatStream Labs</title><style>
body{{background:#101113;color:#f5f6fa;display:grid;place-items:center;margin:0;min-height:100vh;font:16px system-ui}}
main{{margin:24px;max-width:440px}}strong{{color:#ff686e}}h1{{margin:14px 0 8px}}p{{color:#c4c7cd;line-height:1.65}}kbd{{color:white;white-space:nowrap}}
button{{background:#e6394a;color:white;font:600 15px system-ui;border:0;border-radius:8px;padding:12px 20px;cursor:pointer}}
</style><main><strong>ChatStream Labs</strong><h1>{title}</h1><p>{hint}</p></main>{script}</html>"#);
            return ([(header::CACHE_CONTROL,"no-store"),(header::REFERRER_POLICY,"no-referrer"),
                (header::CONTENT_SECURITY_POLICY,"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'")],
                axum::response::Html(html)).into_response();
        }
        if matches!(path.as_str(), "/send" | "/youtube/interaction") {
            let proof = std::env::var("CSL_DOCK_PROOF").unwrap_or_default();
            if parts.method != Method::POST || proof.len() != 64
                || parts.headers.get("x-csl-dock").map(|v| v.as_bytes()) != Some(proof.as_bytes())
                || (path == "/send" && !crate::official::writing(&s)) {
                return plain(StatusCode::FORBIDDEN,"Kirim hanya tersedia di Chat Dock yang terhubung.");
            }
        }
        if matches!(path.as_str(), "/ext" | "/send-set" | "/autoopen-set" | "/autoconn-set") {
            return plain(StatusCode::FORBIDDEN, "Gunakan halaman resmi platform");
        }
    }
    if path == "/events" {
        return events(&s);
    }
    if parts.method == Method::POST {
        let port = s.st.lock().unwrap().port;
        if let Some(o) = parts.headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
            if !o.is_empty() && o != format!("http://localhost:{}", port) && o != format!("http://127.0.0.1:{}", port) && o != format!("http://[::1]:{}",port) {
                return plain(StatusCode::FORBIDDEN, "forbidden");
            }
        }
        let bytes = axum::body::to_bytes(body, 64 * 1024 * 1024).await.unwrap_or_default();
        if let Some(r) = post(&s, &path, &q, bytes).await {
            return r;
        }
    }
    get_route(&s, &path, &q).await
}

async fn get_route(s: &S, path: &str, q: &HashMap<String, String>) -> Response {
    match path {
        "/analytics" => {
            let id = q.get("id").filter(|x| !x.is_empty()).cloned().unwrap_or_else(|| "cur".into());
            let v = {
                let st = s.st.lock().unwrap();
                st.stats.get(&id, &Value::Object(st.viewers.clone()))
            };
            jr_nostore(v)
        }
        "/dash-state" => {
            let st = s.st.lock().unwrap();
            let gl = &st.settings["global"];
            let mut o = Map::new();
            o.insert("protect".into(), json!(!matches!(gl.get("protect"), Some(Value::Bool(false)))));
            o.insert("dockProtect".into(), if truthy(gl.get("dockProtect")) { gl["dockProtect"].clone() } else { json!({}) });
            if let Some(d) = st.dash.as_object() {
                for (k, v) in d {
                    o.insert(k.clone(), v.clone());
                }
            }
            jr_nostore(Value::Object(o))
        }
        "/state" => jr(json!({"protect": !matches!(s.global().get("protect"), Some(Value::Bool(false)))})),
        "/account" if crate::PUBLIC_BUILD => jr(json!({"youtube":crate::official::may_send(s,"youtube"),"twitch":crate::official::may_send(s,"twitch"),"tiktok":false,"kick":false})),
        "/account" => jr(json!({"youtube": s.has_ext("youtube"), "tiktok": s.has_ext("tiktok"), "twitch": s.has_ext("twitch"), "kick": s.has_ext("kick")})),
        "/urls" => {
            let f = |p: &str| {
                if crate::PUBLIC_BUILD { return s.chat_url(p); }
                let e = s.ext_url(p);
                if e.is_empty() { s.chat_url(p) } else { e }
            };
            jr(json!({"youtube": f("youtube"), "tiktok": f("tiktok"), "twitch": f("twitch"), "kick": f("kick")}))
        }
        "/yt.png" | "/tt.png" | "/tw.png" | "/kick.png" | "/icon.png" => match std::fs::read(s.appdir.join(path.trim_start_matches('/'))) {
            Ok(b) => (StatusCode::OK, [(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "max-age=3600")], b).into_response(),
            Err(_) => not_found(),
        },
        "/" => {
            let v = q.get("view").cloned().unwrap_or_default();
            let html = |r: String| {
                let r = if crate::PUBLIC_BUILD {
                    r.replacen("<head>", &format!(r#"<head><meta name="csl-session" content="{}">"#, if v == "overlay" { "" } else { &s.control_token }), 1)
                } else { r };
                (StatusCode::OK, [(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL,"no-store"), (header::CONTENT_SECURITY_POLICY,"frame-ancestors 'self'")], r).into_response()
            };
            if v == "ctl" || v == "galert" {
                // v15.5.0: jendela tombol dan alert memakai halaman mungil sendiri (bukan index.html penuh) -> proses tampilannya jauh lebih ringan
                let mut m = s.mini_html.lock().unwrap();
                if !m.contains_key(&v) {
                    match std::fs::read_to_string(s.appdir.join(format!("{}.html", v))) {
                        Ok(t) => {
                            m.insert(v.clone(), t);
                        }
                        Err(_) => return not_found(),
                    }
                }
                return html(m[&v].clone());
            }
            let mut ih = s.index_html.lock().unwrap();
            if ih.is_none() {
                match std::fs::read_to_string(s.appdir.join("index.html")) {
                    Ok(t) => *ih = Some(t), // dibaca sekali saja
                    Err(_) => return not_found(),
                }
            }
            let source = ih.as_deref().unwrap();
            let mut h = if matches!(v.as_str(), "" | "dock" | "overlay") {
                match source.split_once("<!-- admin-views:start -->")
                    .and_then(|(live, rest)| rest.split_once("<!-- admin-views:end -->")
                        .map(|(_, scripts)| (live, scripts))) {
                    Some((live, scripts)) => [live, scripts].concat(),
                    None => source.to_owned(),
                }
            } else {
                source.to_owned()
            };
            drop(ih);
            let empty = |k: &str| q.get(k).map(|x| x.is_empty()).unwrap_or(true);
            if v != "overlay" && empty("locked") && empty("preview") {
                h = h.replacen("<body class=\"dock p-polos\">", "<body class=\"dock p-polos th-spatial\">", 1); // tema satu-satunya: Spatial UI
            } else if v == "dock" && !empty("locked") && empty("preview") {
                // Tahap 3 (perbaikan kedipan Chat Dock): jendela Chat Dock transparan; selama menunggu pengaturan dari server, JANGAN tampilkan
                // panel "Memuat..." yang buram. Kelas boot0 membuat latar transparan dan menyembunyikan #boot sampai app.js memasang kelas aslinya
                // (className diganti utuh saat pengaturan tiba, jadi boot0 hilang sendiri). Pesan galat dari bootFail() tetap muncul (style inline menang).
                h = h.replacen("<body class=\"dock p-polos\">", "<body class=\"dock p-polos boot0\">", 1);
                h = h.replacen("</head>", "<style>html body.boot0.dock{background:transparent}body.boot0 #boot{display:none}</style></head>", 1);
            }
            html(h)
        }
        _ => not_found(),
    }
}

fn pf_ok(v: Option<&Value>) -> Option<String> {
    let p = vstr(v);
    if PF4.contains(&p.as_str()) { Some(p) } else { None }
}
fn id_s(v: Option<&Value>) -> Value {
    json!(if truthy(v) { vstr(v) } else { String::new() })
}

async fn post(s: &S, path: &str, q: &HashMap<String, String>, bytes: Bytes) -> Option<Response> {
    // json(): balasan JSON; kalau isi rusak -> {error}
    macro_rules! json_h {
        ($b:ident, $body:block) => {{
            let $b = match parse(&bytes) {
                Some(v) => v,
                None => return Some(jr(json!({"error": "Unexpected end of JSON input"}))),
            };
            let out: Value = $body;
            return Some(jr(out));
        }};
    }
    // body(): balasan 'ok'; isi rusak -> callback dilewati
    macro_rules! body_h {
        ($b:ident, $body:block) => {{
            if let Some($b) = parse(&bytes) {
                $body
            }
            return Some(ok());
        }};
    }
    match path {
        "/port-set" => json_h!(b, {
            let p = g(&b, "port").and_then(to_num).unwrap_or(f64::NAN);
            if !(p.fract() == 0.0 && p >= 1024.0 && p <= 65535.0) {
                json!({"error": "Port harus angka bulat antara 1024 dan 65535."})
            } else {
                let p = p as u16;
                let cur = s.st.lock().unwrap().port;
                let mut err: Option<String> = None;
                if p != cur {
                    if let Some((_, n)) = AVOID.iter().find(|(x, _)| *x == p) {
                        err = Some(format!("localhost:{} telah digunakan oleh {}. Pilih port lain (tombol Hindari menampilkan daftarnya).", p, n));
                    } else if std::net::TcpListener::bind(("0.0.0.0", p)).is_err() {
                        err = Some(format!("localhost:{} telah digunakan oleh program lain. Pilih port lain.", p));
                    }
                }
                match err {
                    Some(e) => json!({"error": e}),
                    None => {
                        let mut st = s.st.lock().unwrap();
                        st.cfg.insert("port".into(), json!(p));
                        let _ = std::fs::write(s.cf(), pretty1(&Value::Object(st.cfg.clone())));
                        json!({"ok": true, "restart": p != cur})
                    }
                }
            }
        }),
        "/export-css" => json_h!(b, {
            let re = regex::Regex::new(r#"[\\/:*?"<>|]+"#).unwrap();
            let raw = if truthy(g(&b, "name")) { vstr(g(&b, "name")) } else { "gaya-overlay".into() };
            let n: String = re.replace_all(&raw, "-").chars().take(80).collect();
            let n = if n.is_empty() { "gaya-overlay".to_string() } else { n };
            let css: String = vstr(g(&b, "css")).chars().take(400_000).collect();
            s.bridge.ask("saveCss", vec![json!(n), json!(css)], json!({"canceled": true})).await
        }),
        "/platform" => json_h!(b, {
            match pf_ok(g(&b, "platform")) {
                None => json!({"error": "platform tidak dikenal"}),
                Some(p) => {
                    let on = truthy(g(&b, "on"));
                    let (changed, en) = {
                        let mut st = s.st.lock().unwrap();
                        let was = st.cfg.get(&p).cloned().filter(|x| truthy(Some(x)));
                        st.cfg.entry("enabled").or_insert(json!({}))[&p] = json!(on);
                        if let (true, Some(Value::String(u))) = (on, g(&b, "user")) {
                            if !u.trim().is_empty() {
                                st.cfg.insert(p.clone(), json!(u.trim()));
                            }
                        }
                        let ch = was.is_some() && st.cfg.get(&p) != was.as_ref();
                        (ch, st.cfg["enabled"].clone())
                    };
                    if changed {
                        s.cmd("clear"); // v15.6.6: pindah akun/live = isi chat direset
                    }
                    {
                        let st = s.st.lock().unwrap();
                        s.save_cfg(&st);
                    }
                    if (changed || !on) && matches!(p.as_str(), "youtube" | "twitch") {
                        crate::official::clear_sender(s, &p);
                    }
                    match p.as_str() {
                        "youtube" => conn::start_yt(s),
                        "tiktok" => conn::start_tt(s),
                        "twitch" => conn::start_tw(s),
                        _ => conn::start_kk(s),
                    }
                    s.emit("cfg", json!({"enabled": en}));
                    json!({"ok": true, "enabled": en})
                }
            }
        }),
        // chat contoh dari Dashboard: hanya ditampilkan di tujuannya, tidak masuk riwayat dan tidak masuk statistik
        "/sample" => body_h!(b, {
            if let Some(m) = g(&b, "m").filter(|m| m.is_object()) {
                let p = vstr(m.get("p"));
                let target = vstr(g(&b, "target"));
                if PF4.contains(&p.as_str()) && s.is_en(&p) && (target == "dock" || target == "overlay") {
                    let mut m = m.clone();
                    let id = {
                        let mut st = s.st.lock().unwrap();
                        st.seq += 1;
                        st.seq
                    };
                    m["t"] = json!(now_ms());
                    m["id"] = json!(id);
                    m["sample"] = json!(true);
                    m["target"] = json!(target);
                    s.emit("msg", m);
                }
            }
        }),
        "/sample-clear" => body_h!(_b, {
            s.emit("sampleclear", json!({}));
        }),
        // alert hadiah TikTok: dock meneruskan datanya, cangkang memunculkannya di jendela alert
        "/galert" => body_h!(b, {
            match g(&b, "m").filter(|m| m.is_object()) {
                None => s.note_log("alert: server menerima alert tapi tidak diteruskan (data kosong atau hook alert tidak ada)"),
                Some(m) => {
                    let t = |v: Option<&Value>, n: usize| -> String { match v { Some(Value::String(x)) => x.chars().take(n).collect(), _ => String::new() } };
                    let cl = |v: Option<&Value>, d: f64, lo: f64, hi: f64| -> Value { num(num_or(v, d).max(lo).min(hi)) };
                    let img = vstr(m.get("img"));
                    let img_ok = regex::Regex::new(r"(?i)^https?://").unwrap().is_match(&img);
                    s.bridge.fire("galert", vec![json!({
                        "kind": "gift", "name": t(m.get("name"), 60), "gift": t(m.get("gift"), 60),
                        "n": cl(m.get("n"), 1.0, 1.0, 99999.0), "coins": num(jround(num_or(m.get("coins"), 0.0)).max(0.0).min(1e9)),
                        "others": cl(m.get("others"), 0.0, 0.0, 99999.0), "img": if img_ok { t(m.get("img"), 500) } else { String::new() },
                        "t": num_or(m.get("t"), now_ms() as f64) as i64, "dur": cl(m.get("dur"), 6.0, 2.0, 60.0), "max": cl(m.get("max"), 3.0, 1.0, 10.0),
                        "size": cl(m.get("size"), 100.0, 50.0, 200.0), "order": if vstr(m.get("order")) == "top" { "top" } else { "bottom" }})]);
                }
            }
        }),
        "/analytics-new" => body_h!(_b, {
            s.stats_do(|st| st.end());
            s.sync_since();
        }),
        "/analytics-del" => body_h!(b, {
            let id = vstr(g(&b, "id"));
            s.stats_do(|st| st.remove(&id));
        }),
        "/restart" => body_h!(_b, {
            let s2 = s.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                s2.bridge.fire("relaunch", vec![]);
            });
        }),
        // Kirim PARALEL: platform yang lambat (mis. membuka tab, timeout 9 dtk) tidak menahan platform lain.
        "/official/authorize" if crate::PUBLIC_BUILD => json_h!(b,{
            match crate::official::authorize_sender(s,b["platform"].as_str().unwrap_or("")) {
                Ok(()) => json!({"ok":true}), Err(e) => json!({"error":e})
            }
        }),
        "/official/disconnect" if crate::PUBLIC_BUILD => json_h!(b,{
            match crate::official::disconnect(s,b["platform"].as_str().unwrap_or("")).await { Ok(())=>json!({"ok":true}), Err(e)=>json!({"error":e}) }
        }),
        "/youtube/interaction" if crate::PUBLIC_BUILD => json_h!(b,{ crate::official::interaction::run(s,&b).await }),
        "/send" if crate::PUBLIC_BUILD => json_h!(b,{ crate::official::send(s,&b).await }),
        "/send" => json_h!(b, {
            let text: String = vstr(g(&b, "text")).chars().take(190).collect();
            let mut ts: Vec<String> = vec![];
            for t in g(&b, "targets").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
                let t = vstr(Some(&t));
                if PF4.contains(&t.as_str()) && !ts.contains(&t) {
                    ts.push(t);
                }
            }
            let rs = futures_util::future::join_all(ts.iter().map(|t| ext::ext_send(s, t, &text))).await;
            let mut out = Map::new();
            for (t, r) in ts.into_iter().zip(rs) {
                out.insert(t, json!(r));
            }
            Value::Object(out)
        }),
        "/update-check" => json_h!(_b, {
            json!({"status": s.bridge.ask("checkUpdate", vec![], json!("error")).await})
        }),
        "/win" => body_h!(b, {
            s.bridge.fire("winCtl", vec![g(&b, "which").cloned().unwrap_or(Value::Null), g(&b, "act").cloned().unwrap_or(Value::Null)]);
        }),
        "/draft" => body_h!(b, {
            s.emit("draft", b);
        }),
        "/draft-clear" => body_h!(_b, {
            s.emit("draftclear", json!({}));
        }),
        "/hotkeys" => json_h!(b, {
            let hk = g(&b, "hotkeys").cloned().unwrap_or(Value::Null);
            let snap = {
                let mut st = s.st.lock().unwrap();
                st.settings["global"]["hotkeys"] = hk.clone();
                s.save_settings(&st);
                st.settings.clone()
            };
            s.emit("settings", snap);
            s.bridge.ask("setHotkeys", vec![if truthy(Some(&hk)) { hk } else { json!({}) }], json!({})).await
        }),
        #[cfg(feature = "legacy-fixtures")]
        "/templates-restore" => body_h!(_b, {
            let seeds: Vec<Value> = serde_json::from_str(SEEDS_JSON).unwrap_or_default();
            let snap = {
                let mut st = s.st.lock().unwrap();
                let mine = st.settings["global"].get("templates").and_then(|x| x.as_array()).cloned().unwrap_or_default();
                let mut all: Vec<Value> = seeds.into_iter().filter(|x| !mine.iter().any(|t| t.get("id") == x.get("id"))).collect();
                all.extend(mine);
                st.settings["global"]["templates"] = Value::Array(all);
                s.save_settings(&st);
                st.settings.clone()
            };
            s.emit("settings", snap);
        }),
        "/send-set" => body_h!(b, { s.set_global(&json!({"sendOn": matches!(g(&b, "on"), Some(Value::Bool(true)))})) }), // v15.3.2: bawaan MATI
        "/autoconn-set" => body_h!(b, { s.set_global(&json!({"autoConn": matches!(g(&b, "on"), Some(Value::Bool(true)))})) }),
        "/autoopen-set" => body_h!(b, { s.set_global(&json!({"autoOpen": !matches!(g(&b, "on"), Some(Value::Bool(false)))})) }),
        "/donate-docks" => json_h!(b, {
            match clean_docks(g(&b, "docks").unwrap_or(&Value::Null)) {
                Err(e) => json!({"error": e}),
                Ok(docks) => {
                    s.set_global(&json!({"donateDocks": docks}));
                    // v1.1.10: hotkey milik Browser Dock yang dihapus ikut dibuang
                    let ids: Vec<String> = docks.iter().map(|d| vstr(d.get("id"))).collect();
                    let mut hk = s.global().get("hotkeys").filter(|x| x.is_object()).cloned().unwrap_or(json!({}));
                    let re = regex::Regex::new(r"^dock:([^:]+):").unwrap();
                    let dead: Vec<String> = hk.as_object().unwrap().keys().filter(|k| re.captures(k).map(|m| !ids.contains(&m[1].to_string())).unwrap_or(false)).cloned().collect();
                    if !dead.is_empty() {
                        for k in dead {
                            hk.as_object_mut().unwrap().remove(&k);
                        }
                        s.set_global(&json!({"hotkeys": hk.clone()}));
                        let s2 = s.clone();
                        tokio::spawn(async move {
                            s2.bridge.ask("setHotkeys", vec![hk], json!({})).await;
                        });
                    }
                    json!({"ok": true, "docks": docks})
                }
            }
        }),
        "/donate" => json_h!(b, {
            let act = vstr(g(&b, "act"));
            let r = s.bridge.ask("donate", vec![json!(act), id_s(g(&b, "id"))], json!({"error": "tidak tersedia"})).await;
            if truthy(Some(&r)) { r } else { json!({"ok": true}) }
        }),
        // v1.1.9: mata per jendela. ?t=chat (atau tanpa t) = Chat Dock (kunci global `protect`); ?t=<id> = satu Browser Dock (peta global `dockProtect`)
        "/protect-toggle" => body_h!(_b, {
            let t = q.get("t").filter(|x| !x.is_empty()).cloned().unwrap_or_else(|| "chat".into());
            let gl = s.global();
            if t == "chat" {
                s.set_global(&json!({"protect": matches!(gl.get("protect"), Some(Value::Bool(false)))}));
            } else {
                let mut m = gl.get("dockProtect").filter(|x| x.is_object()).cloned().unwrap_or(json!({}));
                let cur = matches!(m.get(&t), Some(Value::Bool(false)));
                m[&t] = json!(cur);
                s.set_global(&json!({"dockProtect": m}));
            }
        }),
        "/shape" => body_h!(b, {
            let rects = g(&b, "rects").filter(|x| x.is_array()).cloned().unwrap_or(json!([]));
            let list = g(&b, "list").filter(|x| x.is_object()).cloned().unwrap_or(Value::Null);
            s.bridge.fire("shape", vec![rects, list]);
        }),
        "/ready" => body_h!(_b, { s.auto_start() }),
        "/log" => body_h!(b, { s.note_log(&vstr(g(&b, "msg"))) }),
        "/drag" => body_h!(b, { s.bridge.fire("drag", vec![json!(truthy(g(&b, "on"))), id_s(g(&b, "id"))]) }),
        "/resize" => body_h!(b, { s.bridge.fire("resize", vec![json!(truthy(g(&b, "on"))), id_s(g(&b, "edge")), id_s(g(&b, "id"))]) }), // v15.6.1
        "/lock" => body_h!(b, { s.bridge.fire("lock", vec![json!(truthy(g(&b, "on"))), id_s(g(&b, "id"))]) }),
        "/chat-focus" => body_h!(b, { s.bridge.fire("chatFocus", vec![json!(truthy(g(&b, "on")))]) }), // v15.6.0
        "/settings-window" => body_h!(_b, { s.bridge.fire("openSettings", vec![]) }),
        "/open" => json_h!(b, {
            let what = vstr(g(&b, "what"));
            #[cfg(feature = "legacy-fixtures")]
            let id = vstr(g(&b, "id"));
            match what.as_str() {
                "chat" => {
                    s.bridge.fire("openChat", vec![]);
                    json!({"ok": true})
                }
                "ext" if !crate::PUBLIC_BUILD => {
                    s.bridge.fire("open", vec![json!("ext")]);
                    json!({"ok": true})
                }
                #[cfg(feature = "legacy-fixtures")]
                "tpladd" => {
                    let u = format!("/?view=tpladd{}", if id.is_empty() { String::new() } else { format!("&id={}", enc(&id)) });
                    s.bridge.fire("window", vec![json!(u), json!({"width": 980, "height": 600, "title": "Gaya baru"})]);
                    json!({"ok": true})
                }
                #[cfg(feature = "legacy-fixtures")]
                "templates" => {
                    s.bridge.fire("window", vec![json!("/?view=tpl"), json!({"width": 980, "height": 820, "title": "Kelola gaya overlay"})]);
                    json!({"ok": true})
                }
                "report" => {
                    s.bridge.fire("openReport", vec![]);
                    json!({"ok": true})
                }
                "preview" => {
                    s.bridge.fire("window", vec![json!("/?view=overlay&preview=1"), json!({"width": 480, "height": 760, "title": "Pratinjau overlay OBS"})]);
                    json!({"ok": true})
                }
                "youtube" | "tiktok" | "twitch" | "kick" => {
                    let e = if crate::PUBLIC_BUILD { String::new() } else { s.ext_url(&what) };
                    let u2 = if e.is_empty() { s.chat_url(&what) } else { e };
                    if u2.is_empty() {
                        let nm = match what.as_str() { "youtube" => "YouTube", "tiktok" => "TikTok", "twitch" => "Twitch", _ => "Kick" };
                        json!({"error": format!("Isi username {} dulu di Koneksi.", nm)})
                    } else {
                        s.bridge.fire("open", vec![json!(u2)]);
                        json!({"ok": true})
                    }
                }
                _ => json!({"error": "tidak dikenal"}),
            }
        }),
        "/obs-add" => json_h!(b, {
            let port = s.st.lock().unwrap().port;
            let p = num_or(g(&b, "port"), 4455.0) as u16;
            let password = g(&b,"password").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| vstr(s.global().get("obsPass")));
            match ext::obs_add(&password, p, num_or(g(&b, "width"), 0.0) as i64, num_or(g(&b, "height"), 0.0) as i64, &format!("http://localhost:{}/?view=overlay", port)).await {
                Ok(_) => json!({"ok": true}),
                Err(e) => json!({"error": e}),
            }
        }),
        "/settings" => body_h!(b, {
            let view = vstr(g(&b, "view"));
            let values = g(&b, "values").cloned().unwrap_or(Value::Null);
            let (snap, gl) = {
                let mut st = s.st.lock().unwrap();
                if view == "global" {
                    let mut m = st.settings["global"].as_object().cloned().unwrap_or_default();
                    if let Some(vo) = values.as_object() {
                        for (k, x) in vo {
                            m.insert(k.clone(), x.clone());
                        }
                    }
                    st.settings["global"] = Value::Object(m);
                    public_settings(&mut st.settings["global"]);
                } else {
                    st.settings[&view] = values;
                }
                s.save_settings(&st);
                (st.settings.clone(), st.settings["global"].clone())
            };
            s.emit("settings", snap);
            if view == "global" {
                s.hook_protect(&gl);
                s.bridge.fire("global", vec![gl]);
            }
        }),
        "/connect" => body_h!(b, {
            let f = |k: &str| vstr(g(&b, k));
            let room: String = f("kickRoom").chars().filter(|c| c.is_ascii_digit()).collect();
            let chg = {
                let st = s.st.lock().unwrap();
                let c = |k: &str| vstr(st.cfg.get(k));
                c("youtube") != f("youtube") || c("tiktok") != f("tiktok") || c("twitch") != f("twitch") || c("kick") != f("kick") || c("kickRoom") != room
            };
            for p in ["youtube", "twitch"] {
                let changed = vstr(s.st.lock().unwrap().cfg.get(p)) != f(p);
                if changed { crate::official::clear_sender(s, p); }
            }
            if chg {
                s.cmd("clear"); // v15.6.6: pindah dari live A ke live B = isi chat direset semua
            }
            {
                let mut st = s.st.lock().unwrap();
                for k in ["youtube", "tiktok", "twitch", "kick"] {
                    st.cfg.insert(k.into(), json!(f(k)));
                }
                st.cfg.insert("kickRoom".into(), json!(room));
                s.save_cfg(&st);
            }
            conn::start_yt(s);
            conn::start_tt(s);
            conn::start_tw(s);
            conn::start_kk(s);
            if !crate::PUBLIC_BUILD {
            // Hubungkan ditekan: kalau platform sudah "terhubung" sebelum status berubah lagi, tetap pastikan halaman chat-nya terbuka.
            let s2 = s.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(4)).await;
                for p in PF4 {
                    let on = s2.st.lock().unwrap().status.get(p).and_then(|x| x.as_str()) == Some("terhubung");
                    if on {
                        s2.auto_open(p);
                    }
                }
            });
            }
        }),
        "/disconnect" => body_h!(_b, { conn::stop_all(s) }),
        "/test" => body_h!(_b, {
            let list: Vec<Value> = test_messages();
            for (i, m) in list.into_iter().enumerate() {
                let s2 = s.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(i as u64 * 400)).await;
                    s2.push(m);
                });
            }
        }),
        _ => None,
    }
}

fn test_messages() -> Vec<Value> {
    // [platform, nama, teks, tambahan]
    let rows: Vec<(&str, &str, Option<&str>, Value)> = vec![
        ("tiktok", "dewi.anggraini", Some("kak main game apa hari ini?"), json!({})),
        ("youtube", "Budi Santoso", Some("mantap bang, gas terus!"), json!({})),
        ("youtube", "Nightbot", Some("Jangan lupa subscribe dan follow ya!"), json!({})),
        ("youtube", "Andi Pratama", Some("selamat datang semuanya"), json!({"mod": true})),
        ("tiktok", "rizkyy_", Some("seru banget live-nya!!"), json!({})),
        ("youtube", "Sinta_Rahma", Some("Terima kasih banyak kak, semangat terus!"), json!({"sc": {"amount": "Rp50.000", "color": "#ffca28"}})),
        ("tiktok", "rizkyy_", None, json!({"kind": "join"})),
        ("tiktok", "Budi", None, json!({"kind": "gift", "gift": "Rose", "n": 5, "coins": 5})),
        ("tiktok", "dewi.anggraini", None, json!({"kind": "follow"})),
        ("tiktok", "Sinta_Rahma", None, json!({"kind": "like", "others": 3, "n": 48})),
        ("tiktok", "Andi", None, json!({"kind": "share"})),
        ("tiktok", "Rina", None, json!({"kind": "sub"})),
        ("twitch", "gamer_jaya", Some("gas terus bang Kappa"), json!({"emo": [[19, 24, "https://static-cdn.jtvnw.net/emoticons/v2/25/default/dark/2.0"]], "vip": true})),
        ("twitch", "Rina_K", Some("nonton dari tadi, seru!"), json!({"member": true})),
        ("twitch", "BudiBits", Some("mantap kontennya"), json!({"sc": {"amount": "500 bits", "color": "#9c3ee8", "bits": 500}})),
        ("twitch", "Joko", None, json!({"kind": "sub", "plan": "1000", "months": 12, "text": "makasih bang!"})),
        ("twitch", "Sari", None, json!({"kind": "gift", "n": 5, "plan": "1000"})),
        ("twitch", "StreamerBesar", None, json!({"kind": "raid", "n": 120})),
        ("twitch", "Mod1", Some("Giveaway mulai jam 8 malam!"), json!({"kind": "announce"})),
        ("kick", "kick_fans", Some("halo semuanya dari Kick!"), json!({"owner": false, "mod": true})),
        ("kick", "Dimas", Some("sini kak, GG"), json!({"member": true})),
        ("kick", "Putri", Some("semangat live-nya"), json!({"sc": {"amount": "100 Kicks", "color": "#53fc18", "kicks": 100}})),
        ("kick", "Andre", None, json!({"kind": "follow"})),
        ("kick", "Wulan", None, json!({"kind": "sub", "months": 3})),
        ("kick", "Bayu", None, json!({"kind": "gift", "n": 3})),
        ("kick", "Tono", None, json!({"kind": "raid", "n": 80})),
        ("kick", "Lia", None, json!({"kind": "reward", "title": "Pilih lagu", "text": "Dewa 19 - Pupus"})),
    ];
    rows.into_iter()
        .map(|(p, name, text, x)| {
            let mut m = json!({"p": p, "name": name, "test": true});
            if let Some(t) = text {
                m["text"] = json!(t);
            }
            if let Some(o) = x.as_object() {
                for (k, v) in o {
                    m[k] = v.clone();
                }
            }
            m
        })
        .collect()
}

impl Srv {
    /// Sambungkan otomatis hanya kalau pengaturan "Sambung otomatis saat aplikasi dibuka" nyala. Dipanggil 12 dtk setelah siap atau lewat /ready.
    pub fn auto_start(self: &S) {
        if crate::PUBLIC_BUILD { return; }
        {
            let mut st = self.st.lock().unwrap();
            if st.auto_started {
                return;
            }
            st.auto_started = true;
        }
        // v1.1.0: bawaan TIDAK menyambung sendiri saat aplikasi dibuka
        if !matches!(self.global().get("autoConn"), Some(Value::Bool(true))) {
            for p in PF4 {
                let en = self.is_en(p);
                self.set_status(p, if en { "terputus" } else { "nonaktif" });
            }
            return;
        }
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(2500)).await;
            conn::start_yt(&me);
            tokio::time::sleep(Duration::from_millis(600)).await;
            conn::start_tt(&me);
            tokio::time::sleep(Duration::from_millis(400)).await;
            conn::start_tw(&me);
            tokio::time::sleep(Duration::from_millis(400)).await;
            conn::start_kk(&me);
        });
    }
}

#[cfg(all(test, not(feature = "legacy-fixtures")))]
#[tokio::test]
async fn rejected_callback_redirects_without_credentials() {
    let dir = std::env::temp_dir().join(format!("csl-callback-{}", rand::random::<u64>()));
    std::fs::create_dir(&dir).unwrap();
    let s = Srv::new(dir.clone(), dir.clone(), crate::bridge::Bridge::new());
    let port = s.st.lock().unwrap().port;
    let req = Request::builder()
        .uri("/official/callback/youtube?state=fake&code=fake")
        .header(header::HOST, format!("127.0.0.1:{port}"))
        .body(Body::empty()).unwrap();
    let result = handler(State(s), req).await;
    assert_eq!(result.status(), StatusCode::SEE_OTHER);
    assert_eq!(result.headers()[header::LOCATION], "/official/rejected");
    assert_eq!(result.headers()[header::REFERRER_POLICY], "no-referrer");
    assert_eq!(result.headers()[header::CACHE_CONTROL], "no-store");
    let _ = std::fs::remove_dir(&dir);
}
