//! The open message: header, shield, attachments, invoice.
use super::*;

/// The conversation open is still the one clicked: same lead and same messages.
pub(super) fn same_open(open: &Row, clicked: &Row) -> bool { open.lead.mail_ref == clicked.lead.mail_ref && open.thread.iter().map(|m| &m.mail_ref).eq(clicked.thread.iter().map(|m| &m.mail_ref)) }
/// In large messages the pictures inside the text come apart: they are put back in their place.
pub async fn embed(api: &Api, mail_ref: &MailRef, v: &mut Value) {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if v["partial"] != true { return }
    let Some(mut html) = v["html"].as_str().map(String::from) else { return };
    for a in v["attachments"].as_array().cloned().unwrap_or_default() {
        let (Some(p), Some(t)) = (a["part"].as_str(), a["mimeType"].as_str().filter(|t| t.starts_with("image/") && !t.contains('"'))) else { continue };
        let tick = format!("data-posta-part=\"{p}\"");
        if !html.contains(&tick) || a["size"].as_i64().unwrap_or(0) > 20 << 20 { continue }
        if let Ok(b) = api.byte(&format!("api/attachment?{}&part={}", state::asked_for(mail_ref), q(p))).await { html = html.replace(&tick, &format!("src=\"data:{t};base64,{}\"", STANDARD.encode(b))) }
    }
    v["html"] = html.into();
}
/// The warning shows without being asked when the shield is orange or red.
pub(super) fn opens_by_itself(check: &Value) -> bool { check["verdict"] != "ok" }

/// Which of these the antivirus of the server has blocked; an older one doesn't say.
pub(super) fn blocked(check: Option<&Value>, labels: &[String]) -> Vec<String> {
    let l: Vec<&str> = check.and_then(|v| v["blocked"].as_array()).into_iter().flatten().filter_map(Value::as_str).collect();
    labels.iter().filter(|x| l.contains(&x.as_str())).cloned().collect()
}

