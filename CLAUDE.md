# Posta per PC (repo pubblica dal 27/12/2026)

Programma nativo in Rust con Slint per il server Posta, su Windows e Linux. Solo il testo delle mail sta in una WebView: quella che legge ha solo `src/pinch.js`, con lo zoom di WebView2 acceso (`with_hotkeys_zoom(true)`: spento, butta via il pinch del touchpad prima che la pagina lo veda) (due dita o Ctrl e rotella ingrandiscono la mail, non la testata né la finestra) e la regola `script-src 'none'` vieta ogni script della mail: **non toglierla mai**; quella che scrive ha solo `src/editor.js`.

## Le repo

| Nostra | Che cos'è |
|---|---|
| `vinciraia99/posta-windows`, questa | Il programma per PC, riscrittura di `andrea1999-wq/posta-windows` (Tauri) |
| `vinciraia99/posta-webui` | Il server (`server/`) e la pagina web (`webui/`), modello per aspetto e comportamento |
| `vinciraia99/posta-android` | L'app Android, in Kotlin |

Il programma si adegua agli altri due. Deve reggere un server più vecchio, che a una richiesta nuova risponde 404.

| Qui | Copia da |
|---|---|
| `sections.rs` | `SEZIONI` in `webui/web/src/components/SettingsDialog.tsx` |
| `themes.rs` | `webui/web/src/themes.ts` |
| `providers.rs`, `mailboxes.rs` | `webui/web/src/accountForm.ts`, `AccountsDialog.tsx` |
| `filters.rs` | `server/src/query.rs`, `webui/web/src/filters.ts`: si cambiano insieme, nelle tre lingue |
| `document.rs`, `dark.rs` | `webui/shared/srcdoc.ts` e i colori scuri |
| `composer.rs`, `recipients.rs` | `Composer.tsx`, `replies.ts`, `recipients.ts` |
| `uploads.rs` | `bigFiles.ts` |
| `texts/en.json`, `texts/de.json` | `webui/web/src/i18n/`; i testi solo nostri in `texts/pc.json` |

## Com'è fatto

- `ui/*.slint`: finestra, elenco, lettura (`mail.slint`), scrittura (`compose.slint`), pagine a schede (`sheet.slint`).
- `app.rs`: stato e comandi. `sheet.rs`: motore delle pagine a schede; una pagina è una funzione `fn(&Rc<App>)` che si ridisegna da capo, quello che si scrive resta in `sheet::v`.
- Le WebView stanno sempre sopra il resto: `mail-visible` e `editor-visible` le nascondono quando un menu, una domanda o un foglio le copre.
- Mentre si scrive il testo non deve mai sparire: menu e domande (programmare, pixel, bozza, link) sono in `panel.rs` e li disegna la pagina del testo stesso (`posta.pannello` in `editor.js`), con un velo nella finestra (`s-veil`). Un menu nostro che scende sul testo lo spinge in basso (`pushed`); accanto a una mail aperta i menu si aprono sopra l'elenco (`menu-beside`).
- Destinatari: ogni indirizzo finito è un riquadro (`chips` in `composer.rs`, `People` in `compose.slint`), nella finestra resta solo quello che si sta scrivendo.
- La testata della mail (`header.rs`: tasto indietro, "Altro", pixel, risposte, avvisi) è disegnata dentro la pagina, in uno shadow root, perché niente di nativo può stare sopra una WebView. Non ha script: i menu sono `<details>` e i comandi sono collegamenti `posta:<parola>/<comando>`, con una parola casuale che la mail non può conoscere (`App::header_command`).
- Allegati (`App::attachment`, `file.rs`): cartella scelta o Download, quali si aprono da soli (`file::opens`, mai dallo spam). Il tasto destro è solo su Windows (`right_click` in `page.rs`, menu di WebView2). La fattura è un foglio sopra la mail, dentro la stessa pagina (`Header::invoice_sheet`); la legge il server.
- Posta smart in `smart.rs`; righe che entrano ed escono in `motion.rs`; dimensione dell'interfaccia in `App::follow_scale`; colore di accento di Windows in `themes.rs`, spento finché non lo si sceglie; la tavolozza del menu apre i pallini (`Dots` in `parts.slint`) sotto il nome, come sito e Android. Per caricare c'è la linea in alto, niente rotella.
- Nomi, file e commenti sono in inglese. Restano in italiano perché già in uso: i comandi interni (`"archivia"`), i nomi con cui si salvano i dati e quelli di `ultima.txt`.
- Quello che gira su altri fili torna alla finestra con `App::run` o `then`; le chiusure devono essere `Send`, quindi niente `Rc`.
- Dati in `it.posta.pc` (`POSTA_PC_DATI` per provarne un'altra). Si scrive in locale solo cifrato.

- Impostazioni in sezioni (`sections.rs`), con nomi, ordine e colori identici a sito e Android, più "Questo computer": si cambiano nelle tre repo insieme. Una scelta nuova va nella sezione che dice dove se ne vede l'effetto. Il menu sta accanto alla pagina, o sopra se è stretta; `sheet::slide` tiene la pagina lasciata finché scorre via.
- Icona accanto all'orologio (`tray.rs`, `Tray` in `mail.slint`): menu col tasto destro, con "Disabilita notifiche" (spunta = spente, richiesta dall'utente). Le spunte sono legate con `<=>`: con `:` al primo clic Slint scioglie il legame e non seguono più le impostazioni.

## Notifiche a schermo (strategia del 28/12/2026, da costruire)

Chieste dall'utente accanto a quelle di sistema. Finito il lavoro, questa sezione diventa la descrizione di com'è fatto.

