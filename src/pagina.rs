//! The message itself: a web view placed inside our window, without scripts and without network.
use slint::ComponentHandle;
use wry::{NewWindowResponse, Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}};

pub struct Pagina { vista: WebView }
fn posto(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(w.max(1.0), h.max(1.0)).into() } }

impl Pagina {
    /// The window must already be on screen.
    pub fn nuova<C: ComponentHandle>(f: &C, dove: (f32, f32, f32, f32), html: &str, fuori: impl Fn(String) + Clone + 'static) -> Result<Self, String> {
        let altro = fuori.clone();
        let vista = WebViewBuilder::new().with_bounds(posto(dove.0, dove.1, dove.2, dove.3)).with_javascript_disabled().with_incognito(true).with_focused(false).with_html(html)
            .with_navigation_handler(move |u| { let nostra = u.starts_with("about:") || u.starts_with("data:"); if !nostra { fuori(u) } nostra })
            .with_new_window_req_handler(move |u, _| { altro(u); NewWindowResponse::Deny })
            .build_as_child(&f.window().window_handle()).map_err(|e| e.to_string())?;
        Ok(Pagina { vista })
    }
    pub fn sposta(&self, dove: (f32, f32, f32, f32)) { let _ = self.vista.set_bounds(posto(dove.0, dove.1, dove.2, dove.3)); }
}
