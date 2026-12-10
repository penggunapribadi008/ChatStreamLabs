//! Memutar urutan pengaturan, status dan posisi scroll untuk tes pembanding renderer Dock.
use dock_core::{defaults::cur_dock,dock_style::{DockStyle,WindowState,latest_button},header::{Platforms,elapsed}};
use serde_json::{json,Value};

fn main(){
    let steps:Vec<Value>=serde_json::from_reader(std::io::stdin().lock()).unwrap();
    let mut frames=Vec::new();
    let mut platforms=Platforms::default();
    let mut style=DockStyle::default();
    for c in steps {
        platforms.update(&c["enabled"]);
        let filter=platforms.filter(c["filter"].as_str().unwrap_or("all"));
        let w=WindowState{locked:c["locked"]==true,pinned:c["pinned"]==true,preview:c["preview"]==true,booting:c["booting"]==true,filter};
        let settings=cur_dock(&c["settings"]);
        style.apply(&settings,&c["global"],&w);
        let h=platforms.header(&c["viewers"],&c["likes"],&c["status"]);
        let rows:Vec<_>=h.rows.iter().map(|r| json!([r.enabled,r.viewers,r.status])).collect();
        let pos=|i:usize|c["scroll"][i].as_f64().unwrap();
        let btn=latest_button(settings["order"]=="top",w.locked,w.pinned,style.classes.iter().any(|v|v=="lkscroll"),pos(0),pos(1),pos(2));
        frames.push(json!({"classes":style.classes,"root":style.root,"body":style.body,"filter":filter,"options":platforms.filters(),
            "rows":rows,"total":h.total,"likes":h.likes,"since":elapsed(c["now"].as_i64().unwrap(),c["since"].as_i64()),
            "latest":[btn.label,btn.visible,btn.destination]}));
    }
    println!("{}",json!(frames));
}
