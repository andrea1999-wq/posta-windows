//! What is done to messages, and the menus it is chosen from.
use super::*;

impl App {
    /// From the place on the screen, where the rows on their way out still count.
    pub fn row(&self, n: i32) -> Option<Row> {
        let k = self.model.row_data(n as usize)?.key;
        self.rows.borrow().iter().find(|r| k == row_key(r).as_str()).cloned()
    }
    pub(super) fn group_rows(&self, id: &str) -> Vec<Row> {
        let (g, l) = (self.groups.borrow(), self.rows.borrow());
        let Some(n) = g.iter().position(|x| x.1 == id) else { return vec![] };
        l[g[n].0..g.get(n + 1).map_or(l.len(), |x| x.0)].to_vec()
    }
    pub(super) fn choices(&self) -> Vec<Row> {
        let s = self.marked.borrow();
        self.rows.borrow().iter().filter(|r| s.contains(&r.lead.mail_ref)).cloned().collect()
    }
    /// It shows at once; if the server says no, everything goes back.
    pub fn act(self: &Rc<Self>, mail_ref: Vec<MailRef>, action: Value, said: Option<String>) {
        if mail_ref.is_empty() {
            return;
        }
        let before = self.p.borrow_mut().at_once(&mail_ref, &action);
        let leaves = !matches!(action["type"].as_str(), Some("seen" | "flagged"));
        if leaves {
            self.marked.borrow_mut().retain(|r| !mail_ref.contains(r));
            if self.opened.borrow().as_ref().is_some_and(|r| r.members.iter().any(|m| mail_ref.contains(&m.mail_ref))) {
                self.after_open()
            }
        } else {
            self.follow_open()
        }
        self.draw();
        let (api, body) = (self.api.clone(), state::action_body(&mail_ref, &action));
        let (before, done, what) = (OnlyHere(before), mail_ref, action);
        self.run(async move { api.submit("POST", "api/messages/actions", body).await }, move |a, r| {
            let before = before;
            match r {
                Ok(v) => {
                    a.kept.acted(&done, &what);
                    if let Some(d) = said {
                        let u = v["undo"].as_array().cloned().unwrap_or_default();
                        a.notify(
                            &d,
                            (!u.is_empty())
                                .then(|| (tr!("Annulla§disfa"), Box::new(move |a: &Rc<App>| a.cancel(u)) as Run)),
                        )
                    }
                    a.folders()
                }
                Err(e) => {
                    a.p.borrow_mut().come_back(before.0);
                    a.follow_open();
                    a.draw();
                    a.mistake(&e)
                }
            }
        });
    }
    /// Done, and it can be undone.
    pub fn done_with_undo(self: &Rc<Self>, t: &str, undo: Vec<Value>) {
        self.notify(
            t,
            (!undo.is_empty()).then(|| (tr!("Annulla§disfa"), Box::new(move |a: &Rc<App>| a.cancel(undo)) as Run)),
        )
    }
    pub(super) fn cancel(self: &Rc<Self>, l: Vec<Value>) {
        let api = self.api.clone();
        self.run(
            async move {
                for u in l {
                    let mail_ref: Vec<MailRef> = u["uids"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|n| {
                            Some(MailRef {
                                account_id: u["accountId"].as_str()?.into(),
                                folder: u["folder"].as_str()?.into(),
                                uid: n.as_i64()?,
                                uid_validity: u["uidValidity"].as_str()?.into(),
                            })
                        })
                        .collect();
                    api.submit(
                        "POST",
                        "api/messages/actions",
                        state::action_body(&mail_ref, &json!({"type": "move", "destination": u["restoreTo"]})),
                    )
                    .await?;
                }
                Ok(())
            },
            |a, r| {
                if let Err(e) = r {
                    a.mistake(&e)
                }
                a.p.borrow_mut().round += 1;
                a.load(false, false);
                a.folders()
            },
        );
    }
    pub fn mark_read(self: &Rc<Self>, l: &[Row], yes: bool) {
        self.act(state::to_mark(l, yes), json!({"type": "seen", "value": yes}), None)
    }
    pub(super) fn stars(self: &Rc<Self>, l: &[Row], yes: bool) {
        self.act(state::to_star(l, yes), json!({"type": "flagged", "value": yes}), None)
    }
    pub(super) fn archive(self: &Rc<Self>, l: &[Row]) {
        self.act(state::all(l), json!({"type": "archive"}), Some(tr!("Archiviato")))
    }
    pub(super) fn delete(self: &Rc<Self>, l: Vec<Row>) {
        let forever = {
            let p = self.p.borrow();
            l.iter().any(|r| p.usage(&r.lead.mail_ref.account_id, &r.lead.mail_ref.folder) == "trash")
        };
        let leaves = move |a: &Rc<App>| a.act(state::all(&l), json!({"type": "delete"}), Some(tr!("Eliminato")));
        if forever {
            self.ask(
                &tr!("Eliminare per sempre?"),
                &tr!("Il messaggio non si potrà più recuperare."),
                &tr!("Elimina"),
                true,
                leaves,
            )
        } else {
            leaves(self)
        }
    }
    pub(super) fn move_into(self: &Rc<Self>, l: &[Row], mail_folder: &str, label: &str) {
        self.act(
            state::all(l),
            json!({"type": "move", "destination": mail_folder}),
            Some(tr!("Spostato in {0}", label)),
        )
    }
    pub(super) fn for_usage(self: &Rc<Self>, l: &[Row], usage: &str) {
        for r in l {
            let f = self
                .p
                .borrow()
                .mailboxes
                .iter()
                .find(|c| c.id == r.lead.mail_ref.account_id)
                .and_then(|c| c.for_usage(usage))
                .map(|f| (f.path.clone(), f.label()));
            match f {
                Some((c, n)) => self.move_into(std::slice::from_ref(r), &c, &n),
                None => self.say(&tr!("Questa casella non ha una cartella Spam.")),
            }
        }
    }
    pub(super) fn move_menu(self: &Rc<Self>, l: Vec<Row>, x: f32, y: f32) {
        let Some(first) = l.first().map(|r| r.lead.mail_ref.clone()) else { return };
        if l.iter().any(|r| r.lead.mail_ref.account_id != first.account_id) {
            return self.say(&tr!("Scegli messaggi della stessa casella"));
        }
        let entries: Vec<PopupEntry> = self
            .p
            .borrow()
            .mailboxes
            .iter()
            .find(|c| c.id == first.account_id)
            .map(|c| {
                c.sorted()
                    .iter()
                    .filter(|f| f.path != first.folder && f.usage() != "snoozed")
                    .map(|f| entry(&f.path, icon_usage(f.usage()), f.label()))
                    .collect()
            })
            .unwrap_or_default();
        self.open_menu(x, y, entries, move |a, id| {
            let n =
                a.p.borrow()
                    .mailboxes
                    .iter()
                    .find(|c| c.id == first.account_id)
                    .and_then(|c| c.folders.iter().find(|f| f.path == id))
                    .map(|f| f.label())
                    .unwrap_or_default();
            a.move_into(&l, id, &n)
        });
    }
    pub(super) fn snooze_menu(self: &Rc<Self>, l: Vec<Row>, x: f32, y: f32) {
        let entries = dates::postponements(chrono::Local::now())
            .into_iter()
            .map(|(n, t)| PopupEntry { hint: dates::when_due(t).into(), ..entry(&t.to_string(), "i_alarm", n) })
            .collect();
        self.open_menu(x, y, entries, move |a, id| {
            if let Ok(t) = id.parse::<i64>() {
                a.act(
                    state::all(&l),
                    json!({"type": "snooze", "until": dates::iso(t)}),
                    Some(tr!("Posticipato a {0}", dates::when_due(t))),
                )
            }
        });
    }
    pub(super) fn message_entries(&self, r: &Row, read: bool) -> Vec<PopupEntry> {
        let usage = self.p.borrow().usage(&r.lead.mail_ref.account_id, &r.lead.mail_ref.folder).to_string();
        let outgoing = matches!(usage.as_str(), "sent" | "drafts");
        let mut v = vec![];
        if !read {
            v.push(entry("rispondi", "i_reply", tr!("Rispondi")));
            v.push(entry("tutti", "i_reply_all", tr!("Rispondi a tutti")));
            v.push(entry("inoltra", "i_forward", tr!("Inoltra")))
        }
        v.push(if r.is_read() {
            entry("nonletto", "i_unread", tr!("Segna da leggere"))
        } else {
            entry("letto", "i_read", tr!("Segna letto"))
        });
        v.push(if r.star() {
            PopupEntry {
                tint: self.f.global::<C>().get_star(),
                ..entry("nostella", "i_star_full", tr!("Togli il contrassegno"))
            }
        } else {
            entry("stella", "i_star", tr!("Contrassegna"))
        });
        if usage != "archive" {
            v.push(entry("archivia", "i_archive", tr!("Archivia")))
        }
        v.push(if usage == "snoozed" {
            entry("riporta", "i_inbox", tr!("Riporta ora"))
        } else {
            entry("posticipa", "i_alarm", tr!("Posticipa"))
        });
        v.push(entry("sposta", "i_move", tr!("Sposta in…")));
        if !outgoing {
            v.push(entry("gruppo", "i_group", tr!("Gruppo del mittente")));
            if !self.p.borrow().topics.is_empty() {
                v.push(entry("categoria", "i_categories", tr!("Categoria")))
            }
            v.push(if usage == "junk" {
                entry("nospam", "i_shield", tr!("Non è spam"))
            } else {
                entry("spam", "i_spam", tr!("È spam"))
            })
        }
        if read {
            // An older server can't read a day in the text.
            if !crate::event::alerts(self).is_null() {
                v.push(entry("evento", "i_calendar_add", tr!("Crea un evento")))
            }
            v.push(entry("stampa", "i_print", tr!("Stampa")));
            v.push(entry("esporta", "i_pdf", tr!("Esporta in PDF")));
        }
        v.push(PopupEntry { red: true, ..entry("elimina", "i_delete", tr!("Elimina")) });
        v
    }
    pub(super) fn row_menu(self: &Rc<Self>, r: Row, x: f32, y: f32) {
        let v = self.message_entries(&r, false);
        self.open_menu(x, y, v, move |a, id| a.command(id, vec![r], x, y))
    }
    /// For the open message, from its header or from the keyboard.
    pub fn open_command(self: &Rc<Self>, id: &str, x: f32, y: f32) {
        let Some(r) = self.opened.borrow().clone() else { return };
        match id {
            "altro" => {
                let v = self.message_entries(&r, true);
                self.open_menu(x, y, v, move |a, id| a.open_command(id, x, y))
            }
            // From a message inside another one, first back to that one.
            "chiudi" => {
                if !crate::attached::leave(self) {
                    self.close_reading();
                    self.draw()
                }
            }
            "controlla" => {
                // Shown already: it closes.
                let shown = {
                    let mut l = self.notes.borrow_mut();
                    let n = l.len();
                    l.retain(|n| n.id != "esito");
                    l.len() < n
                };
                if shown { self.renew_header(true) } else { self.check(true) }
            }
            "evento" => {
                if let Some(m) = self.current() {
                    crate::event::from_message(self, state::asked_for(&m))
                }
            }
            "riassunto" => crate::summary::start(self),
            "sfondo" => {
                self.other_way.set(!self.other_way.get());
                self.draw_text()
            }
            // The header may have been drawn before the star changed.
            "stella" | "nostella" => self.command(if r.star() { "nostella" } else { "stella" }, vec![r], x, y),
            id => self.command(id, vec![r], x, y),
        }
    }
    /// As if one had clicked it: for the walk through the screens.
    #[cfg(debug_assertions)]
    pub fn try_header(self: &Rc<Self>, c: &str) {
        self.header_command(&format!("posta:{}/{c}", self.word))
    }
    /// A link of the header, see `header.rs`.
    pub fn header_command(self: &Rc<Self>, u: &str) {
        let Some(c) = header::command(u, &self.word) else { return };
        // The keyboard comes back here.
        self.page.pressed();
        let mut p = c.split('/');
        let (what_is, which, how) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
        match (what_is, which.parse::<i32>()) {
            ("show", Ok(n)) => self.show(n, None),
            ("file", Ok(n)) if n >= 0 => self.attachment(n as usize, how),
            ("fattura", _) => self.close_invoice(),
            ("indirizzo", Ok(n)) if n >= 0 => {
                let address = self
                    .read
                    .borrow()
                    .as_ref()
                    .and_then(|d| addresses(d).into_iter().flat_map(|r| r.1).nth(n as usize))
                    .map(|x| x.1);
                if let Some(t) = address {
                    self.f.invoke_copy(t.into());
                    self.say(&tr!("Copiato"))
                }
            }
            ("invito", Ok(n)) if n >= 0 => crate::invites::command(self, n as usize, how),
            ("note", _) => self.hint(which, how == "1"),
            ("pixel", _) => self.pixel(which),
            ("colonne", _) => self.hide_list(!self.f.get_list_hidden()),
            ("back", _) => self.open_command("chiudi", 0.0, 0.0),
            _ => {
                self.open_command(
                    what_is,
                    self.f.get_mail_x() + self.f.get_mail_w() - 276.0,
                    self.f.get_mail_y() + 58.0,
                );
                // The menu closes, and it says what can be done now.
                if self.opened.borrow().is_some()
                    && !matches!(what_is, "rispondi" | "tutti" | "inoltra" | "sfondo" | "controlla" | "riassunto")
                {
                    self.renew_header(!matches!(what_is, "stampa" | "esporta"))
                }
            }
        }
    }
    /// Who may know that their messages are opened.
    pub(super) fn pixel(self: &Rc<Self>, which: &str) {
        let n = self.f.get_which();
        let d = self.read.borrow().clone().unwrap_or_default();
        let after = move |a: &Rc<App>, _: Value| {
            a.stash.empty_out();
            a.show(n, None)
        };
        let who = match which {
            "sender" => &d["from"][0]["address"],
            "domain" => &d["senderDomain"]["domain"],
            "block" => &d["trackers"]["allowedBy"],
            _ => return self.show(n, Some("&remote=1&pixel=1")),
        };
        let Some(who) = who.as_str() else { return };
        if which == "block" {
            self.submit("DELETE", format!("api/pixel-allowed/{}", escape(who)), Value::Null, after)
        } else {
            self.submit("POST", "api/pixel-allowed".into(), json!({"who": who}), after)
        }
    }
    pub fn command(self: &Rc<Self>, id: &str, l: Vec<Row>, x: f32, y: f32) {
        match id {
            "letto" => self.mark_read(&l, true),
            "nonletto" => self.mark_read(&l, false),
            "stella" => self.stars(&l, true),
            "nostella" => self.stars(&l, false),
            "archivia" => self.archive(&l),
            "elimina" => self.delete(l),
            "spam" => self.for_usage(&l, "junk"),
            "nospam" => self.for_usage(&l, "inbox"),
            "riporta" => {
                self.act(state::all(&l), json!({"type": "unsnooze"}), Some(tr!("Riportato nella posta in arrivo")))
            }
            "posticipa" => self.snooze_menu(l, x, y),
            "sposta" => self.move_menu(l, x, y),
            "stampa" => self.page.print_out(),
            "esporta" => crate::export::message(self),
            "gruppo" => {
                let Some(who) =
                    l.first().and_then(|r| r.thread.last()).and_then(|m| m.from.first()).map(|p| p.address.clone())
                else {
                    return;
                };
                let now = l[0].lead.category.clone();
                let choice = |id: &str, i: &str, n: String| PopupEntry { tick: now == id, ..entry(id, i, n) };
                self.open_menu(
                    x,
                    y,
                    vec![
                        choice("person", "i_people", tr!("Persone")),
                        choice("notification", "i_bell", tr!("Notifiche")),
                        choice("newsletter", "i_newsletter", tr!("Newsletter")),
                        choice("", "i_group", tr!("Decidi da solo")),
                    ],
                    move |a, id| {
                        let k = if id.is_empty() { Value::Null } else { id.into() };
                        a.submit("POST", "api/categories".into(), json!({"address": who, "category": k}), |a, _| {
                            a.say(&tr!("Fatto: vale anche per i prossimi messaggi."));
                            a.load(false, false)
                        });
                    },
                );
            }
            "categoria" => {
                let mail_ref = state::all(&l);
                let now = l.first().and_then(|r| r.lead.topic.clone()).unwrap_or_default();
                let mut v: Vec<PopupEntry> = self
                    .p
                    .borrow()
                    .topics
                    .iter()
                    .filter_map(|t| {
                        Some(PopupEntry {
                            tick: t["id"] == now.as_str(),
                            ..entry(t["id"].as_str()?, state::topic_icon(t["id"].as_str()?), t["name"].as_str()?.into())
                        })
                    })
                    .collect();
                v.push(PopupEntry { tick: now.is_empty(), ..entry("", "i_close", tr!("Nessuna")) });
                self.open_menu(x, y, v, move |a, id| a.category(mail_ref, id.into(), false));
            }
            "rispondi" | "tutti" | "inoltra" => crate::composer::reply(self, id, &l[0]),
            _ => {}
        }
    }
    /// The server learns from the correction; with `sender` it holds for everything they send.
    pub(super) fn category(self: &Rc<Self>, mail_ref: Vec<MailRef>, id: String, sender: bool) {
        let v = json!({
            "messages": mail_ref,
            "topic": if id.is_empty() { Value::Null } else { id.as_str().into() },
            "sender": sender,
        });
        self.submit("POST", "api/topics/said".into(), v, move |a, _| {
            a.load(false, false);
            a.folders();
            if sender {
                return a.say(&tr!("Fatto: vale anche per i prossimi messaggi."));
            }
            a.notify(
                &tr!("Categoria cambiata"),
                Some((tr!("Sempre, da questo mittente"), Box::new(move |a: &Rc<App>| a.category(mail_ref, id, true)))),
            );
        });
    }
    pub(super) fn folder_menu(self: &Rc<Self>, v: FolderEntry, x: f32, y: f32) {
        if v.variant != "posta" && v.variant != "titolo" || v.id == state::TOPIC {
            return;
        }
        let d = Where::of(
            (!v.id.is_empty()).then_some(&v.id),
            if v.variant == "titolo" { "INBOX" } else { &v.mail_folder },
        );
        self.open_menu(x, y, vec![entry("letto", "i_all_read", tr!("Segna tutto come letto"))], move |a, _| {
            a.mark_all_read(d)
        });
    }
    pub(super) fn mark_all_read(self: &Rc<Self>, d: Where) {
        self.submit(
            "POST",
            "api/folders/read".into(),
            json!({"accountId": d.mailbox, "folder": d.mail_folder}),
            |a, v| {
                a.p.borrow_mut().round += 1;
                a.load(false, false);
                a.folders();
                if v["pending"] == true {
                    return a.say(&tr!("Segno tutto come letto: ti avviso quando ho finito"));
                }
                let mail_ref: Vec<MailRef> = v["marked"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|m| {
                        m["uids"]
                            .as_array()
                            .cloned()
                            .unwrap_or_default()
                            .into_iter()
                            .filter_map(|n| {
                                Some(MailRef {
                                    account_id: m["accountId"].as_str()?.into(),
                                    folder: m["folder"].as_str()?.into(),
                                    uid: n.as_i64()?,
                                    uid_validity: m["uidValidity"].as_str()?.into(),
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect();
                if mail_ref.is_empty() {
                    a.say(&tr!("Era già tutto letto"))
                } else {
                    a.notify(
                        &tr!("Segnati come letti: {0}", mail_ref.len()),
                        Some((
                            tr!("Annulla§disfa"),
                            Box::new(move |a| {
                                for l in mail_ref.chunks(1000) {
                                    a.act(l.to_vec(), json!({"type": "seen", "value": false}), None)
                                }
                            }),
                        )),
                    )
                }
            },
        );
    }
}
