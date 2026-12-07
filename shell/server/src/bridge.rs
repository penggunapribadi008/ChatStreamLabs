// Jembatan ke cangkang Tauri (pengganti src/sidecar.js). Protokol SAMA: satu JSON per baris lewat stdin/stdout.
//   server -> cangkang (stdout): {t:'ready',port} | {t:'hook',name,args} | {t:'hook',id,name,args} (ditunggu jawabannya)
//   cangkang -> server (stdin) : {t:'reply',id,value} {t:'state',dash} {t:'ver',v} {t:'cmd',name} {t:'setGlobal',obj} {t:'endSession'} {t:'quit'}
// stdout dipakai KHUSUS untuk protokol ini; semua log biasa ke stderr (eprintln!).
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::oneshot;

const WAIT_MS: u64 = 20_000;

pub struct Bridge {
    seq: AtomicU64,
    pending: Mutex<HashMap<u64, oneshot::Sender<Option<Value>>>>,
    out: Mutex<()>,
}

impl Bridge {
    pub fn new() -> Arc<Bridge> {
        Arc::new(Bridge { seq: AtomicU64::new(0), pending: Mutex::new(HashMap::new()), out: Mutex::new(()) })
    }
    pub fn out(&self, v: Value) {
        let _g = self.out.lock().unwrap();
        let mut so = std::io::stdout().lock();
        let _ = writeln!(so, "{}", v);
        let _ = so.flush();
    }
    /// perintah tanpa jawaban
    pub fn fire(&self, name: &str, args: Vec<Value>) {
        self.out(json!({"t": "hook", "name": name, "args": args}));
    }
    /// perintah yang ditunggu jawabannya (maks 20 dtk, lalu nilai bawaan)
    pub async fn ask(&self, name: &str, args: Vec<Value>, dflt: Value) -> Value {
        let id = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        self.out(json!({"t": "hook", "id": id, "name": name, "args": args}));
        match tokio::time::timeout(Duration::from_millis(WAIT_MS), rx).await {
            Ok(Ok(Some(v))) => v, // null yang dikirim cangkang tetap null (JS: hanya undefined yang diganti nilai bawaan)
            _ => {
                self.pending.lock().unwrap().remove(&id);
                dflt
            }
        }
    }
    pub fn reply(&self, id: u64, value: Option<Value>) {
        if let Some(tx) = self.pending.lock().unwrap().remove(&id) {
            let _ = tx.send(value);
        }
    }
}
