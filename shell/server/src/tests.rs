// Tes pembanding: keluaran port Rust harus SAMA dengan kode JS lama (berkas di tests/fixtures dibuat oleh tests/gen-fixtures.js dari src/platforms.js dan src/stats.js).
use crate::{platforms, stats, util};
use serde_json::Value;

fn fx(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}

#[test]
fn platforms_sama_dengan_js() {
    let f = fx(include_str!("../tests/fixtures/platforms.json"));
    for c in f["irc"].as_array().unwrap() {
        let line = c["line"].as_str().unwrap();
        let got = match platforms::parse_irc(line) {
            Some(m) => platforms::twitch_line(&m),
            None => vec![],
        };
        assert_eq!(Value::Array(got), c["out"], "irc: {}", line);
    }
    for c in f["kick"].as_array().unwrap() {
        let got = platforms::kick_event(c["ev"].as_str().unwrap(), &c["data"]);
        assert_eq!(Value::Array(got), c["out"], "kick: {} {}", c["ev"], c["data"]);
    }
}

#[test]
fn stats_sama_dengan_js() {
    let f = fx(include_str!("../tests/fixtures/stats.json"));
    let dir = std::env::temp_dir().join(format!("csl-stats-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("analytics.json");
    let _ = std::fs::remove_file(&file);
    let mut s = stats::Stats::new(file.clone());
    let opt = |v: &Value| v.as_i64();
    let mut last = 0;
    for st in f["script"].as_array().unwrap() {
        let at = st["at"].as_i64().unwrap();
        util::set_fake_now(at);
        last = at;
        match st["op"].as_str().unwrap() {
            "tick" => {
                let v = st["v"].as_array().unwrap();
                s.tick(opt(&v[0]), opt(&v[1]), opt(&v[2]), opt(&v[3]));
            }
            "add" => s.add(&st["m"]),
            "like" => s.like(st["n"].as_i64().unwrap()),
            "end" => s.end(),
            o => panic!("op? {}", o),
        }
    }
    util::set_fake_now(last);
    s.save();
    let viewers = &f["viewers"];
    assert_eq!(s.get("cur", viewers), f["get_cur"], "get(cur)");
    // berkas analytics.json: isi sama dengan versi JS
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved, f["saved"], "analytics.json");
    // 40 menit diam: sesi berakhir sendiri
    util::set_fake_now(f["final"].as_i64().unwrap());
    s.tick(None, None, None, None);
    assert_eq!(s.get("cur", viewers), f["after"], "get(cur) setelah sesi berakhir");
    for (id, want) in f["per"].as_object().unwrap() {
        assert_eq!(s.get(id, viewers), *want, "sesi {}", id);
    }
    // dimuat ulang dari berkas
    s.save();
    let s2 = stats::Stats::new(file.clone());
    for (id, want) in f["per"].as_object().unwrap() {
        assert_eq!(s2.get(id, viewers)["report"], want["report"], "muat ulang: sesi {}", id);
    }
    util::set_fake_now(0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parse_amount_beragam() {
    for (a, cur, v) in [("Rp50.000", "Rp", 50000.0), ("$5.00", "$", 5.0), ("\u{20ac}1,50", "\u{20ac}", 1.5), ("Rp1.234.567,89", "Rp", 1234567.89), ("1,234.5 USD", "USD", 1234.5), ("", "?", 0.0)] {
        let (c, x) = stats::parse_amount(a);
        assert_eq!((c.as_str(), x), (cur, v), "{}", a);
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

#[test]
fn tiktok_protobuf_sama_dengan_pustaka_js() {
    let f = fx(include_str!("../tests/fixtures/tt.json"));
    for c in f["cases"].as_array().unwrap() {
        let msg = c["msg"].as_str().unwrap();
        let got = crate::pb::decode(msg, &unhex(c["hex"].as_str().unwrap())).unwrap();
        assert_eq!(got, c["expect"], "dekode {} {}", msg, c["hex"]);
    }
    for c in f["enc"].as_array().unwrap() {
        let want = c["hex"].as_str().unwrap();
        let got = match c["kind"].as_str().unwrap() {
            "heartbeat" => crate::pb::push_frame("0", "hb", &crate::pb::heartbeat_payload(c["room"].as_str().unwrap(), c["seq"].as_u64().unwrap())),
            "enter" => crate::pb::push_frame("0", "im_enter_room", &crate::pb::enter_room_payload(c["room"].as_str().unwrap(), c["uid"].as_str().unwrap())),
            "ack" | "ack0" => crate::pb::push_frame(c["logId"].as_str().unwrap(), "ack", c["ext"].as_str().unwrap().as_bytes()),
            k => panic!("{}", k),
        };
        assert_eq!(hex(&got), want, "enkode {}", c["kind"]);
    }
}

#[test]
fn tiktok_likes_dari_info_room() {
    // port findLikes: angka terbesar dari field berbentuk like/likes/total_like..., cabang pemilik/hadiah dilewati
    let j = serde_json::json!({"data": {"title": "x", "stats": {"like_count": 1500, "other": 3}, "owner": {"like_count": 99999}, "gift": {"likes": 8}, "deep": {"a": {"b": {"c": {"d": {"e": {"likes": 7}}}}}}}});
    assert_eq!(crate::tiktok::likes_of_for_test(&j), Some(1500.0));
    assert_eq!(crate::tiktok::likes_of_for_test(&serde_json::json!({"data": {"stats": {"totalLikes": "2.5"}}})), Some(2.5));
    assert_eq!(crate::tiktok::likes_of_for_test(&serde_json::json!({"data": {"stats": {"total_like": "42"}}})), Some(42.0));
    assert_eq!(crate::tiktok::likes_of_for_test(&serde_json::json!("x")), None);
}
