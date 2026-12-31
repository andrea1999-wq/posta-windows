//! Addresses in a recipients field, as web/src/writing/recipients.ts.
use crate::conversations::Person;

/// Pieces between commas and semicolons, but not inside "quotes" or <angle brackets>.
pub fn split_up(t: &str) -> Vec<String> {
    let (mut l, mut now, mut quote, mut corner) = (vec![], String::new(), false, false);
    let mut i = t.chars();
    while let Some(c) = i.next() {
        if quote && c == '\\' {
            now.push(c);
            now.extend(i.next());
            continue;
        }
        match c {
            '"' if !corner => quote = !quote,
            '<' if !quote => corner = true,
            '>' if !quote => corner = false,
            _ => {}
        }
        if matches!(c, ',' | ';' | '\n') && !quote && !corner { l.push(std::mem::take(&mut now)) } else { now.push(c) }
    }
    l.push(now);
    l
}
/// "Anna <anna@example.com>" or just the address.
pub fn load(s: &str) -> Person {
    let s = s.trim();
    let Some((label, remainder)) = s.strip_suffix('>').and_then(|s| s.rsplit_once('<')) else {
        return Person { name: String::new(), address: s.into(), photo: None };
    };
    let label = label.trim();
    let label = match label.strip_prefix('"').and_then(|n| n.strip_suffix('"')) {
        Some(n) => {
            let mut o = String::new();
            let mut i = n.chars();
            while let Some(c) = i.next() {
                if c == '\\' { o.extend(i.next()) } else { o.push(c) }
            }
            o
        }
        None => label.into(),
    };
    Person { name: label, address: remainder.trim().into(), photo: None }
}
pub fn is_valid(s: &str) -> bool {
    s.split_once('@').is_some_and(|(a, b)| {
        [a, b].iter().all(|x| !x.is_empty() && !x.contains(|c: char| c.is_whitespace() || "@<>,;\"".contains(c)))
    })
}
/// As it goes in the field: the name in quotes if it has something that would split it.
pub fn whole(p: &Person) -> String {
    let n = p.name.trim();
    if n.is_empty() || n == p.address {
        return p.address.clone();
    }
    if n.contains(|c: char| ",;<>\"\\@()".contains(c)) {
        format!("\"{}\" <{}>", n.replace('\\', "\\\\").replace('"', "\\\""), p.address)
    } else {
        format!("{n} <{}>", p.address)
    }
}
pub fn written_all(l: &[Person]) -> String {
    l.iter().map(|p| whole(p) + ", ").collect()
}
/// The pieces with something in them.
pub fn pieces(t: &str) -> Vec<String> {
    split_up(t).iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}
/// While writing: the recipients that are finished, by a comma or by a space after a whole address, and what is left.
pub fn take(t: &str) -> (Vec<String>, String) {
    let mut l = split_up(t);
    if l.last().is_some_and(|x| x.ends_with(char::is_whitespace) && is_valid(&load(x).address)) {
        l.push(String::new())
    }
    let rest = l.pop().unwrap_or_default();
    (l.iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(), rest.trim_start().into())
}
/// For the server: without empty pieces.
pub fn clean(t: &str) -> String {
    pieces(t).join(", ")
}
/// The first piece that can't be an address.
pub fn wrong(t: &str) -> Option<String> {
    split_up(t).into_iter().map(|x| x.trim().to_string()).find(|x| !x.is_empty() && !is_valid(&load(x).address))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn divided() {
        assert_eq!(
            split_up("a@b.c, \"Rossi, Anna\" <anna@b.c>; <x,y>"),
            ["a@b.c", " \"Rossi, Anna\" <anna@b.c>", " <x,y>"]
        );
        assert_eq!(clean(" a@b.c ,, Anna <b@b.c>, "), "a@b.c, Anna <b@b.c>");
    }
    #[test]
    fn people() {
        let p = load("\"Rossi, \\\"Anna\\\"\" <anna@b.c>");
        assert_eq!((p.name.as_str(), p.address.as_str()), ("Rossi, \"Anna\"", "anna@b.c"));
        assert_eq!(load(&whole(&p)), p);
        assert_eq!(whole(&load("a@b.c")), "a@b.c");
        assert_eq!(whole(&load("Anna <a@b.c>")), "Anna <a@b.c>");
        assert!(is_valid("a@b") && !is_valid("a@") && !is_valid("a b@c") && !is_valid("a@b@c"));
    }
    #[test]
    fn while_typing() {
        let l = |x: &[&str]| x.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(take("a@b.c, an"), (l(&["a@b.c"]), "an".into()));
        assert_eq!(take("an"), (vec![], "an".into()));
        // A space closes a whole address, not a name.
        assert_eq!(take("a@b.c "), (l(&["a@b.c"]), "".into()));
        assert_eq!(take("Anna "), (vec![], "Anna ".into()));
        assert_eq!(
            take("\"Rossi, Anna\" <anna@b.c>; b@c.d;"),
            (l(&["\"Rossi, Anna\" <anna@b.c>", "b@c.d"]), "".into())
        );
        assert_eq!(wrong("a@b.c, boh, "), Some("boh".into()));
        assert_eq!(wrong("a@b.c, "), None);
    }
}
