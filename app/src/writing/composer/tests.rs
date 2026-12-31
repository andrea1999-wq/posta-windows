use super::*;
fn d() -> Value {
    json!({
        "accountId": "1",
        "folder": "INBOX",
        "uid": 7,
        "uidValidity": "9",
        "subject": "Città",
        "date": "2026-12-20T10:00:00Z",
        "messageId": "<x@y>",
        "references": ["<w@y>"],
        "from": [{"name": "Rossi, Ida", "address": "ida@example.com"}],
        "to": [{"name": "", "address": "Io@example.com"}, {"name": "", "address": "ugo@example.com"}],
        "cc": [{"name": "", "address": "ida@example.com"}, {"name": "", "address": "eva@example.com"}],
        "html": "<p>ciao</p><p class=\"posta-avviso\" style=\"x\">pixel</p>",
        "attachments": [
            {"index": 0, "filename": "a.pdf", "size": 5},
            {"index": 1, "inline": true},
            {"index": 2, "part": "1.2", "filename": "b"},
        ],
    })
}
#[test]
fn answers_list() {
    let r = answer("rispondi", &d(), "io@example.com", &signature_html("Ada <3"));
    assert_eq!(
        (r.a.as_str(), r.cc.as_str(), r.subject_line.as_str()),
        ("\"Rossi, Ida\" <ida@example.com>, ", "", "Re: Città")
    );
    assert_eq!(
        (r.answers.as_deref(), r.chain.len(), r.reply_to_of.as_ref().unwrap()["uid"].as_i64()),
        (Some("<x@y>"), 2, Some(7))
    );
    assert!(
        r.html.contains("<div class=\"posta-firma\">-- <br>Ada &lt;3</div>")
            && r.html.contains("<blockquote type=\"cite\"><p>ciao</p></blockquote>")
            && !r.html.contains("posta-avviso")
            && r.old.is_empty()
    );
    let t = answer("tutti", &d(), "io@example.com", "");
    assert_eq!(
        (t.a.as_str(), t.cc.as_str()),
        ("\"Rossi, Ida\" <ida@example.com>, ugo@example.com, ", "eva@example.com, ")
    );
    // One's own message: to those it was for.
    assert_eq!(answer("rispondi", &d(), "IDA@example.com", "").a, "Io@example.com, ugo@example.com, ");
}
#[test]
fn forwards() {
    let i = answer("inoltra", &d(), "io@example.com", "");
    assert_eq!(
        (i.a.as_str(), i.subject_line.as_str(), i.old.len(), i.reply_to_of.is_none()),
        ("", "Fwd: Città", 2, true)
    );
    assert!(i.html.contains("&quot;Rossi, Ida&quot; &lt;ida@example.com&gt;"));
    let f = forward_it(&i.forwarded, &i.old);
    assert_eq!((&f["indices"], &f["parts"], f["uid"].as_i64()), (&json!([0]), &json!(["1.2"]), Some(7)));
    assert!(forward_it(&i.forwarded, &[]).is_null() && forward_it(&None, &i.old).is_null());
    assert_eq!(
        (
            with_prefix("Re", "RE: x"),
            with_prefix("Re", "Rif : x"),
            with_prefix("Re", "Fwd: x"),
            with_prefix("Fwd", "I: x")
        ),
        ("RE: x".into(), "Rif : x".into(), "Re: Fwd: x".into(), "I: x".into())
    );
}
#[test]
fn drafts_and_autosaves() {
    let b = from_draft(&d());
    assert_eq!((b.draft == b.forwarded, b.old.len(), b.html.as_str()), (true, 2, "<p>ciao</p>"));
    let s = from_autosave(&json!({
        "accountId": "1",
        "to": "a@b.c",
        "html": "<p>x</p>",
        "forwardFrom": null,
        "replaceDraft": {"uid": 3},
        "files": ["foto.png"],
    }));
    assert_eq!(
        (s.a.as_str(), s.forwarded.is_none(), s.draft.is_some(), s.lacking),
        ("a@b.c", true, true, vec!["foto.png".to_string()])
    );
}
#[test]
fn mailto_addresses() {
    let m = from_mailto(
        "MAILTO:a@b.c,d%40e.f?subject=Citt%C3%A0+x%0D%0ABcc:%20z@z&body=uno%0Adue%3Cb%3E&cc=g@h.i&attach=/etc/passwd",
        "",
    );
    assert_eq!(
        (m.a.as_str(), m.cc.as_str(), m.html.as_str()),
        ("a@b.c, d@e.f, ", "g@h.i", "<p>uno<br>due&lt;b&gt;</p>")
    );
    assert!(m.subject_line.starts_with("Città+x") && !m.subject_line.contains(['\r', '\n']) && m.ccn.is_empty());
    assert_eq!(from_mailto("100%", "").a, "100%, ");
}
#[test]
fn a_chosen_moment() {
    let t = instant_of("2027-03-05", "09:30").unwrap();
    assert_eq!(
        chrono::DateTime::from_timestamp_millis(t)
            .unwrap()
            .with_timezone(&chrono::Local)
            .format("%d/%m/%Y %H:%M")
            .to_string(),
        "05/03/2027 09:30"
    );
    assert_eq!(instant_of("5/3/2027", "9.30"), Some(t));
    assert!(instant_of("", "09:30").is_none() && instant_of("2027-03-05", "").is_none());
}
#[test]
fn signatures() {
    let p = json!({"signature": "tutte", "signatures": {"2": "sua", "3": ""}});
    assert_eq!(
        (signature_of(&p, "1"), signature_of(&p, "2"), signature_of(&p, "3")),
        ("tutte".into(), "sua".into(), String::new())
    );
    assert_eq!(signature_html(" \n"), "");
    let (x, y) = (at_random(), at_random());
    assert!(x != y && x.len() == 36 && x.as_bytes()[14] == b'4');
}
/// The bar proposes what the script of the page knows: whoever changes one has to change the other.
#[test]
fn bar_and_script_agree() {
    let js = include_str!("../formatting.js");
    // What is between the brackets, without spaces: however the list is laid out.
    let known = |k: &str| {
        let list = js.split_once(&format!("const {k} = [")).and_then(|x| x.1.split_once("];")).unwrap_or_default().0;
        list.split_whitespace().collect::<String>().trim_end_matches(',').to_string()
    };
    let numbers = |l: &[i64]| l.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
    let colors = |l: &[&str]| l.iter().map(|c| format!("'{c}'")).collect::<Vec<_>>().join(",");
    assert_eq!((known("SIZES"), known("WIDTHS")), (numbers(&bar::SIZES), numbers(&bar::WIDTHS)));
    assert_eq!((known("TINTS"), known("MARKERS")), (colors(&bar::TINTS), colors(&bar::MARKERS)));
    for f in bar::FONTS {
        assert!(js.contains(&format!("'{f}': ")) || js.contains(&format!("    {f}: ")), "{f}")
    }
    assert_eq!(
        (bar::number(" 12,6 ", 6, 120), bar::number("900", 6, 120), bar::number("x", 6, 120), bar::number("", 6, 120)),
        (Some(13), Some(120), None, None)
    );
}
/// Every word the scripts of the page look for is among those they are given.
#[test]
fn words_of_the_page() {
    let given = signature::words();
    let ours = Regex::new(r"\btr\('([^']+)'").unwrap();
    let site = Regex::new(r"\btr `([^`]+)`").unwrap();
    let l: Vec<String> = ours
        .captures_iter(include_str!("../signature_panels.js"))
        .chain(site.captures_iter(include_str!("../signatures.js")))
        .map(|c| c[1].to_string())
        .collect();
    assert!(l.len() > 40, "{}", l.len());
    for x in l {
        assert!(given[&x].is_string(), "{x}")
    }
}
#[test]
fn replies_for_this_mailbox() {
    let v = json!({
        "own": [{"id": "1", "name": "Mia"}],
        "shared": [
            {"id": "2", "name": "Di tutti", "accounts": ["a", "b"]},
            {"id": "3", "name": "Altrove", "accounts": ["b"]},
        ],
    });
    assert_eq!(ready::usable(&v, "a"), [("1".into(), "Mia".into(), false), ("2".into(), "Di tutti".into(), true)]);
    assert!(ready::usable(&Value::Null, "a").is_empty());
}
