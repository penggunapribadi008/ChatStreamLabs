//! Bilah penonton, status, durasi live dan opsi filter untuk Chat Dock.
use crate::chat::{truthy, s_of};
use serde_json::Value;

const PLATFORMS: [&str;4] = ["youtube","tiktok","twitch","kick"];

pub struct Platforms([bool;4]);

impl Default for Platforms {
    fn default() -> Self { Self([true,true,false,false]) }
}

impl Platforms {
    pub fn update(&mut self, enabled: &Value) {
        for (i,p) in PLATFORMS.iter().enumerate() {
            if !enabled[p].is_null() { self.0[i]=truthy(enabled.get(*p)); }
        }
    }
    pub fn filters(&self) -> Vec<&'static str> {
        std::iter::once("all").chain(PLATFORMS.into_iter().zip(self.0)
            .filter_map(|(p,on)|on.then_some(p))).collect()
    }
    pub fn filter<'a>(&self, saved: &'a str) -> &'a str {
        if self.filters().contains(&saved) {saved} else {"all"}
    }
    pub fn header(&self, viewers: &Value, likes: &Value, statuses: &Value) -> Header {
        let mut total=None;
        let rows=std::array::from_fn(|i| {
            let p=PLATFORMS[i];
            let viewers=viewers[p].as_u64();
            if let (true,Some(n))=(self.0[i],viewers) { *total.get_or_insert(0u128)+=u128::from(n); }
            PlatformRow {
                platform:p, enabled:self.0[i], viewers:count(viewers.map(u128::from)),
                status:self.0[i].then(||status_label(&s_of(statuses.get(p)))),
            }
        });
        Header {rows,total:count(total),likes:count(likes["tiktok"].as_u64().map(u128::from))}
    }
}

pub struct Header { pub rows:[PlatformRow;4], pub total:String, pub likes:String }
pub struct PlatformRow {
    pub platform:&'static str, pub enabled:bool, pub viewers:String,
    pub status:Option<(&'static str,String)>,
}

fn count(value:Option<u128>)->String {
    let Some(n)=value else {return "-".into()};
    let digits=n.to_string();
    let mut out=String::new();
    for (i,c) in digits.chars().enumerate() {
        if i>0 && (digits.len()-i)%3==0 {out.push('.');}
        out.push(c);
    }
    out
}

fn status_label(value:&str)->(&'static str,String) {
    let value=if value.is_empty() {"-"} else {value};
    let lower=value.to_ascii_lowercase();
    let capital=|s:&str| {let mut chars=s.chars(); chars.next().map(|c|c.to_uppercase().collect::<String>()+chars.as_str()).unwrap_or_default()};
    if lower.starts_with("terhubung") {return ("ok","Terhubung".into());}
    if ["channel tidak ketemu","nama channel kembar","youtube minta persetujuan","username tidak dikenali"].iter().any(|prefix|lower.starts_with(prefix)){
        let text=value.rsplit_once(" - coba lagi ").and_then(|(v,s)|{
            let n=s.strip_suffix(" detik")?;
            (!n.is_empty() && n.bytes().all(|c|c.is_ascii_digit())).then_some(v)
        }).unwrap_or(value);
        return ("bad",capital(text));
    }
    if ["not found","not online","isn't online","tidak ditemukan","offline"].iter().any(|term|lower.contains(term)){
        return ("wait","Belum live, mencoba lagi".into());
    }
    if lower.contains("gagal") || lower.contains("coba lagi") {return ("bad","Gagal tersambung, mencoba lagi".into());}
    ("",capital(value))
}

pub fn elapsed(now_ms:i64,since_ms:Option<i64>)->Option<String> {
    let t=now_ms.saturating_sub(since_ms?).max(0)/1000;
    Some(format!("{:02}:{:02}:{:02}",t/3600,t/60%60,t%60))
}
