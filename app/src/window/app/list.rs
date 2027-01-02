//! The list of messages, with the pictures of the senders.
use super::*;

impl App {
    pub fn go(self: &Rc<Self>, d: Where) {
        self.p.borrow_mut().go(d);
        self.marked.borrow_mut().clear();
        self.upload.set(false);
        self.to_reload.set(false);
        self.model.set_vec(vec![]);
        self.draw();
        self.load(true, false);
    }
    /// The first page: from the disk, then what the server remembers (`quick`), then the real one.
    pub fn load(self: &Rc<Self>, quick: bool, fresh: bool) {
        if self.upload.get() {
            self.to_reload.set(true);
            return;
        }
        self.upload.set(true);
        let (d, round, placeholder) = {
            let p = self.p.borrow();
            (p.place.clone(), p.round, p.mails.is_empty())
        };
        self.f.set_upload(placeholder || fresh);
        let key = format!("elenco {}", d.asked(None, false, false, true));
        if placeholder
            && let Some(p) =
                self.stash.load(&key, 7 * stash::DAY).and_then(|b| serde_json::from_slice::<state::Page>(&b).ok())
        {
            self.arrives(&d, round, state::Page { stale: true, ..p })
        }
        let (api, s) = (self.api.clone(), self.stash.clone());
        let (route, real) = (d.asked(None, quick, fresh, !placeholder), d.asked(None, false, false, false));
        let kept = self.kept.clone();
        self.rt.spawn(async move {
            // Too slow: the copy, while it goes on waiting.
            let mut asked = Box::pin(page(&api, &route));
            let mut r =
                match tokio::time::timeout(if !fresh { kept.wait() } else { Duration::from_secs(600) }, &mut asked)
                    .await
                {
                    Ok(r) => r,
                    Err(_) => {
                        let d2 = d.clone();
                        then(move |a| {
                            if a.p.borrow().place == d2 {
                                a.from_copy(true);
                            }
                        });
                        asked.await
                    }
                };
            let soon = matches!(&r, Ok(p) if p.stale);
            if soon {
                let (d2, p) = (d.clone(), r.as_ref().ok().cloned().unwrap_or_default());
                then(move |a| a.arrives(&d2, round, p));
                r = page(&api, &real).await
            }
            if let Ok(p) = &r
                && !p.stale
                && let Ok(b) = serde_json::to_vec(p)
            {
                s.write_down(&key, &b, s.round());
                kept.remember(p)
            }
            then(move |a| {
                if a.p.borrow().place != d {
                    return;
                }
                a.upload.set(false);
                a.f.set_upload(false);
                match r {
                    Ok(p) => {
                        crate::offline::heard(a, false);
                        let lacking = !p.pending.is_empty() && !d.search.is_empty();
                        if let Some(e) = p.errors.first().and_then(|e| e["error"].as_str()) {
                            a.say(e)
                        }
                        a.arrives(&d, round, p);
                        if lacking {
                            a.load_more()
                        }
                    }
                    Err(Error::GoneOut) => a.gone_out(),
                    Err(e) if crate::kept::lost(&e) && a.from_copy(e.unreachable()) => {}
                    Err(e) => {
                        a.p.borrow_mut().arrival = true;
                        a.draw();
                        a.notify(&e.explain(), Some((tr!("Riprova"), Box::new(|a| a.load(false, false)))))
                    }
                }
                if a.to_reload.replace(false) {
                    a.load(false, false)
                }
            });
        });
    }
    /// The list as the copy has it; false if there is no copy. `gone`: it's the server that isn't there, not the service of the mailbox.
    fn from_copy(self: &Rc<Self>, gone: bool) -> bool {
        let (d, round, page) = {
            let p = self.p.borrow();
            let Some(x) = self.kept.list(&p, &p.place, None) else { return false };
            (p.place.clone(), p.round, x)
        };
        if gone {
            crate::offline::heard(self, true)
        }
        self.p.borrow_mut().arrival = true;
        self.arrives(&d, round, page);
        true
    }
    pub(super) fn arrives(self: &Rc<Self>, d: &Where, round: u64, x: state::Page) {
        let real = !x.stale;
        {
            let mut p = self.p.borrow_mut();
            if p.place != *d {
                return;
            }
            if p.round != round {
                drop(p);
                self.to_reload.set(true);
                return;
            }
            p.first_page(x)
        }
        if real {
            self.follow_reads()
        }
        self.draw();
    }
    pub(super) fn load_more(self: &Rc<Self>) {
        if self.upload.get() {
            return;
        }
        let (d, c) = {
            let p = self.p.borrow();
            let Some(c) = p.cursor.clone() else { return };
            (p.place.clone(), c)
        };
        if c.starts_with(crate::kept::HERE) {
            let x = {
                let p = self.p.borrow();
                self.kept.list(&p, &p.place, Some(&c))
            };
            self.p.borrow_mut().other_page(x.unwrap_or_default());
            return self.draw();
        }
        self.upload.set(true);
        self.f.set_upload(true);
        let (api, route) = (self.api.clone(), d.asked(Some(&c), false, false, false));
        self.run(async move { page(&api, &route).await }, move |a, r| {
            if a.p.borrow().place != d {
                return;
            }
            a.upload.set(false);
            a.f.set_upload(false);
            match r {
                Ok(p) => {
                    let lacking = !p.pending.is_empty();
                    a.p.borrow_mut().other_page(p);
                    a.draw();
                    if lacking || a.rows.borrow().len() < 15 {
                        a.load_more()
                    }
                }
                Err(e) => a.mistake(&e),
            }
            if a.to_reload.replace(false) {
                a.load(false, false)
            }
        });
    }
    pub fn draw(self: &Rc<Self>) {
        let (rows, groups) = {
            let p = self.p.borrow();
            if p.smart() { smart::divide(p.rows(), &p.keep) } else { (p.rows(), vec![]) }
        };
        let (new_rows, photo) = {
            let (p, marked, opened) = (self.p.borrow(), self.marked.borrow(), self.opened.borrow());
            let now = chrono::Local::now();
            let outgoing = matches!(p.place.usage(&p), "sent" | "drafts");
            let with_photo = p.preference("contactPhotos") != false;
            let mut photo = vec![];
            let l: Vec<ListRow> = rows
                .iter()
                .enumerate()
                .map(|(n, r)| {
                    let group = groups.iter().position(|g| g.0 == n);
                    let m = &r.lead;
                    let who = if outgoing {
                        m.to.first()
                    } else {
                        r.thread.last().and_then(|m| m.from.first()).or(m.from.first())
                    };
                    let (addr, view) = who.map_or(("", String::new()), |c| (c.address.as_str(), c.view().to_string()));
                    let label = if outgoing {
                        let a = m.to.iter().map(|x| x.view()).collect::<Vec<_>>().join(", ");
                        tr!("A: {0}", if a.is_empty() { tr!("(nessun destinatario)") } else { a })
                    } else {
                        let x = attendees(&r.thread, |i| p.own(i));
                        if x.is_empty() { tr!("(mittente sconosciuto)") } else { x }
                    };
                    let own = p.mailboxes.iter().find(|c| c.id == m.mail_ref.account_id);
                    let picture = if with_photo { who.and_then(|c| self.photo_of(c, &mut photo)) } else { None };
                    ListRow {
                        key: row_key(r).into(),
                        who: label.into(),
                        subject_line: if m.subject.trim().is_empty() {
                            tr!("(senza oggetto)").into()
                        } else {
                            caption(&m.subject)
                        },
                        preview: caption(&m.snippet),
                        data: dates::short(
                            m.snoozed_until
                                .as_deref()
                                .and_then(dates::instant)
                                .or_else(|| dates::instant(&m.date))
                                .unwrap_or(m.arrived),
                            now,
                        )
                        .into(),
                        how_many: r.thread.len() as i32,
                        is_read: r.is_read(),
                        star: r.star(),
                        answer: r.answer(),
                        opened: m
                            .reads
                            .as_ref()
                            .map_or("", |x| if x["opens"].as_i64().unwrap_or(0) > 0 { "yes" } else { "no" })
                            .into(),
                        attachments: r.attachments(),
                        draft: m.draft,
                        suspicious: m.spam.as_ref().is_some_and(|s| !s.is_empty()),
                        initials: themes::initials(&view).into(),
                        tint: themes::tint_of(addr),
                        photo: picture.unwrap_or_default(),
                        mailbox: own.map_or(NOTHING, |c| themes::from_text(&c.color)),
                        mailbox_name: own.map_or("", |c| c.name.as_str()).into(),
                        logo: own.map_or("", |c| c.logo.as_str()).into(),
                        chosen: opened.as_ref().is_some_and(|a| r.has(&a.lead.mail_ref)),
                        marked: marked.contains(&m.mail_ref),
                        group: group.map_or("", |g| groups[g].1).into(),
                        group_label: group.map(|g| smart::label(groups[g].1)).unwrap_or_default().into(),
                        group_count: group.map_or(0, |g| groups.get(g + 1).map_or(rows.len(), |x| x.0) - groups[g].0)
                            as i32,
                        fresh: false,
                        leaving: false,
                    }
                })
                .collect();
            let reversed = filters::dates_reversed(&p.place.search);
            let placeholder = if !p.arrival {
                String::new()
            } else if reversed {
                tr!("Le date sono invertite: il primo giorno viene dopo l’ultimo.")
            } else if !p.place.search.is_empty() {
                tr!("Nessun messaggio trovato")
            } else if p.place.unread_only {
                tr!("Hai letto tutto")
            } else {
                tr!("Nessun messaggio")
            };
            self.f.set_placeholder(placeholder.into());
            self.f.set_dates_reversed(reversed);
            self.f.set_others(p.cursor.is_some());
            self.f.set_unread_only(p.place.unread_only);
            self.f.set_marked(marked.len() as i32);
            (l, photo)
        };
        *self.rows.borrow_mut() = rows;
        *self.groups.borrow_mut() = groups;
        if motion::sync(&self.model, new_rows, 5) {
            motion::settle(&self.model)
        }
        self.draw_folders();
        for (e, v) in photo {
            self.ask_photos(e, v)
        }
    }
    /// The picture if it's here; otherwise it goes among those to ask for.
    pub(super) fn photo_of(&self, c: &Person, requested: &mut Vec<(String, Option<String>)>) -> Option<Image> {
        if c.address.is_empty() || c.photo.as_deref() == Some("") {
            return None;
        }
        let k = format!("{} {}", c.address.to_lowercase(), c.photo.as_deref().unwrap_or(""));
        if let Some(x) = self.photo.borrow().get(&k) {
            return x.clone();
        }
        // Drawn, each takes some tens of KB: past a few hundred senders it starts again, from the disk.
        if self.photo.borrow().len() >= PHOTOS_KEPT {
            self.photo.borrow_mut().clear()
        }
        self.photo.borrow_mut().insert(k, None);
        requested.push((c.address.clone(), c.photo.clone()));
        None
    }
    pub(super) fn ask_photos(&self, addr: String, version: Option<String>) {
        let (api, s, gates) = (self.api.clone(), self.stash.clone(), self.gates.clone());
        self.rt.spawn(async move {
            let k = format!("{} {}", addr.to_lowercase(), version.as_deref().unwrap_or(""));
            // Without a version one can't know whether it's still the same one.
            let holds = if version.is_some() { 30 * stash::DAY } else { stash::DAY };
            let label = format!("foto {k}");
            let b = match s.load(&label, holds) {
                Some(b) => b,
                None => {
                    let Ok(turn) = gates.acquire().await else { return };
                    let g = s.round();
                    let b = match api
                        .bytes(&format!(
                            "api/avatar?email={}{}",
                            escape(&addr),
                            version.map(|v| format!("&v={}", escape(&v))).unwrap_or_default()
                        ))
                        .await
                    {
                        Ok(b) => b,
                        // The server didn't answer, it may be restarting: in a while the picture can be asked for again. If there is none, no.
                        Err(e) => {
                            drop(turn);
                            if e.unreachable() {
                                tokio::time::sleep(PHOTO_AGAIN).await;
                                then(move |a| {
                                    a.photo.borrow_mut().remove(&k);
                                })
                            }
                            return;
                        }
                    };
                    s.write_down(&label, &b, g);
                    b
                }
            };
            then(move |a| {
                let Ok(i) = Image::load_from_data(&b, None) else { return };
                a.keep_photo(&k, b);
                a.photo.borrow_mut().insert(k, Some(i.clone()));
                a.put_photo(&addr.to_lowercase(), i)
            });
        });
    }
    pub(super) fn keep_photo(&self, k: &str, b: Vec<u8>) {
        let mut l = self.photo_bytes.borrow_mut();
        // Small, but not without end: past a few hundred senders it starts again.
        if l.len() >= PHOTOS_KEPT {
            l.clear()
        }
        l.insert(k.into(), b);
    }
    /// From memory, or else from the disk, and then kept.
    pub(super) fn photo_bytes(&self, k: &str) -> Option<Vec<u8>> {
        if let Some(b) = self.photo_bytes.borrow().get(k) {
            return Some(b.clone());
        }
        let b = self.stash.load(&format!("foto {k}"), 30 * stash::DAY)?;
        self.keep_photo(k, b.clone());
        Some(b)
    }
    /// Only the rows of that sender are drawn again.
    pub(super) fn put_photo(&self, addr: &str, i: Image) {
        let p = self.p.borrow();
        let outgoing = matches!(p.place.usage(&p), "sent" | "drafts");
        for r in self.rows.borrow().iter() {
            let who = if outgoing { r.lead.to.first() } else { r.thread.last().and_then(|m| m.from.first()) };
            if who.is_some_and(|c| c.address.eq_ignore_ascii_case(addr))
                && let Some((n, x)) = self.model.iter().enumerate().find(|x| x.1.key == row_key(r).as_str())
            {
                self.model.set_row_data(n, ListRow { photo: i.clone(), ..x })
            }
        }
        let thread = self.f.get_thread();
        if let Some(r) = self.opened.borrow().as_ref() {
            for (n, m) in r.thread.iter().enumerate() {
                if m.from.first().is_some_and(|c| c.address.eq_ignore_ascii_case(addr))
                    && let Some(x) = thread.row_data(n)
                {
                    thread.set_row_data(n, ThreadEntry { photo: i.clone(), ..x })
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// Asked for by the user: each row says whose mailbox it is with the logo of its service, not with a line of colour,
    /// and its name when the mouse stays on it.
    #[test]
    fn rows_show_the_logo_of_their_mailbox() {
        assert!(include_str!("../../../ui/mail.slint").contains("Sign { glyph: r.logo; hint: r.mailbox-name;"))
    }
}
