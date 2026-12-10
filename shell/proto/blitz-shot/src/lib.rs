use anyrender::render_to_buffer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_paint::paint_scene;
use blitz_traits::shell::{ColorScheme, Viewport};

use blitz_traits::net::{Bytes, NetHandler, NetProvider, Request};
use std::sync::Arc;

pub mod remote_images;
use remote_images::RemoteImages;
struct DockAssets(Option<RemoteImages>);

impl NetProvider for DockAssets {
    fn fetch(&self, _: usize, request: Request, handler: Box<dyn NetHandler>) {
        let url = request.url;
        let data: Option<&'static [u8]> = match (url.host_str(), url.path()) {
            (Some("dock.invalid"), "/yt.png") => Some(include_bytes!("../../../../assets/yt.png")),
            (Some("dock.invalid"), "/tt.png") => Some(include_bytes!("../../../../assets/tt.png")),
            (Some("dock.invalid"), "/tw.png") => Some(include_bytes!("../../../../assets/tw.png")),
            (Some("dock.invalid"), "/kick.png") => {
                Some(include_bytes!("../../../../assets/kick.png"))
            }
            _ => None,
        };
        if let Some(bytes) = data {
            handler.bytes(url.into(), Bytes::from_static(bytes));
        } else if let Some(bytes) = self.0.as_ref().and_then(|remote| remote.get(&url)) {
            handler.bytes(url.into(), bytes);
        } else {
            handler.error(url.into(), "Aset tidak tersedia di pratinjau lokal".into());
        }
    }
}

pub fn raster(html: &str, width: u32, height: u32, scale: f32) -> Vec<u8> {
    raster_with_images(html, width, height, scale, None)
}

pub fn raster_with_images(
    html: &str,
    width: u32,
    height: u32,
    scale: f32,
    remote: Option<&RemoteImages>,
) -> Vec<u8> {
    let mut doc = HtmlDocument::from_html(
        html,
        DocumentConfig {
            base_url: Some("https://dock.invalid/".into()),
            net_provider: Some(Arc::new(DockAssets(remote.cloned()))),
            ..DocumentConfig::default()
        },
    );
    doc.set_viewport(Viewport::new(width, height, scale, ColorScheme::Dark));
    doc.handle_messages();
    doc.resolve(0.0);
    doc.handle_messages();
    doc.resolve(0.0);
    render_to_buffer::<VelloCpuImageRenderer, _>(
        |scene| paint_scene(scene, &mut doc, scale as f64, width, height, 0, 0),
        width,
        height,
    )
}
