// Server lokal ChatStream Labs: keadaan, SSE, pengaturan, dan penghubung konektor. Port dari src/server.js (bagian keadaan + emit).
use crate::bridge::Bridge;
use crate::stats::Stats;
use crate::util::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::AbortHandle;

pub const PF4: [&str; 4] = ["youtube", "tiktok", "twitch", "kick"];

#[cfg(feature = "legacy-fixtures")]
pub const SEEDS_JSON: &str = include_str!("../../../src/seeds.json");
const BOTS: [&str; 16] = ["nightbot", "streamelements", "streamlabs", "moobot", "fossabot", "wizebot", "soundalerts", "restreambot", "botrix", "sery_bot", "pretzelrocks", "coebot", "deepbot", "phantombot", "ankhbot", "vivbot"];
pub const AVOID: [(u16, &str); 14] = [
    (3306, "MySQL"), (3389, "Remote Desktop Windows"), (4200, "Angular"), (4455, "OBS WebSocket (dipakai tombol Tambahkan overlay ke OBS)"), (5000, "Flask / AirPlay"),
    (5173, "Vite"), (5432, "PostgreSQL"), (5500, "Live Server VS Code"), (5900, "VNC"), (6379, "Redis"), (8000, "server web lokal"), (8080, "server web / proxy"),
    (8888, "Jupyter"), (27017, "MongoDB"),
];
const MSG_BATCH_MS: u64 = 25;
const JOIN_KEEP: i64 = 30;

pub fn pidx(p: &str) -> usize {
    PF4.iter().position(|x| *x == p).unwrap_or(0)
}

pub struct ExtConn {
    pub id: u64,
    pub tx: UnboundedSender<String>,
    pub platform: String,
    pub bg: bool,
    pub page: String,
    pub key: String,
}

pub struct St {
    pub cfg: Map<String, Value>,
    pub settings: Value,
    pub port: u16,
    pub history: Vec<Value>,
    pub join_n: i64,
    pub seq: u64,
    pub status: Map<String, Value>,
    pub viewers: Map<String, Value>,
    pub likes_tt: Option<f64>,
    pub likes_timer: bool,
    pub since_last: Option<i64>,
    pub stats: Stats,
    pub yt_live: String,
    pub app_ver: String,
    pub dash: Value,
    pub gen: [u64; 4],
    pub tasks: [Option<AbortHandle>; 4],
    pub vpoll: [Option<AbortHandle>; 4],
    pub ext: Vec<ExtConn>,
    pub pending_ext: HashMap<String, tokio::sync::oneshot::Sender<Value>>,
    pub last_open: HashMap<String, i64>,
    pub opening: HashMap<String, Vec<tokio::sync::oneshot::Sender<String>>>,
    pub kick_cache: Map<String, Value>,
    pub auto_started: bool,
    pub next_ext: u64,
    pub ext_src_ok: bool,
}

pub struct Hub {
    pub clients: Vec<(u64, UnboundedSender<String>)>,
    pub pend: String,
    pub pend_gen: u64,
    pub next: u64,
}

pub struct Srv {
    pub st: Mutex<St>,
    pub hub: Mutex<Hub>,
    pub http: reqwest::Client,
    pub bridge: Arc<Bridge>,
    pub base: PathBuf,
    pub appdir: PathBuf,
    pub official: crate::official::Official,
    pub control_token: String,
    pub index_html: Mutex<Option<String>>,
    pub mini_html: Mutex<HashMap<String, String>>,
    pub gate: Mutex<()>,
}
pub type S = Arc<Srv>;

pub fn read_json(f: &std::path::Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok()
}
pub fn pretty1(v: &Value) -> String {
    // JSON.stringify(v,null,1)
    use serde::Serialize;
    let mut buf = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    if v.serialize(&mut ser).is_err() {
        return v.to_string();
    }
    String::from_utf8(buf).unwrap_or_default()
}
fn to_base36(mut n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    let d = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut s = vec![];
    while n > 0 {
        s.push(d[(n % 36) as usize]);
        n /= 36;
    }
    s.reverse();
    String::from_utf8(s).unwrap()
}

