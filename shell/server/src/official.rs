//! Koneksi resmi hanya untuk kanal yang dimiliki akun pemberi izin.
pub mod interaction;
pub mod youtube;
use crate::server::S;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;

type Result<T> = std::result::Result<T, String>;
const YT: &str = "https://www.googleapis.com/youtube/v3";
const TW: &str = "https://api.twitch.tv/helix";

// A production route is selected only when building the installer. Never take a
// relay destination from localhost, a runtime variable or the OAuth callback.
fn relay_url(host: &str) -> Result<String> {
    let labels: Vec<_> = host.split('.').collect();
    if labels.len() != 4 || labels[2..] != ["workers", "dev"]
        || labels[..2].iter().any(|s| s.is_empty() || s.len()>63
            || s.starts_with('-') || s.ends_with('-')
            || !s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')) {
        return Err("Alamat layanan login YouTube tidak valid.".into());
    }
    Ok(format!("https://{host}/token"))
}

fn relay_host() -> &'static str {
    option_env!("CSL_YOUTUBE_OAUTH_HOST").unwrap_or("").trim()
}

mod desktop_secret;

fn local_secret(client: &str) -> Option<String> {
    if !relay_host().is_empty() { return None; }
    if cfg!(test) { return Some("fixture-only".into()); }
    if let Ok(value) = std::env::var("CSL_GOOGLE_DESKTOP_SECRET") {
        if !value.is_empty() { return Some(value); }
    }
    if option_env!("CSL_GOOGLE_CLIENT_ID") != Some(client) { return None; }
    desktop_secret::read(client)
}

fn youtube_ready() -> bool {
    if !relay_host().is_empty() { return relay_url(relay_host()).is_ok(); }
    // Cache only readiness. Re-read the credential at exchange, never cache its value.
    static READY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READY.get_or_init(|| Platform::Youtube.client().is_ok_and(|id| local_secret(&id).is_some()))
}

#[derive(Clone, Copy, PartialEq)]
enum Platform {
    Youtube,
    Twitch,
}
impl Platform {
    fn parse(p: &str) -> Result<Self> {
        match p {
            "youtube" => Ok(Self::Youtube),
            "twitch" => Ok(Self::Twitch),
            _ => Err("Platform ini memakai halaman resmi.".into()),
        }
    }
    fn name(self) -> &'static str {
        if self == Self::Youtube {
            "youtube"
        } else {
            "twitch"
        }
    }
    fn client(self) -> Result<String> {
        let key = if self == Self::Youtube {
            "CSL_GOOGLE_CLIENT_ID"
        } else {
            "CSL_TWITCH_CLIENT_ID"
        };
        let bundled = if self == Self::Youtube {
            option_env!("CSL_GOOGLE_CLIENT_ID")
        } else {
            option_env!("CSL_TWITCH_CLIENT_ID")
        };
        let runtime = std::env::var(key).ok();
        let selected = if self == Self::Youtube && !cfg!(test) && !relay_host().is_empty() {
            // Explicitly empty runtime config disables login in installer smoke tests.
            if runtime.as_deref()==Some("") {None} else {bundled.map(str::to_owned)}
        } else {
            runtime.or_else(|| bundled.map(str::to_owned))
        };
        selected
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                format!(
                    "Login {} belum dikonfigurasi pada build ini. Gunakan halaman resmi.",
                    self.name()
                )
            })
    }
    fn token_url(self) -> &'static str {
        if self == Self::Youtube {
            "https://oauth2.googleapis.com/token"
        } else {
            "https://id.twitch.tv/oauth2/token"
        }
    }
    fn scopes(self, write: bool, send_only: bool) -> &'static str {
        if self == Self::Twitch && send_only {
            return "user:write:chat";
        }
        match (self, write) {
            (Self::Youtube, true) => "https://www.googleapis.com/auth/youtube.force-ssl",
            (Self::Youtube, false) => "https://www.googleapis.com/auth/youtube.readonly",
            (Self::Twitch, true) => "user:read:chat user:write:chat",
            (Self::Twitch, false) => "user:read:chat",
        }
    }
    fn redirect(self, port: u16) -> String {
        format!(
            "http://{}:{port}/official/callback/{}",
            if self == Self::Youtube {
                "127.0.0.1"
            } else {
                "localhost"
            },
            self.name()
        )
    }
}

struct Pending {
    launch: Option<String>,
    target: Option<String>,
    state: String,
    verifier: String,
    write: bool,
    expires: Instant,
    epoch: u64,
}
#[derive(Clone)]
struct Account {
    target: Option<String>,
    protected: Vec<u8>,
    id: String,
    name: String,
    chat: String,
    write: bool,
    expires: Instant,
    epoch: u64,
}
#[derive(Default)]
pub struct Official {
    interactions: interaction::Interactions,
    #[cfg(test)]
    mock_origin: Mutex<Option<String>>,
    slots: Mutex<HashMap<String, Slot>>,
    send_lock: tokio::sync::Mutex<()>,
}
#[derive(Default)]
struct Slot {
    link: Option<youtube::Link>,
    valid_until: Option<Instant>,
    ready: bool,
    epoch: u64,
    pending: Option<Pending>,
    notice: String,
    account: Option<Account>,
    reader: Option<tokio::task::AbortHandle>,
}

#[cfg(windows)]
fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err("Windows gagal membuka penyimpanan token sesi.".into());
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}
#[cfg(not(windows))]
fn protect(_: &[u8], _: bool) -> Result<Vec<u8>> {
    Err("Login resmi tersedia di Windows.".into())
}

// Alamat pengganti hanya dikompilasi untuk tes unit lokal.
fn endpoint(_s: &S, address: impl Into<String>) -> String {
    let address = address.into();
    #[cfg(test)]
    if let Some(origin) = _s.official.mock_origin.lock().unwrap().as_ref() {
        let url = url::Url::parse(&address).unwrap();
        let scheme = if url.scheme() == "wss" { "ws" } else { "http" };
        return format!("{scheme}://{origin}{}", url.path());
    }
    address
}
fn http() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| "Klien HTTPS tidak tersedia.".into())
}
async fn response(request: reqwest::RequestBuilder) -> Result<Value> {
    request_result(request, false).await
}

// Never forward platform descriptions, URLs, codes or other arbitrary fields to the UI.
fn token_error(status: u16, body: &Value) -> String {
    if status==429 {return "Terlalu banyak permintaan login. Coba lagi nanti.".into();}
    if status>=500 {return "Layanan login belum siap atau tidak tersedia. Coba lagi nanti.".into();}
    let detail = match (body["error"].as_str(), body["error_description"].as_str()) {
        (
            Some("invalid_request"),
            Some("client_secret is missing" | "Missing required parameter: client_secret"),
        ) => "Google meminta client_secret aplikasi desktop. Hubungi pengembang.",
        (Some("invalid_grant"), _) => {
            "Kode ditolak (invalid_grant). Mulai lagi dari Izinkan kirim."
        }
        (Some("invalid_client"), _) => "Kredensial aplikasi ditolak (invalid_client).",
        (Some("redirect_uri_mismatch"), _) => {
            "Alamat kembali aplikasi tidak cocok (redirect_uri_mismatch)."
        }
        (Some("invalid_request"), _) => {
            "Permintaan tidak lengkap atau tidak valid (invalid_request)."
        }
        (Some("unauthorized_client"), _) => "Aplikasi belum diizinkan (unauthorized_client).",
        (Some("invalid_scope"), _) => "Izin yang diminta tidak valid (invalid_scope).",
        _ => "Platform menolak kode login.",
    };
    format!("HTTP {status}. {detail}")
}

