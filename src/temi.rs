//! The same themes and colours of the site (webui/web/src/styles.css), and the names of the pictures.
use crate::{C, Finestra, documento};
use slint::{Color, ComponentHandle, Image};
use std::{cell::RefCell, collections::HashMap};
include!(concat!(env!("OUT_DIR"), "/icone.rs"));

pub struct Tema { pub id: &'static str, pub scuro: bool, /** fondo, superficie, superficie2, bordo, bordo_forte, testo, testo2, tenue, accento, pieno, pericolo, successo, stella, notifica, giornale, foglio, link. */ pub tinte: [u32; 17] }
pub const TEMI: &[Tema] = &[
    Tema { id: "light", scuro: false, tinte: [0xf2f3f7, 0xffffff, 0xf4f5f9, 0xe7e8ee, 0xcfd2dc, 0x10131a, 0x454b59, 0x686d7c, 0x0a64f0, 0x0a64f0, 0xd0232e, 0x15803d, 0xe09600, 0xc2570c, 0x7c4bd0, 0xffffff, 0x0a5fe0] },
    Tema { id: "white", scuro: false, tinte: [0xffffff, 0xffffff, 0xf6f6f8, 0xececf0, 0xcfd2dc, 0x10131a, 0x454b59, 0x686d7c, 0x0a64f0, 0x0a64f0, 0xd0232e, 0x15803d, 0xe09600, 0xc2570c, 0x7c4bd0, 0xffffff, 0x0a5fe0] },
    Tema { id: "sepia", scuro: false, tinte: [0xefe6d3, 0xfbf5e6, 0xf3ead6, 0xe4d8be, 0xcbbb98, 0x33291a, 0x57482f, 0x75654a, 0x8a5a1c, 0x8a5a1c, 0xd0232e, 0x15803d, 0xe09600, 0xc2570c, 0x7c4bd0, 0xfbf5e6, 0x7a4c10] },
    Tema { id: "dark", scuro: true, tinte: [0x000000, 0x1a1b1f, 0x26272c, 0x2b2c32, 0x40424b, 0xf3f4f8, 0xbcbfca, 0x9195a2, 0x6aa8ff, 0x0a64f0, 0xff7b7b, 0x4ade80, 0xffc83d, 0xff9f5f, 0xc0a2fa, 0x1a1b1f, 0x7db3ff] },
    Tema { id: "amoled", scuro: true, tinte: [0x000000, 0x000000, 0x121214, 0x1f2024, 0x3a3c44, 0xf3f4f8, 0xbcbfca, 0x9195a2, 0x6aa8ff, 0x0a64f0, 0xff7b7b, 0x4ade80, 0xffc83d, 0xff9f5f, 0xc0a2fa, 0x000000, 0x7db3ff] },
    Tema { id: "gray", scuro: true, tinte: [0x1b1b1f, 0x1b1b1f, 0x26262b, 0x303036, 0x494951, 0xe4e2e6, 0xc7c6ca, 0x929096, 0xa8c7fa, 0x0b4a9e, 0xff7b7b, 0x4ade80, 0xffc83d, 0xff9f5f, 0xc0a2fa, 0x1b1b1f, 0x7db3ff] },
    Tema { id: "darcula", scuro: true, tinte: [0x2b2b2b, 0x313335, 0x3c3f41, 0x434648, 0x5e6163, 0xd6dade, 0xbbc0c5, 0x9a9fa4, 0x6ea6dd, 0x365880, 0xff7b72, 0x7fae68, 0xffc66d, 0xd78b4a, 0xb294bb, 0x313335, 0x6ea6dd] },
    Tema { id: "dracula", scuro: true, tinte: [0x21222c, 0x282a36, 0x343746, 0x3b3e50, 0x565a75, 0xf8f8f2, 0xd3d4dc, 0x9ea4c4, 0xbd93f9, 0x6b4bb5, 0xff7777, 0x50fa7b, 0xf1fa8c, 0xffb86c, 0xff79c6, 0x282a36, 0x8be9fd] },
    Tema { id: "nord", scuro: true, tinte: [0x272c36, 0x2e3440, 0x3b4252, 0x414959, 0x5c667b, 0xeceff4, 0xd8dee9, 0xa3adc0, 0x88c0d0, 0x476a94, 0xe88a93, 0xa3be8c, 0xebcb8b, 0xdd9a80, 0xc5a0be, 0x2e3440, 0x88c0d0] },
];
/// Name, on light backgrounds, for text on dark ones.
pub const TINTE: &[(&str, u32, u32)] = &[
    ("blue", 0x0a64f0, 0x6aa8ff),
    ("teal", 0x0f7480, 0x5cc8d6),
    ("green", 0x157a3c, 0x5fd38a),
    ("orange", 0xbd4d08, 0xffa05c),
    ("red", 0xd0232e, 0xff8585),
    ("pink", 0xc4257e, 0xff8cc6),
    ("purple", 0x7442d0, 0xbb9dfb),
    ("graphite", 0x525866, 0xb4bac8),
];
pub fn nome(id: &str) -> String { match id { "system" => tr!("Come il sistema"), "light" => tr!("Chiaro"), "white" => tr!("Bianco"), "sepia" => tr!("Seppia"), "dark" => tr!("Scuro"), "gray" => tr!("Grigio scuro"), "amoled" => "AMOLED".into(), "darcula" => "Darcula".into(), "dracula" => "Dracula".into(), "nord" => "Nord".into(), x => x.into() } }

pub fn tema(id: &str, pc_scuro: bool) -> &'static Tema { TEMI.iter().find(|t| t.id == id).unwrap_or(&TEMI[if pc_scuro { 3 } else { 0 }]) }
impl Tema {
    fn colore(&self, n: usize) -> Color { rgb(self.tinte[n]) }
    /// Text and icons, then the background of buttons: the chosen colour, or the theme's own.
    fn accento(&self, tinta: &str) -> (u32, u32) { match TINTE.iter().skip(1).find(|t| t.0 == tinta) { Some(t) => (if self.scuro { t.2 } else { t.1 }, t.1), None => (self.tinte[8], self.tinte[9]) } }
    pub fn applica(&self, f: &Finestra, tinta: &str) {
        let c = f.global::<C>();
        let (acc, pieno) = self.accento(tinta);
        c.set_scuro(self.scuro);
        c.set_fondo(self.colore(0)); c.set_superficie(self.colore(1)); c.set_superficie2(self.colore(2)); c.set_bordo(self.colore(3)); c.set_bordo_forte(self.colore(4));
        c.set_testo(self.colore(5)); c.set_testo2(self.colore(6)); c.set_tenue(self.colore(7));
        c.set_accento(rgb(acc)); c.set_pieno(rgb(pieno)); c.set_attivo(rgb(acc).with_alpha(if self.scuro { 0.18 } else { 0.11 }));
        c.set_velo(if self.scuro { Color::from_argb_u8(56, 140, 145, 165) } else { Color::from_argb_u8(33, 116, 120, 136) });
        c.set_sopra(if self.scuro { Color::from_argb_u8(13, 255, 255, 255) } else { Color::from_argb_u8(11, 24, 28, 45) });
        c.set_pericolo(self.colore(10)); c.set_successo(self.colore(11)); c.set_stella(self.colore(12)); c.set_notifica(self.colore(13)); c.set_giornale(self.colore(14));
    }
    pub fn foglio(&self) -> documento::Colori { let h = |n: usize| format!("#{:06x}", self.tinte[n]); documento::Colori { fondo: h(15), testo: h(5), link: h(16), bordo: h(4) } }
}
pub fn rgb(x: u32) -> Color { Color::from_rgb_u8((x >> 16) as u8, (x >> 8) as u8, x as u8) }
/// "#rrggbb" of a mailbox; blue if it isn't one.
pub fn da_testo(s: &str) -> Color { rgb(s.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(TINTE[0].1)) }

pub fn icona(n: &str) -> Image {
    thread_local!(static FATTE: RefCell<HashMap<String, Image>> = Default::default());
    FATTE.with_borrow_mut(|m| m.entry(n.into()).or_insert_with(|| svg(n).and_then(|b| Image::load_from_svg_data(b).ok()).unwrap_or_default()).clone())
}
/// As `avatarColor` of the site: everybody has the same colour everywhere.
pub fn tinta_di(indirizzo: &str) -> Color {
    let h = indirizzo.encode_utf16().fold(0u32, |h, c| (h * 31 + c as u32) % 360) as f32;
    let k = |n: f32| { let m = (n + h / 30.0) % 12.0; let a = 0.55 * 0.48; ((0.48 - a * (m - 3.0).min(9.0 - m).clamp(-1.0, 1.0)) * 255.0).round() as u8 };
    Color::from_rgb_u8(k(0.0), k(8.0), k(4.0))
}
pub fn iniziali(s: &str) -> String {
    let s = s.replace(['"', '\''], "");
    let o: String = s.split(|c: char| c.is_whitespace() || ".@_-".contains(c)).filter(|p| !p.is_empty()).take(2).filter_map(|p| p.chars().next()).collect::<String>().to_uppercase();
    if o.is_empty() { "?".into() } else { o }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn scelte() {
        assert_eq!((tema("system", true).id, tema("system", false).id, tema("nord", false).id, tema("boh", false).id), ("dark", "light", "nord", "light"));
        assert_eq!(tema("dark", true).accento("green"), (0x5fd38a, 0x157a3c));
        assert_eq!(tema("sepia", false).accento("blue"), (0x8a5a1c, 0x8a5a1c));
        assert_eq!((iniziali("Ada Lovelace"), iniziali("info@example.com"), iniziali("")), ("AL".into(), "IE".into(), "?".into()));
    }
    #[test]
    fn ogni_icona_si_disegna() { for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/icone")).unwrap() { let n = f.unwrap().path().file_stem().unwrap().to_str().unwrap().to_string(); assert!(Image::load_from_svg_data(svg(&n).unwrap()).is_ok(), "{n}") } }
}
