//! Pengaturan bawaan Dock = `DEF.dock` di app.js (COMMON + platDef(true) + avatar:false, max:50) dan `cur('dock')` (digabung dengan pengaturan pengguna).
use serde_json::{json, Map, Value};

// aktivitas per platform: (kunci, warna font bawaan, nyala bawaan: 'd' hanya Pribadi/dock, 'b' dock & overlay, '' mati)
const TT_ACTS: [(&str, &str, &str); 7] = [("Join", "#ffffff", "d"), ("Gift", "#ffd166", "b"), ("Like", "#ff9bb3", ""), ("Follow", "#8be9a8", "b"), ("Share", "#9fd3ff", ""), ("Repost", "#ffb36b", "d"), ("Sub", "#ffe08a", "b")];
const TW_ACTS: [(&str, &str, &str); 5] = [("Sub", "#ffe08a", "b"), ("Gift", "#ffd166", "b"), ("Raid", "#9fd3ff", "b"), ("Announce", "#ffffff", "b"), ("First", "#ffffff", "d")];
const KK_ACTS: [(&str, &str, &str); 5] = [("Sub", "#ffe08a", "b"), ("Gift", "#ffd166", "b"), ("Follow", "#8be9a8", "b"), ("Raid", "#9fd3ff", "b"), ("Reward", "#ffffff", "b")];

pub fn plat_def(dock: bool) -> Map<String, Value> {
    let mut o = Map::new();
    let mut set = |k: &str, v: Value| {
        o.insert(k.to_string(), v);
    };
    for (k, v) in [
        ("ytSc", json!(true)), ("ytScBg", json!("auto")), ("ytScBgC", json!("#ffca28")), ("ytScBgOp", json!(38)), ("ytScFcOn", json!(false)), ("ytScFc", json!("#ffffff")), ("ytScAmt", json!(true)),
        ("ytScHold", json!(3)), ("ytSticker", json!(true)), ("ytMemBadge", json!(true)), ("ytMemNameOn", json!(false)), ("ytMemC", json!("#2ba640")), ("ytModBadge", json!(true)),
        ("ytModNameOn", json!(true)), ("ytModC", json!("#5e84f1")), ("ytGift", json!(false)),
        ("twBits", json!(true)), ("twBitsBg", json!("auto")), ("twBitsBgC", json!("#9c3ee8")), ("twBitsBgOp", json!(38)), ("twBitsFcOn", json!(false)), ("twBitsFc", json!("#ffffff")), ("twBitsAmt", json!(true)),
        ("twBitsHold", json!(3)), ("twHl", json!(true)), ("twMemBadge", json!(true)), ("twMemNameOn", json!(false)), ("twMemC", json!("#b794ff")), ("twVipBadge", json!(true)),
        ("kkKicks", json!(true)), ("kkKicksBg", json!("auto")), ("kkKicksBgC", json!("#53fc18")), ("kkKicksBgOp", json!(38)), ("kkKicksFcOn", json!(false)), ("kkKicksFc", json!("#ffffff")), ("kkKicksAmt", json!(true)),
        ("kkKicksHold", json!(3)), ("kkMemBadge", json!(true)), ("kkMemNameOn", json!(false)), ("kkMemC", json!("#53fc18")), ("kkVipBadge", json!(true)),
    ] {
        set(k, v);
    }
    for (pre, list) in [("tt", &TT_ACTS[..]), ("tw", &TW_ACTS[..]), ("kk", &KK_ACTS[..])] {
        set(&format!("{}Act", pre), json!(true));
        set(&format!("{}GiftMin", pre), json!(0));
        for (k, fc, on) in list {
            set(&format!("{}{}", pre, k), json!(*on == "b" || (*on == "d" && dock)));
            set(&format!("{}{}Bg", pre, k), json!(true));
            set(&format!("{}{}BgC", pre, k), json!("#000000"));
            set(&format!("{}{}BgOp", pre, k), json!(60));
            set(&format!("{}{}Fc", pre, k), json!(fc));
        }
    }
    if dock {
        for (k, v) in [("ttGiftAl", json!(true)), ("ttGiftAlSz", json!(100)), ("ttGiftAlOrder", json!("bottom")), ("ttGiftAlDur", json!(6)), ("ttGiftAlMax", json!(3)), ("ttJoinMax", json!(1)), ("ttLikeTot", json!(true)), ("ttLikeHeart", json!(true)), ("ytGiftAl", json!(true))] {
            set(k, v);
        }
    }
    o
}

fn common() -> Map<String, Value> {
    let v = json!({"fsName": 16, "fsText": 16, "gap": 12, "bg": 90, "max": 300, "fade": 0, "time": false, "viewers": true, "botTag": true, "hideBots": false, "preset": "polos", "anim": "slide", "order": "bottom", "chatBg": false, "chatBgColor": "#000000", "chatBgOp": 60});
    v.as_object().unwrap().clone()
}

/// DEF.dock
pub fn def_dock() -> Map<String, Value> {
    let mut o = common();
    for (k, v) in plat_def(true) {
        o.insert(k, v);
    }
    o.insert("avatar".into(), json!(false));
    o.insert("max".into(), json!(50));
    o
}

/// cur('dock'): bawaan digabung pengaturan pengguna (S.dock) + migrasi lama (alMig, fs, ttJoin)
pub fn cur_dock(user: &Value) -> Map<String, Value> {
    let mut o = def_dock();
    let s = user.as_object().cloned().unwrap_or_default();
    for (k, v) in &s {
        o.insert(k.clone(), v.clone());
    }
    let present = |k: &str| s.get(k).map(|v| !v.is_null()).unwrap_or(false);
    let truthy = |v: &Value| match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|x| x != 0.0).unwrap_or(true),
        Value::String(t) => !t.is_empty(),
        _ => true,
    };
    // alMig
    if !present("ttGiftAl") && present("ttGift") {
        o.insert("ttGiftAl".into(), json!(truthy(&s["ttGift"])));
    }
    if !present("ttGiftAlDur") && present("ttGaDur") {
        o.insert("ttGiftAlDur".into(), s["ttGaDur"].clone());
    }
    if !present("ttGiftAlMax") && present("ttGaMax") {
        o.insert("ttGiftAlMax".into(), s["ttGaMax"].clone());
    }
    if present("fs") && !present("fsName") && !present("fsText") {
        o.insert("fsName".into(), s["fs"].clone());
        o.insert("fsText".into(), s["fs"].clone());
    }
    if !present("ttJoin") && present("joins") {
        o.insert("ttJoin".into(), json!(truthy(&s["joins"])));
    }
    o
}