async fn request_result(request: reqwest::RequestBuilder, token_exchange: bool) -> Result<Value> {
    #[cfg(test)]
    assert_eq!(
        request
            .try_clone()
            .unwrap()
            .build()
            .unwrap()
            .url()
            .host_str(),
        Some("127.0.0.1")
    );
    let r = request
        .send()
        .await
        .map_err(|_| "Koneksi terputus. Hasil permintaan belum diketahui.".to_string())?;
    if !r.status().is_success() {
        if token_exchange {
            let status = r.status().as_u16();
            return Err(token_error(
                status,
                &r.json::<Value>().await.unwrap_or_default(),
            ));
        }
        return Err(format!(
            "Platform menolak permintaan (HTTP {}).",
            r.status().as_u16()
        ));
    }
    if r.status().as_u16()==204 && !token_exchange { return Ok(Value::Null); }
    r.json()
        .await
        .map_err(|_| "Respons platform tidak dapat dibaca.".into())
}
fn field<'a>(value: &'a Value, path: &str) -> Result<&'a str> {
    value
        .pointer(path)
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| "Data akun atau live tidak tersedia.".into())
}
fn access(a: &Account) -> Result<String> {
    if Instant::now() >= a.expires {
        return Err("Sesi berakhir. Sambungkan akun lagi.".into());
    }
    String::from_utf8(protect(&a.protected, false)?).map_err(|_| "Token tidak tersedia.".into())
}
fn check(s: &S, p: Platform, epoch: u64) -> bool {
    s.official
        .slots
        .lock()
        .unwrap()
        .get(p.name())
        .is_some_and(|v| v.epoch == epoch)
}
pub fn update_platform(s: &S, name: &str) {
    if !s.is_en(name) {
        reset(s, name);
        s.set_status(name, "nonaktif");
        publish(s);
        return;
    }
    let active = s
        .official
        .slots
        .lock()
        .unwrap()
        .get(name)
        .is_some_and(|v| v.account.is_some() || v.pending.is_some());
    if !active {
        s.set_status(name, "Mode manual");
    }
}
pub fn may_send(s: &crate::server::Srv, name: &str) -> bool {
    s.official
        .slots
        .lock()
        .unwrap()
        .get(name)
        .is_some_and(|slot| {
            slot.ready
                && slot
                    .valid_until
                    .is_some_and(|deadline| Instant::now() < deadline)
                && slot
                    .account
                    .as_ref()
                    .is_some_and(|a| a.write && a.expires > Instant::now())
        })
}
pub fn writing(s: &crate::server::Srv) -> bool {
    ["youtube", "twitch"].iter().any(|p| may_send(s, p))
}
fn connected(s: &S, p: Platform, a: &Account) {
    let mut slots = s.official.slots.lock().unwrap();
    let Some(slot) = slots.get_mut(p.name()).filter(|v| v.epoch == a.epoch) else {
        return;
    };
    slot.ready = true;
    drop(slots);
    s.set_status(p.name(), &format!("terhubung · {}", a.name));
    publish(s);
}
pub fn clear_sender(s: &S, name: &str) {
    if !crate::PUBLIC_BUILD {
        return;
    }
    reset(s, name);
    publish(s);
}

pub fn reset(s: &S, name: &str) {
    let mut slots = s.official.slots.lock().unwrap();
    let v = slots.entry(name.to_owned()).or_default();
    v.epoch = v.epoch.wrapping_add(1);
    v.ready = false;
    v.valid_until = None;
    v.pending = None;
    v.notice.clear();
    v.account = None;
    if let Some(task) = v.reader.take() {
        task.abort();
    }
}
fn publish(s: &S) {
    let settings = s.st.lock().unwrap().settings.clone();
    s.emit("settings", settings);
}
fn active_target(s: &S, p: Platform) -> Result<String> {
    let st = s.st.lock().unwrap();
    let missing = "Sambungkan live lewat username terlebih dahulu.";
    if st.status.get(p.name()).and_then(Value::as_str) != Some("terhubung") {
        return Err(missing.into());
    }
    match p {
        Platform::Youtube if !st.yt_live.is_empty() => Ok(st.yt_live.clone()),
        Platform::Twitch => st
            .cfg
            .get("twitch")
            .and_then(Value::as_str)
            .and_then(crate::targets::tw_target)
            .ok_or_else(|| missing.into()),
        _ => Err(missing.into()),
    }
}

pub fn sender_status(s: &crate::server::Srv) -> Value {
    let slots = s.official.slots.lock().unwrap();
    let mut result = json!({});
    for p in [Platform::Youtube, Platform::Twitch] {
        let slot = slots.get(p.name());
        let pending = slot
            .and_then(|v| v.pending.as_ref())
            .is_some_and(|v| v.expires > Instant::now());
        let account = slot
            .and_then(|v| v.account.as_ref())
            .filter(|a| a.expires > Instant::now());
        result[p.name()] = json!({
            "configured": p.client().is_ok() && (p!=Platform::Youtube || youtube_ready()),
            "loginHost": if p==Platform::Youtube {relay_host()} else {""},
            "needsSetup": p==Platform::Youtube && p.client().is_ok() && !youtube_ready(),
            "profile": slot.and_then(|v|v.link.as_ref()).map(|l|&l.profile),
            "pending": pending,
            "account": account.map(|a| &a.name),
            "session": account.map(|a| a.epoch.to_string()),
            "notice": slot.map(|v| &v.notice),
        });
    }
    result
}

pub fn authorize_sender(s: &S, name: &str) -> Result<()> {
    let p = Platform::parse(name)?;
    p.client()?;
    if p==Platform::Youtube {
        if s.official.slots.lock().unwrap().get(name).is_some_and(|v|v.link.is_some()) {return Err("Cabut izin akun lama terlebih dahulu.".into());}
        return begin(s,name,true,Some(String::new()));
    }
    begin(s, name, true, Some(active_target(s, p)?))
}

