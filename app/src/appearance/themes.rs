//! The same themes and colours of the site (webui/web/src/styles/themes.css), and the names of the pictures.
use crate::{C, document};
use slint::{Color, Image};
use std::{cell::RefCell, collections::HashMap};
include!(concat!(env!("OUT_DIR"), "/icone.rs"));

pub struct Theme {
    pub id: &'static str,
    pub dark: bool,
    /** In this order: fondo, superficie, superficie2, bordo, bordo_forte, testo, testo2, tenue, accento, pieno, pericolo, successo, stella, notifica, giornale, foglio, link. */
    pub tints: [u32; 17],
}
pub const THEMES: &[Theme] = &[
    Theme {
        id: "light",
        dark: false,
        tints: [
            0xf2f3f7, 0xffffff, 0xf4f5f9, 0xe7e8ee, 0xcfd2dc, 0x10131a, 0x454b59, 0x686d7c, 0x0a64f0, 0x0a64f0,
            0xd0232e, 0x15803d, 0xe09600, 0xc2570c, 0x7c4bd0, 0xffffff, 0x0a5fe0,
        ],
    },
    Theme {
        id: "white",
        dark: false,
        tints: [
            0xffffff, 0xffffff, 0xf6f6f8, 0xececf0, 0xcfd2dc, 0x10131a, 0x454b59, 0x686d7c, 0x0a64f0, 0x0a64f0,
            0xd0232e, 0x15803d, 0xe09600, 0xc2570c, 0x7c4bd0, 0xffffff, 0x0a5fe0,
        ],
    },
    Theme {
        id: "sepia",
        dark: false,
        tints: [
            0xefe6d3, 0xfbf5e6, 0xf3ead6, 0xe4d8be, 0xcbbb98, 0x33291a, 0x57482f, 0x75654a, 0x8a5a1c, 0x8a5a1c,
            0xd0232e, 0x15803d, 0xe09600, 0xc2570c, 0x7c4bd0, 0xfbf5e6, 0x7a4c10,
        ],
    },
    Theme {
        id: "dark",
        dark: true,
        tints: [
            0x000000, 0x1a1b1f, 0x26272c, 0x2b2c32, 0x40424b, 0xf3f4f8, 0xbcbfca, 0x9195a2, 0x6aa8ff, 0x0a64f0,
            0xff7b7b, 0x4ade80, 0xffc83d, 0xff9f5f, 0xc0a2fa, 0x1a1b1f, 0x7db3ff,
        ],
    },
    Theme {
        id: "amoled",
        dark: true,
        tints: [
            0x000000, 0x000000, 0x121214, 0x1f2024, 0x3a3c44, 0xf3f4f8, 0xbcbfca, 0x9195a2, 0x6aa8ff, 0x0a64f0,
            0xff7b7b, 0x4ade80, 0xffc83d, 0xff9f5f, 0xc0a2fa, 0x000000, 0x7db3ff,
        ],
    },
    Theme {
        id: "gray",
        dark: true,
        tints: [
            0x1b1b1f, 0x1b1b1f, 0x26262b, 0x303036, 0x494951, 0xe4e2e6, 0xc7c6ca, 0x929096, 0xa8c7fa, 0x0b4a9e,
            0xff7b7b, 0x4ade80, 0xffc83d, 0xff9f5f, 0xc0a2fa, 0x1b1b1f, 0x7db3ff,
        ],
    },
    Theme {
        id: "darcula",
        dark: true,
        tints: [
            0x2b2b2b, 0x313335, 0x3c3f41, 0x434648, 0x5e6163, 0xd6dade, 0xbbc0c5, 0x9a9fa4, 0x6ea6dd, 0x365880,
            0xff7b72, 0x7fae68, 0xffc66d, 0xd78b4a, 0xb294bb, 0x313335, 0x6ea6dd,
        ],
    },
    Theme {
        id: "dracula",
        dark: true,
        tints: [
            0x21222c, 0x282a36, 0x343746, 0x3b3e50, 0x565a75, 0xf8f8f2, 0xd3d4dc, 0x9ea4c4, 0xbd93f9, 0x6b4bb5,
            0xff7777, 0x50fa7b, 0xf1fa8c, 0xffb86c, 0xff79c6, 0x282a36, 0x8be9fd,
        ],
    },
    Theme {
        id: "nord",
        dark: true,
        tints: [
            0x272c36, 0x2e3440, 0x3b4252, 0x414959, 0x5c667b, 0xeceff4, 0xd8dee9, 0xa3adc0, 0x88c0d0, 0x476a94,
            0xe88a93, 0xa3be8c, 0xebcb8b, 0xdd9a80, 0xc5a0be, 0x2e3440, 0x88c0d0,
        ],
    },
];
/// Name, on light backgrounds, for text on dark ones.
pub const TINTS: &[(&str, u32, u32)] = &[
    ("blue", 0x0a64f0, 0x6aa8ff),
    ("teal", 0x0f7480, 0x5cc8d6),
    ("green", 0x157a3c, 0x5fd38a),
    ("orange", 0xbd4d08, 0xffa05c),
    ("red", 0xd0232e, 0xff8585),
    ("pink", 0xc4257e, 0xff8cc6),
    ("purple", 0x7442d0, 0xbb9dfb),
    ("graphite", 0x525866, 0xb4bac8),
];
pub fn tint_label(id: &str) -> String {
    match id {
        "blue" => tr!("Blu"),
        "teal" => tr!("Ottanio"),
        "green" => tr!("Verde"),
        "orange" => tr!("Arancione"),
        "red" => tr!("Rosso"),
        "pink" => tr!("Rosa"),
        "purple" => tr!("Viola"),
        _ => tr!("Grafite"),
    }
}
pub fn label(id: &str) -> String {
    match id {
        "system" => tr!("Come il sistema"),
        "light" => tr!("Chiaro"),
        "white" => tr!("Bianco"),
        "sepia" => tr!("Seppia"),
        "dark" => tr!("Scuro"),
        "gray" => tr!("Grigio scuro"),
        "amoled" => "AMOLED".into(),
        "darcula" => "Darcula".into(),
        "dracula" => "Dracula".into(),
        "nord" => "Nord".into(),
        x => x.into(),
    }
}

