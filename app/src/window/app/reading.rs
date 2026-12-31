//! The open message: header, shield, attachments, invoice.
use super::*;

/// The conversation open is still the one clicked: same lead and same messages.
pub(super) fn same_open(open: &Row, clicked: &Row) -> bool {
    open.lead.mail_ref == clicked.lead.mail_ref
        && open.thread.iter().map(|m| &m.mail_ref).eq(clicked.thread.iter().map(|m| &m.mail_ref))
}
/// In large messages the pictures inside the text come apart: they are put back in their place.
pub async fn embed(api: &Api, mail_ref: &MailRef, v: &mut Value) {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if v["partial"] != true {
        return;
    }
    let Some(mut html) = v["html"].as_str().map(String::from) else { return };
    for a in v["attachments"].as_array().cloned().unwrap_or_default() {
        let (Some(p), Some(t)) =
            (a["part"].as_str(), a["mimeType"].as_str().filter(|t| t.starts_with("image/") && !t.contains('"')))
        else {
            continue;
        };
        let tick = format!("data-posta-part=\"{p}\"");
        if !html.contains(&tick) || a["size"].as_i64().unwrap_or(0) > 20 << 20 {
            continue;
        }
        if let Ok(b) = api.bytes(&format!("api/attachment?{}&part={}", state::asked_for(mail_ref), escape(p))).await {
            html = html.replace(&tick, &format!("src=\"data:{t};base64,{}\"", STANDARD.encode(b)))
        }
    }
    v["html"] = html.into();
}
/// The warning shows without being asked when the shield is orange or red.
pub(super) fn opens_by_itself(check: &Value) -> bool {
    check["verdict"] != "ok"
}

/// There is a warning to call wrong, or a report to take back; an older server can't learn it and doesn't say.
fn report_button(check: &Value) -> String {
    match check["reported"].as_bool() {
        Some(true) => tr!("Ritira la segnalazione"),
        Some(false) if opens_by_itself(check) => tr!("Avviso sbagliato"),
        _ => String::new(),
    }
}

/// Which of these the antivirus of the server has blocked; an older one doesn't say.
pub(super) fn blocked(check: Option<&Value>, labels: &[String]) -> Vec<String> {
    let l: Vec<&str> =
        check.and_then(|v| v["blocked"].as_array()).into_iter().flatten().filter_map(Value::as_str).collect();
    labels.iter().filter(|x| l.contains(&x.as_str())).cloned().collect()
}

