use blitz_traits::net::{Bytes, Url};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_ENTRIES: usize = 192;
const CACHE_BYTES: usize = 48 * 1024 * 1024;
const RETRY: Duration = Duration::from_secs(60);

enum Record {
    Pending,
    Ready(Bytes),
    Failed(Instant),
}
struct Entry {
    record: Record,
    used: u64,
}
#[derive(Default)]
struct Cache {
    items: HashMap<String, Entry>,
    used: u64,
    bytes: usize,
    revision: u64,
}

impl Cache {
    fn evict(&mut self) -> bool {
        let key = self
            .items
            .iter()
            .filter(|(_, e)| !matches!(e.record, Record::Pending))
            .min_by_key(|(_, e)| e.used)
            .map(|(k, _)| k.clone());
        let Some(key) = key else { return false };
        if let Some(Entry {
            record: Record::Ready(b),
            ..
        }) = self.items.remove(&key)
        {
            self.bytes -= b.len();
        }
        true
    }
    fn finish(&mut self, url: String, data: Option<Bytes>) {
        let record = if let Some(bytes) = data {
            while self.bytes + bytes.len() > CACHE_BYTES && self.evict() {}
            self.bytes += bytes.len();
            Record::Ready(bytes)
        } else {
            Record::Failed(Instant::now())
        };
        self.items.insert(
            url,
            Entry {
                record,
                used: self.used,
            },
        );
        self.revision = self.revision.wrapping_add(1);
    }
}

#[derive(Clone)]
pub struct RemoteImages {
    cache: Arc<Mutex<Cache>>,
    jobs: mpsc::SyncSender<String>,
}

impl RemoteImages {
    pub fn new() -> Self {
        Self::workers(|| {
            let agent = ureq::AgentBuilder::new()
                .redirects(0)
                .timeout(Duration::from_secs(6))
                .build();
            move |url: &str| download(&agent, url)
        })
    }
    fn workers<F: Fn(&str) -> Option<Bytes> + Send + 'static>(make: impl Fn() -> F) -> Self {
        let cache = Arc::new(Mutex::new(Cache::default()));
        let (jobs, rx) = mpsc::sync_channel::<String>(64);
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..3 {
            let cache = cache.clone();
            let rx = rx.clone();
            let fetch = make();
            std::thread::spawn(move || loop {
                let job = rx.lock().unwrap().recv();
                let Ok(url) = job else { break };
                let data = fetch(&url);
                cache.lock().unwrap().finish(url, data);
            });
        }
        Self { cache, jobs }
    }
    pub fn revision(&self) -> u64 {
        let mut c = self.cache.lock().unwrap();
        let len = c.items.len();
        c.items
            .retain(|_, e| !matches!(&e.record,Record::Failed(t) if t.elapsed()>=RETRY));
        if c.items.len() != len {
            c.revision = c.revision.wrapping_add(1);
        }
        c.revision
    }
    pub fn failed(&self, url: &str) -> bool {
        let Ok(url) = Url::parse(url) else {
            return true;
        };
        if !allowed(&url) {
            return true;
        }
        matches!(self.cache.lock().unwrap().items.get(url.as_str()).map(|e| &e.record),
            Some(Record::Failed(t)) if t.elapsed()<RETRY)
    }
    pub(crate) fn get(&self, url: &Url) -> Option<Bytes> {
        if !allowed(url) {
            return None;
        }
        let mut c = self.cache.lock().unwrap();
        c.used = c.used.wrapping_add(1);
        let used = c.used;
        if let Some(entry) = c.items.get_mut(url.as_str()) {
            entry.used = used;
            match &entry.record {
                Record::Ready(b) => return Some(b.clone()),
                Record::Pending => return None,
                Record::Failed(t) if t.elapsed() < RETRY => return None,
                _ => {}
            }
        }
        while c.items.len() >= MAX_ENTRIES {
            if !c.evict() {
                return None;
            }
        }
        let key = url.to_string();
        if self.jobs.try_send(key.clone()).is_ok() {
            c.items.insert(
                key,
                Entry {
                    record: Record::Pending,
                    used,
                },
            );
        }
        None
    }
}

pub(crate) fn allowed(url: &Url) -> bool {
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    [
        "ytimg.com",
        "ggpht.com",
        "googleusercontent.com",
        "jtvnw.net",
        "twitchcdn.net",
        "kick.com",
        "kickcdn.com",
        "tiktokcdn.com",
        "tiktokcdn-us.com",
        "tiktokcdn-eu.com",
        "tiktokv.com",
        "byteoversea.com",
        "ibytedtos.com",
        "byteimg.com",
        "muscdn.com",
        "tiktokcdn-in.com",
    ]
    .iter()
    .any(|d| {
        host == *d
            || host
                .strip_suffix(d)
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

fn download(agent: &ureq::Agent, src: &str) -> Option<Bytes> {
    let mut url = Url::parse(src).ok()?;
    for _ in 0..5 {
        if !allowed(&url) {
            return None;
        }
        let response = agent.get(url.as_str()).call().ok()?;
        if (300..400).contains(&response.status()) {
            url = url.join(response.header("Location")?).ok()?;
            continue;
        }
        if response.status() != 200 {
            return None;
        }
        let mut buf = Vec::new();
        response
            .into_reader()
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut buf)
            .ok()?;
        return checked_bytes(buf);
    }
    None
}

fn checked_bytes(buf: Vec<u8>) -> Option<Bytes> {
    if buf.len() > MAX_BYTES {
        return None;
    }
    let reader = image::ImageReader::new(Cursor::new(&buf))
        .with_guessed_format()
        .ok()?;
    if !matches!(
        reader.format(),
        Some(
            image::ImageFormat::Png
                | image::ImageFormat::Jpeg
                | image::ImageFormat::Gif
                | image::ImageFormat::WebP
        )
    ) {
        return None;
    }
    let (w, h) = reader.into_dimensions().ok()?;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 4_194_304 {
        return None;
    }
    // Validasi dekode sebelum menandai URL berhasil, agar gift rusak lanjut ke format berikutnya.
    image::load_from_memory(&buf).ok()?;
    Some(Bytes::from(buf))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_platform_cdn_and_checks_format() {
        assert!(allowed(
            &Url::parse("https://p16.tiktokcdn.com/gift.webp").unwrap()
        ));
        assert!(!allowed(&Url::parse("https://fakejtvnw.net/test").unwrap()));
        assert!(!allowed(&Url::parse("https://127.0.0.1/a.png").unwrap()));
        assert!(checked_bytes(include_bytes!("../../../../assets/tt.png").to_vec()).is_some());
        assert!(checked_bytes(b"not an image".to_vec()).is_none());
    }
    #[test]
    fn completed_download_repaints_pixels_and_reuses_cache() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let calls = Arc::new(AtomicUsize::new(0));
        let remote = RemoteImages::workers(|| {
            let calls = calls.clone();
            move |_url: &str| {
                calls.fetch_add(1, Ordering::SeqCst);
                Some(Bytes::from_static(include_bytes!(
                    "../../../../assets/yt.png"
                )))
            }
        });
        let html = r#"<html><body><img width="44" height="44" src="https://static-cdn.jtvnw.net/test.png"></body></html>"#;
        let blank = crate::raster(html, 80, 80, 1.0);
        crate::raster_with_images(html, 80, 80, 1.0, Some(&remote));
        let start = Instant::now();
        while remote.revision() == 0 && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let loaded = crate::raster_with_images(html, 80, 80, 1.0, Some(&remote));
        assert_ne!(blank, loaded);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