pub fn theme(id: &str, pc_dark: bool) -> &'static Theme {
    THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[if pc_dark { 3 } else { 0 }])
}
/// The browser draws letters with stronger strokes than Slint does. With the variable font of Windows 11, which has every weight in
/// between, a little more of it gives the same look; measured on the same words next to Edge. Elsewhere the weights stay as they are.
pub static DENSER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
impl Theme {
    fn color(&self, n: usize) -> Color {
        rgb(self.tints[n])
    }
    /// Text and icons, then the background of buttons: the chosen colour, or the theme's own.
    pub fn accent(&self, tint: &str) -> (u32, u32) {
        match TINTS.iter().skip(1).find(|t| t.0 == tint) {
            Some(t) => (if self.dark { t.2 } else { t.1 }, t.1),
            None => (self.tints[8], self.tints[9]),
        }
    }
    /// From any colour: made as light or as dark as it takes to be read.
    pub fn accent_from(&self, c: u32) -> (u32, u32) {
        (legible(c, self.tints[1]), legible(c, 0xffffff))
    }
    pub fn apply(&self, c: &C<'_>, (acc, full): (u32, u32)) {
        c.set_dark(self.dark);
        if DENSER.load(std::sync::atomic::Ordering::Relaxed) {
            c.set_plain(if self.dark { 480 } else { 450 });
            c.set_semi(if self.dark { 680 } else { 660 });
            c.set_strong(700)
        }
        c.set_bottom(self.color(0));
        c.set_surface(self.color(1));
        c.set_surface2(self.color(2));
        c.set_border(self.color(3));
        c.set_strong_border(self.color(4));
        c.set_caption(self.color(5));
        c.set_text2(self.color(6));
        c.set_muted(self.color(7));
        c.set_accent(rgb(acc));
        c.set_full(rgb(full));
        c.set_active(rgb(acc).with_alpha(if self.dark { 0.18 } else { 0.11 }));
        c.set_veil(if self.dark {
            Color::from_argb_u8(56, 140, 145, 165)
        } else {
            Color::from_argb_u8(33, 116, 120, 136)
        });
        c.set_above(if self.dark {
            Color::from_argb_u8(13, 255, 255, 255)
        } else {
            Color::from_argb_u8(11, 24, 28, 45)
        });
        c.set_box(if self.dark { mix(self.color(5), self.color(1), 0.09) } else { self.color(1) });
        c.set_danger(self.color(10));
        c.set_success(self.color(11));
        c.set_star(self.color(12));
        c.set_notification(self.color(13));
        c.set_newsletter(self.color(14));
    }
    /// For the header of a message (`App::tints`).
    pub fn paper(&self) -> [Color; 8] {
        [15, 5, 7, 4, 16, 9, 10, 3].map(|n| rgb(self.tints[n]))
    }
    pub fn sheet(&self) -> document::Colors {
        let h = |n: usize| format!("#{:06x}", self.tints[n]);
        document::Colors { bottom: h(15), caption: h(5), link: h(16), border: h(4) }
    }
}
fn mix(a: Color, b: Color, k: f32) -> Color {
    let m = |a: u8, b: u8| (a as f32 * k + b as f32 * (1.0 - k)).round() as u8;
    Color::from_rgb_u8(m(a.red(), b.red()), m(a.green(), b.green()), m(a.blue(), b.blue()))
}
pub fn rgb(x: u32) -> Color {
    Color::from_rgb_u8((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
/// How far apart two colours are to the eye, from 1 to 21.
fn contrast(a: u32, b: u32) -> f64 {
    let light = |c: u32| {
        let k = |s: u32| {
            let x = (c >> s & 0xff) as f64 / 255.0;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * k(16) + 0.7152 * k(8) + 0.0722 * k(0) + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}
/// White or black, whichever is read better on that colour.
pub fn ink(on: Color) -> Color {
    let c = (on.red() as u32) << 16 | (on.green() as u32) << 8 | on.blue() as u32;
    if contrast(c, 0xffffff) >= 3.0 { rgb(0xffffff) } else { rgb(0x10131a) }
}
/// The same hue, moved towards white or black until it can be read on `on`.
fn legible(c: u32, on: u32) -> u32 {
    let goal = if contrast(on, 0xffffff) > contrast(on, 0) { 255.0 } else { 0.0 };
    (0..=20)
        .map(|n| {
            [16, 8, 0].iter().fold(0, |o, s| {
                let x = (c >> s & 0xff) as f64;
                o | ((x + (goal - x) * n as f64 / 20.0).round() as u32) << s
            })
        })
        .find(|x| contrast(*x, on) >= 4.5)
        .unwrap_or(goal as u32 * 0x010101)
}
/// The accent colour chosen in Windows.
#[cfg(windows)]
pub fn pc_accent() -> Option<u32> {
    // Written the other way round: blue, green, red.
    let c = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\DWM")
        .and_then(|k| k.get_u32("AccentColor"))
        .ok()?;
    Some((c & 0xff) << 16 | c & 0xff00 | c >> 16 & 0xff)
}
#[cfg(not(windows))]
pub fn pc_accent() -> Option<u32> {
    None
}
/// "#rrggbb" of a mailbox; blue if it isn't one.
pub fn from_text(s: &str) -> Color {
    rgb(hex(s))
}
fn hex(s: &str) -> u32 {
    s.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(TINTS[0].1)
}

pub fn glyph(n: &str) -> Image {
    thread_local!(static DONE: RefCell<HashMap<String, Image>> = Default::default());
    DONE.with_borrow_mut(|m| {
        m.entry(n.into())
            .or_insert_with(|| svg(n).and_then(|b| Image::load_from_svg_data(b).ok()).unwrap_or_default())
            .clone()
    })
}
/// As `avatarColor` of the site: everybody has the same colour everywhere.
pub fn tint_of(addr: &str) -> Color {
    let h = addr.encode_utf16().fold(0u32, |h, c| (h * 31 + c as u32) % 360) as f32;
    let k = |n: f32| {
        let m = (n + h / 30.0) % 12.0;
        let a = 0.55 * 0.48;
        ((0.48 - a * (m - 3.0).min(9.0 - m).clamp(-1.0, 1.0)) * 255.0).round() as u8
    };
    Color::from_rgb_u8(k(0.0), k(8.0), k(4.0))
}
pub fn initials(s: &str) -> String {
    let s = s.replace(['"', '\''], "");
    let o: String = s
        .split(|c: char| c.is_whitespace() || ".@_-".contains(c))
        .filter(|p| !p.is_empty())
        .take(2)
        .filter_map(|p| p.chars().next())
        .collect::<String>()
        .to_uppercase();
    if o.is_empty() { "?".into() } else { o }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choices() {
        assert_eq!(
            (theme("system", true).id, theme("system", false).id, theme("nord", false).id, theme("boh", false).id),
            ("dark", "light", "nord", "light")
        );
        assert_eq!(theme("dark", true).accent("green"), (0x5fd38a, 0x157a3c));
        assert_eq!(theme("sepia", false).accent("blue"), (0x8a5a1c, 0x8a5a1c));
        assert_eq!(
            (initials("Ada Lovelace"), initials("info@example.com"), initials("")),
            ("AL".into(), "IE".into(), "?".into())
        );
    }
    #[test]
    fn colours_that_can_be_read() {
        for t in THEMES {
            for c in [0x000000, 0xffffff, 0xffb900, 0x0078d4, 0x107c10, 0x7a7574] {
                let (acc, full) = t.accent_from(c);
                assert!(contrast(acc, t.tints[1]) >= 4.5 && contrast(full, 0xffffff) >= 4.5, "{} {c:06x}", t.id);
            }
        }
        // Already good: it stays as it is.
        assert_eq!(theme("light", false).accent_from(0x0a5fe0), (0x0a5fe0, 0x0a5fe0));
        assert!((contrast(0, 0xffffff) - 21.0).abs() < 0.01);
    }
    #[test]
    fn written_on_any_mailbox() {
        assert_eq!(
            (ink(rgb(0x0a64f0)), ink(rgb(0xffd54a)), ink(rgb(0xc2570c))),
            (rgb(0xffffff), rgb(0x10131a), rgb(0xffffff))
        )
    }
    #[test]
    fn every_icon_draws() {
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/icons")).unwrap() {
            let n = f.unwrap().path().file_stem().unwrap().to_str().unwrap().to_string();
            assert!(Image::load_from_svg_data(svg(&n).unwrap()).is_ok(), "{n}")
        }
    }
}
