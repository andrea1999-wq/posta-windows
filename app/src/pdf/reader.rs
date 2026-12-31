//! An attached PDF, read inside Posta: a web view of its own over the whole window, with the same PDF.js as the site (`pdf/`).
//! It's apart from the one of the messages, which has no script and must never have one. It asks nothing of the network: page, PDF.js
//! and document come from here, and its policy allows nothing else.
use crate::{
    app::{App, then},
    file,
    page::{HITS, Spot, move_to, spot},
};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::{borrow::Cow, cell::RefCell, io::Read, rc::Rc};
use wry::{NewWindowResponse, WebView, WebViewBuilder, http::Response};

include!(concat!(env!("OUT_DIR"), "/pdf.rs"));
const SCHEME: &str = "postapdf";
const POLICY: &str = "default-src 'none'; script-src 'self' postapdf:; worker-src 'self' postapdf:; connect-src 'self' postapdf:; style-src 'self' postapdf: 'unsafe-inline'; img-src 'self' postapdf: data: blob:; font-src 'self' postapdf: data: blob:; base-uri 'none'; form-action 'none'";

struct Reader {
    v: WebView,
    place: Spot,
    hits: u8,
    /** Which attachment of the open message. */
    n: usize,
}
thread_local!(static R: RefCell<Option<Reader>> = const { RefCell::new(None) });

fn mime_type(p: &str) -> &'static str {
    match p.rsplit_once('.').map(|x| x.1) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}
fn unpacked(p: &str) -> Option<Vec<u8>> {
    let mut o = vec![];
    flate2::read::GzDecoder::new(packed(p)?).read_to_end(&mut o).ok()?;
    Some(o)
}
fn answer(p: &str, b: Option<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let r = Response::builder()
        .status(if b.is_some() { 200 } else { 404 })
        .header("content-type", mime_type(p))
        .header("content-security-policy", POLICY)
        .header("x-content-type-options", "nosniff")
        .header("cache-control", "no-store");
    r.body(Cow::Owned(b.unwrap_or_default())).unwrap_or_default()
}

