//! The page given to the web view for one message, as webui/shared/srcdoc.ts. The server takes scripts
//! away; the policy written here is the lock that keeps them out: nothing loads except inline styles and data: pictures.
use crate::dark::{self, Tints};
use regex::Regex;
use std::sync::LazyLock;

pub struct Colors {
    pub bottom: String,
    pub caption: String,
    pub link: String,
    pub border: String,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    Light,
    Dark,
}
const RULES: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:; form-action 'none'; base-uri 'none'; frame-src 'none'; script-src 'none'";

pub fn caption(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// On a light sheet the message must not notice that the computer is dark: it would write in white on white.
fn without_dark(css: &str) -> String {
    static SCHEMA: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(^|[^\w-])color-scheme\s*:[^;}]*;?").expect("schema"));
    static ASKS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\(\s*prefers-color-scheme\s*:\s*(dark|light)\s*\)").expect("chiede"));
    ASKS.replace_all(&SCHEMA.replace_all(css, "$1"), |c: &regex::Captures| {
        if c[1].eq_ignore_ascii_case("dark") { "(max-width: 0px)" } else { "(min-width: 0px)" }
    })
    .into_owned()
}
/// A sheet can't close its own element and go on as HTML.
fn closed(css: &str) -> String {
    css.replace("</", "<\\/")
}

pub fn document(html: &str, css: &str, way: Way, drawn: bool, c: &Colors, zoom: f32) -> String {
    build(html, css, way, drawn, c, zoom, None)
}
/// The same under a header of ours, which the message can't cover: it stays in a box of its own, painted below.
pub fn reading(html: &str, css: &str, way: Way, drawn: bool, c: &Colors, zoom: f32, header: &str) -> String {
    build(html, css, way, drawn, c, zoom, Some(header))
}
fn build(html: &str, css: &str, way: Way, drawn: bool, c: &Colors, zoom: f32, header: Option<&str>) -> String {
    let dark = way == Way::Dark;
    let fit = dark && drawn;
    let t = Tints { bottom: c.bottom.clone(), caption: c.caption.clone() };
    let body = if fit { dark::html(html, &t) } else { html.into() };
    let his = if fit {
        dark::css(css, &t)
    } else if dark {
        css.into()
    } else {
        without_dark(css)
    };
    let base = format!(
        "body{{margin:0;padding:20px 24px;font:15px/1.55 'Segoe UI Variable Text',system-ui,'Segoe UI',Roboto,sans-serif;word-wrap:break-word;overflow-wrap:anywhere}}img{{max-width:100%;height:auto}}img:not([src]){{display:inline-block;min-width:1px;min-height:1px;background:rgba(128,128,128,.12)}}pre{{white-space:pre-wrap}}blockquote{{margin:.5em 0 .5em .25em;padding-left:.9em;border-left:3px solid {}}}table{{max-width:100%}}th,td{{overflow-wrap:break-word}}",
        c.border
    );
    // On a light sheet our colours come first: a message with its own background keeps it, or its white text would vanish.
    let before = if !dark {
        "html,body{background:#fff;color:#1d1f23;color-scheme:light}a{color:#1a5fd0}".into()
    } else if fit {
        format!(
            "a{{color:{}}}img[src^=\"data:image/png\"],img[src^=\"data:image/gif\"],img[src^=\"data:image/webp\"],img[src^=\"data:image/svg\"]{{filter:drop-shadow(0 0 .6px rgba(255,255,255,.75))}}",
            c.link
        )
    } else {
        String::new()
    };
    let mut after = if !dark {
        String::new()
    } else if fit {
        format!("html,body{{background:{};color:{};color-scheme:dark}}", c.bottom, c.caption)
    } else {
        format!(
            "html,body{{background:{};color:{};color-scheme:dark}}body *{{color:inherit!important;background-color:transparent!important;border-color:{}!important}}a,a *{{color:{}!important}}",
            c.bottom, c.caption, c.border, c.link
        )
    };
    let body = match header {
        // The room at the end is for the buttons that float over it.
        // The header is in the same page: a message that gives the body a width of its own (PrestaShop's do, by the size of the
        // window: 478px between 501 and 768) would narrow and cut the header too. More precise than theirs, and after them.
        Some(h) => {
            after += "html,body{margin:0!important;padding:0!important;transform:none!important;filter:none!important;perspective:none!important}:root:root,:root:root>body{width:auto!important;min-width:0!important;max-width:none!important}";
            format!(
                "{h}<div style=\"position:relative!important;z-index:0!important;contain:layout!important;overflow-x:auto!important\"><div data-zoom=\"{zoom}\" style=\"box-sizing:border-box!important;margin:0 auto!important;padding:18px 24px 84px!important;touch-action:pan-x pan-y!important;zoom:{zoom}\">{body}</div></div>"
            )
        }
        None => body,
    };
    if zoom != 1.0 && header.is_none() {
        after += &format!("body{{zoom:{zoom}}}")
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"{RULES}\"><meta name=\"referrer\" content=\"no-referrer\"><style>{base}{before}</style><style>{}</style><style>{after}</style></head><body>{body}</body></html>",
        closed(&his)
    )
}