fn begin(s: &S, name: &str, write: bool, target: Option<String>) -> Result<()> {
    let p = Platform::parse(name)?;
    let client = p.client()?;
    if p==Platform::Youtube && !youtube_ready() {
        return Err("Layanan login YouTube belum disiapkan di build ini.".into());
    }
    if !s.is_en(name) {
        return Err("Aktifkan platform di Koneksi terlebih dahulu.".into());
    }
    reset(s, name);
    let state = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
    let launch_key = URL_SAFE_NO_PAD.encode(Sha256::digest(state.as_bytes()));
    let verifier = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let port = s.st.lock().unwrap().port;
    let mut url = url::Url::parse(if p == Platform::Youtube {
        "https://accounts.google.com/o/oauth2/v2/auth"
    } else {
        "https://id.twitch.tv/oauth2/authorize"
    })
    .unwrap();
    if p==Platform::Youtube && target.as_deref()==Some("") {
        url.query_pairs_mut().extend_pairs([("access_type","offline"),("prompt","consent select_account")]);
    }
    url.query_pairs_mut().extend_pairs([
        ("client_id", client.as_str()),
        ("redirect_uri", &p.redirect(port)),
        ("scope", p.scopes(write, target.is_some())),
        ("state", &state),
        ("response_type", "code"),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
    ]);
    {
        let mut slots = s.official.slots.lock().unwrap();
        let v = slots.get_mut(name).unwrap();
        let owner = s.clone();
        let epoch = v.epoch;
        v.reader = Some(
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(300)).await;
                {
                    let mut slots = owner.official.slots.lock().unwrap();
                    let Some(slot) = slots
                        .get_mut(p.name())
                        .filter(|v| v.epoch == epoch && v.pending.is_some())
                    else {
                        return;
                    };
                    slot.pending = None;
                    slot.notice = "Waktu login habis. Coba lagi.".into();
                }
                publish(&owner);
            })
            .abort_handle(),
        );
        v.pending = Some(Pending {
            launch: (p == Platform::Youtube).then(|| url.to_string()),
            target,
            state,
            verifier,
            write,
            expires: Instant::now() + Duration::from_secs(300),
            epoch: v.epoch,
        });
    }

    publish(s);
    let browser = if p == Platform::Youtube {
        format!("http://127.0.0.1:{port}/official/google#{launch_key}")
    } else {
        url.to_string()
    };
    s.bridge.fire("open", vec![json!(browser)]);
    Ok(())
}
pub fn take_launch(s: &S, key: &str) -> Option<String> {
    let mut slots = s.official.slots.lock().unwrap();
    let pending = slots.get_mut("youtube")?.pending.as_mut()?;
    if pending.expires <= Instant::now()
        || key != URL_SAFE_NO_PAD.encode(Sha256::digest(pending.state.as_bytes()))
    {
        return None;
    }
    pending.launch.take()
}

