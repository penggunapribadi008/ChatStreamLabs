// blitz-shot <html> <png> [lebar] [tinggi] [skala]  -> render HTML statis memakai Blitz (CPU, tanpa GPU) dan simpan PNG RGBA.
use anyrender::render_to_buffer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_paint::paint_scene;
use blitz_traits::shell::{ColorScheme, Viewport};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let html = std::fs::read_to_string(&a[1]).expect("html");
    let w: u32 = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(460);
    let h: u32 = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(800);
    let scale: f32 = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(1.0);
    let (pw, ph) = ((w as f32 * scale) as u32, (h as f32 * scale) as u32);
    let t0 = std::time::Instant::now();
    let mut doc = HtmlDocument::from_html(&html, DocumentConfig::default());
    doc.set_viewport(Viewport::new(pw, ph, scale, ColorScheme::Dark));
    doc.resolve(0.0);
    let t1 = t0.elapsed();
    let buf = render_to_buffer::<VelloCpuImageRenderer, _>(|scene| paint_scene(scene, &mut doc, scale as f64, pw, ph, 0, 0), pw, ph);
    eprintln!("layout {:?}, total {:?}, {} byte", t1, t0.elapsed(), buf.len());
    image::save_buffer(&a[2], &buf, pw, ph, image::ColorType::Rgba8).expect("png");
}
