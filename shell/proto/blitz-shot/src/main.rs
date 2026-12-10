// blitz-shot <html> <png> [lebar] [tinggi] [skala]  -> render HTML statis memakai Blitz (CPU, tanpa GPU) dan simpan PNG RGBA.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let html = std::fs::read_to_string(&a[1]).expect("html");
    let w: u32 = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(460);
    let h: u32 = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(800);
    let scale: f32 = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(1.0);
    let (pw, ph) = ((w as f32 * scale) as u32, (h as f32 * scale) as u32);
    let t0 = std::time::Instant::now();
    let buf = blitz_shot::raster(&html, pw, ph, scale);
    eprintln!("total {:?}, {} byte", t0.elapsed(), buf.len());
    image::save_buffer(&a[2], &buf, pw, ph, image::ColorType::Rgba8).expect("png");
}
