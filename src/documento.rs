//! The page given to the web view for one message, as webui/shared/srcdoc.ts. The web view has no scripts; the policy written
//! here is a second lock: nothing loads except inline styles and data: pictures.
use crate::buio::{self, Tinte};
use regex::Regex;
use std::sync::LazyLock;

pub struct Colori { pub fondo: String, pub testo: String, pub link: String, pub bordo: String }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo { Chiaro, Scuro }
const REGOLE: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:; form-action 'none'; base-uri 'none'; frame-src 'none'; script-src 'none'";

pub fn testo(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
/// On a light sheet the message must not notice that the computer is dark: it would write in white on white.
fn senza_buio(css: &str) -> String {
    static SCHEMA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(^|[^\w-])color-scheme\s*:[^;}]*;?").expect("schema"));
    static CHIEDE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\(\s*prefers-color-scheme\s*:\s*(dark|light)\s*\)").expect("chiede"));
    CHIEDE.replace_all(&SCHEMA.replace_all(css, "$1"), |c: &regex::Captures| if c[1].eq_ignore_ascii_case("dark") { "(max-width: 0px)" } else { "(min-width: 0px)" }).into_owned()
}
/// A sheet can't close its own element and go on as HTML.
fn chiuso(css: &str) -> String { css.replace("</", "<\\/") }

pub fn documento(html: &str, css: &str, modo: Modo, disegnato: bool, c: &Colori, scala: f32) -> String {
    let scuro = modo == Modo::Scuro;
    let adatta = scuro && disegnato;
    let t = Tinte { fondo: c.fondo.clone(), testo: c.testo.clone() };
    let corpo = if adatta { buio::html(html, &t) } else { html.into() };
    let suo = if adatta { buio::css(css, &t) } else if scuro { css.into() } else { senza_buio(css) };
    let base = format!("body{{margin:0;padding:20px 24px;font:15px/1.55 system-ui,'Segoe UI',Roboto,sans-serif;word-wrap:break-word;overflow-wrap:anywhere}}img{{max-width:100%;height:auto}}img:not([src]){{display:inline-block;min-width:1px;min-height:1px;background:rgba(128,128,128,.12)}}pre{{white-space:pre-wrap}}blockquote{{margin:.5em 0 .5em .25em;padding-left:.9em;border-left:3px solid {}}}table{{max-width:100%}}", c.bordo);
    // On a light sheet our colours come first: a message with its own background keeps it, or its white text would vanish.
    let prima = if !scuro { "html,body{background:#fff;color:#1d1f23;color-scheme:light}a{color:#1a5fd0}".into() }
        else if adatta { format!("a{{color:{}}}img[src^=\"data:image/png\"],img[src^=\"data:image/gif\"],img[src^=\"data:image/webp\"],img[src^=\"data:image/svg\"]{{filter:drop-shadow(0 0 .6px rgba(255,255,255,.75))}}", c.link) }
        else { String::new() };
    let mut dopo = if !scuro { String::new() }
        else if adatta { format!("html,body{{background:{};color:{};color-scheme:dark}}", c.fondo, c.testo) }
        else { format!("html,body{{background:{};color:{};color-scheme:dark}}body *{{color:inherit!important;background-color:transparent!important;border-color:{}!important}}a,a *{{color:{}!important}}", c.fondo, c.testo, c.bordo, c.link) };
    if scala != 1.0 { dopo += &format!("body{{zoom:{scala}}}") }
    format!("<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"{REGOLE}\"><meta name=\"referrer\" content=\"no-referrer\"><style>{base}{prima}</style><style>{}</style><style>{dopo}</style></head><body>{corpo}</body></html>", chiuso(&suo))
}

/// Written without formatting: addresses become links.
pub fn da_testo(s: &str) -> String {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https?://[^\s<>"]+[^\s<>".,;:!?)\]']"#).expect("link"));
    let (mut o, mut da) = (String::from("<pre style=\"font:inherit;margin:0\">"), 0);
    for m in LINK.find_iter(s) { let u = testo(m.as_str()); o += &testo(&s[da..m.start()]); o += &format!("<a href=\"{u}\">{u}</a>"); da = m.end() }
    o + &testo(&s[da..]) + "</pre>"
}

#[cfg(test)]
mod prove {
    use super::*;
    fn c() -> Colori { Colori { fondo: "#1a1b1f".into(), testo: "#f3f4f8".into(), link: "#7db3ff".into(), bordo: "#40424b".into() } }
    #[test]
    fn niente_da_fuori() {
        for m in [Modo::Chiaro, Modo::Scuro] { let d = documento("<p>x</p>", "p{}</style><script>1</script>", m, true, &c(), 1.0); assert!(d.contains("script-src 'none'") && !d.contains("</style><script>"), "{m:?}") }
    }
    #[test]
    fn chiaro_e_scuro() {
        let css = "@media (prefers-color-scheme: dark){p{color:#fff}}:root{color-scheme: light dark;}";
        let d = documento("<p style=\"color:#000\">x</p>", css, Modo::Chiaro, true, &c(), 1.0);
        assert!(d.contains("@media (max-width: 0px)") && !d.contains("light dark") && d.contains("color:#000"));
        assert!(documento("<p style=\"color:#000\">x</p>", "", Modo::Scuro, true, &c(), 1.2).contains("<p style=\"color:#f3f4f8\">x</p>"));
        assert!(documento("x", "", Modo::Scuro, false, &c(), 1.2).contains("body{zoom:1.2}"));
    }
    #[test]
    fn testo_semplice() { assert_eq!(da_testo("vedi https://example.com/a?b=1&c. <b>"), "<pre style=\"font:inherit;margin:0\">vedi <a href=\"https://example.com/a?b=1&amp;c\">https://example.com/a?b=1&amp;c</a>. &lt;b&gt;</pre>") }
}
