//! Recipients and subject, with the suggestions.
use super::*;

pub(super) fn nth(k: &str) -> usize {
    match k {
        "a" => 0,
        "cc" => 1,
        _ => 2,
    }
}
/// What is still being written in a field, after its boxes.
pub(super) fn typed(a: &App, k: &str) -> String {
    match k {
        "a" => a.f.get_s_a(),
        "cc" => a.f.get_s_cc(),
        _ => a.f.get_s_ccn(),
    }
    .into()
}
/// The recipients of a field, as the server reads them.
pub(super) fn field(a: &App, k: &str) -> String {
    let mut l = st(|s| s.chips[nth(k)].clone()).unwrap_or_default();
    l.push(typed(a, k));
    dest::clean(&l.join(", "))
}
pub(super) fn put_people(a: &App, k: &str, l: Vec<String>, rest: &str) {
    let chips = model(
        l.iter()
            .map(|x| {
                let p = dest::load(x);
                Chip { label: p.view().into(), address: p.address.as_str().into(), wrong: !dest::is_valid(&p.address) }
            })
            .collect(),
    );
    let t = rest.into();
    match k {
        "a" => {
            a.f.set_s_a_chips(chips);
            a.f.set_s_a(t)
        }
        "cc" => {
            a.f.set_s_cc_chips(chips);
            a.f.set_s_cc(t)
        }
        _ => {
            a.f.set_s_ccn_chips(chips);
            a.f.set_s_ccn(t)
        }
    }
    st(|s| s.chips[nth(k)] = l);
}
pub(super) fn chips(k: &str) -> Vec<String> {
    st(|s| s.chips[nth(k)].clone()).unwrap_or_default()
}
/// What was being written becomes a box too.
pub(super) fn finish(a: &App, k: &str) {
    let t = typed(a, k);
    if !t.trim().is_empty() {
        let mut l = chips(k);
        l.extend(dest::pieces(&t));
        put_people(a, k, l, "")
    }
}
pub(super) fn fields(a: &App) -> [String; 4] {
    [field(a, "a"), field(a, "cc"), field(a, "ccn"), a.f.get_s_subject().into()]
}
pub(super) fn fingerprint(a: &App) -> String {
    let c = fields(a).join("\0");
    st(|s| {
        format!(
            "{c}\0{}\0{}\0{}\0{}",
            s.i.mailbox,
            s.html,
            s.i.old.len(),
            s.new_all.iter().map(|n| n.label.as_str()).collect::<Vec<_>>().join("/")
        )
    })
    .unwrap_or_default()
}
pub(super) fn touched(a: &App) -> bool {
    let now = fingerprint(a);
    st(|s| s.ready && (s.resumed || now != s.before)).unwrap_or(false)
}
pub(super) fn without_suggestions(a: &App) {
    st(|s| {
        s.search += 1;
        s.found.clear()
    });
    a.f.set_s_suggestions(model(vec![]))
}
pub fn written(a: &Rc<App>, k: &str, t: &str) {
    if k == "oggetto" {
        return heading(a);
    }
    let (done, rest) = dest::take(t);
    if !done.is_empty() {
        let mut l = chips(k);
        l.extend(done);
        put_people(a, k, l, &rest);
        focus(a, k)
    }
    let word = rest.trim().to_string();
    if word.is_empty() {
        return without_suggestions(a);
    }
    let Some(round) = st(|s| {
        s.field = k.into();
        s.search += 1;
        s.search
    }) else {
        return;
    };
    T.with(|x| {
        x.1.start(TimerMode::SingleShot, Duration::from_millis(140), move || {
            let word = word.clone();
            with(|a| {
                let api = a.api.clone();
                a.run(async move { api.load(&format!("api/recipients?q={}", escape(&word))).await }, move |a, r| {
                    if st(|s| s.search) != Some(round) {
                        return;
                    }
                    // Those already in the field aren't proposed again.
                    let already: Vec<String> = ["a", "cc", "ccn"]
                        .iter()
                        .flat_map(|k| chips(k))
                        .collect::<Vec<_>>()
                        .iter()
                        .map(|x| dest::load(x).address.to_lowercase())
                        .collect();
                    let l: Vec<Person> = r.ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
                    let l: Vec<Person> =
                        l.into_iter().filter(|p| !already.contains(&p.address.to_lowercase())).take(5).collect();
                    a.f.set_s_suggestions(model(
                        l.iter()
                            .map(|p| Suggestion {
                                variant: "contatto".into(),
                                caption: p.view().into(),
                                hint: if p.name.trim().is_empty() { "".into() } else { p.address.as_str().into() },
                                initials: themes::initials(p.view()).into(),
                                tint: themes::tint_of(&p.address),
                                ..Default::default()
                            })
                            .collect(),
                    ));
                    st(|s| s.found = l);
                });
            })
        })
    });
}
pub fn contact(a: &Rc<App>, addr: &str) {
    let Some((k, p)) = st(|s| (s.field.clone(), s.found.iter().find(|p| p.address == addr).cloned())) else { return };
    let p = p.unwrap_or_else(|| dest::load(addr));
    let mut l = chips(&k);
    l.push(dest::whole(&p));
    put_people(a, &k, l, "");
    without_suggestions(a);
    focus(a, &k);
}
pub fn remove(a: &Rc<App>, n: usize) {
    let link = st(|s| {
        let (v, x, l) = (s.i.old.len(), s.new_all.len(), s.linked.len());
        if n < v {
            s.i.old.remove(n);
            None
        } else if n < v + x {
            s.new_all.remove(n - v);
            None
        } else if n < v + x + l {
            let l = s.linked.remove(n - v - x);
            s.orphans.retain(|o| *o != l.id);
            Some(l)
        } else {
            if let Some(c) = &s.rises {
                c.still.store(true, Ordering::Relaxed)
            }
            None
        }
    })
    .flatten();
    if let Some(l) = link {
        js(&format!("posta.removeLink({})", text_js(&l.url)));
        let api = a.api.clone();
        a.rt.spawn(async move { uploads::remove(&api, &l.id).await });
    }
    draw(a);
}
pub(super) fn weight(s: &State) -> i64 {
    s.i.old.iter().map(|x| x["size"].as_i64().unwrap_or(0).max(0)).sum::<i64>()
        + s.new_all.iter().map(|x| x.weight as i64).sum::<i64>()
}
pub(super) fn limit(s: &State) -> Option<i64> {
    s.limits.get(&s.i.mailbox).copied().filter(|m| *m >= 0)
}
pub(super) fn draw(a: &App) {
    let Some((l, t, too_much)) = st(|s| {
        let p = |label: String, weight: String, variant: &str| Ready {
            label: label.into(),
            weight: weight.into(),
            glyph: file::glyph(variant).into(),
        };
        let mut l: Vec<Ready> =
            s.i.old
                .iter()
                .map(|x| {
                    p(
                        sheet::text_of(x, "filename").into(),
                        file::size_text(x["size"].as_i64().unwrap_or(0)),
                        sheet::text_of(x, "mimeType"),
                    )
                })
                .collect();
        l.extend(
            s.new_all.iter().map(|x| p(x.label.clone(), file::size_text(x.weight as i64), file::mime_type(&x.label))),
        );
        let with_weight = !l.is_empty();
        l.extend(s.linked.iter().map(|x| Ready {
            glyph: "i_link".into(),
            ..p(format!("{} · {}", x.label, x.drive), file::size_text(x.weight as i64), "")
        }));
        if let Some(c) = &s.rises {
            l.push(Ready {
                glyph: "i_outbox".into(),
                ..p(
                    if c.how_many == 1 { tr!("Carico il file…") } else { tr!("Carico {0} file…", c.how_many) },
                    format!("{}%", c.done_all * 100 / c.weight.max(1)),
                    "",
                )
            })
        }
        let (now, max) = (weight(s), limit(s));
        (
            l,
            max.filter(|_| with_weight)
                .map(|m| tr!("{0} su {1} al massimo", file::size_text(now), file::size_text(m)))
                .unwrap_or_default(),
            max.is_some_and(|m| now > m),
        )
    }) else {
        return;
    };
    a.f.set_s_attachments(model(l));
    a.f.set_s_weight(t.into());
    a.f.set_s_too_heavy(too_much);
}