/// URL widget Browser Dock: kosong = '' (diam), hanya http/https yang diterima, selain itu None (ditolak)
pub fn clean_donate_url(u: Option<&Value>) -> Option<String> {
    let v = vstr(u);
    let v = v.trim();
    if v.is_empty() {
        return Some(String::new());
    }
    match url::Url::parse(v) {
        Ok(x) if x.scheme() == "http" || x.scheme() == "https" => Some(x.to_string()),
        _ => None,
    }
}
pub fn clean_docks(a: &Value) -> Result<Vec<Value>, String> {
    let mut out: Vec<Value> = vec![];
    let mut seen: Vec<String> = vec![];
    let n = |v: Option<&Value>, d: i64| -> i64 {
        let x = v.and_then(to_num).map(jround).unwrap_or(f64::NAN);
        if x >= 200.0 && x <= 7680.0 { x as i64 } else { d }
    };
    for d in a.as_array().cloned().unwrap_or_default() {
        if out.len() >= 5 {
            break;
        }
        let raw: String = vstr(d.get("id")).chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').take(24).collect();
        let mut id = raw;
        if id.is_empty() || seen.contains(&id) {
            id = format!("d{}{}", to_base36(now_ms() as u64), out.len());
        }
        seen.push(id.clone());
        let nm: String = vstr(d.get("name")).trim().chars().take(40).collect();
        let name = if nm.is_empty() { format!("Browser Dock {}", out.len() + 1) } else { nm };
        let Some(url) = clean_donate_url(d.get("url")) else {
            return Err(format!("URL \"{}\" tidak valid. Awali dengan http:// atau https://.", name));
        };
        let op = {
            let r = d.get("opacity").and_then(to_num).map(jround).unwrap_or(f64::NAN);
            let r = if r.is_nan() || r == 0.0 { 100.0 } else { r };
            r.max(10.0).min(100.0) as i64
        };
        let dock_op = match d.get("dockOp") {
            Some(v) if !v.is_null() && to_num(v).is_some() => jround(to_num(v).unwrap()).max(0.0).min(100.0) as i64,
            _ => 100,
        };
        out.push(json!({"id": id, "name": name, "url": url, "mute": truthy(d.get("mute")), "fit": !matches!(d.get("fit"), Some(Value::Bool(false))),
            "auto": truthy(d.get("auto")), "opacity": op, "dockOp": dock_op, "refW": n(d.get("refW"), 1280), "refH": n(d.get("refH"), 720)}));
    }
    Ok(out)
}

pub fn public_settings(global: &mut Value) {
    if crate::PUBLIC_BUILD {
        if !global.is_object() { *global = json!({}); }
        for key in ["autoConn", "sendOn", "autoOpen"] { global[key] = json!(false); }
    }
}

pub fn display_settings(s: &Srv, settings: &Value) -> Value {
    let mut copy = settings.clone();
    if crate::PUBLIC_BUILD {
        if let Some(g) = copy["global"].as_object_mut() {
            g.remove("obsPass");
            g.remove("templates");
            g.remove("botNames");
            g.remove("tplSeeded");
            g.insert("sendOn".into(), json!(crate::official::writing(s)));
            g.insert("senders".into(), crate::official::sender_status(s));
        }
    }
    copy
}