pub fn is_open() -> bool {
    R.with_borrow(|r| r.is_some())
}
/// `false`: there's no reader here, whoever asked opens it in another way.
pub fn open(a: &Rc<App>, n: usize, name: &str, bytes: Vec<u8>) -> bool {
    close();
    let t = a.theme();
    let [surface, text, muted, border, accent, full, _, veil] = a.tints().map(crate::header::css);
    let icon = |k: &str| crate::header::glyph(k);
    let info = json!({
        "name": name,
        "dark": t.dark,
        "colors": {
            "back": t.sheet().border,
            "surface": surface,
            "text": text,
            "muted": muted,
            "border": border,
            "accent": accent,
            "full": full,
            "veil": veil,
        },
        "icons": {
            "smaller": icon("i_zoom_out"),
            "bigger": icon("i_zoom_in"),
            "save": icon("i_download"),
            "close": icon("i_close"),
        },
        "words": {
            "smaller": tr!("Rimpicciolisci"),
            "bigger": tr!("Ingrandisci"),
            "whole": tr!("Torna alla larghezza della finestra"),
            "save": tr!("Scarica"),
            "close": tr!("Chiudi"),
            "page": tr!("Pagina {0} di {1}", "{0}", "{1}"),
            "opening": tr!("Apro il PDF…"),
            "open": tr!("Apri"),
            "locked": tr!("Questo PDF è protetto da password."),
            "wrong": tr!("Password sbagliata. Riprova."),
            "broken": tr!("Questo PDF non si può mostrare: il file è rovinato o non è un PDF. Puoi comunque scaricarlo."),
        },
    })
    .to_string();
    let place = room(a);
    let made = WebViewBuilder::new()
        .with_bounds(spot(place))
        .with_incognito(true)
        .with_devtools(false)
        .with_focused(true)
        .with_hotkeys_zoom(true)
        .with_back_forward_navigation_gestures(false)
        .with_custom_protocol(SCHEME.into(), move |_, q| {
            let p = q.uri().path().trim_start_matches('/');
            answer(
                p,
                match p {
                    "file" => Some(bytes.clone()),
                    "info.json" => Some(info.clone().into_bytes()),
                    p => unpacked(p),
                },
            )
        })
        .with_url(format!("{SCHEME}://localhost/index.html"))
        .with_ipc_handler(|r| {
            let t = r.into_body();
            then(move |a| arrived(a, &serde_json::from_str(&t).unwrap_or_default()))
        })
        .with_navigation_handler(|u| ours(&u))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .build_as_child(&a.f.window().window_handle());
    match made {
        Ok(v) => {
            let _ = v.focus();
            R.set(Some(Reader { v, place, hits: HITS, n }));
            true
        }
        Err(e) => {
            eprintln!("lettore PDF: {e}");
            false
        }
    }
}
fn ours(u: &str) -> bool {
    u.starts_with("postapdf://localhost/") || u.starts_with("http://postapdf.localhost/")
}
pub fn close() {
    if let Some(r) = R.take() {
        let _ = r.v.focus_parent();
        crate::page::uncovered()
    }
}
fn arrived(a: &Rc<App>, v: &Value) {
    let Some(n) = R.with_borrow(|r| r.as_ref().map(|r| r.n)) else { return };
    match v["t"].as_str().unwrap_or("") {
        "close" => close(),
        "save" => a.attachment(n, "salva"),
        "link" => file::outside_page(v["u"].as_str().unwrap_or("").into()),
        #[cfg(debug_assertions)]
        "drawn" => {
            println!("PDF: disegnata la pagina {}", v["n"]);
            DRAWN.set(true)
        }
        "broken" => eprintln!("PDF: {}", v["why"]),
        _ => {}
    }
}
/// The whole window, less the row where a notice says what was saved.
fn room(a: &App) -> Spot {
    let (s, k) = (a.f.window().size(), a.f.window().scale_factor());
    (0.0, 0.0, s.width as f32, s.height as f32 - if a.f.get_notice_open() { 64.0 * k } else { 0.0 })
}
/// At every turn. What opens in its place, or a message that goes away, closes it.
pub fn follow(a: &App) {
    if !is_open() {
        return;
    }
    let f = &a.f;
    if f.get_screen() != "posta"
        || f.get_sheet_open()
        || f.get_composing()
        || f.get_question_open()
        || a.current().is_none()
    {
        return close();
    }
    let place = room(a);
    R.with_borrow_mut(|r| {
        if let Some(r) = r
            && (r.hits > 0 || place != r.place)
        {
            move_to(&r.v, place);
            r.place = place;
            r.hits = r.hits.saturating_sub(1)
        }
    });
}
#[cfg(debug_assertions)]
thread_local!(static DRAWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
/// For the guided try-outs: a press of its buttons, or whether it has drawn a page.
#[cfg(debug_assertions)]
pub fn try_out(c: &str) {
    if c == "pronto" {
        if !DRAWN.get() {
            eprintln!("il PDF non si è visto");
            std::process::exit(1)
        }
        return;
    }
    R.with_borrow(|r| {
        if let Some(r) = r {
            let _ = r.v.evaluate_script(&match c {
                "grande" => "document.querySelectorAll('#tools button')[2].click()".to_string(),
                "chiudi" => "document.querySelectorAll('#tools button')[4].click()".into(),
                "salva" => "document.querySelectorAll('#tools button')[3].click()".into(),
                x => {
                    format!("document.querySelector('#key').value={x:?};document.querySelector('form').requestSubmit()")
                }
            });
        } else {
            eprintln!("il lettore PDF non è aperto");
            std::process::exit(1)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everything_is_inside() {
        for p in [
            "index.html",
            "reader.js",
            "reader.css",
            "lib/pdf.min.mjs",
            "lib/pdf.worker.min.mjs",
            "lib/cmaps/UniJIS-UTF16-H.bcmap",
            "lib/wasm/openjpeg_nowasm_fallback.js",
            "lib/LICENSE",
        ] {
            assert!(unpacked(p).is_some_and(|b| b.len() > 100), "{p}")
        }
        assert!(unpacked("../Cargo.toml").is_none() && unpacked("").is_none());
        assert_eq!((answer("x", None).status().as_u16(), answer("a.mjs", Some(vec![1])).status().as_u16()), (404, 200));
    }
    #[test]
    fn nothing_from_outside() {
        assert!(ours("postapdf://localhost/index.html") && ours("http://postapdf.localhost/index.html"));
        assert!(
            !ours("https://example.com/")
                && !ours("http://postapdf.localhost.example.com/")
                && !ours("file:///etc/passwd")
        );
        assert!(!POLICY.contains("http") && !POLICY.contains('*') && !POLICY.contains("unsafe-eval"));
    }
}
