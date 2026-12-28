//! The message itself: a web view placed inside our window, without network. The only script in it is ours, for the zoom (`pinch.js`): the message has none, the server takes them away and the page forbids them.
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use wry::{NewWindowResponse, Rect, WebView, WebViewBuilder, dpi::{PhysicalPosition, PhysicalSize}};

/// In the pixels of the screen: GTK has a scale of its own, different from the window's.
pub type Spot = (f32, f32, f32, f32);
/// On Linux GTK lays the page out again on its own when it appears, a few turns later and at the wrong size: for a while it's told again.
pub const HITS: u8 = if cfg!(target_os = "linux") { 12 } else { 0 };
#[derive(Default)]
pub struct Page { view: RefCell<Option<WebView>>, place: Cell<Spot>, yes: Cell<bool>, hits: Cell<u8>, html: RefCell<Option<String>> }
pub fn spot(p: Spot) -> Rect { Rect { position: PhysicalPosition::new(p.0.round() as i32, p.1.round() as i32).into(), size: PhysicalSize::new(p.2.round().max(1.0) as u32, p.3.round().max(1.0) as u32).into() } }
pub fn move_to(v: &WebView, p: Spot) {
    #[cfg(target_os = "linux")]
    {
        use {gtk::prelude::{Cast, GtkWindowExt, WidgetExt}, wry::WebViewExtUnix};
        let w = v.webview(); let k = w.scale_factor() as f32;
        if let Some(f) = w.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) { f.resize((p.2 / k).max(1.0) as i32, (p.3 / k).max(1.0) as i32) }
    }
    let _ = v.set_bounds(spot(p));
}

/// On an attachment the right button offers where to put it, in place of the page's own menu.
#[cfg(windows)]
fn right_click(v: &WebView) -> windows::core::Result<()> {
    use webview2_com::{ContextMenuRequestedEventHandler, CustomItemSelectedEventHandler, Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND, ICoreWebView2_11, ICoreWebView2Environment9}, take_pwstr};
    use windows::{Win32::System::Com::IStream, core::{BOOL, HSTRING, Interface, PWSTR}};
    use wry::WebViewExtWindows;
    let page: ICoreWebView2_11 = v.webview().cast()?;
    let maker: ICoreWebView2Environment9 = v.environment().cast()?;
    let asked = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        unsafe {
            let (target, mut linked) = (args.ContextMenuTarget()?, BOOL::default());
            target.HasLinkUri(&mut linked)?;
            if !linked.as_bool() { return Ok(()) }
            let mut u = PWSTR::null();
            target.LinkUri(&mut u)?;
            let Some(base) = attachment_link(&take_pwstr(u)) else { return Ok(()) };
            let l = args.MenuItems()?;
            let mut count = 0;
            l.Count(&mut count)?;
            for _ in 0..count { l.RemoveValueAtIndex(0)? }
            for (n, (label, what_is)) in [(tr!("Scarica"), "salva"), (tr!("Scarica in una cartella…"), "dove")].into_iter().enumerate() {
                let i = maker.CreateContextMenuItem(&HSTRING::from(label), None::<&IStream>, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?;
                let u = format!("{base}{what_is}");
                let chosen = CustomItemSelectedEventHandler::create(Box::new(move |_, _| { let u = u.clone(); crate::app::then(move |a| a.header_command(&u)); Ok(()) }));
                let mut token = 0;
                i.add_CustomItemSelected(&chosen, &mut token)?;
                l.InsertValueAtIndex(n as u32, &i)?;
            }
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe { page.add_ContextMenuRequested(&asked, &mut token) }
}
/// "posta:word/file/3/apri" → "posta:word/file/3/". None: it isn't an attachment. The word is checked when it's used.
#[cfg_attr(not(windows), allow(dead_code))]
fn attachment_link(u: &str) -> Option<String> {
    let mut p = u.strip_prefix("posta:")?.split('/');
    match (p.next(), p.next(), p.next(), p.next(), p.next()) { (Some(w), Some("file"), Some(n), Some(how), None) if how != "tutti" && n.parse::<usize>().is_ok() => Some(format!("posta:{w}/file/{n}/")), _ => None }
}

impl Page {
    pub fn show(&self, html: String) { *self.html.borrow_mut() = Some(html) }
    /// Called at every turn: it follows the space left for it in the window. Made only when the first message is opened.
    pub fn follow<C: ComponentHandle>(&self, f: &C, place: Spot, is_visible: bool, outside: fn(String)) {
        let mut v = self.view.borrow_mut();
        if v.is_none() {
            if !is_visible || place.2 < 10.0 || self.html.borrow().is_none() { return }
            let html = self.html.borrow_mut().take().unwrap_or_default();
            let done_one = WebViewBuilder::new().with_bounds(spot(place)).with_initialization_script(include_str!("pinch.js")).with_incognito(true).with_focused(false).with_devtools(false)
                // On: turned off, WebView2 throws the pinch of the touchpad away before the page sees it. `pinch.js` stops the zoom of the whole page.
                .with_hotkeys_zoom(true).with_html(html)
                .with_navigation_handler(move |u| { let our = u.starts_with("about:") || u.starts_with("data:"); if !our { outside(u) } our })
                .with_new_window_req_handler(move |u, _| { outside(u); NewWindowResponse::Deny })
                .with_download_started_handler(|_, _| false)
                .build_as_child(&f.window().window_handle());
            match done_one { Ok(x) => {
                #[cfg(windows)]
                if let Err(e) = right_click(&x) { eprintln!("tasto destro: {e}") }
                *v = Some(x); self.place.set(place); self.yes.set(true); self.hits.set(HITS) } Err(e) => eprintln!("pagina: {e}") }
            return;
        }
        let Some(x) = v.as_ref() else { return };
        if let Some(h) = self.html.borrow_mut().take() { if let Err(e) = x.load_html(&h) { eprintln!("pagina: {e}") } }
        if is_visible != self.yes.get() { let _ = x.set_visible(is_visible); self.yes.set(is_visible); self.hits.set(HITS) }
        let c = self.hits.get();
        if is_visible && (c > 0 || place != self.place.get()) { move_to(x, place); self.place.set(place); self.hits.set(c.saturating_sub(1)) }
    }
    /// The header drawn again without moving the message. The addresses stay open if they were; with `keep` the menus too.
    /// False: there is no page yet, it has to be shown whole.
    pub fn renew(&self, header: &str, keep: bool) -> bool {
        let v = self.view.borrow();
        let Some(v) = v.as_ref() else { return false };
        let which = if keep { "details" } else { ".z" };
        v.evaluate_script(&format!("(()=>{{const r=document.querySelector('posta-header')?.shadowRoot;if(!r)return;const l=()=>[...r.querySelectorAll('{which}')],o=l().map(d=>d.open);r.innerHTML={};l().forEach((d,n)=>{{d.open=!!o[n]}})}})()", serde_json::Value::from(header))).is_ok()
    }
    pub fn pressed(&self) { if let Some(v) = self.view.borrow().as_ref() { let _ = v.focus_parent(); } }
    pub fn print_out(&self) { if let Some(v) = self.view.borrow().as_ref() { let _ = v.print(); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_right_button_knows_attachments() {
        assert_eq!(attachment_link("posta:w/file/3/apri").as_deref(), Some("posta:w/file/3/"));
        for u in ["posta:w/file/0/tutti", "posta:w/file/x/apri", "posta:w/archivia", "https://example.com/file/3/apri", "posta:w/file/3/apri/x"] { assert_eq!(attachment_link(u), None, "{u}") }
    }
}
