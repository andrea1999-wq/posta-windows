//! What a message starts from: nothing, a reply, a draft, an address touched.
use super::*;

pub(super) fn people(d: &Value, k: &str) -> Vec<Person> {
    serde_json::from_value(d[k].clone()).unwrap_or_default()
}
pub(super) fn in_row(l: &[Person]) -> String {
    l.iter().map(dest::whole).collect::<Vec<_>>().join(", ")
}
pub(super) fn in_rows(t: &str) -> String {
    document::caption(t).replace("\r\n", "\n").replace('\n', "<br>")
}
pub(super) fn signature_html(f: &str) -> String {
    if f.trim().is_empty() {
        String::new()
    } else {
        format!("<div class=\"posta-firma\">-- <br>{}</div>", in_rows(f.trim()))
    }
}
pub(super) fn signature_of(p: &Value, mailbox: &str) -> String {
    p["signatures"][mailbox].as_str().or_else(|| p["signature"].as_str()).unwrap_or("").into()
}
/// The line announcing the pixel applies to that send, not to a resumed draft or a quote.
pub(super) fn original(d: &Value) -> String {
    static NOTICE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<p\b[^>]*\bclass="posta-avviso"[^>]*>[^<]*</p>"#).expect("avviso"));
    match d["html"].as_str() {
        Some(h) => NOTICE.replace_all(h, "").into_owned(),
        None => in_rows(text_of(d, "text")),
    }
}
pub(super) fn with_prefix(p: &str, o: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(re|aw|sv|antw|r|rif)\s*:").expect("re"));
    static FWD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(fwd?|wg|vs|i|inoltro)\s*:").expect("fwd"));
    if if p == "Re" { RE.is_match(o) } else { FWD.is_match(o) } { o.into() } else { format!("{p}: {o}") }
}
pub(super) fn ref_of(d: &Value) -> Value {
    json!(serde_json::from_value::<MailRef>(d.clone()).unwrap_or_default())
}
pub(super) fn to_attach(d: &Value) -> Vec<Value> {
    list(&d["attachments"]).into_iter().filter(|a| a["inline"] != true).collect()
}
pub(super) fn answer(way: &str, d: &Value, own_address: &str, sign_off: &str) -> Start {
    let (senders, a0, o) = (people(d, "from"), people(d, "to"), text_of(d, "subject"));
    let mut chain = list(&d["references"]);
    if d["messageId"].is_string() {
        chain.push(d["messageId"].clone())
    }
    let moment = dates::instant(text_of(d, "date")).map(dates::full).unwrap_or_default();
    let mut i = Start { mailbox: text_of(d, "accountId").into(), chain, ..Default::default() };
    let above = format!("<p><br></p>{sign_off}");
    if way == "inoltra" {
        let mut t = vec![
            format!("---------- {} ----------", tr!("Messaggio inoltrato")),
            format!("{}: {}", tr!("Da"), in_row(&senders)),
            format!("{}: {moment}", tr!("Data")),
            format!("{}: {o}", tr!("Oggetto")),
            format!("{}: {}", tr!("A"), in_row(&a0)),
        ];
        let cc = in_row(&people(d, "cc"));
        if !cc.is_empty() {
            t.push(format!("Cc: {cc}"))
        }
        i.subject_line = with_prefix("Fwd", o);
        i.forwarded = Some(ref_of(d));
        i.old = to_attach(d);
        i.html = format!(
            "{above}<p>{}</p><div>{}</div>",
            t.iter().map(|x| document::caption(x)).collect::<Vec<_>>().join("<br>"),
            original(d)
        );
        return i;
    }
    let own = senders.iter().any(|p| p.address.eq_ignore_ascii_case(own_address));
    let recipients = match people(d, "replyTo") {
        l if l.is_empty() => senders.clone(),
        l => l,
    };
    let mut seen = vec![own_address.to_lowercase()];
    let mut unique = |l: Vec<Person>| {
        l.into_iter()
            .filter(|p| {
                let k = p.address.to_lowercase();
                let yes = !seen.contains(&k);
                if yes {
                    seen.push(k)
                }
                yes
            })
            .collect::<Vec<_>>()
    };
    // Replying to one's own message: to those it was for.
    let a = if way == "tutti" {
        unique(if own { a0 } else { [recipients.clone(), a0].concat() })
    } else if own {
        a0
    } else {
        recipients.clone()
    };
    if way == "tutti" {
        i.cc = dest::written_all(&unique(people(d, "cc")))
    }
    i.a = dest::written_all(if a.is_empty() { &recipients } else { &a });
    i.subject_line = with_prefix("Re", o);
    i.answers = d["messageId"].as_str().map(Into::into);
    i.reply_to_of = Some(ref_of(d));
    i.html = format!(
        "{above}<p>{}</p><blockquote type=\"cite\">{}</blockquote>",
        document::caption(&tr!(
            "{0}, {1} ha scritto:",
            moment,
            senders.first().map_or_else(|| tr!("qualcuno"), dest::whole)
        )),
        original(d)
    );
    i
}
pub(super) fn from_draft(d: &Value) -> Start {
    let f = |k: &str| dest::written_all(&people(d, k));
    Start {
        mailbox: text_of(d, "accountId").into(),
        a: f("to"),
        cc: f("cc"),
        ccn: f("bcc"),
        subject_line: text_of(d, "subject").into(),
        html: original(d),
        answers: d["inReplyTo"].as_str().map(Into::into),
        chain: list(&d["references"]),
        draft: Some(ref_of(d)),
        forwarded: Some(ref_of(d)),
        old: to_attach(d),
        ..Default::default()
    }
}
/// What the automatic save had kept. The files chosen then have to be attached again.
pub(super) fn from_autosave(d: &Value) -> Start {
    let x = |k: &str| Some(d[k].clone()).filter(Value::is_object);
    Start {
        mailbox: text_of(d, "accountId").into(),
        a: text_of(d, "to").into(),
        cc: text_of(d, "cc").into(),
        ccn: text_of(d, "bcc").into(),
        subject_line: text_of(d, "subject").into(),
        html: text_of(d, "html").into(),
        answers: d["inReplyTo"].as_str().map(Into::into),
        chain: list(&d["references"]),
        draft: x("replaceDraft"),
        forwarded: x("forwardFrom"),
        reply_to_of: x("answering"),
        old: list(&d["forwardAttachments"]),
        lacking: list(&d["files"]).iter().filter_map(|f| f.as_str().map(Into::into)).collect(),
    }
}
/// "mailto:a@b.c?subject=…": plain text, whatever is in it.
pub(super) fn from_mailto(u: &str, sign_off: &str) -> Start {
    let free = |t: &str| {
        let (b, mut o, mut i) = (t.as_bytes(), vec![], 0);
        while i < b.len() {
            match (b[i], t.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
                (b'%', Some(x)) => {
                    o.push(x);
                    i += 3
                }
                (x, _) => {
                    o.push(x);
                    i += 1
                }
            }
        }
        String::from_utf8_lossy(&o).into_owned()
    };
    let u = if u.get(..7).is_some_and(|x| x.eq_ignore_ascii_case("mailto:")) { &u[7..] } else { u };
    let (a, remainder) = u.split_once('?').unwrap_or((u, ""));
    let mut i = Start { a: free(a), ..Default::default() };
    let mut body = String::new();
    for p in remainder.split('&') {
        let (k, v) = p.split_once('=').unwrap_or((p, ""));
        let v = free(v);
        let row = || v.split(['\r', '\n']).collect::<Vec<_>>().join(" ");
        match k.to_lowercase().as_str() {
            "to" => {
                if !i.a.is_empty() {
                    i.a += ", "
                }
                i.a += &row()
            }
            "cc" => i.cc = row(),
            "bcc" => i.ccn = row(),
            "subject" => i.subject_line = row(),
            "body" => body = v,
            _ => {}
        }
    }
    i.a = i.a.replace(['\r', '\n'], " ");
    if !i.a.trim().is_empty() {
        i.a = dest::clean(&i.a) + ", "
    }
    i.html = if body.is_empty() { "<p><br></p>".into() } else { format!("<p>{}</p>", in_rows(&body)) } + sign_off;
    i
}
