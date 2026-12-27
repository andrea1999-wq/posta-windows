//! Addresses in a recipients field, as web/src/recipients.ts.
use crate::conversazioni::Persona;

/// Pieces between commas and semicolons, but not inside "quotes" or <angle brackets>.
pub fn dividi(t: &str) -> Vec<String> {
    let (mut l, mut ora, mut virgolette, mut angolo) = (vec![], String::new(), false, false);
    let mut i = t.chars();
    while let Some(c) = i.next() {
        if virgolette && c == '\\' { ora.push(c); ora.extend(i.next()); continue }
        match c { '"' if !angolo => virgolette = !virgolette, '<' if !virgolette => angolo = true, '>' if !virgolette => angolo = false, _ => {} }
        if matches!(c, ',' | ';' | '\n') && !virgolette && !angolo { l.push(std::mem::take(&mut ora)) } else { ora.push(c) }
    }
    l.push(ora);
    l
}
/// "Anna <anna@example.com>" or just the address.
pub fn leggi(s: &str) -> Persona {
    let s = s.trim();
    let Some((nome, resto)) = s.strip_suffix('>').and_then(|s| s.rsplit_once('<')) else { return Persona { name: String::new(), address: s.into(), photo: None } };
    let nome = nome.trim();
    let nome = match nome.strip_prefix('"').and_then(|n| n.strip_suffix('"')) {
        Some(n) => { let mut o = String::new(); let mut i = n.chars(); while let Some(c) = i.next() { if c == '\\' { o.extend(i.next()) } else { o.push(c) } } o }
        None => nome.into(),
    };
    Persona { name: nome, address: resto.trim().into(), photo: None }
}
pub fn valido(s: &str) -> bool { s.split_once('@').is_some_and(|(a, b)| [a, b].iter().all(|x| !x.is_empty() && !x.contains(|c: char| c.is_whitespace() || "@<>,;\"".contains(c)))) }
/// As it goes in the field: the name in quotes if it has something that would split it.
pub fn intero(p: &Persona) -> String {
    let n = p.name.trim();
    if n.is_empty() || n == p.address { return p.address.clone() }
    if n.contains(|c: char| ",;<>\"\\@()".contains(c)) { format!("\"{}\" <{}>", n.replace('\\', "\\\\").replace('"', "\\\""), p.address) } else { format!("{n} <{}>", p.address) }
}
pub fn scritti(l: &[Persona]) -> String { l.iter().map(|p| intero(p) + ", ").collect() }
/// What is still being written, after the last finished piece.
pub fn scrivendo(t: &str) -> String { dividi(t).pop().unwrap_or_default().trim().into() }
/// The chosen contact in place of what was being written.
pub fn con(t: &str, scelto: &str) -> String {
    let mut l = dividi(t); l.pop();
    let mut o: String = l.iter().map(|x| x.trim()).filter(|x| !x.is_empty()).map(|x| format!("{x}, ")).collect();
    o += scelto; o + ", "
}
/// For the server: without empty pieces.
pub fn pulito(t: &str) -> String { dividi(t).iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ") }
/// The first piece that can't be an address.
pub fn sbagliato(t: &str) -> Option<String> { dividi(t).into_iter().map(|x| x.trim().to_string()).find(|x| !x.is_empty() && !valido(&leggi(x).address)) }

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn divisi() {
        assert_eq!(dividi("a@b.c, \"Rossi, Anna\" <anna@b.c>; <x,y>"), ["a@b.c", " \"Rossi, Anna\" <anna@b.c>", " <x,y>"]);
        assert_eq!(pulito(" a@b.c ,, Anna <b@b.c>, "), "a@b.c, Anna <b@b.c>");
    }
    #[test]
    fn persone() {
        let p = leggi("\"Rossi, \\\"Anna\\\"\" <anna@b.c>"); assert_eq!((p.name.as_str(), p.address.as_str()), ("Rossi, \"Anna\"", "anna@b.c"));
        assert_eq!(leggi(&intero(&p)), p);
        assert_eq!(intero(&leggi("a@b.c")), "a@b.c"); assert_eq!(intero(&leggi("Anna <a@b.c>")), "Anna <a@b.c>");
        assert!(valido("a@b") && !valido("a@") && !valido("a b@c") && !valido("a@b@c"));
    }
    #[test]
    fn mentre_si_scrive() {
        assert_eq!(scrivendo("a@b.c, an"), "an"); assert_eq!(scrivendo("a@b.c, "), "");
        assert_eq!(con("a@b.c, an", "Anna <x@y.z>"), "a@b.c, Anna <x@y.z>, "); assert_eq!(con("an", "x@y.z"), "x@y.z, ");
        assert_eq!(sbagliato("a@b.c, boh, "), Some("boh".into())); assert_eq!(sbagliato("a@b.c, "), None);
    }
}
