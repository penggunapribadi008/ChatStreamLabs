mod dock;
#[cfg(windows)]
mod window;
#[cfg(not(windows))]
#[path = "portable.rs"]
mod window;

use blitz_shot::remote_images::RemoteImages;
use chrono::Utc;
use dock::Dock;
use serde_json::Value;
use std::error::Error;
use std::io::{BufRead, BufReader};
use std::sync::mpsc::{self, SyncSender};
use std::time::{Duration, Instant};

const TITLE: &str = "ChatStream Labs — Pratinjau Blitz";

enum Update {
    Event(Value),
    Offline,
}

fn read_events(url: &str, tx: &SyncSender<Update>) -> Result<(), Box<dyn Error>> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(3))
        .build();
    let response = agent.get(url).set("Accept", "text/event-stream").call()?;
    if !response
        .header("Content-Type")
        .unwrap_or("")
        .starts_with("text/event-stream")
    {
        return Err("Respons server bukan stream event ChatStream Labs".into());
    }
    for line in BufReader::new(response.into_reader()).lines() {
        let line = line?;
        // csl-server mengirim tepat satu field data JSON pada setiap event.
        if let Some(data) = line.strip_prefix("data: ") {
            let event = serde_json::from_str(data)?;
            tx.send(Update::Event(event))?;
        }
    }
    Ok(())
}

