//! Sending, drafts, automatic saves and closing.
use super::*;

pub(super) fn shared(a: &App) -> Value {
    let [t, cc, ccn, subject_line] = fields(a);
    st(|s| {
        json!({
            "accountId": s.i.mailbox,
            "to": t,
            "cc": cc,
            "bcc": ccn,
            "subject": subject_line,
            "html": s.html,
            "inReplyTo": s.i.answers,
            "references": s.i.chain,
            "replaceDraft": s.i.draft,
            "answering": s.i.reply_to_of,
        })
    })
    .unwrap_or_default()
}
/// Which of the attachments already on the server go with it.
pub(super) fn forward_it(r: &Option<Value>, old: &[Value]) -> Value {
    let Some(r) = r.as_ref().filter(|_| !old.is_empty()) else { return Value::Null };
    let mut o = r.clone();
    o["indices"] = old.iter().filter(|x| !x["part"].is_string()).map(|x| x["index"].clone()).collect();
    o["parts"] = old.iter().filter(|x| x["part"].is_string()).map(|x| x["part"].clone()).collect();
    o
}
pub(super) fn to_send(a: &App) -> (Value, Vec<Newer>) {
    let mut c = shared(a);
    let n = st(|s| {
        c["forwardFrom"] = forward_it(&s.i.forwarded, &s.i.old);
        c["autosave"] = s.id.as_str().into();
        s.new_all.clone()
    })
    .unwrap_or_default();
    (c, n)
}
pub(super) async fn form(api: Arc<crate::api::Api>, dismiss: &'static str, c: Value, l: Vec<Newer>) -> Outcome<Value> {
    use reqwest::multipart::{Form, Part};
    let mut f = Form::new().text("payload", c.to_string());
    for x in l {
        let label = x.label.clone();
        let b = tokio::task::spawn_blocking(move || std::fs::read(&x.path))
            .await
            .map_err(|_| Error::Unreachable)?
            .map_err(|e| Error::Server {
                caption: tr!("Non riesco a leggere “{0}”: {1}", label, e),
                status: 0,
                expired: false,
                code: false,
            })?;
        f = f.part(
            "files",
            Part::bytes(b)
                .file_name(label.replace(|c: char| c.is_control(), "_"))
                .mime_str(file::mime_type(&label))
                .map_err(|_| Error::Unreachable)?,
        );
    }
    api.form(dismiss, f).await
}
pub(super) fn stop(a: &App, yes: bool) {
    st(|s| s.sending = yes);
    a.f.set_s_frozen(yes);
    if !yes {
        a.f.set_s_state("".into())
    }
}
/// `moment` None: it leaves after the wait chosen in the settings.
pub(super) fn send(a: &Rc<App>, moment: Option<i64>) {
    if !st(|s| s.ready && !s.sending).unwrap_or(false) {
        return;
    }
    let c = fields(a);
    if c[..3].iter().all(|x| x.is_empty()) {
        focus(a, "a");
        return a.say(&tr!("Aggiungi almeno un destinatario"));
    }
    if let Some(x) = c[..3].iter().find_map(|x| dest::wrong(x)) {
        return a.say(&tr!("Questo indirizzo non va: {0}", x));
    }
    if st(|s| s.rises.is_some()).unwrap_or(false) {
        return a.say(&tr!("Aspetta che finisca il caricamento, o fermalo."));
    }
    // With another mailbox chosen, what was fine before may be too much.
    if let Some((now, max)) = st(|s| limit(s).map(|m| (weight(s), m))).flatten().filter(|x| x.0 > x.1) {
        return a.say(&tr!(
            "Gli allegati pesano {0}: con questa casella possono pesare al massimo {1} in tutto.",
            file::size_text(now),
            file::size_text(max)
        ));
    }
    // Over the button that sends, the first below the text.
    let question = move |a: &Rc<App>| {
        let chosen = st(|s| s.pixel).flatten();
        if chosen.is_none() && asks_pixel(a) {
            question_pixel(a, a.f.get_editor_x() + 22.0, None, move |a, n| parts(a, moment, n))
        } else {
            parts(a, moment, chosen.unwrap_or(0))
        }
    };
    if !c[3].trim().is_empty() {
        return question(a);
    }
    let p = Panel {
        heading: tr!("Senza oggetto?"),
        caption: tr!("Il messaggio non ha un oggetto."),
        choices: vec![
            choice("invia", "i_send", tr!("Invia lo stesso")).look("first"),
            choice("", "i_write", tr!("Continua a scrivere")),
        ],
        ..Default::default()
    };
    panel(a, 0.0, p, move |a, id, _| if id == "invia" { question(a) } else { focus(a, "oggetto") });
}
pub(super) fn asks_pixel(a: &App) -> bool {
    preferences(a)["askTracking"] != false
}
/// `now`: the choice in use, from the eye; None: asked while sending.
pub(super) fn question_pixel(a: &Rc<App>, at: f32, now: Option<i32>, f: impl FnOnce(&Rc<App>, i32) + 'static) {
    let no = if now.is_some() { ("i_eye_off", tr!("No, senza pixel")) } else { ("i_send", tr!("No, invia e basta")) };
    let l = [
        (no.0, no.1, tr!("Nessun tracciamento.")),
        ("i_eye_off", tr!("Sì, nascosto"), tr!("Chi riceve non viene avvisato, ma può scoprirlo.")),
        ("i_eye", tr!("Sì, con un avviso"), tr!("Una riga in fondo al messaggio lo dice a chi riceve.")),
    ];
    let choices = l
        .into_iter()
        .enumerate()
        .map(|(n, (i, t, hint))| crate::panel::Choice {
            tick: now == Some(n as i32),
            ..choice(&n.to_string(), i, t).hint(hint)
        })
        .collect();
    let p = Panel {
        menu: true,
        heading: tr!("Vuoi sapere se viene aperto?"),
        choices,
        note: tr!("Chi blocca le immagini non risulta. Nell'Unione Europea di regola serve il consenso di chi riceve."),
        ..Default::default()
    };
    panel(a, at, p, move |a, id, _| match id.parse() {
        Ok(n) => f(a, n),
        Err(_) => in_text(),
    });
}
pub(super) fn parts(a: &Rc<App>, moment: Option<i64>, pixel: i32) {
    if !st(|s| s.ready && !s.sending).unwrap_or(false) {
        return;
    }
    stop(a, true);
    a.f.set_s_state(tr!("Invio…").into());
    with_text(move |a| {
        let waiting = preferences(a)["undoSendSeconds"].as_i64().unwrap_or(10);
        let (mut c, l) = to_send(a);
        c["undoSeconds"] = waiting.into();
        c["sendAt"] = json!(moment.map(dates::iso));
        c["track"] = (pixel > 0).into();
        c["trackNotice"] = (pixel == 2).into();
        c["awaitUntil"] = json!(crate::waiting::answer_by(
            moment.unwrap_or_else(|| chrono::Local::now().timestamp_millis() + waiting * 1000),
            st(|s| s.days).unwrap_or(0)
        ));
        let api = a.api.clone();
        let round = st(|s| s.round);
        a.run(form(api, "api/send", c, l), move |a, r| {
            if st(|s| s.round) != round {
                return;
            }
            let r = match r {
                Ok(r) => r,
                Err(e) => {
                    stop(a, false);
                    return a.mistake(&e);
                }
            };
            drop(a);
            dismiss(a);
            let queue = &r["queued"];
            if queue.is_object() {
                let id = text_of(queue, "id").to_string();
                let cancel: Run = Box::new(move |a: &Rc<App>| {
                    a.submit("POST", format!("api/outbox/{}/cancel", escape(&id)), Value::Null, |a, v| {
                        a.refresh();
                        match serde_json::from_value::<MailRef>(v["draft"].clone()) {
                            Ok(r) if r.uid > 0 => draft(a, &r),
                            _ => a.say(&tr!("Invio annullato")),
                        }
                    })
                });
                let scheduled = queue["scheduled"] == true;
                let t = dates::instant(text_of(queue, "sendAt")).unwrap_or(0);
                let stop = (tr!("Annulla§disfa"), cancel);
                if scheduled {
                    a.notify_for(&tr!("Parte {0}", dates::when_due(t)), Some(stop), 9)
                } else {
                    let id = text_of(queue, "id").to_string();
                    let now: Run = Box::new(move |a: &Rc<App>| {
                        a.submit("POST", format!("api/outbox/{}/send-now", escape(&id)), Value::Null, |a, _| {
                            a.say(&tr!("Invio…"));
                            a.refresh()
                        })
                    });
                    a.notify_leaving(
                        std::time::Instant::now()
                            + crate::wait::left(t - chrono::Local::now().timestamp_millis(), waiting),
                        stop,
                        (tr!("Invia ora"), now),
                    );
                }
            } else {
                a.say(&r["warning"].as_str().map_or_else(|| tr!("Inviato"), |w| tr!("Inviato. {0}", w)))
            }
            a.refresh();
        });
    });
}
/// Puts it among the drafts; from then on the attachments are in the draft.
pub(super) fn save_draft(a: &Rc<App>, and_close: bool) {
    if !st(|s| s.ready && !s.sending).unwrap_or(false) {
        return;
    }
    stop(a, true);
    a.f.set_s_state(tr!("Salvo…").into());
    with_text(move |a| {
        let (c, l) = to_send(a);
        let (saved_fingerprint, round, api) = (fingerprint(a), st(|s| s.round), a.api.clone());
        let with_file = st(|s| !s.new_all.is_empty() || !s.i.old.is_empty()).unwrap_or(false) && !and_close;
        a.run(
            async move {
                let r = form(api.clone(), "api/drafts", c, l).await?["draft"].clone();
                let d = match serde_json::from_value::<MailRef>(r.clone()) {
                    Ok(x) if with_file && x.uid > 0 => {
                        Some(api.load(&format!("api/message?{}&remote=0", state::asked_for(&x))).await?)
                    }
                    _ => None,
                };
                Ok((r, d))
            },
            move |a, r| {
                if st(|s| s.round) != round {
                    return;
                }
                stop(a, false);
                let (r, d) = match r {
                    Ok(r) => r,
                    Err(e) => return a.mistake(&e),
                };
                drop(a);
                a.refresh();
                if and_close {
                    dismiss(a);
                    return a.say(&tr!("Bozza salvata"));
                }
                let unchanged = fingerprint(a) == saved_fingerprint;
                st(|s| {
                    // The automatic save of before was thrown away: the next is a new one.
                    s.id = at_random();
                    s.orphans.clear();
                    s.resumed = false;
                    if r.is_object() {
                        s.i.draft = Some(r.clone())
                    }
                    if let Some(d) = d {
                        s.i.forwarded = Some(r);
                        s.i.old = to_attach(&d);
                        s.new_all.clear()
                    }
                });
                draw(a);
                if unchanged {
                    let now = fingerprint(a);
                    st(|s| {
                        s.saved = now.clone();
                        s.before = now
                    });
                }
                a.say(&tr!("Bozza salvata"));
            },
        );
    });
}
pub(super) fn autosave(a: &Rc<App>) {
    let now = fingerprint(a);
    let Some(id) = st(|s| (now != s.saved && now != s.before).then(|| s.id.clone())).flatten() else { return };
    let mut c = shared(a);
    st(|s| {
        c["forwardFrom"] = json!(s.i.forwarded);
        c["forwardAttachments"] = s.i.old.clone().into();
        c["files"] = s.new_all.iter().map(|x| x.label.clone()).collect()
    });
    let (api, id2) = (a.api.clone(), id.clone());
    a.run(async move { api.submit("PUT", &format!("api/autosaves/{}", escape(&id2)), c).await }, move |a, r| {
        let again = st(|s| s.id == id).unwrap_or(false);
        // Arrived after it was sent or closed: it must not come back.
        if !again {
            if r.is_ok() {
                let api = a.api.clone();
                a.rt.spawn(async move {
                    let _ = api.submit("DELETE", &format!("api/autosaves/{}", escape(&id)), Value::Null).await;
                });
            }
            return;
        }
        if r.is_ok() {
            st(|s| s.saved = now);
            if a.store.load().unfinished.as_deref() != Some(&id) {
                a.store.change(|i| i.unfinished = Some(id))
            }
        }
    });
}
pub(super) fn drop(a: &App) {
    a.store.change(|i| i.unfinished = None);
    if let Some(id) = st(|s| s.id.clone()) {
        let api = a.api.clone();
        a.rt.spawn(async move {
            let _ = api.submit("DELETE", &format!("api/autosaves/{}", escape(&id)), Value::Null).await;
        });
    }
}
/// Closes, whatever is in it.
pub(super) fn dismiss(a: &App) {
    if let Some(c) = S.with_borrow_mut(|s| s.take()).and_then(|s| s.rises) {
        c.still.store(true, Ordering::Relaxed)
    }
    pressed();
    V.set(None);
    a.f.set_s_ready(false);
    a.f.set_composing(false);
    a.f.invoke_focus_list();
}
/// Signed out: what was being written stays on the server, in its automatic save, for whoever signs in again.
pub fn let_go(a: &App) {
    if is_open() {
        dismiss(a)
    }
}
/// Without keeping it: nobody will get the links, and the files must not stay there for nothing.
pub(super) fn leave(a: &App) {
    if let Some(l) = st(|s| std::mem::take(&mut s.orphans)).filter(|l| !l.is_empty()) {
        let api = a.api.clone();
        a.rt.spawn(async move {
            for x in l {
                uploads::remove(&api, &x).await
            }
        });
    }
    drop(a);
    dismiss(a)
}
/// Elsewhere in the program: a signature is saved, a message asks.
pub fn go_away(a: &Rc<App>) {
    if signature::signing() { signature::finish(a, false) } else { close(a) }
}
pub fn close(a: &Rc<App>) {
    if signature::signing() {
        return signature::finish(a, true);
    }
    if st(|s| s.sending).unwrap_or(true) {
        return;
    }
    if !st(|s| s.ready).unwrap_or(false) {
        return dismiss(a);
    }
    with_text(|a| {
        if !touched(a) {
            return leave(a);
        }
        let choices = vec![
            choice("bozza", "i_drafts", tr!("Salva bozza")).look("first"),
            choice("", "i_write", tr!("Continua a scrivere")),
            choice("butta", "i_delete", tr!("Butta via")).look("red"),
        ];
        panel(
            a,
            0.0,
            Panel {
                heading: tr!("Salvare la bozza?"),
                caption: tr!("Il messaggio non è stato inviato."),
                choices,
                ..Default::default()
            },
            |a, id, _| match id {
                "bozza" => save_draft(a, true),
                "butta" => leave(a),
                _ => in_text(),
            },
        );
    });
}
