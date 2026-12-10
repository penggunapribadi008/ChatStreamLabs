//! Tampilan Chat Dock. Model ini dipakai untuk menghasilkan kelas body dan properti CSS renderer.
use crate::activity::number;
use crate::chat::{s_of, truthy};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub type Properties = BTreeMap<String, String>;

pub struct WindowState<'a> {
    pub locked: bool,
    pub pinned: bool,
    pub preview: bool,
    pub booting: bool,
    pub filter: &'a str,
}

#[derive(Default)]
pub struct DockStyle {
    pub classes: Vec<String>,
    pub root: Properties,
    pub body: Properties,
}

fn rgb(color: &str) -> [u32; 3] {
    let digits: String = color.chars().skip(1).take_while(|c| c.is_ascii_hexdigit()).collect();
    let value = u32::from_str_radix(&digits, 16).unwrap_or(0);
    [(value >> 16) & 255, (value >> 8) & 255, value & 255]
}

impl DockStyle {
    pub fn apply(&mut self, s: &Map<String, Value>, global: &Value, w: &WindowState) {
        let on = |k: &str| truthy(s.get(k));
        let val = |k: &str| s_of(s.get(k));
        let n = |k: &str| s.get(k).map(number).unwrap_or(0.0);
        let mut classes = vec!["dock".to_string()];
        let transparent_chat = !on("chatBg");
        for (class, enabled) in [("preview",w.preview),("locked",w.locked),("pinned",w.locked && w.pinned),
            ("cb",!transparent_chat),("ot",s["order"] == "top")] {
            if enabled { classes.push(class.into()); }
        }
        // Di Dock preset selalu polos. Templat global dan CSS draf berlaku di overlay.
        classes.push("p-polos".into());
        let anim = val("anim");
        classes.push(format!("an-{}", if anim.is_empty() || anim=="auto" { "slide" } else { &anim }));
        for (class, enabled) in [("noanim",w.booting),("sv",on("viewers")),("st",on("time")),
            ("na",!on("avatar")),("nobt",!on("botTag")),("hb",on("hideBots")),("nolt",s.get("ttLikeTot")==Some(&Value::Bool(false)))] {
            if enabled { classes.push(class.into()); }
        }
        if w.filter!="all" { classes.push(format!("f-{}",w.filter)); }
        if global["sendOn"]!=true { classes.push("nosend".into()); }
        if w.locked && global.is_object() && global["lockScroll"]!=false { classes.push("lkscroll".into()); }
        if !w.locked { classes.push("th-spatial".into()); self.body.clear(); }
        self.classes=classes;

        for (var,key) in [("--fsn","fsName"),("--fst","fsText"),("--fs","fsText"),("--gap","gap")] {
            self.root.insert(var.into(),format!("{}px",val(key)));
        }
        let name=n("fsName");
        let text=n("fsText");
        self.root.insert("--bg".into(),(n("bg")/100.0).to_string());
        for (key,x) in [("--p5-scale",text/17.5),("--nr",name/text),("--zn",name/20.0),("--zt",text/20.0)] {
            self.root.insert(key.into(),format!("{x:.3}"));
        }
        let [r,g,b]=rgb(&val("chatBgColor"));
        let a=n("chatBgOp")/100.0;
        self.root.insert("--cbg".into(), if transparent_chat {"transparent".into()} else {format!("rgba({r},{g},{b},{a})")});
        self.body.remove("--ctext");
        if transparent_chat { return; }
        let base=if w.locked {[20.,20.,26.]} else {[20.,21.,26.]};
        let blend=|c:u32,i:usize| f64::from(c)*a+base[i]*(1.0-a);
        let dark=(0.299*blend(r,0)+0.587*blend(g,1)+0.114*blend(b,2))/255.0 < 0.55;
        for (var,light_ink,dark_ink) in [("--ctext","#ffffff","#14110f"),("--yc","#ff8f8a","#b3262c"),
            ("--tcl","#6fe3ee","#0a7f88"),("--wc","#b794ff","#5b21b6"),("--kc","#53fc18","#2a8a0c")] {
            self.body.insert(var.into(),if dark { light_ink } else { dark_ink }.into());
        }
    }
}

pub struct LatestButton {
    pub label: &'static str,
    pub visible: bool,
    pub destination: f64,
}

pub fn latest_button(top: bool, locked: bool, pinned: bool, lock_scroll: bool,
    scroll_top: f64, scroll_height: f64, viewport: f64) -> LatestButton {
    let distance=if top {scroll_top} else {scroll_height-scroll_top-viewport};
    LatestButton {
        label: if top {"↑ Chat terbaru"} else {"↓ Chat terbaru"},
        visible: (!locked || !pinned || lock_scroll) && distance>=70.0,
        destination: if top {0.0} else {scroll_height},
    }
}
