//! Le lingue dell'app. Il testo italiano sta nel codice e fa da chiave, le altre lingue sono in testi.json.
//! Vale la lingua scelta nelle impostazioni di Posta, che la lascia in un cookie; altrimenti quella del PC.
use std::{collections::HashMap, fmt::{Display, Write}, sync::{LazyLock, atomic::{AtomicUsize, Ordering}}};

const LINGUE: [&str; 3] = ["it", "en", "de"];
static ADESSO: AtomicUsize = AtomicUsize::new(0);
static TESTI: LazyLock<HashMap<String, [String; 2]>> = LazyLock::new(|| serde_json::from_str(include_str!("testi.json")).expect("testi.json"));

pub fn nota(l: &str) -> bool { LINGUE.contains(&l) }
/// La prima delle lingue preferite che l'app conosce, altrimenti l'inglese.
fn decidi(preferite: &[String]) -> usize { preferite.iter().filter_map(|p| p.get(..2)).find_map(|p| LINGUE.iter().position(|l| p.eq_ignore_ascii_case(l))).unwrap_or(1) }
/// Cambia lingua; vero se è diversa da prima.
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
    // I nomi sono uno dopo l'altro, separati da uno zero.
    if b.is_empty() || unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut quante, Some(PWSTR(b.as_mut_ptr())), &mut lungo) }.is_err() { return vec![] }
    String::from_utf16_lossy(&b).split('\0').filter(|s| !s.is_empty()).map(Into::into).collect()
}
#[cfg(not(windows))]
fn del_pc() -> Vec<String> { ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|n| std::env::var(n).ok()).filter(|v| !v.is_empty()).collect() }

/// Mette i valori al posto di {0}, {1}…, senza rileggere quello che contengono.
pub fn componi(chiave: &'static str, valori: &[&dyn Display]) -> String {
    let n = ADESSO.load(Ordering::Relaxed);
    let mut r = if n == 0 { chiave } else { TESTI.get(chiave).map_or(chiave, |t| &t[n - 1]) };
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
/// Per le finestre in ui/: testi.js lo legge prima di mostrarle.
pub fn per_pagine() -> String {
    let n = ADESSO.load(Ordering::Relaxed);
    let t: HashMap<&String, &String> = if n == 0 { HashMap::new() } else { TESTI.iter().map(|(k, t)| (k, &t[n - 1])).collect() };
    format!("window.POSTA_TESTI={}", serde_json::json!({"lingua": LINGUE[n], "testi": t}))
}

#[cfg(test)]
mod prove {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn sceglie() {
        for (p, l) in [(&["it-IT"][..], "it"), (&["fr-FR", "de-CH", "en"], "de"), (&["de_DE.UTF-8"], "de"), (&["C", "fr"], "en"), (&[], "en")] { assert_eq!(LINGUE[decidi(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>())], l, "{p:?}") }
        assert!(!nota("fr") && !nota("") && nota("de"));
    }
    /// Ogni testo del codice e delle finestre è tradotto, niente avanza, e i valori ci sono tutti.
    #[test]
    fn completi() {
        fn fra<'a>(s: &'a str, prima: &str, chiude: char) -> Vec<&'a str> { s.split(prima).skip(1).filter_map(|x| { let f = x.char_indices().find(|(i, c)| *c == chiude && !x[..*i].ends_with('\\'))?.0; Some(&x[..f]) }).collect() }
        let radice = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let leggi = |d: &str, e: &str| std::fs::read_dir(radice.join(d)).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == e)).map(|p| std::fs::read_to_string(p).unwrap()).collect::<Vec<_>>();
        let mut usati = HashSet::new();
        for s in leggi("src", "rs") { for k in fra(&s.split("#[cfg(test)]").next().unwrap().replace("include_str!", ""), "tr!(\"", '"') { usati.insert(k.replace("\\\"", "\"")); } }
        for s in leggi("ui", "js") { for q in ['"', '\''] { for k in fra(&s, &format!("tr({q}"), q) { usati.insert(k.into()); } } }
        for s in leggi("ui", "html") { for k in fra(&s, ">", '<') { let k = k.trim(); if !["", "Posta"].contains(&k) { usati.insert(k.into()); } } }
        let posti = |s: &str| (0..9).filter(|n| s.contains(&format!("{{{n}}}"))).collect::<Vec<_>>();
        let mancano: Vec<_> = usati.iter().filter(|k| !TESTI.contains_key(*k)).collect();
        assert!(mancano.is_empty() && usati.len() > 30, "da tradurre: {mancano:#?}");
        for (k, t) in TESTI.iter() { assert!(usati.contains(k), "non serve più: {k}"); for t in t { assert!(!t.trim().is_empty() && posti(t) == posti(k), "{k} -> {t}") } }
    }
}
