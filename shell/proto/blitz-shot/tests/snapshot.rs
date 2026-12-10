use serde_json::json;
use std::path::Path;
use std::process::Command;

fn snapshot(dir: &Path, message: &str) -> image::RgbaImage {
    let input = dir.join("input.json");
    let output = dir.join("output.png");
    let events = json!([
        {"type":"init","data":{"settings":{"dock":{},"global":{}},"viewers":{"youtube":300,"tiktok":30}}},
        {"type":"msg","data":{"p":"youtube","name":"Rani","text":message}}
    ]);
    std::fs::write(&input, events.to_string()).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_dock-preview"))
        .arg("--snapshot")
        .arg(input)
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success(), "dock-preview gagal membuat snapshot");
    let img = image::open(&output).unwrap().to_rgba8();
    std::fs::remove_file(output).unwrap();
    img
}

#[test]
fn chat_text_changes_pixels_below_the_viewer_header() {
    let dir = std::env::temp_dir().join(format!(
        "csl-preview-snapshot-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let before = snapshot(&dir, "iiiiiiiiii");
    let after = snapshot(&dir, "WWWWWWWWWW");
    std::fs::remove_file(dir.join("input.json")).unwrap();
    std::fs::remove_dir(dir).unwrap();
    assert_eq!(before.dimensions(), (460, 720));
    assert_eq!(before.dimensions(), after.dimensions());
    let changed = before
        .enumerate_pixels()
        .filter(|(x, y, p)| *y > 200 && *p != after.get_pixel(*x, *y))
        .count();
    assert!(
        changed > 30,
        "Teks chat tidak terlihat pada PNG: {changed} piksel berbeda"
    );
}