impl App {
    pub fn close_reading(&self) { *self.opened.borrow_mut() = None; *self.read.borrow_mut() = None; *self.invoice.borrow_mut() = None; self.notes.borrow_mut().clear(); self.f.set_opened(false) }
    /// The next one in its place, as when tidying up one after the other.
    pub(super) fn after_open(self: &Rc<Self>) {
        let n = self.opened.borrow().as_ref().and_then(|a| self.rows.borrow().iter().position(|r| r.lead.mail_ref == a.lead.mail_ref));
        self.close_reading();
        self.move_step.set(None);
        // With two columns the list comes back in its place.
        if self.f.get_two() { return }
        let p = self.p.borrow().rows();
        let Some(r) = n.and_then(|n| p.get(n).or(p.last()).cloned()) else { return };
        self.open_row(r, false);
    }
    pub(super) fn follow_open(&self) {
        let mut a = self.opened.borrow_mut();
        let Some(r) = a.as_mut() else { return };
        let p = self.p.borrow();
        for m in r.thread.iter_mut().chain(&mut r.members).chain([&mut r.lead]) { if let Some(x) = p.mails.iter().chain(&p.rest).find(|x| x.mail_ref == m.mail_ref) { *m = x.clone() } }
    }
    pub fn open_row(self: &Rc<Self>, r: Row, mark: bool) {
        if r.lead.draft { return crate::composer::draft(self, &r.lead.mail_ref) }
        // The same one again, already there or on its way: drawing it all again would only make it flicker. After an error it's asked again.
        if self.opened.borrow().as_ref().is_some_and(|o| same_open(o, &r)) && self.f.get_reading_error().is_empty() && (self.read.borrow().is_some() || self.f.get_reading()) { return }
        let n = r.thread.iter().position(|m| !m.seen).unwrap_or(r.thread.len() - 1);
        self.f.set_subject_line(if r.lead.subject.trim().is_empty() { tr!("(senza oggetto)").into() } else { caption(&r.lead.subject) });
        self.f.set_opened(true);
        let mut photo = vec![];
        { let p = self.p.borrow(); let now = chrono::Local::now();
          self.f.set_thread(model(r.thread.iter().map(|m| { let c = m.from.first().cloned().unwrap_or_default(); let a = m.to.iter().map(|x| if p.own(&x.address) { tr!("io") } else { x.view().to_string() }).collect::<Vec<_>>().join(", ");
              ThreadEntry { key: "".into(), who: if p.own(&c.address) { tr!("io").into() } else { caption(c.view()) }, a: tr!("a {0}", if a.is_empty() { tr!("(nascosti)") } else { a }).into(), data: dates::short(dates::instant(&m.date).unwrap_or(m.arrived), now).into(), preview: caption(&m.snippet), initials: themes::initials(c.view()).into(), tint: themes::tint_of(&c.address), photo: self.photo_of(&c, &mut photo).unwrap_or_default(), is_read: m.seen } }).collect())); }
        for (e, v) in photo { self.ask_photos(e, v) }
        let already = r.is_read();
        *self.opened.borrow_mut() = Some(r.clone());
        self.show(n as i32, None);
        if mark && !already && self.p.borrow().preference("markReadOnOpen") != false { self.mark_read(&[r], true) } else { self.draw() }
    }
    pub(super) fn read_key(&self, r: &MailRef) -> String { let p = self.p.borrow(); format!("m {} {} {} {}", state::asked_for(r), language::right_now(), p.preference("alwaysShowImages"), p.preference("blockTrackers")) }
    /// `modo`: "&remote=1" with the pictures; None: as the settings say.
    pub(super) fn show(self: &Rc<Self>, n: i32, way: Option<&'static str>) {
        let Some(m) = self.opened.borrow().as_ref().and_then(|r| r.thread.get(n as usize).cloned()) else { return };
        self.f.set_which(n); self.f.set_reading(true); self.f.set_reading_error("".into()); self.notes.borrow_mut().clear();
        *self.read.borrow_mut() = None; *self.invoice.borrow_mut() = None; self.other_way.set(false);
        let (api, s, mail_ref, k) = (self.api.clone(), self.stash.clone(), m.mail_ref.clone(), (way.is_none() && state::keepable(&m)).then(|| self.read_key(&m.mail_ref)));
        let r2 = mail_ref.clone();
        let (kept, arrived) = (self.kept.clone(), crate::search::when(&m));
        self.run(async move {
            if let Some(v) = k.as_ref().and_then(|k| s.load(k, 30 * stash::DAY)).and_then(|b| serde_json::from_slice(&b).ok()) { return Ok(v) }
            let (g, g2) = (s.round(), kept.stash.round());
            let ask = async { let mut v = api.load(&format!("api/message?{}{}", state::asked_for(&mail_ref), way.unwrap_or(""))).await?;
            embed(&api, &mail_ref, &mut v).await;
            // Without the message inside, the envelope can still be read.
            let _ = crate::pec::open(&api, &mail_ref, &mut v, way == Some("&remote=1")).await; Ok(v) };
            let copy = || kept.message(&mail_ref);
            let v = match tokio::time::timeout(if way.is_none() && kept.has(&mail_ref) { kept.wait() } else { Duration::from_secs(600) }, ask).await {
                Ok(Ok(v)) => v, Ok(Err(e)) => return if crate::kept::lost(&e) { copy().ok_or(e) } else { Err(e) }, Err(_) => return copy().ok_or(Error::Slow),
            };
            if way.is_none() { kept.put(&mail_ref, &v, arrived, g2) }
            if let Some(k) = k { s.write_down(&k, v.to_string().as_bytes(), g) }
            Ok(v)
        }, move |a, r| {
            // Meanwhile another one may have been opened.
            if a.current().is_none_or(|x| x != r2) { return }
            a.f.set_reading(false);
            match r { Ok(v) => { *a.read.borrow_mut() = Some(v); a.draw_reading(); a.check(false); crate::invites::look(a) } Err(Error::Server { expired: true, .. }) => a.f.set_reading_error(tr!("Il messaggio non è più qui.").into()), Err(e) => a.f.set_reading_error(e.explain().into()) }
        });
    }
    pub fn current(&self) -> Option<MailRef> { self.opened.borrow().as_ref().and_then(|r| r.thread.get(self.f.get_which() as usize)).map(|m| m.mail_ref.clone()) }
    pub(super) fn draw_reading(&self) { let l = self.read.borrow().as_ref().map(|d| self.notes_for(d)).unwrap_or_default(); *self.notes.borrow_mut() = l; self.draw_text() }
    /// What there is to say, or to decide, about the message.
    pub(super) fn notes_for(&self, d: &Value) -> Vec<header::Note> {
        let c = self.f.global::<C>();
        let mut notes = vec![];
        let hint = |id: &str, i: &str, t: String, tint: Color, action: String, other: String| header::Note { id: id.into(), glyph: i.into(), caption: t, tint, action, other };
        if let Some(t) = d["snoozedUntil"].as_str().and_then(dates::instant) { notes.push(hint("riporta", "i_alarm", tr!("Posticipato: torna nella posta in arrivo {0}.", dates::come_back(t)), c.get_accent(), tr!("Riporta ora"), String::new())) }
        if let Some(s) = d["spam"].as_array().filter(|s| !s.is_empty()) { notes.push(hint("spam", "i_shield_warning", s.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "), c.get_notification(), tr!("È spam"), tr!("Non è spam"))) }
        if let Some(k) = d["code"].as_str() { notes.push(hint("codice", "i_key", tr!("Codice: {0}", k), c.get_accent(), tr!("Copia"), String::new())) }
        if d["pec"].is_object() { let bad = crate::pec::trouble(&d["pec"]); notes.push(hint("busta", if bad { "i_warning" } else { "i_help" }, crate::pec::label(&d["pec"]), if bad { c.get_danger() } else { c.get_muted() }, if d["other"].is_null() { String::new() } else if d["inside"] == true { tr!("Mostra la busta") } else { tr!("Nascondi la busta") }, String::new())) }
        if d["remoteContentBlocked"].as_i64().unwrap_or(0) > 0 {
            let domain = if d["allowlistSkipped"].is_null() { d["senderDomain"]["display"].as_str() } else { None };
            notes.push(hint("immagini", "i_no_images", tr!("Immagini esterne bloccate"), c.get_muted(), tr!("Mostra"), domain.map(|x| tr!("Sempre da {0}", x)).unwrap_or_default()));
        }
        if d["unsubscribe"].is_object() && d["unsubscribedAt"].is_string() { notes.push(hint("disdetta", "i_done", tr!("È una newsletter: ti sei già disiscritto."), c.get_successo(), String::new(), String::new())) }
        else if d["unsubscribe"].is_object() { notes.push(hint("disdici", "i_newsletter", tr!("È una newsletter."), c.get_newsletter(), tr!("Disiscriviti"), tr!("Non è una newsletter"))) }
        notes
    }
    pub(super) fn header(&self, d: &Value) -> header::Header {
        let (p, now) = (self.p.borrow(), chrono::Local::now());
        let opened = self.opened.borrow();
        let Some(r) = opened.as_ref() else { return Default::default() };
        let people = |k: &str| serde_json::from_value::<Vec<Person>>(d[k].clone()).unwrap_or_default();
        let mut rest: Vec<String> = [people("from"), people("to"), people("cc")].concat().iter().filter(|x| !p.own(&x.address)).map(|x| x.address.to_lowercase()).collect();
        rest.sort(); rest.dedup();
        let with_photo = p.preference("contactPhotos") != false;
        header::Header {
            invites: crate::invites::of(self.current().as_ref()),
            list_hidden: self.f.get_can_hide() && self.f.get_list_hidden(), word: self.word.clone(), subject: self.f.get_subject_line().into(), which: self.f.get_which() as usize, to_all: rest.len() > 1, notes: self.notes.borrow().clone(), pixel: header::Pixel::of(d), invoice: self.invoice.borrow().clone(),
            backdrop: d["html"].is_string().then(|| if self.theme().dark == self.other_way.get() { ("i_moon", tr!("Messaggio su sfondo scuro")) } else { ("i_sun", tr!("Messaggio su sfondo bianco")) }),
            shield: Some(self.shield(self.current().and_then(|m| self.checker.borrow().get(&m).cloned()).as_ref())), addresses: addresses(d), when: d["date"].as_str().and_then(dates::instant).map(dates::whole_one).unwrap_or_default(),
            people: r.thread.iter().zip(self.f.get_thread().iter()).map(|(m, x)| { let f = m.from.first().cloned().unwrap_or_default();
                header::Person { who: x.who.into(), to: x.a.into(), date: dates::instant(&m.date).map_or_else(|| x.data.to_string(), |t| dates::short(t, now)), preview: m.snippet.clone(), initials: x.initials.into(), tint: x.tint, photo: if with_photo && f.photo.as_deref() != Some("") { self.photo_bytes(&format!("{} {}", f.address.to_lowercase(), f.photo.as_deref().unwrap_or(""))) } else { None } } }).collect(),
            attachments: d["attachments"].as_array().into_iter().flatten().enumerate().filter(|(_, a)| a["inline"] != true).map(|(position, a)| header::Attachment { position, label: a["filename"].as_str().unwrap_or("").into(), weight: file::weight(a["size"].as_i64().unwrap_or(0)), glyph: file::glyph(a["mimeType"].as_str().unwrap_or("")).into(), invoice: a["invoice"] == true }).collect(),
            menu: self.message_entries(r, true).into_iter().map(|e| header::Entry { id: e.id.into(), glyph: e.glyph.into(), label: e.label.into(), red: e.red }).collect(),
            tints: self.tints(), zoom: self.scale.get(),
        }
    }
    /// The list next to the message, away or back: until Posta closes, or until the columns are chosen in the settings.
    pub fn hide_list(&self, yes: bool) { if self.f.get_list_hidden() != yes { self.f.set_list_hidden(yes); self.renew_header(true) } }
    pub(super) fn renew_header(&self, or_all: bool) { self.renew_open(or_all, false) }
    pub fn renew_open(&self, or_all: bool, keep: bool) {
        let h = match self.read.borrow().as_ref() { Some(d) => self.header(d).inner(), None => return };
        if !self.page.renew(&h, keep) && or_all { self.draw_text() }
    }
    /// The text in the web view, with the theme's colours.
    pub(super) fn draw_text(&self) {
        let l = self.read.borrow();
        let Some(d) = l.as_ref() else { return };
        let t = self.theme();
        let (html, drawn) = match d["html"].as_str() { Some(h) => (h.to_string(), d["htmlStyle"] == "designed"), None => (document::from_text(d["text"].as_str().unwrap_or("")), false) };
        // The message can be seen the other way round from the theme: on white, or on dark.
        let way = if t.dark != self.other_way.get() { Way::Dark } else { Way::Light };
        // A light theme has no colours for a dark sheet.
        let sheet = if way == Way::Dark && !t.dark { themes::theme("dark", true).sheet() } else { t.sheet() };
        self.page.show(document::reading(&html, d["css"].as_str().unwrap_or(""), way, drawn, &sheet, self.store.load().text_zoom(), &self.header(d).html()));
    }
    pub(super) fn hint(self: &Rc<Self>, id: &str, other: bool) {
        let (Some(mail_ref), Some(r)) = (self.current(), self.opened.borrow().clone()) else { return };
        let d = self.read.borrow().clone().unwrap_or_default();
        let n = self.f.get_which();
        let sender = d["from"][0]["address"].as_str().unwrap_or("").to_string();
        match (id, other) {
            ("riporta", _) => self.command("riporta", vec![r], 0.0, 0.0),
            ("spam", false) => self.command("spam", vec![r], 0.0, 0.0),
            ("spam", true) => self.submit("POST", "api/not-spam".into(), json!({"messages": [mail_ref]}), move |a, _| { a.of(&tr!("Fatto: ne terrò conto.")); a.load(false, false); a.show(n, Some("")) }),
            ("busta", _) => { if let Some(d) = self.read.borrow_mut().as_mut() { crate::pec::turn(d) } self.draw_reading(); crate::invites::look(self) }
            ("codice", _) => { self.f.invoke_copy(d["code"].as_str().unwrap_or("").into()); self.of(&tr!("Copiato")) }
            ("immagini", false) => self.show(n, Some("&remote=1")),
            ("immagini", true) => self.submit("POST", "api/image-domains".into(), json!({"domain": d["senderDomain"]["domain"]}), move |a, _| { a.stash.empty_out(); a.show(n, None) }),
            ("disdici", true) => self.submit("POST", "api/categories".into(), json!({"address": sender, "category": "notification"}), move |a, _| { a.of(&tr!("Fatto: vale anche per i prossimi messaggi.")); a.load(false, false); a.show(n, Some("")) }),
            ("disdici", false) => { let u = d["unsubscribe"].clone(); let s = |k: &str| u[k].as_str().unwrap_or("").to_string(); match u["kind"].as_str() {
                Some("clic") => self.ask(&tr!("Disiscriviti"), &tr!("Chiedere a {0} di non mandarti più questi messaggi? Chi li manda saprà che li hai aperti. Se è spam, meglio di no.", s("host")), &tr!("Disiscriviti"), false, move |a| a.submit("POST", "api/message/unsubscribe".into(), json!(mail_ref), move |a, _| { a.of(&tr!("Richiesta accettata. Può servire qualche giorno perché smettano.")); a.stash.empty_out(); a.show(n, Some("")) })),
                Some("mail") => crate::composer::to_whom(self, &s("mailto")),
                _ => file::outside(&s("url")),
            } }
            _ => {}
        }
    }
    /// Viruses and signs of fraud: the warning opens by itself when the shield is orange or red; asked, it says what it found.
    pub(super) fn check(self: &Rc<Self>, asked_for: bool) {
        let Some(mail_ref) = self.current() else { return };
        let own = self.read.borrow().as_ref().is_some_and(|d| d["from"].as_array().into_iter().flatten().any(|x| self.p.borrow().own(x["address"].as_str().unwrap_or(""))));
        if own && !asked_for { return }
        if let Some(v) = self.checker.borrow().get(&mail_ref).cloned() { if asked_for || opens_by_itself(&v) { self.outcome(&v) } return }
        if asked_for { self.of(&tr!("Controllo allegati, mittente e collegamenti…")) }
        let (api, body) = (self.api.clone(), { let mut v = json!(mail_ref); v["once"] = true.into(); v });
        self.run(async move { api.submit("POST", "api/message/check", body).await }, move |a, r| match r {
            // The shield takes its colour; whatever is open in the header stays open.
            Ok(v) => { a.checker.borrow_mut().insert(mail_ref.clone(), v.clone()); if a.current() == Some(mail_ref) { if asked_for || opens_by_itself(&v) { a.outcome(&v) } else { a.renew_open(true, true) } } }
            Err(e) => if asked_for { a.of(&tr!("Controllo non riuscito: {0}", e.explain())) },
        });
    }
    pub(super) fn outcome(&self, v: &Value) {
        let (i, t, tint) = self.shield(Some(v));
        let mut rows = vec![t]; rows.extend(v["notes"].as_array().into_iter().flatten().filter_map(|n| n["text"].as_str()).map(|x| format!("• {x}")));
        { let mut l = self.notes.borrow_mut(); l.retain(|n| n.id != "esito"); l.insert(0, header::Note { id: "esito".into(), glyph: i.into(), caption: rows.join("\n"), tint, ..Default::default() }) }
        self.renew_header(true);
    }
    /// How the shield looks: green, orange or red, as on the site; empty until the check is over.
    pub(super) fn shield(&self, v: Option<&Value>) -> (&'static str, String, Color) {
        let c = self.f.global::<C>();
        match v.map(|v| v["verdict"].as_str().unwrap_or("")) {
            None => ("i_shield_empty", tr!("Controlla se ci sono virus o truffe"), c.get_text2()),
            Some("ok") => ("i_shield", tr!("Non ho trovato niente di sospetto"), c.get_successo()),
            Some("danger") => ("i_shield_off", tr!("Questo messaggio è pericoloso"), c.get_danger()),
            _ => ("i_shield_warning", tr!("Fai attenzione"), c.get_notification()),
        }
    }
    pub fn about(&self, n: usize) -> Option<(MailRef, String, String)> {
        let (d, mail_ref) = (self.read.borrow(), self.current()?);
        let x = d.as_ref()?["attachments"].get(n)?;
        let which = match x["part"].as_str() { Some(p) => format!("part={}", q(p)), None => format!("index={}", x["index"].as_i64().unwrap_or(n as i64)) };
        let inside = x["inside"].as_i64().map(|n| format!("&inside={n}")).unwrap_or_default();
        let via = format!("{}&{which}{inside}", state::asked_for(&mail_ref));
        Some((mail_ref, file::safe_name(x["filename"].as_str().unwrap_or("")), via))
    }
    /// With a virus inside, only after a yes.
    pub fn attachment(self: &Rc<Self>, n: usize, how: &str) {
        let bad = self.current().map(|r| {
            let labels: Vec<String> = self.read.borrow().as_ref().and_then(|d| d["attachments"].as_array().cloned()).unwrap_or_default().iter().enumerate()
                .filter(|(i, a)| if how == "tutti" { a["inline"] != true } else { *i == n }).filter_map(|(_, a)| a["filename"].as_str().map(String::from)).collect();
            blocked(self.checker.borrow().get(&r), &labels)
        }).unwrap_or_default();
        if bad.is_empty() { return self.attachment_now(n, how) }
        let how = how.to_string();
        self.ask(&tr!("Allegato pericoloso"), &tr!("L'antivirus ha bloccato {0}. Aprilo solo se sai per certo cos'è.", bad.join(", ")), &tr!("Scarica lo stesso"), true, move |a| a.attachment_now(n, &how));
    }
    pub(super) fn attachment_now(self: &Rc<Self>, n: usize, how: &str) {
        match how {
            "tutti" => self.all_attachments(),
            "fattura" => self.read_invoice(n),
            "salva" => { let (d, gone) = file::place(self.store.load().folder.as_deref()); self.download(n, Some(d), gone) }
            "dove" => self.run(async { Ok(rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_path_buf())) }, move |a, r| if let Ok(Some(d)) = r { a.download(n, Some(d), false) }),
            // What can run isn't opened with a click: it's only saved.
            _ => match self.about(n) { Some(x) if file::executable(&x.1) => self.attachment_now(n, "salva"), _ => self.download(n, None, false) },
        }
    }
    /// Into a folder, or only to look at it.
    pub(super) fn download(self: &Rc<Self>, n: usize, to: Option<std::path::PathBuf>, gone: bool) {
        let Some((mail_ref, label, via)) = self.about(n) else { return };
        let (api, kept) = (self.api.clone(), self.kept.clone());
        self.of(&tr!("Scarico {0}…", label));
        // Nothing opens by itself from the spam.
        let opens = file::opens(&label, &self.store.load()) && self.p.borrow().usage(&mail_ref.account_id, &mail_ref.folder) != "junk";
        let save = to.is_some();
        self.run(async move { let b = kept.attachment(&api, &via).await?; let r = match to { Some(d) => file::save_in(&d, &label, &b), None => file::keep_briefly(&label, &b) }; r.map_err(on_disk) }, move |a, r| match r {
            Ok(f) if save => {
                let d = f.parent().map(|p| p.to_path_buf()).unwrap_or_default(); let label = f.file_name().unwrap_or_default().to_string_lossy().to_string();
                a.notify(&if gone { tr!("La cartella scelta non c’è più: {0} è in Download", label) } else { tr!("Salvato: {0}", label) }, Some((tr!("Apri la cartella"), Box::new(move |_| file::open(&d)))));
                if opens { file::open(&f) }
            }
            Ok(f) => { a.f.set_notice_open(false); file::open(&f) }
            Err(e) => a.mistake(&e),
        });
    }
    /// All of them, in a folder with the name of the message. One that fails doesn't stop the others.
    pub(super) fn all_attachments(self: &Rc<Self>) {
        let l: Vec<_> = self.read.borrow().as_ref().map(|d| d["attachments"].as_array().into_iter().flatten().enumerate().filter(|(_, a)| a["inline"] != true).map(|(n, _)| n).collect::<Vec<_>>()).unwrap_or_default().into_iter().filter_map(|n| self.about(n)).collect();
        if l.is_empty() { return }
        let (dir, gone) = file::place(self.store.load().folder.as_deref());
        let (api, label, total) = (self.api.clone(), file::folder_name(self.read.borrow().as_ref().and_then(|d| d["subject"].as_str()).unwrap_or("")), l.len());
        self.of(&tr!("Scarico {0} allegati…", total));
        self.run(async move {
            let d = file::new_folder(&dir, &label).map_err(on_disk)?;
            let (mut done, mut last) = (0, None);
            for (_, label, via) in l {
                let r = match api.byte(&format!("api/attachment?{via}")).await { Ok(b) => file::save_in(&d, &label, &b).map(|_| ()).map_err(on_disk), Err(Error::GoneOut) => { let _ = std::fs::remove_dir(&d); return Err(Error::GoneOut) } Err(e) => Err(e) };
                match r { Ok(()) => done += 1, Err(e) => last = Some(e) }
            }
            match last { Some(e) if done == 0 => { let _ = std::fs::remove_dir(&d); Err(e) } _ => Ok((d, done)) }
        }, move |a, r| match r {
            Ok((d, done)) => {
                let label = d.file_name().unwrap_or_default().to_string_lossy().to_string();
                let t = if done < total { tr!("Scaricati {0} allegati su {1}, in {2}", done, total, label) } else if gone { tr!("La cartella scelta non c’è più: {0} è in Download", label) } else { tr!("{0} allegati in {1}", done, label) };
                a.notify(&t, Some((tr!("Apri la cartella"), Box::new(move |_| file::open(&d)))));
            }
            Err(e) => a.mistake(&e),
        });
    }
    pub(super) fn read_invoice(self: &Rc<Self>, n: usize) {
        let Some((mail_ref, _, via)) = self.about(n) else { return };
        let api = self.api.clone();
        self.of(&tr!("Un momento…"));
        self.run(async move { api.load(&format!("api/attachment/invoice?{via}")).await }, move |a, r| {
            if a.current() != Some(mail_ref) { return }
            a.f.set_notice_open(false);
            match r { Ok(v) => { *a.invoice.borrow_mut() = Some((n, v)); a.renew_header(true) } Err(e) => a.mistake(&e) }
        });
    }
}
