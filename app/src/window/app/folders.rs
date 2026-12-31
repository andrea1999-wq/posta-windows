//! The menu on the left: mailboxes, folders and categories.
use super::*;

impl App {
    pub fn folders(self: &Rc<Self>) {
        let (api, s) = (self.api.clone(), self.stash.clone());
        self.run(
            async move {
                let g = s.round();
                let (c, f) = tokio::try_join!(api.load("api/accounts"), api.load("api/folders"))?;
                s.write_down("caselle", c.to_string().as_bytes(), g);
                s.write_down("cartelle", f.to_string().as_bytes(), g);
                Ok((c, f))
            },
            |a, r| {
                if let Ok((c, f)) = r {
                    a.put_mailboxes(&c);
                    a.put_folders(&f);
                    a.draw();
                    if !RESUMED.replace(true) {
                        crate::composer::resume(a)
                    }
                }
            },
        );
        for (route, which) in [
            ("api/outbox", 0),
            ("api/topics", 1),
            ("api/starred/unread", 2),
            ("api/searches", 3),
            ("api/awaited", 4),
            ("api/away", 5),
        ] {
            if which > 3 && !crate::waiting::supported(self) {
                continue;
            }
            let api = self.api.clone();
            self.run(async move { api.load(route).await }, move |a, r| {
                if let Ok(v) = r {
                    {
                        let mut p = a.p.borrow_mut();
                        let l = |v: &Value| v.as_array().cloned().unwrap_or_default();
                        match which {
                            0 => p.outbox = l(&v),
                            1 => p.topics = if v["on"] == true { l(&v["topics"]) } else { vec![] },
                            2 => p.stars = v["unread"].as_i64().unwrap_or(0),
                            4 => p.awaited = l(&v["messages"]),
                            5 => p.away = !l(&v["active"]).is_empty(),
                            _ => p.lookups = l(&v).iter().filter_map(|x| x.as_str().map(Into::into)).collect(),
                        }
                    }
                    if which != 3 {
                        a.draw_folders()
                    }
                }
            });
        }
    }
    pub(super) fn put_mailboxes(&self, v: &Value) {
        let mut l: Vec<state::Mailbox> = serde_json::from_value(v.clone()).unwrap_or_default();
        let mut p = self.p.borrow_mut();
        for c in &mut l {
            if let Some(x) = p.mailboxes.iter_mut().find(|x| x.id == c.id) {
                c.folders = std::mem::take(&mut x.folders)
            }
        }
        let known = crate::providers::all(&[]);
        for c in &mut l {
            c.logo = crate::mailboxes::logo(&known, c).into()
        }
        p.mailboxes = l;
    }
    pub(super) fn put_folders(&self, v: &Value) {
        {
            let mut p = self.p.borrow_mut();
            for x in v.as_array().into_iter().flatten() {
                if let Some(c) = p.mailboxes.iter_mut().find(|c| x["accountId"] == c.id) {
                    c.folders = serde_json::from_value(x["folders"].clone()).unwrap_or_default();
                    c.error = x["error"].as_str().map(Into::into)
                }
            }
        }
        self.draw_folders();
    }
    pub(super) fn draw_folders(&self) {
        let p = self.p.borrow();
        let (d, many) = (&p.place, p.mailboxes.len() > 1);
        let entry = |glyph: &str, label: String, number: i64, mailbox: &str, mail_folder: &str| FolderEntry {
            variant: "posta".into(),
            id: mailbox.into(),
            mail_folder: mail_folder.into(),
            glyph: glyph.into(),
            label: label.into(),
            number: number as i32,
            chosen: d.mailbox.as_deref().unwrap_or("") == mailbox && d.mail_folder == mail_folder,
            opened: true,
            ..Default::default()
        };
        let mut common = vec![];
        if many {
            common.push(entry("i_all", tr!("Tutte le caselle"), p.unread_count(), "", "INBOX"))
        }
        if !p.mailboxes.is_empty() {
            common.push(entry(
                if p.stars > 0 { "i_star_full" } else { "i_star" },
                tr!("Contrassegnate"),
                p.stars,
                "",
                state::STARS,
            ))
        }
        if many {
            common.push(entry("i_send", tr!("Tutti gli inviati"), 0, "", state::SENT));
            common.push(entry("i_drafts", tr!("Tutte le bozze"), 0, "", state::DRAFTS));
            common.push(entry(
                "i_spam",
                tr!("Tutto lo spam"),
                p.mailboxes.iter().filter_map(|c| c.for_usage("junk")).map(|f| f.unread_count()).sum(),
                "",
                state::SPAM,
            ));
            common.push(entry("i_delete", tr!("Tutto il cestino"), 0, "", state::TRASH));
        }
        let other = |glyph: &str, label: String, variant: &str| FolderEntry {
            variant: variant.into(),
            glyph: glyph.into(),
            label: label.into(),
            opened: true,
            ..Default::default()
        };
        common.push(other("i_calendar", tr!("Calendario"), "calendario"));
        if !p.mailboxes.is_empty() {
            common.push(other("i_subscriptions", tr!("Iscrizioni"), "iscrizioni"));
            common.push(other("i_pixel", tr!("Pixel di lettura"), "pixel"))
        }
        if !p.outbox.is_empty() {
            common.push(FolderEntry {
                number: p.outbox.len() as i32,
                red: p.outbox.iter().any(|x| x["state"] == "failed"),
                ..other("i_clock", tr!("Posta in uscita"), "uscita")
            })
        }
        if !p.awaited.is_empty() {
            let late = p.awaited.iter().filter(|x| x["late"] == true).count();
            common.push(FolderEntry {
                number: if late > 0 { late } else { p.awaited.len() } as i32,
                red: late > 0,
                ..other("i_hourglass", tr!("Aspetto risposta"), "attesa")
            })
        }
        if p.away {
            common.push(other("i_palm", tr!("Risposta automatica"), "impostazioni risposte"))
        }
        let shut = self.shut.borrow();
        let heading = |id: &str, glyph: &str, label: &str, number: i64, opened: bool| FolderEntry {
            variant: "titolo".into(),
            id: id.into(),
            glyph: glyph.into(),
            label: label.into(),
            number: number as i32,
            opened,
            ..Default::default()
        };
        let mut boxes = vec![];
        // Every mailbox in a card of its own colour; the rest in cards without one.
        let card = |mut l: Vec<FolderEntry>, tint: Color| {
            let last = l.len() - 1;
            for (n, x) in l.iter_mut().enumerate() {
                x.tint = tint;
                x.card = if last == 0 {
                    1
                } else if n == 0 {
                    2
                } else if n == last {
                    4
                } else {
                    3
                }
            }
            l
        };
        for c in &p.mailboxes {
            let opened = *shut.get(&c.id).unwrap_or(&(!many || d.mailbox.as_ref() == Some(&c.id)));
            let mut l =
                vec![heading(&c.id, &c.logo, c.view(), c.for_usage("inbox").map_or(0, |f| f.unread_count()), opened)];
            if let Some(e) = &c.error {
                l.push(FolderEntry {
                    variant: "errore".into(),
                    id: c.id.as_str().into(),
                    label: e.into(),
                    ..Default::default()
                })
            }
            if opened {
                for f in c.sorted() {
                    l.push(FolderEntry {
                        indent: if f.usage().is_empty() { f.inner() as i32 } else { 0 },
                        ..entry(icon_usage(f.usage()), f.label(), f.unread_count(), &c.id, &f.path)
                    })
                }
            }
            boxes.append(&mut card(l, themes::from_text(&c.color)));
        }
        // Next to the shared entries, wherever they are: they are about every mailbox too.
        let mut topics = vec![];
        let themes_shown: Vec<&Value> = p.topics.iter().filter(|t| t["hidden"] != true).collect();
        if !themes_shown.is_empty() {
            let opened = *shut.get(state::TOPIC).unwrap_or(&true);
            let mut l = vec![heading(state::TOPIC, "i_categories", &tr!("Categorie"), 0, opened)];
            if opened {
                for t in themes_shown {
                    l.push(entry(
                        state::topic_icon(t["id"].as_str().unwrap_or("")),
                        t["name"].as_str().unwrap_or("").into(),
                        t["unread"].as_i64().unwrap_or(0),
                        "",
                        &format!("{}{}", state::TOPIC, t["id"].as_str().unwrap_or("")),
                    ))
                }
            }
            topics = card(l, Color::default());
        }
        drop(shut);
        if !common.is_empty() {
            common = card(common, Color::default())
        }
        let below = self.store.load().menu_below;
        let l: Vec<FolderEntry> = if below {
            boxes.into_iter().chain(topics).chain(common).collect()
        } else {
            common.into_iter().chain(topics).chain(boxes).collect()
        };
        if motion::sync(&self.folders_shown, l, 60) {
            motion::settle(&self.folders_shown)
        }
        let n = p.unread_count();
        self.f.set_heading(self.list_name(&p).into());
        self.f.set_many(many && d.mailbox.is_none());
        crate::tray::number(n);
    }
    pub(super) fn list_name(&self, p: &Mail) -> String {
        let d = &p.place;
        if let Some(c) = d.mailbox.as_ref().and_then(|c| p.mailboxes.iter().find(|x| x.id == *c)) {
            return c.folders.iter().find(|f| f.path == d.mail_folder).map_or_else(|| c.view().into(), |f| f.label());
        }
        match d.mail_folder.as_str() {
            state::STARS => tr!("Contrassegnate"),
            state::SENT => tr!("Tutti gli inviati"),
            state::SPAM => tr!("Tutto lo spam"),
            state::DRAFTS => tr!("Tutte le bozze"),
            state::TRASH => tr!("Tutto il cestino"),
            c => match c.strip_prefix(state::TOPIC) {
                Some(id) => {
                    p.topics.iter().find(|t| t["id"] == id).and_then(|t| t["name"].as_str()).unwrap_or("").into()
                }
                None => tr!("Posta in arrivo"),
            },
        }
    }
}