#[cfg(windows)]
fn send_message(port: u16, targets: &[&str], text: &str) -> (bool, String) {
    let body = serde_json::json!({ "text":text, "targets":targets });
    let request = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(50))
        .build()
        .post(&format!("http://127.0.0.1:{port}/send"))
        .set("X-CSL-Session",&std::env::var("CSL_PREVIEW_SESSION").unwrap_or_default())
        .set("Content-Type", "application/json")
        .send_string(&body.to_string());
    let reply: Value = match request
        .map_err(|e| e.to_string())
        .and_then(|r| serde_json::from_reader(r.into_reader()).map_err(|e| e.to_string()))
    {
        Ok(v) => v,
        Err(_) => {
            return (
                false,
                "Hasil kirim belum diketahui. Cek chat sebelum mencoba lagi.".into(),
            )
        }
    };
    let success = targets.iter().any(|p| reply[*p] == "ok");
    let status = targets
        .iter()
        .map(|p| {
            let message = match reply[*p].as_str() {
                Some("ok") => "terkirim",
                Some(e) => e,
                None => "hasil tidak tersedia",
            };
            format!("{p}: {message}")
        })
        .collect::<Vec<_>>()
        .join(" | ");
    (success, status)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--snapshot") {
        if args.len() != 3 {
            return Err("Gunakan --snapshot <event.json> <gambar.png>".into());
        }
        let events: Vec<Value> = serde_json::from_reader(std::fs::File::open(&args[1])?)?;
        let mut dock = Dock::default();
        let now = Utc::now().timestamp_millis();
        for event in events {
            dock.apply(&event, now);
        }
        dock.settle_entries();
        let buf = blitz_shot::raster(&dock.html(now, 0), 460, 720, 1.0);
        image::save_buffer(&args[2], &buf, 460, 720, image::ColorType::Rgba8)?;
        return Ok(());
    }
    if args.len() > 1 {
        return Err("Gunakan dock-preview [port lokal]".into());
    }
    let port: u16 = args.first().map(|s| s.parse()).transpose()?.unwrap_or(3000);
    if port == 0 {
        return Err("Port harus antara 1 dan 65535".into());
    }
    let url = format!("http://127.0.0.1:{port}/events");
    let (tx, rx) = mpsc::sync_channel(256);
    std::thread::spawn(move || loop {
        if let Err(error) = read_events(&url, &tx) {
            eprintln!("Koneksi Dock: {error}");
        }
        if tx.send(Update::Offline).is_err() {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
    });
    let (mut width, mut height) = (460, 720);
    let mut window = window::Display::new(
        &format!("{TITLE} — Menunggu server di port {port}"),
        width,
        height,
    )?;
    let remote = RemoteImages::new();
    let mut revision = 0;
    let mut dock = Dock::default();
    let mut background = Vec::<u32>::new();
    let mut had_hearts = false;
    let mut last_html = String::new();
    let mut next = Instant::now();
    let mut offset = 0usize;
    let mut connected = false;
    #[cfg(windows)]
    let (sent, feedback) = mpsc::channel();
    #[cfg(windows)]
    let mut sending = false;
    #[cfg(windows)]
    let mut notice = String::new();
    while window.open() {
        window.pump();
        if !window.open() {
            break;
        }
        let now = Utc::now().timestamp_millis();
        for update in rx.try_iter().take(256) {
            match update {
                Update::Event(e) => {
                    if e["type"] == "init" {
                        connected = true;
                        offset = 0;
                        window.set_title(TITLE);
                    }
                    if connected {
                        dock.apply(&e, now);
                    }
                }
                Update::Offline => {
                    connected = false;
                    window.set_title(&format!("{TITLE} — Menunggu server di port {port}"));
                }
            }
        }
        if window.filter_key() {
            dock.next_filter();
            #[cfg(windows)]
            notice.clear();
            offset = 0;
        }
        #[cfg(windows)]
        {
            if let Ok((ok, status)) = feedback.try_recv() {
                sending = false;
                if ok {
                    window.clear_sent();
                }
                notice = status;
            }
            let enabled = dock.can_send() && connected;
            let destination = if dock.send_filter() == "all" {
                "semua platform tersambung"
            } else {
                dock.send_filter()
            };
            let label = if notice.is_empty() {
                format!("Tujuan: {destination} (F8)")
            } else {
                notice.clone()
            };
            window.composer(enabled, sending, &label, dock.send_filter());
            if let Some(text) = window
                .submission()
                .filter(|text| enabled && !sending && !text.is_empty())
            {
                let targets = dock.send_targets();
                if targets.is_empty() {
                    notice = "Belum ada platform yang tersambung.".into();
                } else if text.chars().count() > 190 {
                    notice = "Maksimal 190 karakter per pesan.".into();
                } else {
                    sending = true;
                    notice = format!("Mengirim ke {}…", targets.join(", "));
                    window.composer(enabled, true, &notice, dock.send_filter());
                    let sent = sent.clone();
                    std::thread::spawn(move || {
                        let _ = sent.send(send_message(port, &targets, &text));
                    });
                }
            }
        }
        offset = window.offset(offset, dock.max_offset(), dock.top());
        let (w, h) = window.size();
        let size = (w.clamp(1, 2560), h.clamp(1, 2160));
        if size != (width, height) || Instant::now() >= next {
            let frame_started = Instant::now();
            let html = dock.view(
                now,
                offset,
                size.1 / 12 + 8,
                if window.clear() {
                    window::CLEAR_CSS
                } else {
                    ""
                },
                |u| remote.failed(u),
            );
            let version = remote.revision();
            let changed = html != last_html || size != (width, height) || version != revision;
            if changed {
                revision = version;
                (width, height) = size;
                let buf = blitz_shot::raster_with_images(
                    &html,
                    width as u32,
                    height as u32,
                    1.0,
                    Some(&remote),
                );
                background = buf
                    .chunks_exact(4)
                    .map(|p| u32::from_be_bytes([0, p[0], p[1], p[2]]))
                    .collect();
                last_html = html;
            }
            let active = dock.has_hearts();
            if changed || active || had_hearts {
                let mut frame = background.clone();
                dock.paint_hearts(now, &mut frame, width, height);
                window.present(frame, width, height);
            }
            had_hearts = active;
            let frame_ms = if active || dock.has_recent_entry(now) {
                33
            } else {
                125
            };
            next = frame_started + Duration::from_millis(frame_ms);
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    #[test]
    fn receives_chunked_sse_from_local_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/events", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            request.read_line(&mut first).unwrap();
            assert!(first.starts_with("GET /events "));
            loop {
                let mut line = String::new();
                if request.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
            }
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n").unwrap();
            let data = "data: {\"type\":\"init\",\"data\":{}}\n\n: heartbeat\n\ndata: {\"type\":\"msg\",\"data\":{\"p\":\"youtube\",\"name\":\"A\",\"text\":\"halo!\"}}\n\n";
            for piece in data.as_bytes().chunks(11) {
                write!(stream, "{:x}\r\n", piece.len()).unwrap();
                stream.write_all(piece).unwrap();
                stream.write_all(b"\r\n").unwrap();
            }
            stream.write_all(b"0\r\n\r\n").unwrap();
        });
        let (tx, rx) = mpsc::sync_channel(4);
        read_events(&url, &tx).unwrap();
        server.join().unwrap();
        let events: Vec<_> = rx.try_iter().collect();
        assert_eq!(events.len(), 2);
        let mut dock = Dock::default();
        for update in events {
            if let Update::Event(event) = update {
                dock.apply(&event, 100000);
            }
        }
        assert!(dock.html(100000, 0).contains("halo!"));
    }
}