/// Written without formatting: addresses become links.
pub fn from_text(s: &str) -> String {
    static LINK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"https?://[^\s<>"]+[^\s<>".,;:!?)\]']"#).expect("link"));
    let (mut o, mut origin) = (String::from("<pre style=\"font:inherit;margin:0\">"), 0);
    for m in LINK.find_iter(s) {
        let u = caption(m.as_str());
        o += &caption(&s[origin..m.start()]);
        o += &format!("<a href=\"{u}\">{u}</a>");
        origin = m.end()
    }
    o + &caption(&s[origin..]) + "</pre>"
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c() -> Colors {
        Colors { bottom: "#1a1b1f".into(), caption: "#f3f4f8".into(), link: "#7db3ff".into(), border: "#40424b".into() }
    }
    #[test]
    fn nothing_from_outside() {
        for m in [Way::Light, Way::Dark] {
            let d = document("<p>x</p>", "p{}</style><script>1</script>", m, true, &c(), 1.0);
            assert!(d.contains("script-src 'none'") && !d.contains("</style><script>"), "{m:?}")
        }
    }
    #[test]
    fn light_and_dark() {
        let css = "@media (prefers-color-scheme: dark){p{color:#fff}}:root{color-scheme: light dark;}";
        let d = document("<p style=\"color:#000\">x</p>", css, Way::Light, true, &c(), 1.0);
        assert!(d.contains("@media (max-width: 0px)") && !d.contains("light dark") && d.contains("color:#000"));
        assert!(
            document("<p style=\"color:#000\">x</p>", "", Way::Dark, true, &c(), 1.2)
                .contains("<p style=\"color:#f3f4f8\">x</p>")
        );
        assert!(document("x", "", Way::Dark, false, &c(), 1.2).contains("body{zoom:1.2}"));
    }
    #[test]
    fn under_the_header() {
        let d = reading("<p>x</p>", "body{padding:9px}", Way::Light, true, &c(), 1.2, "<posta-header></posta-header>");
        let (h, m) = (d.find("<posta-header>").unwrap(), d.find("<p>x</p>").unwrap());
        assert!(
            h < m
                && d[h..m].contains("contain:layout!important;overflow-x:auto!important")
                && d[h..m].contains("zoom:1.2")
                && !d.contains("body{zoom")
        );
    }
    /// As PrestaShop's messages: the width of the body by the size of the window would narrow the header too.
    #[test]
    fn the_message_does_not_narrow_the_page() {
        let theirs = "@media only screen and (min-width:501px) and (max-width:768px){body{width:478px!important;margin:auto!important}}html body{min-width:600px!important}";
        let d = reading("<p>x</p>", theirs, Way::Light, true, &c(), 1.0, "<posta-header></posta-header>");
        let (them, ours) = (d.find("width:478px").unwrap(), d.find(":root:root>body{width:auto!important").unwrap());
        assert!(
            them < ours && d[ours..].contains("min-width:0!important;max-width:none!important"),
            "ours after theirs, and stronger than html body"
        );
        assert!(
            !document("<p>x</p>", theirs, Way::Light, true, &c(), 1.0).contains(":root:root"),
            "the editor has no header"
        );
    }
    #[test]
    fn plain_text() {
        assert_eq!(
            from_text("vedi https://example.com/a?b=1&c. <b>"),
            "<pre style=\"font:inherit;margin:0\">vedi <a href=\"https://example.com/a?b=1&amp;c\">https://example.com/a?b=1&amp;c</a>. &lt;b&gt;</pre>"
        )
    }
}