impl App {
    pub fn close_reading(&self) {
        *self.opened.borrow_mut() = None;
        *self.read.borrow_mut() = None;
        *self.invoice.borrow_mut() = None;
        self.notes.borrow_mut().clear();
        self.f.set_opened(false)
    }
    /// The next one in its place, as when tidying up one after the other.
    pub(super) fn after_open(self: &Rc<Self>) {
        let n = self
            .opened
            .borrow()
            .as_ref()
            .and_then(|a| self.rows.borrow().iter().position(|r| r.lead.mail_ref == a.lead.mail_ref));
        self.close_reading();
        self.move_step.set(None);
        // With two columns the list comes back in its place.
        if self.f.get_two() {
            return;
        }
        let p = self.p.borrow().rows();
        let Some(r) = n.and_then(|n| p.get(n).or(p.last()).cloned()) else { return };
        self.open_row(r, false);
    }
    pub(super) fn follow_open(&self) {
        let mut a = self.opened.borrow_mut();
        let Some(r) = a.as_mut() else { return };
        let p = self.p.borrow();
        for m in r.thread.iter_mut().chain(&mut r.members).chain([&mut r.lead]) {
            if let Some(x) = p.mails.iter().chain(&p.rest).find(|x| x.mail_ref == m.mail_ref) {
                *m = x.clone()
            }
        }
    }
    /// Whoever received it may have opened it while it's on screen here.
    pub(super) fn follow_reads(&self) {
        let Some(at) = self.current() else { return };
        let Some(reads) = ({
            let p = self.p.borrow();
            p.mails.iter().chain(&p.rest).find(|x| x.mail_ref == at).and_then(|m| m.reads.clone())
        }) else {
            return;
        };
        match self.read.borrow_mut().as_mut() {
            Some(d) if d["reads"].is_object() && d["reads"] != reads => d["reads"] = reads,
            _ => return,
        }
        let l = self.read.borrow().as_ref().map(|d| self.notes_for(d)).unwrap_or_default();
        *self.notes.borrow_mut() = l;
        self.renew_header(false);
    }
    pub fn open_row(self: &Rc<Self>, r: Row, mark: bool) {
        if r.lead.draft {
            return crate::composer::draft(self, &r.lead.mail_ref);
        }
        // The same one again, already there or on its way: drawing it all again would only make it flicker. After an error it's asked again.
        if self.opened.borrow().as_ref().is_some_and(|o| same_open(o, &r))
            && self.f.get_reading_error().is_empty()
            && (self.read.borrow().is_some() || self.f.get_reading())
        {
            return;
        }
        let n = r.thread.iter().position(|m| !m.seen).unwrap_or(r.thread.len() - 1);
        self.f.set_subject_line(if r.lead.subject.trim().is_empty() {
            tr!("(senza oggetto)").into()
        } else {
            caption(&r.lead.subject)
        });
        self.f.set_opened(true);
        let mut photo = vec![];
        {
            let p = self.p.borrow();
            let now = chrono::Local::now();
            self.f.set_thread(model(
                r.thread
                    .iter()
                    .map(|m| {
                        let c = m.from.first().cloned().unwrap_or_default();
                        let a =
                            m.to.iter()
                                .map(|x| if p.own(&x.address) { tr!("io") } else { x.view().to_string() })
                                .collect::<Vec<_>>()
                                .join(", ");
                        ThreadEntry {
                            key: "".into(),
                            who: if p.own(&c.address) { tr!("io").into() } else { caption(c.view()) },
                            a: tr!("a {0}", if a.is_empty() { tr!("(nascosti)") } else { a }).into(),
                            data: dates::short(dates::instant(&m.date).unwrap_or(m.arrived), now).into(),
                            preview: caption(&m.snippet),
                            initials: themes::initials(c.view()).into(),
                            tint: themes::tint_of(&c.address),
                            photo: self.photo_of(&c, &mut photo).unwrap_or_default(),
                            is_read: m.seen,
                        }
                    })
                    .collect(),
            ));
        }
        for (e, v) in photo {
            self.ask_photos(e, v)
        }
        let already = r.is_read();
        *self.opened.borrow_mut() = Some(r.clone());
        self.show(n as i32, None);
        if mark && !already && self.p.borrow().preference("markReadOnOpen") != false {
            self.mark_read(&[r], true)
        } else {
            self.draw()
        }
    }
    pub(super) fn read_key(&self, r: &MailRef) -> String {
        let p = self.p.borrow();
        format!(
            "m {} {} {} {} {}",
            state::asked_for(r),
            language::current(),
            p.preference("alwaysShowImages"),
            p.preference("imagesEverywhere"),
            p.preference("blockTrackers")
        )
    }
    /// The message on screen, or kept on this computer since it was opened, as the server sent it: a reply quotes it without asking again.
    pub fn at_hand(&self, r: &MailRef) -> Option<Value> {
        let shown = if self.current().as_ref() == Some(r) { self.read.borrow().clone() } else { None };
        let d = shown
            .or_else(|| {
                self.stash.load(&self.read_key(r), 30 * stash::DAY).and_then(|b| serde_json::from_slice(&b).ok())
            })
            .or_else(|| self.kept.message(r))?;
        Some(crate::pec::envelope(crate::attached::outermost(&d).clone()))
    }
    /// `way`: "&remote=1" with the pictures; None: as the settings say.
    pub(super) fn show(self: &Rc<Self>, n: i32, way: Option<&'static str>) {
        let Some(m) = self.opened.borrow().as_ref().and_then(|r| r.thread.get(n as usize).cloned()) else { return };
        self.f.set_which(n);
        self.f.set_reading(true);
        self.f.set_reading_error("".into());
        self.notes.borrow_mut().clear();
        *self.read.borrow_mut() = None;
        *self.invoice.borrow_mut() = None;
        self.other_way.set(false);
        let (api, s, mail_ref, k) = (
            self.api.clone(),
            self.stash.clone(),
            m.mail_ref.clone(),
            (way.is_none() && state::keepable(&m)).then(|| self.read_key(&m.mail_ref)),
        );
        let r2 = mail_ref.clone();
        let (kept, arrived) = (self.kept.clone(), crate::search::when(&m));
        self.run(
            async move {
                if let Some(v) =
                    k.as_ref().and_then(|k| s.load(k, 30 * stash::DAY)).and_then(|b| serde_json::from_slice(&b).ok())
                {
                    return Ok(v);
                }
                let (g, g2) = (s.round(), kept.stash.round());
                let ask = async {
                    let mut v =
                        api.load(&format!("api/message?{}{}", state::asked_for(&mail_ref), way.unwrap_or(""))).await?;
                    embed(&api, &mail_ref, &mut v).await;
                    // Without the message inside, the envelope can still be read.
                    let _ = crate::pec::open(&api, &mail_ref, &mut v, way == Some("&remote=1")).await;
                    Ok(v)
                };
                let copy = || kept.message(&mail_ref);
                let v = match tokio::time::timeout(
                    if way.is_none() && kept.has(&mail_ref) { kept.wait() } else { Duration::from_secs(600) },
                    ask,
                )
                .await
                {
                    Ok(Ok(v)) => v,
                    Ok(Err(e)) => return if crate::kept::lost(&e) { copy().ok_or(e) } else { Err(e) },
                    Err(_) => return copy().ok_or(Error::Slow),
                };
                if way.is_none() {
                    kept.put(&mail_ref, &v, arrived, g2)
                }
                if let Some(k) = k {
                    s.write_down(&k, v.to_string().as_bytes(), g)
                }
                Ok(v)
            },
            move |a, r| {
                // Meanwhile another one may have been opened.
                if a.current().is_none_or(|x| x != r2) {
                    return;
                }
                a.f.set_reading(false);
                match r {
                    Ok(v) => {
                        *a.read.borrow_mut() = Some(v);
                        a.draw_reading();
                        a.check(false);
                        crate::invites::look(a)
                    }
                    Err(Error::Server { expired: true, .. }) => {
                        a.f.set_reading_error(tr!("Il messaggio non è più qui.").into())
                    }
                    Err(e) => a.f.set_reading_error(e.explain().into()),
                }
            },
        );
    }
    pub fn current(&self) -> Option<MailRef> {
        self.opened
            .borrow()
            .as_ref()
            .and_then(|r| r.thread.get(self.f.get_which() as usize))
            .map(|m| m.mail_ref.clone())
    }
    /// Another one in its place, without leaving the message: see `attached.rs`.
    pub fn read_instead(&self, d: Value) {
        *self.read.borrow_mut() = Some(d);
        *self.invoice.borrow_mut() = None;
        self.draw_reading()
    }
    pub(super) fn draw_reading(&self) {
        let l = self.read.borrow().as_ref().map(|d| self.notes_for(d)).unwrap_or_default();
        *self.notes.borrow_mut() = l;
        self.draw_text()
    }
    /// What there is to say, or to decide, about the message.
    pub(super) fn notes_for(&self, d: &Value) -> Vec<header::Note> {
        let c = self.f.global::<C>();
        let mut notes = vec![];
        let hint = |id: &str, i: &str, t: String, tint: Color, action: String, other: String| header::Note {
            id: id.into(),
            glyph: i.into(),
            caption: t,
            tint,
            action,
            other,
        };
        if crate::attached::is_inner(d) {
            notes.push(crate::attached::note(c.get_accent()))
        }
        if let Some(t) = d["snoozedUntil"].as_str().and_then(dates::instant) {
            notes.push(hint(
                "riporta",
                "i_alarm",
                tr!("Posticipato: torna nella posta in arrivo {0}.", dates::when_due(t)),
                c.get_accent(),
                tr!("Riporta ora"),
                String::new(),
            ))
        }
        if let Some(s) = d["spam"].as_array().filter(|s| !s.is_empty()) {
            notes.push(hint(
                "spam",
                "i_shield_warning",
                s.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "),
                c.get_notification(),
                tr!("È spam"),
                tr!("Non è spam"),
            ))
        }
        if d["reads"].is_object() {
            let (seen, to) = (
                d["reads"]["opens"].as_i64().unwrap_or(0) > 0,
                ["to", "cc", "bcc"].iter().map(|k| d[*k].as_array().map_or(0, Vec::len)).sum::<usize>(),
            );
            notes.push(hint(
                "letture",
                if seen { "i_eye" } else { "i_eye_off" },
                crate::more::openings(&d["reads"], to > 1),
                if seen { c.get_accent() } else { c.get_muted() },
                String::new(),
                String::new(),
            ))
        }
        if let Some(k) = d["code"].as_str() {
            notes.push(hint("codice", "i_key", tr!("Codice: {0}", k), c.get_accent(), tr!("Copia"), String::new()))
        }
        if d["pec"].is_object() {
            let bad = crate::pec::trouble(&d["pec"]);
            notes.push(hint(
                "busta",
                if bad { "i_warning" } else { "i_help" },
                crate::pec::label(&d["pec"]),
                if bad { c.get_danger() } else { c.get_muted() },
                if d["other"].is_null() {
                    String::new()
                } else if d["inside"] == true {
                    tr!("Mostra la busta")
                } else {
                    tr!("Nascondi la busta")
                },
                String::new(),
            ))
        }
        if d["remoteContentBlocked"].as_i64().unwrap_or(0) > 0 && d["remoteContentLoaded"] != true {
            let domain = if d["allowlistSkipped"].is_null() { d["senderDomain"]["display"].as_str() } else { None };
            notes.push(hint(
                "immagini",
                "i_no_images",
                tr!("Immagini esterne bloccate"),
                c.get_muted(),
                tr!("Mostra"),
                domain.map(|x| tr!("Sempre da {0}", x)).unwrap_or_default(),
            ));
        }
        if d["unsubscribe"].is_object() && d["unsubscribedAt"].is_string() {
            notes.push(hint(
                "disdetta",
                "i_done",
                tr!("È una newsletter: ti sei già disiscritto."),
                c.get_success(),
                String::new(),
                String::new(),
            ))
        } else if d["unsubscribing"] == true {
            notes.push(hint(
                "disdetta",
                "i_newsletter",
                tr!("Un momento…"),
                c.get_newsletter(),
                String::new(),
                String::new(),
            ))
        } else if d["unsubscribe"].is_object() {
            let t = if d["unsubscribeForged"] == true {
                tr!("È una newsletter, ma il mittente potrebbe essere falso. Disiscriviti solo se lo conosci.")
            } else {
                tr!("È una newsletter.")
            };
            notes.push(hint(
                "disdici",
                "i_newsletter",
                t,
                c.get_newsletter(),
                if d["unsubscribe"]["kind"] == "pagina" { tr!("Disiscriviti sul sito") } else { tr!("Disiscriviti") },
                tr!("Non è una newsletter"),
            ))
        }
        notes
    }
    pub(super) fn header(&self, d: &Value) -> header::Header {
        let (p, now) = (self.p.borrow(), chrono::Local::now());
        let opened = self.opened.borrow();
        let Some(r) = opened.as_ref() else { return Default::default() };
        let people = |k: &str| {
            serde_json::from_value::<Vec<Person>>(crate::attached::outermost(d)[k].clone()).unwrap_or_default()
        };
        // Who the answer goes to is a matter of the message that arrived.
        let mut rest: Vec<String> = [people("from"), people("to"), people("cc")]
            .concat()
            .iter()
            .filter(|x| !p.own(&x.address))
            .map(|x| x.address.to_lowercase())
            .collect();
        rest.sort();
        rest.dedup();
        let with_photo = p.preference("contactPhotos") != false;
        crate::attached::header(
            d,
            header::Header {
                invites: crate::invites::of(self.current().as_ref()),
                long: crate::summary::offered(self, r.thread.len()),
                list_hidden: self.f.get_can_hide() && self.f.get_list_hidden(),
                word: self.word.clone(),
                subject: self.f.get_subject_line().into(),
                which: self.f.get_which() as usize,
                to_all: rest.len() > 1,
                notes: self.notes.borrow().clone(),
                pixel: header::Pixel::of(d),
                invoice: self.invoice.borrow().clone(),
                backdrop: d["html"].is_string().then(|| {
                    if self.theme().dark == self.other_way.get() {
                        ("i_moon", tr!("Messaggio su sfondo scuro"))
                    } else {
                        ("i_sun", tr!("Messaggio su sfondo bianco"))
                    }
                }),
                shield: Some(self.shield(self.current().and_then(|m| self.checker.borrow().get(&m).cloned()).as_ref())),
                addresses: addresses(d),
                when: d["date"].as_str().and_then(dates::instant).map(dates::full).unwrap_or_default(),
                people: r
                    .thread
                    .iter()
                    .zip(self.f.get_thread().iter())
                    .map(|(m, x)| {
                        let f = m.from.first().cloned().unwrap_or_default();
                        header::Person {
                            who: x.who.into(),
                            to: x.a.into(),
                            date: dates::instant(&m.date).map_or_else(|| x.data.to_string(), |t| dates::short(t, now)),
                            preview: m.snippet.clone(),
                            initials: x.initials.into(),
                            tint: x.tint,
                            photo: if with_photo && f.photo.as_deref() != Some("") {
                                self.photo_bytes(&format!(
                                    "{} {}",
                                    f.address.to_lowercase(),
                                    f.photo.as_deref().unwrap_or("")
                                ))
                            } else {
                                None
                            },
                        }
                    })
                    .collect(),
                attachments: d["attachments"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .filter(|(_, a)| a["inline"] != true)
                    .map(|(position, a)| header::Attachment {
                        position,
                        label: a["filename"].as_str().unwrap_or("").into(),
                        weight: file::size_text(a["size"].as_i64().unwrap_or(0)),
                        glyph: file::glyph(a["mimeType"].as_str().unwrap_or("")).into(),
                        invoice: a["invoice"] == true,
                    })
                    .collect(),
                menu: self
                    .message_entries(r, true)
                    .into_iter()
                    .map(|e| header::Entry {
                        id: e.id.into(),
                        glyph: e.glyph.into(),
                        label: e.label.into(),
                        red: e.red,
                    })
                    .collect(),
                tints: self.tints(),
                zoom: self.scale.get(),
            },
        )
    }
    /// The list next to the message, away or back: until Posta closes, or until the columns are chosen in the settings.
    pub fn hide_list(&self, yes: bool) {
        if self.f.get_list_hidden() != yes {
            self.f.set_list_hidden(yes);
            self.renew_header(true)
        }
    }
    pub(super) fn renew_header(&self, or_all: bool) {
        self.renew_open(or_all, false)
    }
    pub fn renew_open(&self, or_all: bool, keep: bool) {
        let h = match self.read.borrow().as_ref() {
            Some(d) => self.header(d).inner(),
            None => return,
        };
        if !self.page.renew(&h, keep) && or_all {
            self.draw_text()
        }
    }
    /// The text in the web view, with the theme's colours.
    pub(super) fn draw_text(&self) {
        let l = self.read.borrow();
        let Some(d) = l.as_ref() else { return };
        let t = self.theme();
        let (html, drawn) = match d["html"].as_str() {
            Some(h) => (h.to_string(), d["htmlStyle"] == "designed"),
            None => (document::from_text(d["text"].as_str().unwrap_or("")), false),
        };
        // The message can be seen the other way round from the theme: on white, or on dark.
        let way = if t.dark != self.other_way.get() { Way::Dark } else { Way::Light };
        // A light theme has no colours for a dark sheet.
        let sheet = if way == Way::Dark && !t.dark { themes::theme("dark", true).sheet() } else { t.sheet() };
        self.page.show(document::reading(
            &html,
            d["css"].as_str().unwrap_or(""),
            way,
            drawn,
            &sheet,
            self.store.load().text_zoom(),
            &self.header(d).html(),
        ));
    }
    /// What is open, for a white sheet: text, style, whether it has a design of its own, header, name.
    pub fn for_paper(&self) -> Option<(String, String, bool, String, String)> {
        let l = self.read.borrow();
        let d = l.as_ref()?;
        let (html, drawn) = match d["html"].as_str() {
            Some(h) => (h.to_string(), d["htmlStyle"] == "designed"),
            None => (document::from_text(d["text"].as_str().unwrap_or("")), false),
        };
        let h = header::Header {
            tints: themes::theme("light", false).paper(),
            zoom: 1.0,
            notes: vec![],
            invoice: None,
            long: false,
            ..self.header(d)
        };
        Some((
            html,
            d["css"].as_str().unwrap_or("").into(),
            drawn,
            h.html(),
            d["subject"].as_str().unwrap_or("").into(),
        ))
    }
    pub(super) fn hint(self: &Rc<Self>, id: &str, other: bool) {
        let (Some(mail_ref), Some(r)) = (self.current(), self.opened.borrow().clone()) else { return };
        let d = self.read.borrow().clone().unwrap_or_default();
        let n = self.f.get_which();
        let sender = d["from"][0]["address"].as_str().unwrap_or("").to_string();
        match (id, other) {
            ("esito", _) => self.wrong_warning(mail_ref),
            ("riporta", _) => self.command("riporta", vec![r], 0.0, 0.0),
            ("spam", false) => self.command("spam", vec![r], 0.0, 0.0),
            ("spam", true) => {
                self.submit("POST", "api/not-spam".into(), json!({"messages": [mail_ref]}), move |a, _| {
                    a.say(&tr!("Fatto: ne terrò conto."));
                    a.load(false, false);
                    a.show(n, Some(""))
                })
            }
            ("torna", _) => {
                crate::attached::leave(self);
            }
            ("busta", _) => {
                if let Some(d) = self.read.borrow_mut().as_mut() {
                    crate::pec::swap_envelope(d)
                }
                self.draw_reading();
                crate::invites::look(self)
            }
            ("codice", _) => {
                self.f.invoke_copy(d["code"].as_str().unwrap_or("").into());
                self.say(&tr!("Copiato"))
            }
            ("immagini", false) if crate::attached::is_inner(&d) => crate::attached::images(self),
            ("immagini", false) => self.show(n, Some("&remote=1")),
            ("immagini", true) => self.submit(
                "POST",
                "api/image-domains".into(),
                json!({"domain": d["senderDomain"]["domain"]}),
                move |a, _| {
                    a.stash.empty_out();
                    a.show(n, None)
                },
            ),
            ("disdici", true) => self.submit(
                "POST",
                "api/categories".into(),
                json!({"address": sender, "category": "notification", "message": mail_ref}),
                move |a, _| {
                    a.say(&tr!("Fatto: vale anche per i prossimi messaggi."));
                    a.load(false, false);
                    a.show(n, Some(""))
                },
            ),
            ("disdici", false) => {
                let u = d["unsubscribe"].clone();
                let s = |k: &str| u[k].as_str().unwrap_or("").to_string();
                match u["kind"].as_str() {
                    Some("clic") => {
                        let forged = d["unsubscribeForged"] == true;
                        let explain = if forged {
                            tr!(
                                "Chiedere a {0} di non mandarti più questi messaggi? Il mittente potrebbe essere falso. Se non lo conosci, la richiesta conferma solo che il tuo indirizzo è in uso.",
                                s("host")
                            )
                        } else {
                            tr!(
                                "Chiedere a {0} di non mandarti più questi messaggi? Chi li manda saprà che li hai aperti. Se è spam, meglio di no.",
                                s("host")
                            )
                        };
                        self.ask(&tr!("Disiscriviti"), &explain, &tr!("Disiscriviti"), false, move |a| {
                            a.unsubscribe(mail_ref, forged)
                        })
                    }
                    Some("mail") => crate::composer::to_whom(self, &s("mailto")),
                    _ => file::outside(&s("url")),
                }
            }
            _ => {}
        }
    }
    /// Its row says at once that it's being asked, then that it's done, and has no button any more: one can't ask twice.
    fn unsubscribe(self: &Rc<Self>, m: MailRef, forged: bool) {
        let mark = move |a: &Rc<App>, m: &MailRef, k: &str, v: Value| {
            if a.current().as_ref() != Some(m) {
                return;
            }
            {
                let mut l = a.read.borrow_mut();
                let Some(d) = l.as_mut() else { return };
                d[k] = v;
            }
            let l = a.read.borrow().as_ref().map(|d| a.notes_for(d)).unwrap_or_default();
            *a.notes.borrow_mut() = l;
            a.renew_header(true)
        };
        mark(self, &m, "unsubscribing", true.into());
        let (api, mut v) = (self.api.clone(), json!(m));
        v["forged"] = forged.into();
        self.run(async move { api.submit("POST", "api/message/unsubscribe", v).await }, move |a, r| match r {
            // The other messages of the same sender, kept on the computer, don't know it yet: they're asked for again.
            Ok(_) => {
                a.stash.empty_out();
                mark(a, &m, "unsubscribedAt", chrono::Utc::now().to_rfc3339().into())
            }
            Err(e) => {
                mark(a, &m, "unsubscribing", Value::Null);
                a.mistake(&e)
            }
        })
    }
    /// Viruses and signs of fraud: the warning opens by itself when the shield is orange or red; asked, it says what it found.
    pub(super) fn check(self: &Rc<Self>, asked_for: bool) {
        let Some(mail_ref) = self.current() else { return };
        let own = self.read.borrow().as_ref().is_some_and(|d| {
            d["from"].as_array().into_iter().flatten().any(|x| self.p.borrow().own(x["address"].as_str().unwrap_or("")))
        });
        if own && !asked_for {
            return;
        }
        if let Some(v) = self.checker.borrow().get(&mail_ref).cloned() {
            if asked_for || opens_by_itself(&v) {
                self.outcome(&v)
            }
            return;
        }
        if asked_for {
            self.say(&tr!("Controllo allegati, mittente e collegamenti…"))
        }
        let (api, body) = (self.api.clone(), {
            let mut v = json!(mail_ref);
            v["once"] = true.into();
            v
        });
        self.run(async move { api.submit("POST", "api/message/check", body).await }, move |a, r| match r {
            // The shield takes its colour; whatever is open in the header stays open.
            Ok(v) => {
                {
                    let mut l = a.checker.borrow_mut();
                    if l.len() >= CHECKS_KEPT {
                        l.clear()
                    }
                    l.insert(mail_ref.clone(), v.clone());
                }
                if a.current() == Some(mail_ref) {
                    if asked_for || opens_by_itself(&v) { a.outcome(&v) } else { a.renew_open(true, true) }
                }
            }
            Err(e) => {
                if asked_for {
                    a.say(&tr!("Controllo non riuscito: {0}", e.explain()))
                }
            }
        });
    }
    /// The warning was wrong, or it wasn't after all: the server learns it and answers with the new outcome.
    fn wrong_warning(self: &Rc<Self>, m: MailRef) {
        let Some(v) = self.checker.borrow().get(&m).cloned() else { return };
        let wrong = v["reported"] != true;
        let send = move |a: &Rc<App>| {
            let mut body = json!(m);
            body["wrong"] = wrong.into();
            a.submit("POST", "api/message/check/wrong".into(), body, move |a, v| {
                {
                    // The same file or a similar message may have been checked already: next time they're asked for again.
                    let mut l = a.checker.borrow_mut();
                    l.clear();
                    l.insert(m.clone(), v.clone());
                }
                a.say(&if wrong {
                    tr!("Fatto: Posta ne impara e avviserà meno per messaggi simili.")
                } else {
                    tr!("Segnalazione ritirata.")
                });
                if a.current() == Some(m) {
                    a.outcome(&v)
                }
            })
        };
        // It opens again what was blocked: that's worth a question.
        if wrong && v["verdict"] == "danger" {
            self.ask(
                &tr!("Segnalare l'avviso come sbagliato?"),
                &tr!(
                    "Questo messaggio e i suoi allegati non saranno più bloccati. Fallo solo se sai per certo che sono sicuri."
                ),
                &tr!("Avviso sbagliato"),
                true,
                send,
            )
        } else {
            send(self)
        }
    }
    pub(super) fn outcome(&self, v: &Value) {
        let (i, t, tint) = self.shield(Some(v));
        let mut rows = vec![t];
        rows.extend(
            v["notes"].as_array().into_iter().flatten().filter_map(|n| n["text"].as_str()).map(|x| format!("• {x}")),
        );
        {
            let mut l = self.notes.borrow_mut();
            l.retain(|n| n.id != "esito");
            l.insert(
                0,
                header::Note {
                    id: "esito".into(),
                    glyph: i.into(),
                    caption: rows.join("\n"),
                    tint,
                    action: report_button(v),
                    ..Default::default()
                },
            )
        }
        self.renew_header(true);
    }
    /// How the shield looks: green, orange or red, as on the site; empty until the check is over.
    pub(super) fn shield(&self, v: Option<&Value>) -> (&'static str, String, Color) {
        let c = self.f.global::<C>();
        match v.map(|v| v["verdict"].as_str().unwrap_or("")) {
            None => ("i_shield_empty", tr!("Controlla se ci sono virus o truffe"), c.get_text2()),
            Some("ok") => ("i_shield", tr!("Non ho trovato niente di sospetto"), c.get_success()),
            Some("danger") => ("i_shield_off", tr!("Questo messaggio è pericoloso"), c.get_danger()),
            _ => ("i_shield_warning", tr!("Fai attenzione"), c.get_notification()),
        }
    }
}
