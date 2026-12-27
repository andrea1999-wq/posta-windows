//! The languages. The Italian text is in the code and is the key; the others come from the site's own files (`testi/en.json`,
//! `testi/de.json`, copied as they are) and from `testi/pc.json` for what only this program says.
use std::{collections::HashMap, fmt::{Display, Write}, sync::{LazyLock, atomic::{AtomicUsize, Ordering}}};

pub const LINGUE: [&str; 3] = ["it", "en", "de"];
static ADESSO: AtomicUsize = AtomicUsize::new(0);
static TESTI: LazyLock<HashMap<String, [String; 2]>> = LazyLock::new(|| {
    let leggi = |s: &str| serde_json::from_str::<HashMap<String, String>>(s).expect("testi del sito");
    let (en, mut de) = (leggi(include_str!("../testi/en.json")), leggi(include_str!("../testi/de.json")));
    let mut o: HashMap<String, [String; 2]> = en.into_iter().filter_map(|(k, e)| { let d = de.remove(&k)?; Some((k, [e, d])) }).collect();
    o.extend(serde_json::from_str::<HashMap<String, [String; 2]>>(include_str!("../testi/pc.json")).expect("testi/pc.json"));
    o
});

pub fn nota(l: &str) -> bool { LINGUE.contains(&l) }
pub fn adesso() -> &'static str { LINGUE[ADESSO.load(Ordering::Relaxed)] }
/// The first of the preferred languages the program knows, otherwise English.
fn decidi(preferite: &[String]) -> usize { preferite.iter().filter_map(|p| p.get(..2)).find_map(|p| LINGUE.iter().position(|l| p.eq_ignore_ascii_case(l))).unwrap_or(1) }
/// True if it's another one than before. None: the computer's.
pub fn usa(scelta: Option<&str>) -> bool {
    let n = scelta.and_then(|s| LINGUE.iter().position(|l| *l == s)).unwrap_or_else(|| decidi(&del_pc()));
    ADESSO.swap(n, Ordering::Relaxed) != n
}
#[cfg(windows)]
fn del_pc() -> Vec<String> {
    use windows::{Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME}, core::PWSTR};
    let (mut quante, mut lungo) = (0, 0);
    let _ = unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut quante, None, &mut lungo) };
    let mut b = vec![0u16; lungo as usize];
    // The names follow one another, separated by a zero.
    if b.is_empty() || unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut quante, Some(PWSTR(b.as_mut_ptr())), &mut lungo) }.is_err() { return vec![] }
    String::from_utf16_lossy(&b).split('\0').filter(|s| !s.is_empty()).map(Into::into).collect()
}
#[cfg(not(windows))]
fn del_pc() -> Vec<String> { ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|n| std::env::var(n).ok()).filter(|v| !v.is_empty()).collect() }

/// Puts the values in place of {0}, {1}..., without reading again what they contain.
pub fn componi(chiave: &str, valori: &[&dyn Display]) -> String {
    let n = ADESSO.load(Ordering::Relaxed);
    // After "§" there's only what tells apart two equal Italian words.
    let mut r = if n == 0 { chiave.split('§').next().unwrap_or_default() } else { TESTI.get(chiave).map_or(chiave, |t| &t[n - 1]) };
    let mut o = String::new();
    while let Some(i) = r.find('{') {
        o.push_str(&r[..i]);
        let v = r.get(i + 1..i + 3).and_then(|s| s.strip_suffix('}')).and_then(|n| n.parse::<usize>().ok()).and_then(|n| valori.get(n));
        r = match v { Some(v) => { let _ = write!(o, "{v}"); &r[i + 3..] } None => { o.push('{'); &r[i + 1..] } };
    }
    o + r
}
macro_rules! tr {
    ($chiave:literal $(, $valore:expr)* $(,)?) => { $crate::lingua::componi($chiave, &[$(&$valore as &dyn std::fmt::Display),*]) };
}

#[cfg(test)]
mod prove {
    use super::*;
    use std::collections::BTreeSet;
    #[test]
    fn sceglie() {
        for (p, l) in [(&["it-IT"][..], "it"), (&["fr-FR", "de-CH", "en"], "de"), (&["de_DE.UTF-8"], "de"), (&["C", "fr"], "en"), (&[], "en")] { assert_eq!(LINGUE[decidi(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>())], l, "{p:?}") }
        assert!(!nota("fr") && !nota("") && nota("de"));
    }
    #[test]
    fn parole_uguali() {
        assert_eq!(TESTI["Annulla§disfa"][0], "Undo");
        ADESSO.store(0, Ordering::Relaxed);
        assert_eq!(componi("Annulla§disfa", &[]), "Annulla");
    }
    /// Every text of the code and of the windows is translated.
    #[test]
    fn completi() {
        let radice = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut mancano = BTreeSet::new(); let mut quanti = 0;
        for (d, e, prima) in [("src", "rs", "tr!(\""), ("ui", "slint", "T.t(\"")] {
            for f in std::fs::read_dir(radice.join(d)).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == e)) {
                let s = std::fs::read_to_string(&f).unwrap();
                for x in s.split("#[cfg(test)]").next().unwrap().split(prima).skip(1) {
                    // "include_str!" ends the same way.
                    if x.starts_with("../") || x.starts_with("editore") { continue }
                    let Some(fine) = x.char_indices().find(|(i, c)| *c == '"' && !x[..*i].ends_with('\\')) else { continue };
                    let k = x[..fine.0].replace("\\\"", "\""); quanti += 1;
                    if !TESTI.contains_key(&k) { mancano.insert(k); }
                }
            }
        }
        assert!(mancano.is_empty(), "da tradurre: {mancano:#?}");
        assert!(quanti > 20);
        let posti = |s: &str| (0..9).filter(|n| s.contains(&format!("{{{n}}}"))).collect::<Vec<_>>();
        for (k, t) in TESTI.iter() { for t in t { assert!(!t.trim().is_empty() && posti(t) == posti(k), "{k} -> {t}") } }
    }
}
