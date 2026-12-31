//! The languages. The Italian text is in the code and is the key; the others come from the site's own files (`texts/en.json`,
//! `texts/de.json`, copied as they are) and from `texts/pc.json` for what only this program says.
use std::{
    collections::HashMap,
    fmt::{Display, Write},
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
};

pub const LANGUAGES: [&str; 3] = ["it", "en", "de"];
static RIGHT_NOW: AtomicUsize = AtomicUsize::new(0);
static TEXTS: LazyLock<HashMap<String, [String; 2]>> = LazyLock::new(|| {
    let load = |s: &str| serde_json::from_str::<HashMap<String, String>>(s).expect("testi del sito");
    let (en, mut de) = (load(include_str!("../../texts/en.json")), load(include_str!("../../texts/de.json")));
    let mut o: HashMap<String, [String; 2]> = en
        .into_iter()
        .filter_map(|(k, e)| {
            let d = de.remove(&k)?;
            Some((k, [e, d]))
        })
        .collect();
    o.extend(
        serde_json::from_str::<HashMap<String, [String; 2]>>(include_str!("../../texts/pc.json"))
            .expect("texts/pc.json"),
    );
    o
});

#[cfg(test)]
fn is_known(l: &str) -> bool {
    LANGUAGES.contains(&l)
}
pub fn current() -> &'static str {
    LANGUAGES[RIGHT_NOW.load(Ordering::Relaxed)]
}
/// The first of the preferred languages the program knows, otherwise English.
fn preferred(favourites: &[String]) -> usize {
    favourites
        .iter()
        .filter_map(|p| p.get(..2))
        .find_map(|p| LANGUAGES.iter().position(|l| p.eq_ignore_ascii_case(l)))
        .unwrap_or(1)
}
/// True if it's another one than before. None: the computer's.
pub fn set(chosen: Option<&str>) -> bool {
    let n = chosen.and_then(|s| LANGUAGES.iter().position(|l| *l == s)).unwrap_or_else(|| preferred(&of_pc()));
    RIGHT_NOW.swap(n, Ordering::Relaxed) != n
}
#[cfg(windows)]
fn of_pc() -> Vec<String> {
    use windows::{
        Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME},
        core::PWSTR,
    };
    let (mut count, mut long) = (0, 0);
    let _ = unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut long) };
    let mut b = vec![0u16; long as usize];
    // The names follow one another, separated by a zero.
    if b.is_empty()
        || unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(PWSTR(b.as_mut_ptr())), &mut long) }
            .is_err()
    {
        return vec![];
    }
    String::from_utf16_lossy(&b).split('\0').filter(|s| !s.is_empty()).map(Into::into).collect()
}
#[cfg(not(windows))]
fn of_pc() -> Vec<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|n| std::env::var(n).ok()).filter(|v| !v.is_empty()).collect()
}

/// Puts the values in place of {0}, {1}..., without reading again what they contain.
pub fn compose(key: &str, values: &[&dyn Display]) -> String {
    let n = RIGHT_NOW.load(Ordering::Relaxed);
    // After "§" there's only what tells apart two equal Italian words.
    let mut r =
        if n == 0 { key.split('§').next().unwrap_or_default() } else { TEXTS.get(key).map_or(key, |t| &t[n - 1]) };
    let mut o = String::new();
    while let Some(i) = r.find('{') {
        o.push_str(&r[..i]);
        let v = r
            .get(i + 1..i + 3)
            .and_then(|s| s.strip_suffix('}'))
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| values.get(n));
        r = match v {
            Some(v) => {
                let _ = write!(o, "{v}");
                &r[i + 3..]
            }
            None => {
                o.push('{');
                &r[i + 1..]
            }
        };
    }
    o + r
}
macro_rules! tr {
    ($key:literal $(, $value:expr)* $(,)?) => { $crate::language::compose($key, &[$(&$value as &dyn std::fmt::Display),*]) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    #[test]
    fn chooses() {
        for (p, l) in [
            (&["it-IT"][..], "it"),
            (&["fr-FR", "de-CH", "en"], "de"),
            (&["de_DE.UTF-8"], "de"),
            (&["C", "fr"], "en"),
            (&[], "en"),
        ] {
            assert_eq!(LANGUAGES[preferred(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>())], l, "{p:?}")
        }
        assert!(!is_known("fr") && !is_known("") && is_known("de"));
    }
    #[test]
    fn same_words() {
        assert_eq!(TEXTS["Annulla§disfa"][0], "Undo");
        RIGHT_NOW.store(0, Ordering::Relaxed);
        assert_eq!(compose("Annulla§disfa", &[]), "Annulla");
    }
    /// The files of a folder, and of those inside it.
    fn files(d: &std::path::Path) -> Vec<std::path::PathBuf> {
        std::fs::read_dir(d)
            .unwrap()
            .map(|f| f.unwrap().path())
            .flat_map(|p| if p.is_dir() { files(&p) } else { vec![p] })
            .collect()
    }
    /// Every text of the code and of the windows is translated.
    #[test]
    fn complete() {
        let root_of = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut lacking = BTreeSet::new();
        let mut how_many = 0;
        for (d, e, call) in [("src", "rs", r"\btr!"), ("ui", "slint", r"\bT\.t")] {
            let text = regex::Regex::new(&(call.to_owned() + r#"\(\s*"((?:[^"\\]|\\.)*)""#)).unwrap();
            for f in files(&root_of.join(d))
                .into_iter()
                .filter(|p| p.extension().is_some_and(|x| x == e) && !p.ends_with("tests.rs"))
            {
                // Windows can write the ends of the lines its own way.
                let s = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
                for m in text.captures_iter(s.split("#[cfg(test)]\nmod tests {").next().unwrap()) {
                    let k = m[1].replace("\\\"", "\"");
                    how_many += 1;
                    if !TEXTS.contains_key(&k) {
                        lacking.insert(k);
                    }
                }
            }
        }
        assert!(lacking.is_empty(), "da tradurre: {lacking:#?}");
        assert!(how_many > 500, "{how_many}");
        let spots = |s: &str| (0..9).filter(|n| s.contains(&format!("{{{n}}}"))).collect::<Vec<_>>();
        for (k, t) in TEXTS.iter() {
            for t in t {
                assert!(!t.trim().is_empty() && spots(t) == spots(k), "{k} -> {t}")
            }
        }
    }
}