**Scelte dell'utente**

- Uno stile solo alla volta, mai due avvisi per la stessa mail: **Sistema** (quelle di oggi), **Completa** (mittente, oggetto, inizio del testo senza HTML; sotto Segna come letto, Rispondi, Elimina), **Semplice** (stesso riquadro, solo "Vai alla mail").
- Elimina chiede conferma, dentro la notifica stessa. Rispondi porta davanti la finestra con la risposta pronta.
- Raggruppate per casella, per mittente o per niente, a scelta; si parte da casella.
- Più mail nello stesso gruppo: elenco compatto, una riga per mail con mittente e oggetto; i tasti compaiono sulla riga toccata.
- Molto colore, preso da quello delle caselle: bordo, logo e velo del riquadro come nel menu. Per mittente o senza gruppi ogni riga porta il colore della sua casella.
- Durata e posizione impostabili. Anteprima nelle impostazioni, con lo stile vero.

**Proposte nostre, l'utente può cambiarle**

- Durata in secondi a scelta libera (di partenza 8), o finché non si chiude; col mouse sopra il tempo si ferma. Posizione: alto o basso, a sinistra, al centro o a destra (di partenza basso a destra). Impostabili anche le righe per gruppo (di partenza 4, poi "altre N") e se aspettare quando c'è un programma a schermo intero o Non disturbare (di partenza sì).
- Chi aggiorna resta su Sistema finché non sceglie.
- Con Windows Hello e Posta bloccata i tasti non agiscono: si apre la finestra, che chiede lo sblocco.

**Com'è da fare**

- Il server non si tocca. Manda già il testo ripulito dall'HTML (fino a 500 caratteri, seconda riga di `body`), `account` (indirizzo della casella), `tag`, `url` e, se le mail arrivano insieme, `items` con una notifica per ognuna. Oggi `notices.rs` ignora `items` e mostra solo il riassunto: va letto, e se manca (server vecchio, più di 15 mail) resta il riassunto con solo "Vai alla mail".
- `url` passa da `state::from_notification`, che dà casella, validità e numero: bastano per le azioni con `App::act`. Senza numero ("Con privacy", sicurezza, aggiornamenti) niente tasti sulla mail.
- "Cosa mostrano" e "Solo per i messaggi di persone" le applica il server e valgono per tutti gli stili: con "Mittente e oggetto" il testo non arriva, e l'anteprima lo deve dire.
- `src/popups.rs`: gruppi, durata, posizione, righe; logica senza finestra, così si prova. `ui/popup.slint`: il riquadro, un componente solo usato sia a schermo sia nell'anteprima, così l'anteprima non può mentire. `notifications.rs` resta la porta unica (`show`, `remove`) e smista secondo lo stile.
- Finestra a schermo: senza cornice, sempre sopra, fuori dalla barra delle applicazioni e **senza mai prendere la tastiera** a chi sta scrivendo altrove (su Windows `WS_EX_NOACTIVATE`). Sta nell'area libera dello schermo, sopra la barra, e segue la scala. Nessuna WebView: solo testo, mai HTML.
- `clear` dal server toglie la riga già letta altrove; vuoto il gruppo, si chiude il riquadro. Se un'azione fallisce la riga torna e dice perché.
- Impostazioni nella sezione Notifiche, salvate in `store.rs` perché valgono per questo computer. Sotto le scelte: l'anteprima con una mail sola e con più mail di due caselle finte, uno schermo in miniatura con la posizione, e "Prova sullo schermo".

**Ordine:** 1. `items` e gruppi, con le prove; 2. riquadro e finestra; 3. azioni e conferma; 4. impostazioni e anteprima; 5. testi in inglese e tedesco, avvisi in `tests/fake_server.py`, fotografie di ogni stile su Windows e Linux; 6. versione nuova. Fuoco della tastiera, schermo intero e più monitor li prova l'utente: le fotografie non li mostrano.

## Compilare e provare

Mai sul Raspberry: fa tutto GitHub Actions.

- `check.yml`: solo se compila, sui due sistemi, in pochi minuti.
- `app.yml`: prove, programma, e le schermate di `tests/steps.txt` fotografate contro `tests/fake_server.py` (artefatti `foto-windows` e `foto-linux`: vanno guardate).
- `release.yml`: setup (`packaging/setup.nsi`), AppImage, prova d'installazione; con `pubblica` anche la release con `ultima.txt` firmata.
- `tests/editor.py`: `editor.js` in un browser vero, con Playwright, anche in locale.
- Ogni cosa nuova esce con le sue prove, accanto al codice.

La chiave degli aggiornamenti è nel segreto `POSTA_CHIAVE_AGGIORNAMENTI`; quella pubblica nella variabile `POSTA_AGG_FIRMA`. Se si perde, i programmi installati non si aggiornano più.

## Regole

- **Scudo arancione o rosso: aprendo la mail l'avviso con i motivi compare da solo**, senza toccare niente. Vale per sito, Android e PC, e per ogni esito diverso da `ok`; con il verde resta chiuso dietro lo scudo. Chi legge lo può chiudere, ma riaprendo la mail ricompare. È stato chiesto più volte: non tornare a mostrarlo solo per il rosso. Qui lo decide `opens_by_itself` in `app.rs`, con la sua prova.
- Commenti in inglese; testi in italiano dentro `tr!` e `T.t`, con inglese e tedesco. README nelle due lingue.
- Il server in uso non si mostra né si suggerisce: l'indirizzo si scrive a mano.
- Niente segreti, indirizzi veri o dati personali nel codice, nelle prove e nei commit.