impl Srv {
    pub fn new(base: PathBuf, appdir: PathBuf, bridge: Arc<Bridge>) -> S {
        let cf = base.join("config.json");
        let sf = base.join("settings.json");

        let mut cfg: Map<String, Value> = match read_json(&cf) {
            Some(Value::Object(m)) => m,
            _ => serde_json::from_value(json!({"port": 3000, "youtube": "", "tiktok": "", "twitch": "", "kick": "", "kickRoom": ""})).unwrap(),
        };
        // Platform yang dinyalakan (switch di Koneksi). Pertama kali: YouTube & TikTok nyala; Twitch/Kick nyala hanya kalau username-nya sudah pernah diisi.
        {
            let e = cfg.get("enabled").and_then(|x| x.as_object()).cloned().unwrap_or_default();
            let mut en = Map::new();
            for p in PF4 {
                let v = match e.get(p).filter(|x| !x.is_null()) {
                    Some(x) => truthy(Some(x)),
                    None => p == "youtube" || p == "tiktok" || truthy(cfg.get(p)),
                };
                en.insert(p.into(), json!(v));
            }
            cfg.insert("enabled".into(), Value::Object(en));
        }
        let mut settings = match read_json(&sf) {
            Some(v @ Value::Object(_)) => v,
            _ => json!({}),
        };
        for k in ["dock", "overlay", "global"] {
            if !settings.get(k).map(|x| truthy(Some(x))).unwrap_or(false) {
                settings[k] = json!({});
            }
        }
        public_settings(&mut settings["global"]);
        let save = |s: &Value| {
            let _ = std::fs::write(&sf, s.to_string());
        };
        // Keep historical template migration only in the legacy compatibility tests.
        #[cfg(feature = "legacy-fixtures")]
        {
        let seeds: Vec<Value> = serde_json::from_str(SEEDS_JSON).unwrap_or_default();
        if !truthy(settings["global"].get("tplSeeded")) {
            let mine = settings["global"].get("templates").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let mut all = seeds.clone();
            for t in mine {
                if !seeds.iter().any(|x| x.get("id") == t.get("id")) {
                    all.push(t);
                }
            }
            settings["global"]["templates"] = Value::Array(all);
            settings["global"]["tplSeeded"] = json!(true);
            save(&settings);
        }
        {
            let mark = "/* twitch-kick */";
            let mut ch = false;
            if let Some(ts) = settings["global"].get_mut("templates").and_then(|x| x.as_array_mut()) {
                for t in ts.iter_mut() {
                    let Some(sd) = seeds.iter().find(|x| x.get("id") == t.get("id")) else { continue };
                    if vstr(t.get("css")).contains(mark) {
                        continue;
                    }
                    let sdcss = vstr(sd.get("css"));
                    if let Some(i) = sdcss.find(mark) {
                        t["css"] = json!(format!("{}\n{}", vstr(t.get("css")), &sdcss[i..]));
                        ch = true;
                    }
                }
            }
            if ch {
                save(&settings);
            }
        }
        }
        // pindahan dari versi lama (satu URL) ke daftar dock
        if !settings["global"].get("donateDocks").map(|x| x.is_array()).unwrap_or(false) {
            let u = clean_donate_url(settings["global"].get("donateUrl"));
            let docks = match u {
                Some(u) if !u.is_empty() => json!([{"id": "d1", "name": "Browser Dock 1", "url": u, "mute": truthy(settings["global"].get("donateMute")), "refW": 1280, "refH": 720}]),
                _ => json!([]),
            };
            settings["global"]["donateDocks"] = docks;
            save(&settings);
        }
        // v1.0.2: Donate Dock berganti nama jadi Browser Dock (nama buatan sendiri tidak disentuh)
        {
            let re = regex::Regex::new(r"^Donate Dock( \d+)?$").unwrap();
            let mut ch = false;
            if let Some(ds) = settings["global"]["donateDocks"].as_array_mut() {
                for d in ds.iter_mut() {
                    let nm = vstr(d.get("name"));
                    if re.is_match(&nm) {
                        d["name"] = json!(nm.replacen("Donate Dock", "Browser Dock", 1));
                        ch = true;
                    }
                }
            }
            if ch {
                save(&settings);
            }
        }
        let port = cfg.get("port").and_then(to_num).filter(|x| *x != 0.0).unwrap_or(3000.0) as u16;
        let stats = Stats::new(base.join("analytics.json"));
        let kc = match read_json(&base.join("kick-cache.json")) {
            Some(Value::Object(m)) => m,
            _ => Map::new(),
        };
        let mut status = Map::new();
        let mut viewers = Map::new();
        for p in PF4 {
            status.insert(p.into(), json!(if crate::PUBLIC_BUILD { "terputus" } else { "" }));
            viewers.insert(p.into(), Value::Null);
        }
        let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::limited(10)).build().unwrap();
        let st = St {
            cfg, settings, port, history: vec![], join_n: 0, seq: 0, status, viewers, likes_tt: None, likes_timer: false, since_last: None, stats, yt_live: String::new(),
            app_ver: String::new(), dash: json!({"chat": {}, "docks": {}}), gen: [0; 4], tasks: [None, None, None, None], vpoll: [None, None, None, None], ext: vec![],
            pending_ext: HashMap::new(), last_open: HashMap::new(), opening: HashMap::new(), kick_cache: kc,
            auto_started: false, next_ext: 0, ext_src_ok: false,
        };
        Arc::new(Srv {
            st: Mutex::new(st),
            hub: Mutex::new(Hub { clients: vec![], pend: String::new(), pend_gen: 0, next: 0 }),
            http,
            bridge,
            base,
            appdir,
            official: Default::default(),
            control_token: format!("{:032x}", rand::random::<u128>()),
            index_html: Mutex::new(None),
            mini_html: Mutex::new(HashMap::new()),
            gate: Mutex::new(()),
        })
    }

    // ---------- berkas
    pub fn cf(&self) -> PathBuf {
        self.base.join("config.json")
    }
    pub fn save_cfg(&self, st: &St) {
        let _ = std::fs::write(self.cf(), pretty1(&Value::Object(st.cfg.clone())));
    }
    pub fn save_settings(&self, st: &St) {
        let _ = std::fs::write(self.base.join("settings.json"), st.settings.to_string());
    }
    pub fn note_log(&self, msg: &str) {
        use std::io::Write;
        let m: String = msg.chars().take(800).collect();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.base.join("log.txt")) {
            let _ = writeln!(f, "{} {}", iso_now(), m);
        }
    }

    // ---------- SSE
    pub fn flush_pend(&self) {
        let mut h = self.hub.lock().unwrap();
        h.pend_gen += 1;
        if h.pend.is_empty() {
            return;
        }
        let s = std::mem::take(&mut h.pend);
        h.clients.retain(|(_, tx)| tx.send(s.clone()).is_ok());
    }
    pub fn emit(self: &Arc<Self>, ty: &str, data: Value) {
        let data = if ty == "settings" { display_settings(self,&data) } else { data };
        let s = format!("data: {}\n\n", json!({"type": ty, "data": data}));
        if ty == "msg" {
            let mut h = self.hub.lock().unwrap();
            let first = h.pend.is_empty();
            h.pend.push_str(&s);
            if h.pend.len() > 262_144 {
                drop(h);
                self.flush_pend();
            } else if first {
                let g = h.pend_gen;
                drop(h);
                let me = self.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(MSG_BATCH_MS)).await;
                    let cur = me.hub.lock().unwrap().pend_gen;
                    if cur == g {
                        me.flush_pend();
                    }
                });
            }
            return;
        }
        self.flush_pend();
        let mut h = self.hub.lock().unwrap();
        h.clients.retain(|(_, tx)| tx.send(s.clone()).is_ok());
    }

    // ---------- pengaturan dasar
    pub fn is_en(&self, p: &str) -> bool {
        let st = self.st.lock().unwrap();
        is_en_st(&st, p)
    }
    pub fn global(&self) -> Value {
        self.st.lock().unwrap().settings["global"].clone()
    }
    pub fn is_bot(&self, n: &str) -> bool {
        let n = n.to_lowercase();
        let n = n.trim();
        if crate::PUBLIC_BUILD {
            return BOTS.contains(&n.trim_start_matches('@'));
        }
        let st = self.st.lock().unwrap();
        let custom = vstr(st.settings["global"].get("botNames")).to_lowercase();
        BOTS.contains(&n) || custom.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).any(|s| s == n)
    }
    pub fn set_global(self: &Arc<Self>, v: &Value) {
        let (g, prot, doprot) = {
            let mut st = self.st.lock().unwrap();
            if let (Some(go), Some(vo)) = (st.settings["global"].as_object_mut(), v.as_object()) {
                for (k, x) in vo {
                    go.insert(k.clone(), x.clone());
                }
            }
            public_settings(&mut st.settings["global"]);
            self.save_settings(&st);
            let g = st.settings["global"].clone();
            (g, st.settings.clone(), v.get("protect").is_some() || v.get("dockProtect").is_some())
        };
        self.emit("settings", prot);
        if doprot {
            self.hook_protect(&g);
        }
        self.bridge.fire("global", vec![g]);
    }
    pub fn hook_protect(&self, g: &Value) {
        let on = !matches!(g.get("protect"), Some(Value::Bool(false)));
        let dp = match g.get("dockProtect") {
            Some(v) if truthy(Some(v)) => v.clone(),
            _ => json!({}),
        };
        self.bridge.fire("protect", vec![json!(on), dp]);
    }
    pub fn cmd(self: &Arc<Self>, name: &str) {
        if name == "clear" {
            let mut st = self.st.lock().unwrap();
            st.history.clear();
            st.join_n = 0;
        }
        self.emit("cmd", json!({"name": name}));
    }

    // ---------- pesan, status, penonton, like
    pub fn push(self: &Arc<Self>, mut m: Value) {
        let kind = truthy(m.get("kind"));
        let bot = if !kind { Some(self.is_bot(&vstr(m.get("name")))) } else { None };
        // gerbang: klien SSE baru tidak boleh menerima pesan yang sama dua kali (di riwayat 'init' dan lewat event)
        let gate = self.gate.lock().unwrap();
        {
            let mut st = self.st.lock().unwrap();
            st.seq += 1;
            m["t"] = json!(now_ms());
            m["id"] = json!(st.seq);
            if let Some(b) = bot {
                m["bot"] = json!(b);
            }
            st.history.push(m.clone());
            if vstr(m.get("kind")) == "join" {
                st.join_n += 1;
                if st.join_n > JOIN_KEEP {
                    if let Some(i) = st.history.iter().position(|x| vstr(x.get("kind")) == "join") {
                        st.history.remove(i);
                        st.join_n -= 1;
                    }
                }
            }
            if st.history.len() > 300 {
                let o = st.history.remove(0);
                if vstr(o.get("kind")) == "join" {
                    st.join_n -= 1;
                }
            }
        }
        self.emit("msg", m.clone());
        drop(gate);
        if vstr(m.get("kind")) != "like" {
            self.stats_do(|s| s.add(&m));
            self.sync_since();
        }
    }
    /// jalankan operasi statistik, lalu jadwalkan simpan 60 dtk lagi kalau perlu
    pub fn stats_do<R>(self: &Arc<Self>, f: impl FnOnce(&mut Stats) -> R) -> R {
        let (r, timer) = {
            let mut st = self.st.lock().unwrap();
            let r = f(&mut st.stats);
            (r, st.stats.needs_timer())
        };
        if timer {
            let me = self.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                me.st.lock().unwrap().stats.flush_if_dirty();
            });
        }
        r
    }
    pub fn sync_since(self: &Arc<Self>) {
        let ch = {
            let mut st = self.st.lock().unwrap();
            let v = st.stats.since();
            if v == st.since_last {
                None
            } else {
                st.since_last = v;
                Some(v)
            }
        };
        if let Some(v) = ch {
            self.emit("since", json!({"since": v}));
        }
    }
    pub fn set_status(self: &Arc<Self>, k: &str, v: &str) {
        let snap = {
            let mut st = self.st.lock().unwrap();
            st.status.insert(k.into(), json!(v));
            Value::Object(st.status.clone())
        };
        eprintln!("[{}] {}", k, v);
        self.emit("status", snap);
        if v == "terhubung" {
            let me = self.clone();
            let k = k.to_string();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                me.auto_open(&k);
            });
        }
    }
    pub fn viewers_tuple(st: &St) -> [Option<i64>; 4] {
        let g = |p: &str| st.viewers.get(p).and_then(|x| x.as_f64()).map(|f| f as i64);
        [g("youtube"), g("tiktok"), g("twitch"), g("kick")]
    }
    pub fn set_viewers(self: &Arc<Self>, k: &str, n: Option<i64>) {
        let snap = {
            let mut st = self.st.lock().unwrap();
            st.viewers.insert(k.into(), n.map(|x| json!(x)).unwrap_or(Value::Null));
            Value::Object(st.viewers.clone())
        };
        if n.is_some() {
            self.stats_do(|s| {
                if !s.active() {
                    // s.tick membutuhkan keempat angka: ambil dari snapshot
                    let g = |p: &str| snap.get(p).and_then(|x| x.as_i64());
                    s.tick(g("youtube"), g("tiktok"), g("twitch"), g("kick"));
                }
            });
        }
        self.emit("viewers", snap);
        self.sync_since();
    }
    pub fn emit_likes(self: &Arc<Self>) {
        let v = {
            let mut st = self.st.lock().unwrap();
            st.likes_timer = false;
            json!({"tiktok": st.likes_tt.map(num).unwrap_or(Value::Null)})
        };
        self.emit("likes", v);
    }
    pub fn set_likes(self: &Arc<Self>, k: &str, n: Option<f64>) {
        if k != "tiktok" {
            return;
        }
        if let Some(x) = n {
            if !(x >= 0.0) {
                return;
            }
        }
        let (sched, now_null) = {
            let mut st = self.st.lock().unwrap();
            if st.likes_tt == n {
                return;
            }
            st.likes_tt = n;
            if n.is_none() {
                (false, true)
            } else if !st.likes_timer {
                st.likes_timer = true;
                (true, false)
            } else {
                (false, false)
            }
        };
        if now_null {
            self.emit_likes();
        } else if sched {
            let me = self.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                me.emit_likes();
            });
        }
    }
}

pub fn is_en_st(st: &St, p: &str) -> bool {
    !matches!(st.cfg.get("enabled").and_then(|e| e.get(p)), Some(Value::Bool(false)))
}
pub fn iso_now() -> String {
    // ISO 8601 UTC seperti Date.toISOString()
    let ms = now_ms();
    let secs = ms.div_euclid(1000);
    let msr = ms.rem_euclid(1000);
    let days = secs.div_euclid(86400);
    let sod = secs.rem_euclid(86400);
    // sipil dari hari (algoritma Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", y, m, d, sod / 3600, (sod % 3600) / 60, sod % 60, msr)
}

/// kata-kata ala backoff() JS
pub fn backoff(n: u32, base: u64) -> u64 {
    (base * 2u64.pow(n.min(2))).min(60_000)
}
