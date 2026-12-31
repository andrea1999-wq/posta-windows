//! The attachments of the open message: opened, saved, read inside Posta.
use super::*;

impl App {
    pub fn about(&self, n: usize) -> Option<(MailRef, String, String)> {
        let (d, mail_ref) = (self.read.borrow(), self.current()?);
        let x = d.as_ref()?["attachments"].get(n)?;
        let which = match x["part"].as_str() {
            Some(p) => format!("part={}", escape(p)),
            None => format!("index={}", x["index"].as_i64().unwrap_or(n as i64)),
        };
        let inside = crate::attached::inside(x);
        let route = format!("{}&{which}{inside}", state::asked_for(&mail_ref));
        Some((mail_ref, file::safe_name(x["filename"].as_str().unwrap_or("")), route))
    }
    /// With a virus inside, only after a yes.
    pub fn attachment(self: &Rc<Self>, n: usize, how: &str) {
        let bad = self
            .current()
            .map(|r| {
                let labels: Vec<String> = self
                    .read
                    .borrow()
                    .as_ref()
                    .and_then(|d| d["attachments"].as_array().cloned())
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .filter(|(i, a)| if how == "tutti" { a["inline"] != true } else { *i == n })
                    .filter_map(|(_, a)| a["filename"].as_str().map(String::from))
                    .collect();
                blocked(self.checker.borrow().get(&r), &labels)
            })
            .unwrap_or_default();
        if bad.is_empty() {
            return self.attachment_now(n, how);
        }
        let how = how.to_string();
        self.ask(
            &tr!("Allegato pericoloso"),
            &tr!("L'antivirus ha bloccato {0}. Aprilo solo se sai per certo cos'è.", bad.join(", ")),
            &tr!("Scarica lo stesso"),
            true,
            move |a| a.attachment_now(n, &how),
        );
    }
    pub(super) fn attachment_now(self: &Rc<Self>, n: usize, how: &str) {
        match how {
            "tutti" => self.all_attachments(),
            "fattura" => self.read_invoice(n),
            "salva" => {
                let (d, gone) = file::place(self.store.load().folder.as_deref());
                self.download(n, Some(d), gone)
            }
            "dove" => self.run(
                async { Ok(rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_path_buf())) },
                move |a, r| {
                    if let Ok(Some(d)) = r {
                        a.download(n, Some(d), false)
                    }
                },
            ),
            // What can run isn't opened with a click: it's only saved.
            _ => match self.about(n) {
                Some(x) if file::executable(&x.1) => self.attachment_now(n, "salva"),
                // Certified mail too: what comes with a receipt, or the message in the envelope.
                Some(_)
                    if self.read.borrow().as_ref().is_some_and(|d| crate::attached::is_eml(&d["attachments"][n])) =>
                {
                    crate::attached::open(self, n)
                }
                Some(x)
                    if self.store.load().pdf_inside
                        && (file::kind(&x.1) == Some(file::Kind::Pdf)
                            || self
                                .read
                                .borrow()
                                .as_ref()
                                .is_some_and(|d| d["attachments"][n]["mimeType"] == "application/pdf")) =>
                {
                    self.read_pdf(n)
                }
                _ => self.download(n, None, false),
            },
        }
    }
    /// Into a folder, or only to look at it.
    pub(super) fn download(self: &Rc<Self>, n: usize, to: Option<std::path::PathBuf>, gone: bool) {
        let Some((mail_ref, label, route)) = self.about(n) else { return };
        let (api, kept) = (self.api.clone(), self.kept.clone());
        self.say(&tr!("Scarico {0}…", label));
        // Nothing opens by itself from the spam, nor what is already being read here.
        let opens = !crate::pdf::is_open()
            && file::can_open(&label, &self.store.load())
            && self.p.borrow().usage(&mail_ref.account_id, &mail_ref.folder) != "junk";
        let save = to.is_some();
        self.run(
            async move {
                let b = kept.attachment(&api, &route).await?;
                let r = match to {
                    Some(d) => file::save_in(&d, &label, &b),
                    None => file::keep_briefly(&label, &b),
                };
                r.map_err(on_disk)
            },
            move |a, r| match r {
                Ok(f) if save => {
                    let d = f.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                    let label = f.file_name().unwrap_or_default().to_string_lossy().to_string();
                    a.notify(
                        &if gone {
                            tr!("La cartella scelta non c’è più: {0} è in Download", label)
                        } else {
                            tr!("Salvato: {0}", label)
                        },
                        Some((tr!("Apri la cartella"), Box::new(move |_| file::open(&d)))),
                    );
                    if opens {
                        file::open(&f)
                    }
                }
                Ok(f) => {
                    a.f.set_notice_open(false);
                    file::open(&f)
                }
                Err(e) => a.mistake(&e),
            },
        );
    }
    /// All of them, in a folder with the name of the message. One that fails doesn't stop the others.
    pub(super) fn all_attachments(self: &Rc<Self>) {
        let l: Vec<_> = self
            .read
            .borrow()
            .as_ref()
            .map(|d| {
                d["attachments"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .filter(|(_, a)| a["inline"] != true)
                    .map(|(n, _)| n)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
            .into_iter()
            .filter_map(|n| self.about(n))
            .collect();
        if l.is_empty() {
            return;
        }
        let (dir, gone) = file::place(self.store.load().folder.as_deref());
        let (api, label, total) = (
            self.api.clone(),
            file::folder_name(self.read.borrow().as_ref().and_then(|d| d["subject"].as_str()).unwrap_or("")),
            l.len(),
        );
        self.say(&tr!("Scarico {0} allegati…", total));
        self.run(
            async move {
                let d = file::new_folder(&dir, &label).map_err(on_disk)?;
                let (mut done, mut last) = (0, None);
                for (_, label, route) in l {
                    let r = match api.bytes(&format!("api/attachment?{route}")).await {
                        Ok(b) => file::save_in(&d, &label, &b).map(|_| ()).map_err(on_disk),
                        Err(Error::GoneOut) => {
                            let _ = std::fs::remove_dir(&d);
                            return Err(Error::GoneOut);
                        }
                        Err(e) => Err(e),
                    };
                    match r {
                        Ok(()) => done += 1,
                        Err(e) => last = Some(e),
                    }
                }
                match last {
                    Some(e) if done == 0 => {
                        let _ = std::fs::remove_dir(&d);
                        Err(e)
                    }
                    _ => Ok((d, done)),
                }
            },
            move |a, r| match r {
                Ok((d, done)) => {
                    let label = d.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let t = if done < total {
                        tr!("Scaricati {0} allegati su {1}, in {2}", done, total, label)
                    } else if gone {
                        tr!("La cartella scelta non c’è più: {0} è in Download", label)
                    } else {
                        tr!("{0} allegati in {1}", done, label)
                    };
                    a.notify(&t, Some((tr!("Apri la cartella"), Box::new(move |_| file::open(&d)))));
                }
                Err(e) => a.mistake(&e),
            },
        );
    }
    pub(super) fn read_invoice(self: &Rc<Self>, n: usize) {
        let Some((mail_ref, _, route)) = self.about(n) else { return };
        let api = self.api.clone();
        self.say(&tr!("Un momento…"));
        self.run(async move { api.load(&format!("api/attachment/invoice?{route}")).await }, move |a, r| {
            if a.current() != Some(mail_ref) {
                return;
            }
            a.f.set_notice_open(false);
            match r {
                Ok(v) => {
                    *a.invoice.borrow_mut() = Some((n, v));
                    a.renew_header(true)
                }
                Err(e) => a.mistake(&e),
            }
        });
    }
    pub(super) fn close_invoice(&self) {
        *self.invoice.borrow_mut() = None;
        self.renew_header(true)
    }
    fn read_pdf(self: &Rc<Self>, n: usize) {
        let Some((mail_ref, label, route)) = self.about(n) else { return };
        let (api, kept) = (self.api.clone(), self.kept.clone());
        self.say(&tr!("Scarico {0}…", label));
        self.run(async move { kept.attachment(&api, &route).await }, move |a, r| {
            if a.current() != Some(mail_ref) {
                return;
            }
            a.f.set_notice_open(false);
            match r {
                Ok(b) => {
                    if !crate::pdf::open(a, n, &label, b.to_vec()) {
                        a.download(n, None, false)
                    }
                }
                Err(e) => a.mistake(&e),
            }
        });
    }
}