pub async fn callback(s: &S, name: &str, q: &HashMap<String, String>) -> Result<()> {
    let p = Platform::parse(name)?;
    let pending = {
        let mut slots = s.official.slots.lock().unwrap();
        let slot = slots.get_mut(name).ok_or("Login belum dimulai.")?;
        let ok = slot
            .pending
            .as_ref()
            .is_some_and(|v| v.expires > Instant::now() && Some(&v.state) == q.get("state"));
        if !ok {
            return Err("Permintaan login kedaluwarsa atau tidak cocok.".into());
        }
        if let Some(timer) = slot.reader.take() {
            timer.abort();
        }
        slot.pending.take().unwrap()
    };
    let epoch = pending.epoch;
    let result = finish(s, p, pending, q).await;
    if let Err(e) = &result {
        let mut slots = s.official.slots.lock().unwrap();
        if let Some(slot) = slots.get_mut(name).filter(|v| v.epoch == epoch) {
            slot.notice = e.clone();
        }
        drop(slots);
        publish(s);
    }
    result
}
async fn finish(s: &S, p: Platform, pending: Pending, q: &HashMap<String, String>) -> Result<()> {
    let code = q.get("code").ok_or("Login dibatalkan.")?;
    let client = p.client()?;
    let port = s.st.lock().unwrap().port;
    let redirect = p.redirect(port);
    let http = http()?;
    let mut form = vec![
        ("client_id", client.as_str()),
        ("code", code.as_str()),
        ("grant_type", "authorization_code"),
        ("redirect_uri", &redirect),
        ("code_verifier", &pending.verifier),
    ];
    let mut token_url = p.token_url().to_string();
    let secret;
    if p == Platform::Youtube {
        if !relay_host().is_empty() {
            token_url = relay_url(relay_host())?;
            if pending.target.as_deref()==Some("") {token_url=format!("https://{}/session",relay_host());}
        } else {
            secret = local_secret(&client).ok_or("Konfigurasi Google lokal tidak tersedia. Periksa Credential Manager lalu buka ulang CSL.")?;
            form.push(("client_secret", secret.as_str()));
        }
    }
    let started_ms=crate::util::now_ms();
    let requested_at = Instant::now();
    let result = request_result(http.post(endpoint(s, token_url)).form(&form), true)
        .await
        .map_err(|e| format!("Penukaran kode login gagal. {e}"))?;
    let token = field(&result, "/access_token")?;
    let scopes: Vec<&str> = if let Some(arr) = result["scope"].as_array() {
        arr.iter().filter_map(Value::as_str).collect()
    } else {
        result["scope"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .collect()
    };
    if !p
        .scopes(pending.write, pending.target.is_some())
        .split_whitespace()
        .all(|scope| scopes.contains(&scope))
    {
        return Err("Izin yang dipilih belum diberikan.".into());
    }
    if p==Platform::Youtube && pending.target.as_deref()==Some("") {
        return youtube::bind(s,pending.epoch,&result,started_ms).await;
    }
    let (id, name, chat) = if p == Platform::Youtube {
        let chan = response(
            http.get(endpoint(s, format!("{YT}/channels")))
                .bearer_auth(token)
                .query(&[("part", "snippet"), ("mine", "true")]),
        )
        .await
        .map_err(|e| format!("Pemeriksaan kanal YouTube gagal. {e}"))?;
        let id = field(&chan, "/items/0/id")?;
        let name = field(&chan, "/items/0/snippet/title")?;
        let live = response(
            http.get(endpoint(s, format!("{YT}/liveBroadcasts")))
                .bearer_auth(token)
                .query(&[
                    ("part", "id,snippet,status"),
                    ("broadcastStatus", "active"),
                    ("broadcastType", "all"),
                    ("maxResults", "50"),
                ]),
        )
        .await
        .map_err(|e| format!("Pencarian siaran YouTube gagal. {e}"))?;
        let mut active = live["items"].as_array().into_iter().flatten().filter(|v| {
            pending
                .target
                .as_ref()
                .map_or(true, |id| v["id"].as_str() == Some(id.as_str()))
                && v.pointer("/status/lifeCycleStatus") == Some(&json!("live"))
                && v.pointer("/snippet/channelId").and_then(Value::as_str) == Some(id)
        });
        let item = active.next().ok_or(
            "Belum menemukan siaran aktif milik akun ini. Mulai live lalu sambungkan lagi.",
        )?;
        if active.next().is_some() {
            return Err("Ada beberapa siaran aktif. Gunakan halaman resmi untuk memilih.".into());
        }
        (
            id.to_owned(),
            name.to_owned(),
            field(item, "/snippet/liveChatId")?.to_owned(),
        )
    } else {
        let u = response(
            http.get(endpoint(s, format!("{TW}/users")))
                .bearer_auth(token)
                .header("Client-Id", &client),
        )
        .await?;
        if let Some(target) = &pending.target {
            if !field(&u, "/data/0/login")?.eq_ignore_ascii_case(target) {
                return Err("Akun Twitch berbeda dari kanal yang tersambung.".into());
            }
        }
        let id = field(&u, "/data/0/id")?;
        (
            id.to_owned(),
            field(&u, "/data/0/display_name")?.to_owned(),
            id.to_owned(),
        )
    };
    let ttl = result["expires_in"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or("Masa berlaku token tidak tersedia.")?;
    if let Some(target) = &pending.target {
        if active_target(s, p)? != *target {
            return Err("Kanal berubah selama login. Ulangi pemberian izin.".into());
        }
    }
    let account = Account {
        target: pending.target,
        protected: protect(token.as_bytes(), true)?,
        id,
        name,
        chat,
        write: pending.write,
        expires: requested_at + Duration::from_secs(ttl.min(86400)),
        epoch: pending.epoch,
    };
    let valid_until = if p == Platform::Twitch {
        validate_twitch(s, &account, &client, &http).await?
    } else {
        account.expires
    };
    {
        let mut slots = s.official.slots.lock().unwrap();
        let slot = slots.get_mut(p.name()).unwrap();
        if slot.epoch != pending.epoch {
            return Err("Login sudah dibatalkan.".into());
        }
        slot.account = Some(account.clone());
        let owner = s.clone();
        let generation = account.epoch;
        slot.valid_until = Some(valid_until);
        let sender_only = account.target.is_some();
        slot.ready = sender_only;
        slot.reader = Some(
            tokio::spawn(async move {
                let monitor = monitor_session(&owner, p, &account, &client, &http, valid_until);
                let reason = if sender_only {
                    monitor.await
                } else {
                    tokio::select! {
                        reason = monitor => reason,
                        result = read(&owner, p, &account, &client, &http) =>
                            result.err().unwrap_or_else(|| "Live berakhir.".into()),
                    }
                };
                {
                    let mut slots = owner.official.slots.lock().unwrap();
                    let Some(slot) = slots.get_mut(p.name()).filter(|v| v.epoch == generation)
                    else {
                        return;
                    };
                    slot.ready = false;
                    slot.account = None;
                    slot.valid_until = None;
                    slot.notice = reason.clone();
                }
                if !sender_only {
                    owner.set_status(p.name(), &reason);
                }
                publish(&owner);
            })
            .abort_handle(),
        );
    }
    publish(s);
    Ok(())
}
#[cfg(not(test))]
const VALIDATION_PERIOD: Duration = Duration::from_secs(55 * 60);
#[cfg(test)]
const VALIDATION_PERIOD: Duration = Duration::from_millis(150);
const EXPIRED: &str = "Izin berakhir. Hubungkan lagi untuk mengirim.";

async fn validate_twitch(
    s: &S,
    account: &Account,
    client: &str,
    http: &reqwest::Client,
) -> Result<Instant> {
    let started = Instant::now();
    let info = response(
        http.get(endpoint(s, "https://id.twitch.tv/oauth2/validate"))
            .bearer_auth(access(account)?),
    )
    .await
    .map_err(|_| "Sesi Twitch tidak bisa diverifikasi. Hubungkan lagi.")?;
    if field(&info, "/client_id")? != client || field(&info, "/user_id")? != account.id {
        return Err("Identitas sesi Twitch berubah.".into());
    }
    let scopes = info["scopes"]
        .as_array()
        .ok_or("Izin Twitch tidak tersedia.")?;
    for scope in Platform::Twitch
        .scopes(account.write, account.target.is_some())
        .split_whitespace()
    {
        if !scopes.iter().any(|v| v.as_str() == Some(scope)) {
            return Err("Izin Twitch berubah. Hubungkan lagi.".into());
        }
    }
    let ttl = info["expires_in"]
        .as_u64()
        .filter(|ttl| *ttl > 0)
        .ok_or(EXPIRED)?;
    let expires = account
        .expires
        .min(started + Duration::from_secs(ttl.min(86400)));
    if expires <= Instant::now() {
        return Err(EXPIRED.into());
    }
    Ok(expires.min(started + Duration::from_secs(3600)))
}

// Pemeriksaan berjalan meskipun tidak ada pesan. Masa validasi juga diperiksa
// oleh may_send agar Dock tidak mengirim dengan sesi lama setelah PC bangun.
async fn monitor_session(
    s: &S,
    p: Platform,
    account: &Account,
    client: &str,
    http: &reqwest::Client,
    mut deadline: Instant,
) -> String {
    loop {
        let next = if p == Platform::Twitch {
            (Instant::now() + VALIDATION_PERIOD).min(deadline)
        } else {
            deadline
        };
        tokio::time::sleep_until(next.into()).await;
        if p != Platform::Twitch || Instant::now() >= deadline {
            return EXPIRED.into();
        }
        deadline = match validate_twitch(s, account, client, http).await {
            Ok(end) => end,
            Err(reason) => return reason,
        };
        let mut slots = s.official.slots.lock().unwrap();
        let Some(slot) = slots.get_mut(p.name()).filter(|v| v.epoch == account.epoch) else {
            return "Sesi sudah ditutup.".into();
        };
        slot.valid_until = Some(deadline);
    }
}

async fn read(s: &S, p: Platform, a: &Account, client: &str, http: &reqwest::Client) -> Result<()> {
    let mut seen = VecDeque::new();
    if p == Platform::Youtube {
        let mut page = String::new();
        loop {
            let mut req = http
                .get(endpoint(s, format!("{YT}/liveChat/messages")))
                .bearer_auth(access(a)?)
                .query(&[
                    ("liveChatId", a.chat.as_str()),
                    ("part", "id,snippet,authorDetails"),
                ]);
            if !page.is_empty() {
                req = req.query(&[("pageToken", &page)]);
            }
            let batch = response(req).await?;
            if !check(s, p, a.epoch) {
                return Ok(());
            }
            if page.is_empty() {
                connected(s, p, a);
            }
            for item in batch["items"].as_array().into_iter().flatten() {
                if let Some(msg) = youtube_message(item) {
                    push_once(s, &mut seen, item["id"].as_str(), msg);
                }
            }
            if batch["offlineAt"].is_string() {
                return Ok(());
            }
            page = field(&batch, "/nextPageToken")?.into();
            tokio::time::sleep(Duration::from_millis(
                batch["pollingIntervalMillis"]
                    .as_u64()
                    .unwrap_or(5000)
                    .max(1000),
            ))
            .await;
        }
    }
    let mut url = endpoint(s, "wss://eventsub.wss.twitch.tv/ws");
    let mut transferred = false;
    loop {
        let (mut socket, _) = tokio::time::timeout(
            Duration::from_secs(15),
            tokio_tungstenite::connect_async(&url),
        )
        .await
        .map_err(|_| "Twitch tidak merespons.")?
        .map_err(|_| "Koneksi Twitch gagal.")?;
        let mut timeout = Duration::from_secs(15);
        loop {
            let frame = tokio::time::timeout(timeout, socket.next())
                .await
                .map_err(|_| "Koneksi Twitch kedaluwarsa.")?
                .ok_or("Koneksi Twitch ditutup.")?
                .map_err(|_| "Koneksi Twitch terputus.")?;
            let body = match frame {
                Message::Text(t) => t,
                Message::Ping(v) => {
                    socket
                        .send(Message::Pong(v))
                        .await
                        .map_err(|_| "Twitch terputus.")?;
                    continue;
                }
                Message::Close(_) => return Err("Twitch terputus. Sambungkan lagi.".into()),
                _ => continue,
            };
            let event: Value =
                serde_json::from_str(&body).map_err(|_| "Event Twitch tidak terbaca.")?;
            if !check(s, p, a.epoch) {
                return Ok(());
            }
            match event
                .pointer("/metadata/message_type")
                .and_then(Value::as_str)
            {
                Some("session_welcome") => {
                    if !transferred {
                        response(http.post(endpoint(s,format!("{TW}/eventsub/subscriptions"))).header("Client-Id",client).bearer_auth(access(a)?).json(&json!({"type":"channel.chat.message","version":"1","condition":{"broadcaster_user_id":a.id,"user_id":a.id},"transport":{"method":"websocket","session_id":field(&event,"/payload/session/id")?}}))).await?;
                    }
                    timeout = Duration::from_secs(
                        event
                            .pointer("/payload/session/keepalive_timeout_seconds")
                            .and_then(Value::as_u64)
                            .unwrap_or(10)
                            .min(600)
                            + 5,
                    );
                    connected(s, p, a);
                }
                Some("notification") => {
                    let v = &event["payload"]["event"];
                    if v["broadcaster_user_id"] == a.id {
                        if let (Ok(text), Ok(name)) =
                            (field(v, "/message/text"), field(v, "/chatter_user_name"))
                        {
                            push_once(
                                s,
                                &mut seen,
                                v["message_id"].as_str(),
                                json!({"p":"twitch","text":text,"name":name,"owner":v["chatter_user_id"]==a.id}),
                            );
                        }
                    }
                }
                Some("session_reconnect") => {
                    let next = url::Url::parse(field(&event, "/payload/session/reconnect_url")?)
                        .map_err(|_| "Alamat sambung ulang tidak valid.")?;
                    if next.scheme() != "wss"
                        || !next
                            .host_str()
                            .is_some_and(|h| h == "twitch.tv" || h.ends_with(".twitch.tv"))
                    {
                        return Err("Alamat sambung ulang tidak dikenal.".into());
                    }
                    url = next.into();
                    transferred = true;
                    break;
                }
                Some("revocation") => return Err("Izin Twitch dicabut. Sambungkan lagi.".into()),
                _ => {}
            }
        }
    }
}
fn push_once(s: &S, seen: &mut VecDeque<String>, id: Option<&str>, msg: Value) {
    let Some(id) = id else { return };
    if seen.iter().any(|v| v == id) {
        return;
    }
    seen.push_back(id.into());
    if seen.len() > 4096 {
        seen.pop_front();
    }
    s.push(msg);
}
fn youtube_message(item: &Value) -> Option<Value> {
    let snippet = &item["snippet"];
    let author = &item["authorDetails"];
    let name = author["displayName"].as_str()?;
    let text = snippet["displayMessage"].as_str()?;
    let mut m = json!({"p":"youtube","text":text,"name":name,"avatar":author["profileImageUrl"],"mod":author["isChatModerator"],"owner":author["isChatOwner"],"member":author["isChatSponsor"]});
    if let Some(amount) = snippet
        .pointer("/superChatDetails/amountDisplayString")
        .or_else(|| snippet.pointer("/superStickerDetails/amountDisplayString"))
    {
        m["sc"] = json!({"amount":amount,"color":"#ffca28"});
    }
    Some(m)
}
pub async fn disconnect(s: &S, name: &str) -> Result<()> {
    let p = Platform::parse(name)?;
    let token = s
        .official
        .slots
        .lock()
        .unwrap()
        .get(name)
        .and_then(|slot| slot.account.as_ref())
        .and_then(|a| access(a).ok());
    let token=if p==Platform::Youtube {youtube::unlink(s)?.or(token)}else{token};
    reset(s, name);
    publish(s);
    if let Some(token) = token {
        let http = http()?;
        let req = if p == Platform::Youtube {
            http.post(endpoint(s, "https://oauth2.googleapis.com/revoke"))
                .form(&[("token", token)])
        } else {
            http.post(endpoint(s, "https://id.twitch.tv/oauth2/revoke"))
                .form(&[("client_id", p.client()?), ("token", token)])
        };
        #[cfg(test)]
        assert_eq!(
            req.try_clone().unwrap().build().unwrap().url().host_str(),
            Some("127.0.0.1")
        );
        if !req.send().await.is_ok_and(|v| v.status().is_success()) {
            return Err("Sesi lokal sudah ditutup. Periksa izin aplikasi di akun platform.".into());
        }
    }
    Ok(())
}
pub async fn send(s: &S, b: &Value) -> Value {
    let Ok(_sending) = s.official.send_lock.try_lock() else {
        return json!({"error":"Tunggu hasil kiriman sebelumnya."});
    };
    let text = b["text"].as_str().unwrap_or("").trim();
    if text.is_empty() || text.chars().count() > 190 || text.chars().any(char::is_control) {
        return json!({"error":"Pesan harus 1–190 karakter dalam satu baris."});
    }
    let mut output = serde_json::Map::new();
    let mut selected = Vec::new();
    for dest in b["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if output.contains_key(dest) {
            continue;
        }
        output.insert(
            dest.into(),
            json!("Kirim belum diizinkan untuk tujuan ini."),
        );
        if let Ok(p) = Platform::parse(dest) {
            if !may_send(s, dest) {
                continue;
            }
            if let Some(a) = s
                .official
                .slots
                .lock()
                .unwrap()
                .get(dest)
                .and_then(|v| v.account.clone())
                .filter(|a| a.write && a.expires > Instant::now())
            {
                selected.push((p, a));
            }
        }
    }
    if selected.is_empty() {
        return Value::Object(output);
    }
    // Bind Enter/Send to the exact account sessions shown in the composer.
    if selected.len() != output.len() || selected.iter().any(|(p,a)| {
        b["sessions"][p.name()].as_str() != Some(a.epoch.to_string().as_str())
    }) {
        return json!({"error":"Akun berubah. Periksa kembali tujuan pesan."});
    }
    for (p, a) in selected {
        let r=async{
            if !check(s,p,a.epoch)||!may_send(s,p.name())||!s.is_en(p.name()){return Err("Akun atau tujuan sudah berubah.".into());}
            if let Some(target) = &a.target {
                if active_target(s, p)? != *target {
                    return Err("Tujuan berubah. Hubungkan akun lagi.".into());
                }
            }
            let http=http()?;let token=access(&a)?;
            if p==Platform::Youtube{
                let result=response(http.post(endpoint(s,format!("{YT}/liveChat/messages"))).bearer_auth(token).query(&[("part","snippet")]).json(&json!({"snippet":{"liveChatId":a.chat,"type":"textMessageEvent","textMessageDetails":{"messageText":text}}}))).await?;
                field(&result,"/id")?;
            }else{
                let result=response(http.post(endpoint(s,format!("{TW}/chat/messages"))).header("Client-Id",p.client()?).bearer_auth(token).json(&json!({"broadcaster_id":a.chat,"sender_id":a.id,"message":text}))).await?;
                if result.pointer("/data/0/is_sent")!=Some(&Value::Bool(true)){return Err(result.pointer("/data/0/drop_reason/message").and_then(Value::as_str).unwrap_or("Twitch belum mengonfirmasi pengiriman.").into());}
            } Ok::<_,String>(())
        }.await;
        output.insert(
            p.name().into(),
            json!(r.err().unwrap_or_else(|| "ok".into())),
        );
    }
    Value::Object(output)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use axum::{
        extract::{
            ws::{Message as AxMessage, WebSocketUpgrade},
            Request, State,
        },
        response::IntoResponse,
        routing::get,
        Router,
    };
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[test]
    fn relay_only_accepts_worker_hostnames() {
        assert_eq!(relay_url("csl-login.demo.workers.dev").unwrap(),"https://csl-login.demo.workers.dev/token");
        for bad in ["","localhost","evil.workers.dev","a.b.workers.dev.evil","a.b.workers.dev@evil","a.b.workers.dev:90","a.b.workers.dev/x","a.b.workers.dev?x","a.b.workers.dev#x","https://a.b.workers.dev","a.-b.workers.dev"] {
            assert!(relay_url(bad).is_err());
        }
    }
    #[test]
    fn token_errors_expose_only_known_reasons() {
        for error in [
            "invalid_grant",
            "invalid_client",
            "invalid_request",
            "secret-fixture",
        ] {
            let msg = token_error(
                400,
                &json!({"error":error,"error_description":"secret-fixture"}),
            );
            assert!(!msg.contains("secret-fixture"));
            if error != "secret-fixture" {
                assert!(msg.contains(error));
            }
        }
        let missing =
            json!({"error":"invalid_request","error_description":"client_secret is missing"});
        assert!(token_error(400, &missing).contains("client_secret"));
    }

    #[derive(Default)]
    struct MockApi {
        checks: AtomicUsize,
        posts: AtomicUsize,
        validation: Mutex<Option<Value>>,
    }

    async fn mock(State(api): State<Arc<MockApi>>, req: Request) -> axum::response::Response {
        let route = req.uri().path().to_owned();
        let method = req.method().clone();
        if route.ends_with("/transition") {
            assert_eq!(req.headers().get("content-length").unwrap(), "0");
        }
        let body = axum::body::to_bytes(req.into_body(), 8192).await.unwrap();
        let result = match route.as_str() {
            "/token" | "/session" | "/refresh" | "/oauth2/token" => {
                let form: HashMap<String, String> =
                    url::form_urlencoded::parse(&body).into_owned().collect();
                if form["grant_type"]=="refresh_token" {
                    assert_eq!(form["refresh_token"],"refresh-fixture");
                    assert_eq!(form.len(),if relay_host().is_empty(){4}else{3});
                    return json!({"access_token":"renewed-fixture","scope":Platform::Youtube.scopes(true,true),"expires_in":3600}).to_string().into_response();
                }
                assert!(form["code_verifier"].len() >= 43);
                if !relay_host().is_empty() || route=="/oauth2/token" {
                    assert!(!form.contains_key("client_secret"));
                } else {
                    assert_eq!(form.get("client_secret").map(String::as_str), Some("fixture-only"));
                }
                if form["code"] == "fixture-rejected" {
                    return (
                        axum::http::StatusCode::BAD_REQUEST,
                        json!({
                            "error":"invalid_grant", "error_description":"secret-fixture"
                        })
                        .to_string(),
                    )
                        .into_response();
                }
                assert_eq!(form["code"], "fixture-code");
                let scope = if route != "/oauth2/token" {
                    json!(Platform::Youtube.scopes(true, false))
                } else {
                    json!(["user:read:chat", "user:write:chat"])
                };
                json!({"refresh_token":"refresh-fixture","access_token":"private-fixture","scope":scope,"expires_in":3600})
            }
            "/youtube/v3/channels" => {
                json!({"items":[{"id":"owner","snippet":{"title":"Kanal uji","customUrl":"@kanaluji"}}]})
            }
            "/youtube/v3/liveBroadcasts" => {
                json!({"items":[{"id":"video-test1","snippet":{"channelId":"owner","liveChatId":"room"},"status":{"lifeCycleStatus":"live"}}]})
            }
            "/youtube/v3/liveChat/messages" | "/youtube/v3/liveChat/moderators" if method=="DELETE" => return axum::http::StatusCode::NO_CONTENT.into_response(),
            "/youtube/v3/liveChat/moderators" if method=="GET"=>json!({"items":[{"id":"mod-id","snippet":{"moderatorDetails":{"channelId":"viewer"}}}]}),
            "/youtube/v3/liveChat/moderators" | "/youtube/v3/liveChat/bans"=>{
                let data:Value=serde_json::from_slice(&body).unwrap();
                assert_eq!(data["snippet"]["liveChatId"],"room");
                if route.ends_with("bans"){
                    assert_eq!(data["snippet"]["bannedUserDetails"]["channelId"],"viewer");
                    if data["snippet"]["type"]=="temporary"{assert_eq!(data["snippet"]["banDurationSeconds"],300);}
                }else{assert_eq!(data["snippet"]["moderatorDetails"]["channelId"],"viewer");}
                json!({"id":"ok"})
            }
            "/youtube/v3/liveChat/messages" if method == "GET" => {
                let msg = json!({"id":"1","authorDetails":{"displayName":"Penonton"},"snippet":{"displayMessage":"Pesan YouTube"}});
                json!({"items":[msg.clone(),msg],"nextPageToken":"next","pollingIntervalMillis":60000})
            }
            "/helix/users" => {
                json!({"data":[{"id":"owner","login":"kanaluji","display_name":"Kanal Twitch"}]})
            }
            "/oauth2/validate" => {
                let validation = api.validation.lock().unwrap().clone();
                match validation {
                    Some(Value::Null) => {
                        return axum::http::StatusCode::UNAUTHORIZED.into_response()
                    }
                    Some(response) => response,
                    None => {
                        json!({"client_id":"fixture-twitch","user_id":"owner","expires_in":3600,"scopes":["user:read:chat","user:write:chat"]})
                    }
                }
            }
            "/helix/eventsub/subscriptions" => {
                let b: Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(b["transport"]["session_id"], "socket");
                json!({"data":[{}]})
            }
            "/youtube/v3/liveChat/messages/transition" => json!({"id":"poll","snippet":{"pollDetails":{"status":"closed","metadata":{"questionText":"Q","options":[{"optionText":"A","tally":"2"},{"optionText":"B","tally":"0"}]}}}}),
            "/youtube/v3/liveChat/messages" if serde_json::from_slice::<Value>(&body).unwrap()["snippet"]["type"]=="pollEvent" => {
                let mut poll:Value=serde_json::from_slice(&body).unwrap();
                assert_eq!(poll["snippet"]["liveChatId"],"room");
                poll["id"]=json!("poll");
                poll["snippet"]["pollDetails"]["status"]=json!("active");
                poll
            }
            "/youtube/v3/liveChat/messages" | "/helix/chat/messages" => {
                api.posts.fetch_add(1, Ordering::SeqCst);
                let b: Value = serde_json::from_slice(&body).unwrap();
                if route.contains("youtube") {
                    assert_eq!(b["snippet"]["liveChatId"], "room");
                    json!({"id":"sent"})
                } else {
                    assert_eq!(b["sender_id"], "owner");
                    json!({"data":[{"is_sent":false,"drop_reason":{"message":"Slow mode"}}]})
                }
            }
            "/@kanaluji/live" => {
                api.checks.fetch_add(1, Ordering::SeqCst);
                return "<html>offline</html>".into_response();
            }
            "/revoke" | "/oauth2/revoke" => json!({}),
            _ => return axum::http::StatusCode::NOT_FOUND.into_response(),
        };
        result.to_string().into_response()
    }
    async fn ws(upgrade: WebSocketUpgrade) -> impl IntoResponse {
        upgrade.on_upgrade(|mut sock|async move{
            let welcome=json!({"metadata":{"message_type":"session_welcome"},"payload":{"session":{"id":"socket","keepalive_timeout_seconds":10}}});
            let msg=json!({"metadata":{"message_type":"notification"},"payload":{"event":{"broadcaster_user_id":"owner","message_id":"1","chatter_user_name":"Penonton","message":{"text":"Pesan Twitch"}}}});
            for frame in [welcome,msg.clone(),msg]{sock.send(AxMessage::Text(frame.to_string())).await.unwrap();}
            while sock.recv().await.is_some(){}
        })
    }
    #[tokio::test]
    async fn official_accounts_read_direct_send_and_disconnect() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let api = Arc::new(MockApi::default());
        let posts = &api.posts;
        let mock_api = Router::new()
            .route("/ws", get(ws))
            .fallback(mock)
            .with_state(api.clone());
        let server = tokio::spawn(async move { axum::serve(listener, mock_api).await.unwrap() });
        let dir = std::env::temp_dir().join(format!("csl-accounts-{}", rand::random::<u64>()));
        std::fs::create_dir(&dir).unwrap();
        let s = crate::server::Srv::new(dir.clone(), dir.clone(), crate::bridge::Bridge::new());
        *s.official.mock_origin.lock().unwrap() = Some(addr.to_string());
        // Processus tes tersendiri, tanpa kredensial pengguna.
        std::env::set_var("CSL_GOOGLE_CLIENT_ID", "fixture-google");
        std::env::set_var("CSL_TWITCH_CLIENT_ID", "fixture-twitch");
        s.st.lock()
            .unwrap()
            .cfg
            .insert("enabled".into(), json!({"youtube":true,"twitch":true}));
        begin(&s, "youtube", true, None).unwrap();
        let state = s.official.slots.lock().unwrap()["youtube"]
            .pending
            .as_ref()
            .unwrap()
            .state
            .clone();
        let key = URL_SAFE_NO_PAD.encode(Sha256::digest(state.as_bytes()));
        assert!(take_launch(&s, "unknown").is_none());
        assert!(take_launch(&s, &key).unwrap().starts_with("https://accounts.google.com/"));
        assert!(take_launch(&s, &key).is_none());
        let rejected = HashMap::from([
            ("state".into(), state),
            ("code".into(), "fixture-rejected".into()),
        ]);
        let err = callback(&s, "youtube", &rejected).await.unwrap_err();
        assert!(err.contains("Penukaran kode login") && err.contains("invalid_grant"));
        assert!(!err.contains("secret-fixture"));
        assert!(callback(&s, "youtube", &rejected).await.is_err());
        for p in [Platform::Youtube, Platform::Twitch] {
            begin(&s, p.name(), true, None).unwrap();
            let mut q = HashMap::from([
                ("state".into(), "salah".into()),
                ("code".into(), "fixture-code".into()),
            ]);
            assert!(callback(&s, p.name(), &q).await.is_err());
            q.insert(
                "state".into(),
                s.official.slots.lock().unwrap()[p.name()]
                    .pending
                    .as_ref()
                    .unwrap()
                    .state
                    .clone(),
            );
            callback(&s, p.name(), &q).await.unwrap();
            assert!(callback(&s, p.name(), &q).await.is_err());
        }
        tokio::time::timeout(Duration::from_secs(8), async {
            while s.st.lock().unwrap().history.len() != 2 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert!(writing(&s));
        let mut b = json!({"targets":["youtube","twitch","youtube"],"text":"pesan uji"});
        assert!(send(&s,&b).await["error"].is_string());
        let accounts = sender_status(&s);
        b["sessions"] = json!({"youtube":accounts["youtube"]["session"],"twitch":accounts["twitch"]["session"]});
        assert_eq!(posts.load(Ordering::SeqCst), 0);
        let result = send(&s,&b).await;
        assert_eq!(result, json!({"youtube":"ok","twitch":"Slow mode"}));
        assert_eq!(posts.load(Ordering::SeqCst), 2);
        for p in ["youtube", "twitch"] {
            disconnect(&s, p).await.unwrap();
        }
        assert!(!writing(&s));
        {
            let mut st = s.st.lock().unwrap();
            st.cfg.insert("twitch".into(), json!("kanaluji"));
            st.yt_live = "video-test1".into();
            for name in ["youtube", "twitch"] {
                st.status.insert(name.into(), json!("terhubung"));
            }
        }
        for name in ["youtube", "twitch"] {
            authorize_sender(&s, name).unwrap();
            let state = s.official.slots.lock().unwrap()[name]
                .pending
                .as_ref()
                .unwrap()
                .state
                .clone();
            let query = HashMap::from([
                ("state".into(), state),
                ("code".into(), "fixture-code".into()),
            ]);
            callback(&s, name, &query).await.unwrap();
            assert!(may_send(&s, name));
            assert_eq!(s.st.lock().unwrap().status[name], "terhubung");
        }
        assert_eq!(s.st.lock().unwrap().history.len(), 2);
        assert!(send(&s,&b).await["error"].is_string());
        let accounts = sender_status(&s);
        b["sessions"] = json!({"youtube":accounts["youtube"]["session"],"twitch":accounts["twitch"]["session"]});
        let session=&accounts["youtube"]["session"];
        let mut request=json!({"action":"create","question":"Q","options":["A","B"],"session":"stale"});
        assert!(interaction::run(&s,&request).await["error"].is_string());
        request["session"]=session.clone();
        assert_eq!(interaction::run(&s,&request).await["poll"]["status"],"active");
        request["action"]=json!("close");
        assert!(interaction::run(&s,&request).await["error"].is_string());
        request["id"]=json!("poll");
        assert_eq!(interaction::run(&s,&request).await["poll"]["options"][0]["tally"],"2");
        request["action"]=json!("refresh");
        assert_eq!(interaction::run(&s,&request).await,json!({"poll":null}));
        assert!(interaction::run(&s,&request).await["wait"].is_number());
        let mut m=json!({});
        interaction::remember(&s,"video-test1",&json!({"author":{"channelId":"viewer"},"messageId":"abc"}),&mut m);
        let mut cmd=json!({"session":session,"action":"delete","ref":"fake"});
        assert!(interaction::run(&s,&cmd).await["error"].is_string());
        cmd["ref"]=m["ytRef"].clone();
        cmd["seconds"]=json!(300);
        for action in ["timeout","hide","promote","demote","delete"] {
            cmd["action"]=json!(action);
            assert_eq!(interaction::run(&s,&cmd).await,json!({"ok":true}));
        }
        assert!(interaction::run(&s,&cmd).await["error"].is_string());
        s.st.lock().unwrap().yt_live = "other-video".into();
        let result = send(&s,&b).await;
        assert_ne!(result["youtube"], "ok");
        assert_eq!(result["twitch"], "Slow mode");
        assert_eq!(posts.load(Ordering::SeqCst), 3);
        // Cabut izin tanpa chat baru. Timer harus membersihkan sesi pengirim.
        *api.validation.lock().unwrap() = Some(Value::Null);
        tokio::time::timeout(Duration::from_secs(4), async {
            while may_send(&s, "twitch") {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert!(sender_status(&s)["twitch"]["account"].is_null());
        assert!(may_send(&s, "youtube"));
        assert_eq!(s.st.lock().unwrap().status["twitch"], "terhubung");
        assert_eq!(posts.load(Ordering::SeqCst), 3);
        for invalid in [
            json!({"client_id":"other","user_id":"owner","expires_in":60,"scopes":["user:write:chat"]}),
            json!({"client_id":"fixture-twitch","user_id":"other","expires_in":60,"scopes":["user:write:chat"]}),
            json!({"client_id":"fixture-twitch","user_id":"owner","expires_in":60,"scopes":["user:read:chat"]}),
            json!({"client_id":"fixture-twitch","user_id":"owner","expires_in":0,"scopes":["user:write:chat"]}),
        ] {
            *api.validation.lock().unwrap() = Some(invalid);
            authorize_sender(&s, "twitch").unwrap();
            let state = s.official.slots.lock().unwrap()["twitch"]
                .pending
                .as_ref()
                .unwrap()
                .state
                .clone();
            let query = HashMap::from([
                ("state".into(), state),
                ("code".into(), "fixture-code".into()),
            ]);
            assert!(callback(&s, "twitch", &query).await.is_err());
            assert!(!may_send(&s, "twitch"));
        }
        authorize_sender(&s, "twitch").unwrap();
        let state = s.official.slots.lock().unwrap()["twitch"]
            .pending
            .as_ref()
            .unwrap()
            .state
            .clone();
        let denied = HashMap::from([
            ("state".into(), state),
            ("error".into(), "access_denied".into()),
        ]);
        assert!(callback(&s, "twitch", &denied).await.is_err());
        assert!(!may_send(&s, "twitch"));
        assert_eq!(s.st.lock().unwrap().status["twitch"], "terhubung");
        disconnect(&s, "youtube").await.unwrap();
        assert!(!dir.join("youtube-session-v2.dpapi").exists());
        s.st.lock().unwrap().yt_live.clear();
        std::env::set_var("CSL_TEST_YT",format!("http://{addr}"));
        authorize_sender(&s,"youtube").unwrap();
        let state=s.official.slots.lock().unwrap()["youtube"].pending.as_ref().unwrap().state.clone();
        callback(&s,"youtube",&HashMap::from([("state".into(),state),("code".into(),"fixture-code".into())])).await.unwrap();
        assert!(!may_send(&s,"youtube"));
        assert_eq!(sender_status(&s)["youtube"]["profile"]["handle"],"@kanaluji");
        assert_eq!(s.st.lock().unwrap().cfg["youtube"], "@kanaluji");
        tokio::time::timeout(Duration::from_secs(6), async {
            while api.checks.load(Ordering::SeqCst)<2 {
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        }).await.unwrap();
        crate::conn::stop_all(&s);
        assert!(!sender_status(&s).to_string().contains("refresh-fixture"));
        let path=dir.join("youtube-session-v2.dpapi");
        let bytes=std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("refresh-fixture"));
        let mut stored:Value=serde_json::from_slice(&protect(&bytes,false).unwrap()).unwrap();
        stored["until"]=json!(0);
        std::fs::write(&path,protect(stored.to_string().as_bytes(),true).unwrap()).unwrap();
        let restored=crate::server::Srv::new(dir.clone(),dir.clone(),crate::bridge::Bridge::new());
        *restored.official.mock_origin.lock().unwrap()=Some(addr.to_string());
        youtube::restore(&restored);
        youtube::follow(&restored);
        tokio::time::timeout(Duration::from_secs(2), async {
            while api.checks.load(Ordering::SeqCst)<3 {
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        }).await.unwrap();
        crate::conn::stop_all(&restored);
        std::env::remove_var("CSL_TEST_YT");
        assert_eq!(sender_status(&restored)["youtube"]["profile"]["name"],"Kanal uji");
        {
            let mut st=restored.st.lock().unwrap();
            st.cfg.insert("enabled".into(),json!({"youtube":true}));
            st.status.insert("youtube".into(),json!("terhubung"));
            st.yt_live="video-test1".into();
        }
        youtube::connected_live(&restored);
        tokio::time::timeout(Duration::from_secs(3),async {
            while !may_send(&restored,"youtube"){tokio::time::sleep(Duration::from_millis(10)).await;}
        }).await.unwrap();
        assert_eq!(access(restored.official.slots.lock().unwrap()["youtube"].account.as_ref().unwrap()).unwrap(),"renewed-fixture");
        restored.st.lock().unwrap().yt_live="different".into();
        youtube::connected_live(&restored);
        assert!(!may_send(&restored,"youtube"));
        tokio::time::timeout(Duration::from_secs(3),async {
            while !sender_status(&restored)["youtube"]["notice"].as_str().unwrap_or("").contains("Hanya baca"){
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }).await.unwrap();
        assert!(!may_send(&restored,"youtube"));
        assert!(interaction::run(&restored,&request).await["error"].is_string());
        disconnect(&restored,"youtube").await.unwrap();
        assert!(!path.exists());
        server.abort();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
