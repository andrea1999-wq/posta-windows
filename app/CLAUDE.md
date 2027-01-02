# Posta per PC

Programma nativo in Rust con Slint per il server Posta, su Windows e Linux. Solo il testo delle mail sta in una WebView: quella che legge ha solo `src/reading/pinch.js`, con lo zoom di WebView2 acceso (`with_hotkeys_zoom(true)`: spento, butta via il pinch del touchpad prima che la pagina lo veda) (due dita o Ctrl e rotella ingrandiscono la mail, non la testata né la finestra; su Linux il gesto del touchpad lo prenderebbe WebKit per tutta la pagina, quindi `take_pinches` in `page.rs` lo ferma e lo passa a `pinch.js`, e il passo `pizzico` delle fotografie lo controlla) e la regola `script-src 'none'` vieta ogni script della mail: **non toglierla mai**; quella che scrive ha solo `src/writing/editor.js`.

## Da dove viene

Il codice nasce dal lavoro di `vinciraia99`, unito al nostro nella 0.40.0. Sta in `app/`; il server e la pagina web in `posta-webui`, l'app Android in `posta-android`. Il programma si adegua agli altri due e deve reggere un server più vecchio, che a una richiesta nuova risponde 404.

| Qui | Copia da |
|---|---|
| `sections.rs` | `SECTIONS` in `webui/web/src/settings/components/sections.tsx` |
| `themes.rs` | `webui/web/src/appearance/themes.ts` |
| `providers.rs`, `mailboxes.rs` | `webui/web/src/mailboxes/accountForm.ts`, `AccountsDialog.tsx` |
| `filters.rs` | `server/src/mail/query.rs`, `webui/web/src/list/filters.ts`: si cambiano insieme, nelle tre lingue |
| `document.rs`, `dark.rs` | `webui/shared/srcdoc.ts` e i colori scuri |
| `writing/composer/`, `recipients.rs` | `Composer.tsx`, `replies.ts`, `recipients.ts` |
| `uploads.rs` | `bigFiles.ts` |
| `texts/en.json`, `texts/de.json` | `webui/web/src/core/i18n/`; i testi solo nostri in `texts/pc.json` |

## Cartelle, file e README (regola dell'utente, 28/12/2026)

Il codice sta in `src/`, in cartelle per componente. **Leggere questa tabella prima di cercare un file o di crearne uno.**

| Cartella | File |
|---|---|
| `window/` | `app/mod.rs`, `app/look.rs`, `app/signing_in.rs`, `app/folders.rs`, `app/list.rs`, `app/actions.rs`, `app/reading.rs`, `app/attachments.rs`, `app/search.rs`, `app/wiring.rs`, `app/window.rs`, `tray.rs`, `lock.rs`, `startup.rs`, `mail_links.rs`, `walkthrough.rs` |
| `appearance/` | `themes.rs`, `motion.rs`, `sheet.rs` |
| `core/` | `api.rs`, `net.rs`, `way.rs`, `tunnel.rs`, `store.rs`, `keyring.rs`, `stash.rs`, `language.rs`, `dates.rs` |
| `mailboxes/` | `mailboxes.rs`, `private_window.rs`, `providers.rs`, `site_sign_in.rs` |
| `list/` | `state.rs`, `conversations.rs`, `filters.rs`, `smart.rs`, `more.rs` |
| `reading/` | `page.rs`, `header.rs`, `document.rs`, `dark.rs`, `pec.rs`, `attached.rs`, `summary.rs`, `file.rs`, `pinch.js` |
| `pdf/` | `reader.rs`, `export.rs` |
| `signatures/` | `choose.rs`, `settings.rs` |
| `writing/` | `composer/mod.rs`, `composer/start.rs`, `composer/opening.rs`, `composer/fields.rs`, `composer/menus.rs`, `composer/bar.rs`, `composer/files.rs`, `composer/sending.rs`, `composer/signature.rs`, `composer/helping.rs`, `composer/ready.rs`, `recipients.rs`, `uploads.rs`, `wait.rs`, `panel.rs`, `editor.js`, `formatting.js`, `pictures.js`, `signatures.js`, `signature_panels.js`, `assistant.js`, `pictures.css` |
| `offline/` | `kept.rs`, `search.rs`, `collect.rs`, `offline.rs` |
| `transfer/` | `files.rs`, `settings.rs`, `options.rs` |
| `answers/` | `replies.rs`, `away.rs`, `waiting.rs` |
| `calendar/` | `calendar.rs`, `event.rs`, `events.rs`, `reminders.rs`, `places.rs`, `invites.rs`, `event_file.rs`, `connected.rs`, `alerts.rs` |
| `notices/` | `notices.rs`, `notifications.rs`, `popups.rs`, `popup_queue.rs`, `sounds.rs` |
| `settings/` | `way_settings.rs`, `settings.rs`, `mail_settings.rs`, `notice_settings.rs`, `sections.rs`, `security.rs`, `assistants.rs`, `server_sign_ins.rs`, `users.rs` |
| `updates/` | `update.rs` |

- **Nessun file di codice oltre 800 righe**, prove e script compresi: "lo deve poter leggere una persona". Quando un file ci si avvicina si divide **per argomento**, con un nome che dice che cosa c'è dentro; mai `parte1` e `parte2`, mai righe unite per stare nel limite.
- **Un file nuovo** va nella cartella del suo componente, con una riga nel README di quella cartella (in inglese e in italiano) e nella tabella qui sopra. Un componente nuovo: cartella, README bilingue, riga nel `README.md` principale in tutte e due le lingue e riga qui.
- **Niente file sciolti** fuori dalle cartelle.
- Spostato, rinominato o tolto un file, si aggiornano nello stesso commit README, questa tabella e i percorsi scritti altrove (prove, script, commenti, i `CLAUDE.md` delle altre due repo).
- Lo controlla `tests/folders.py`, che su GitHub ferma la build.
- I moduli si dichiarano in `main.rs` con `#[path = "cartella/file.rs"]`, e nel codice restano `crate::api`, mai `crate::core::api`.
- Un modulo diviso è una cartella: `window/app/mod.rs` e `writing/composer/mod.rs` tengono tipi e stato, i pezzi cominciano con `use super::*`, ciò che si passano è `pub(super)` e le prove stanno in `tests.rs`. Da fuori restano `crate::app` e `crate::composer`.
- I percorsi di `include_str!` partono dal file che li scrive: spostandolo vanno corretti.
- `ui/` (le finestre in Slint) e `texts/` (le traduzioni, che sono dati e non codice) restano come sono.
- La stessa regola vale nelle tre repo: `posta-webui` (`folders.test.ts`), `posta-android` e `posta-windows` (`folders.py`).

## Com'è fatto

- `ui/*.slint`: finestra, elenco, lettura (`mail.slint`), scrittura (`compose.slint`), pagine a schede (`sheet.slint`).
- `window/app/`: stato e comandi. `sheet.rs`: motore delle pagine a schede; una pagina è una funzione `fn(&Rc<App>)` che si ridisegna da capo, quello che si scrive resta in `sheet::v`.
- Un'icona senza testo dice che cosa fa quando il mouse ci si ferma (regola dell'utente, 31/12/2026): `IconButton` lo fa da solo con `hint`, per il resto si mette un `HintSpot`. Lo disegna `HintLayer` (`parts.slint`), dove la WebView non lo copre; il `Tooltip` di Slint ci finirebbe sotto.
- Le WebView stanno sempre sopra il resto: `mail-visible` e `editor-visible` le nascondono quando un menu, una domanda o un foglio le copre.
- Mentre si scrive il testo non deve mai sparire: menu e domande (programmare, pixel, bozza, link) sono in `panel.rs` e li disegna la pagina del testo stesso (`posta.openPanel` in `editor.js`), con un velo nella finestra (`s-veil`). Un menu nostro che scende sul testo lo spinge in basso (`pushed`); accanto a una mail aperta i menu si aprono sopra l'elenco (`menu-beside`).
- Barra di scrittura (1.22.0), foto e firme (1.23.0): che cosa si fa al testo sta in `formatting.js`, `pictures.js`, `signatures.js` e `assistant.js`, **ricavati** dai file del sito (posta-webui) e mai modificati qui. Si rifanno con `packaging/from_site.py`, che in cima dice come. I menu sono in `composer/bar.rs` (`posta.format(nome, argomenti)`), la pagina racconta com'è il testo al cursore con il messaggio `aspetto`; caratteri, grandezze e colori sono scritti in tutti e due e la prova `bar_and_script_agree` li confronta. `tests/editor.py` gira in `check.yml`.
- Firme (1.23.0): `State::signature` dice che la finestra di scrittura sta facendo una firma e non un messaggio: niente destinatari, si salva da sola, “Fatto” torna alle impostazioni. I due riquadri (modelli e icone) li disegna la pagina, `signature_panels.js`; le parole gliele dà il programma (`signature::words`, una prova cerca quelle dimenticate). L'elenco delle firme è tenuto in `choose.rs` e si rilegge a ogni messaggio nuovo: se cambia, `posta.setSignature` cambia quella sotto il testo, ma non se è stata toccata a mano.
- Posta senza server (1.23.0, `offline/`): seconda `Stash` in `copia/`, con spazio suo (`Stash::room`). Si usa quando `kept::lost(errore)` o il server ci mette più di quanto scelto; `Kept::is_away` accende l'avviso sopra l'elenco (`away` in `mail.slint`), e un cursore che comincia con `kept::HERE` è un elenco nostro, mai da mandare al server. Senza server si legge e si cerca, non si agisce. I messaggi si raccolgono da `/api/offline/message`, che non li segna come aperti. Regole di ricerca uguali a `web/src/offline/search.ts`.
- PEC (1.23.0, `reading/pec.rs`): il messaggio vero prende il posto della busta dentro lo stesso `Value` letto (`other` tiene l'altra metà, `inside` dice quale si vede), e i suoi allegati hanno `inside`. Mai scrivere "certificata" come garanzia nostra: la firma del gestore non è verificata.
- Esporta e importa (1.23.0, `transfer/`): sezione `trasferimenti`, dal server 1.26. L'export va su disco mentre arriva (`.part`), l'import usa i pezzi di `uploads::submit`; se il file ha una password il server risponde 423 e il file resta lì finché non la si scrive o si annulla.
- Dove una WebView sparisce o si sposta, il disegno col processore non ridipinge da solo ciò che c'era sotto: `page::uncovered()` lo fa rifare a tutta la finestra per qualche giro (`repaint` in `mail.slint`). Va chiamata ogni volta che si nasconde, sposta o butta una WebView. `tests/screenshots.sh` ferma la build se in `rispondi` o `invia` resta del nero.
- Dal server 1.30 (`waiting::known`): risposte pronte, attese, risposta automatica, riassunti, impostazioni in un file. Qui si riscrivono solo le risposte pronte senza stile proprio (`replies::plain`): le altre, e quelle per tutti, si aprono sul sito con `/?settings=risposte`.
- Destinatari: ogni indirizzo finito è un riquadro (`chips` in `writing/composer/fields.rs`, `People` in `compose.slint`), nella finestra resta solo quello che si sta scrivendo.
- Dall'elenco dei pixel di lettura si apre la mail esatta (`see_sent` in `more.rs`, `/api/tracked/open`, dal server 1.19.2); l'oggetto si cerca solo se il server non risponde o non la trova.
- La testata della mail (`header.rs`: tasto indietro, "Altro", pixel, risposte, avvisi) è disegnata dentro la pagina, in uno shadow root, perché niente di nativo può stare sopra una WebView. Non ha script: i menu sono `<details>` e i comandi sono collegamenti `posta:<parola>/<comando>`, con una parola casuale che la mail non può conoscere (`App::header_command`).
- Allegati (`App::attachment`, `file.rs`): cartella scelta o Download, quali si aprono da soli (`file::opens`, mai dallo spam). Il tasto destro è solo su Windows (`right_click` in `page.rs`, menu di WebView2). La fattura è un foglio sopra la mail, dentro la stessa pagina (`Header::invoice_sheet`); la legge il server.
- Posta smart in `smart.rs`; righe che entrano ed escono in `motion.rs`; dimensione dell'interfaccia in `App::follow_scale`; colore di accento di Windows in `themes.rs`, spento finché non lo si sceglie; la tavolozza del menu apre i pallini (`Dots` in `parts.slint`) sotto il nome, come sito e Android. Per caricare c'è la linea in alto, niente rotella.
- Nomi, file e commenti sono in inglese. Restano in italiano perché già in uso: i comandi interni (`"archivia"`), i nomi con cui si salvano i dati e quelli di `ultima.txt`.
- Quello che gira su altri fili torna alla finestra con `App::run` o `then`; le chiusure devono essere `Send`, quindi niente `Rc`.
- Dati in `it.posta.app` (`POSTA_APP_DATA` per provarne un'altra). Si scrive in locale solo cifrato.
- Disegno della finestra: **di partenza con la scheda grafica** (`winit-femtovg`), perché col processore le lettere vengono meno curate; il processore usa circa 130 MB in meno e si sceglie in "Questo computer" (`Settings::renderer`). Vale dal prossimo avvio. `main` mette `SLINT_BACKEND` prima di ogni finestra, se non c'è già. Su Windows 11 si usa il Segoe UI variabile (`themes::DENSER`).
- PDF: `pdf/reader.rs` li legge in una WebView sua, separata da quella delle mail che non ha script; `pdf/export.rs` salva il messaggio. Su Linux l'accesso è cifrato con una chiave nel portachiavi (`core/keyring.rs`).
- Consumi (1.21.2): `reqwest` con `gzip` (il server comprime già); a finestra nascosta `refresh_later` chiede solo `api/folders` e segna `missed`, il resto quando torna (`watch_away`, `front_as`), e le notizie del server fanno un aggiornamento al secondo al più; dopo `AWAY` nascosta la WebView della mail si chiude (`Page::let_go`) e si rifà alla prossima occhiata; il giro della finestra va a 16 ms solo se serve, altrimenti 250 ms (`App::still`); `Stash::write_down` salta quello che è uguale all'ultima scrittura; le foto della testata stanno in memoria (`photo_bytes`).

- Impostazioni in sezioni (`sections.rs`), con nomi, ordine e colori identici a sito e Android, più "Questo computer": si cambiano nelle tre repo insieme. Una scelta nuova va nella sezione che dice dove se ne vede l'effetto. "Accessi e aggiornamenti" la vedono tutti (dalla 1.20.0): versione e aggiornamenti in cima, Google e Microsoft solo per chi gestisce (`sections::shown`). Il menu sta accanto alla pagina, o sopra se è stretta; `sheet::slide` tiene la pagina lasciata finché scorre via.
- Tasto che nasconde la colonna centrale, l'elenco delle mail (1.21.0, chiesto dall'utente, uguale a `columns.ts` e `ColumnsButton.tsx` del sito): `list-hidden` e `can-hide` in `mail.slint`, `hide_list` in `window/app/reading.rs`, `list_hidden` in `header.rs`. Il tasto sta solo sopra l'elenco, e nella mail soltanto mentre l'elenco è nascosto. Con tre colonne nasconde l'elenco fino alla chiusura di Posta; con due colonne o sotto i 900 punti non c'è. Scegliere le colonne nelle impostazioni lo riporta. Il passo `testata colonne` delle fotografie lo controlla.
- Uno `ScrollView` con dentro un nostro componente (non un layout diretto) vuole `content-height` scritto a mano, altrimenti non scorre: era successo alle pagine delle impostazioni nella 1.17.0. Vuole anche `x: 0; y: 0`, altrimenti una pagina più corta della finestra viene centrata e perde la cima (fino alla 1.19.1). Il passo `scorri` delle fotografie ferma la build se la pagina resta in cima, il passo `altro` se non comincia dall'alto.
- Collegamenti `mailto:` da altri programmi (`mail_links.rs`): il link arriva fra gli argomenti; se Posta è già aperta glielo passa `startup::already_open` dalla stessa porta, dopo la parola. Aspetta in `WAITING` finché ci sono la posta sullo schermo e una casella (avvio, blocco, accesso). Su Windows il setup registra `Posta.mailto` e la voce in `RegisteredApplications`, ma il predefinito lo può scegliere solo la persona nelle impostazioni di Windows: il tasto apre quella pagina. Su Linux basta `xdg-mime`; l'AppImage si scrive prima una voce sua, `posta-appimage.desktop`.
- File `.ics` aperti dal computer: stessa strada (`mail_links::given` riconosce un file che esiste, anche scritto `file://`, e ne passa il percorso intero), poi `event_file.rs`. Il setup registra `Posta.ics`, `FileAssociations` e il nostro nome in `.ics\OpenWithProgids`: disinstallando si toglie solo quello.
- Icona accanto all'orologio (`tray.rs`, `Tray` in `mail.slint`): menu col tasto destro, con "Disabilita notifiche" (spunta = spente, richiesta dall'utente). Le spunte sono legate con `<=>`: con `:` al primo clic Slint scioglie il legame e non seguono più le impostazioni.

## Notifiche a schermo (dalla 1.18.0)

**Scelte dell'utente (28/12/2026)**

- Uno stile solo alla volta, mai due avvisi per la stessa mail: **Sistema** (di partenza), **Completa** (mittente, oggetto, inizio del testo senza HTML; Segna come letto, Rispondi, Elimina), **Semplice** (stesso riquadro, solo "Vai alla mail").
- Elimina chiede conferma nella notifica stessa. Rispondi porta davanti la finestra con la risposta pronta.
- Raggruppate per casella, per mittente o per niente, a scelta. Più mail nel gruppo: una riga ciascuna, i tasti compaiono sulla riga toccata.
- Molto colore, sempre quello della casella; per mittente ogni riga porta colore e nome della sua.
- Durata e posizione impostabili, anteprima nelle impostazioni.

**Com'è fatto**

- Anteprima del testo (1.21.4): il server manda l'inizio del testo con la mail citata; `own_words` in `popup_queue.rs` la taglia a "Il … ha scritto:" e simili (con una data dentro), alle intestazioni di Outlook e alle righe con `>`, per tutti e due gli stili. Se resta vuota si tiene il testo intero.
- Porta unica `popups::arrive`: legge quello che manda il server e smista tra `notifications.rs` (sistema) e la nostra finestra. Con più mail insieme il server manda `items`, una per una: valgono quelle, e il riassunto solo se mancano (server vecchio, più di 15 mail). Il server non è stato toccato: il testo arriva già senza HTML.
- `Queue` in `src/notices/popup_queue.rs` decide gruppi, righe e schede senza finestre, con le prove. `ui/popup.slint`: `NoticeBox` è lo stesso componente sullo schermo e nell'anteprima, che usa le caselle vere e segue "Cosa mostrano".
- Senza `mail` (riassunti, sicurezza, aggiornamenti) niente azioni, solo "Apri Posta". Se un'azione fallisce la riga resta e dice perché.
- La finestra **non deve mai prendere la tastiera**: nasce con attributi suoi (`popups::prepare`, solo mentre `OPENING` è acceso) e si ricrea ogni volta, perché da nascosta a visibile Windows la attiverebbe. Su Windows `never_in_front` rimette `WS_EX_NOACTIVATE`, che la libreria ogni tanto toglie; su Linux è fuori dal gestore delle finestre.
- Niente trasparenza: senza scheda grafica o compositore verrebbe nera. Ogni finestra Slint ha i suoi colori globali: si danno con `App::dress`.
- Il tempo si ferma col mouse sopra o durante un'azione. "Aspetta a schermo intero" c'è solo su Windows (`SHQueryUserNotificationState`), che non dice nulla di Non disturbare.
- Rispondi e Vai alla mail chiudono prima la pagina aperta (`more::close`), che altrimenti resterebbe sopra.
- Con Windows Hello e Posta bloccata i tasti aprono la finestra, che chiede lo sblocco.

## Apertura e pacchetti di Linux (dalla 1.18.0)

- **Scelte dell'utente (28/12/2026)**: all'accensione del PC non si apre, resta accanto all'orologio (`--hidden`) o si apre ingrandita (`--maximized`); a parte, come si apre quando la apre lui (normale o ingrandita). Ingrandita, non a schermo intero vero.
- La scelta per l'accensione sta solo nella voce di avvio del sistema (`Start` in `startup.rs`): il setup di Windows, aggiornando, la conserva. L'altra è `open_large`, e vale solo se la finestra non era già sullo schermo.
- `packaging/packages.sh` fa `.deb`, `.rpm` e Arch con nfpm (`packaging/linux/nfpm.yaml`); le librerie sono quelle del sistema. `/usr/lib/posta-app/kind` dice al programma da quale pacchetto viene.
- Aggiornamento dei pacchetti: si scarica quello firmato, si chiede una volta per versione e solo a finestra aperta, poi `pkexec /usr/lib/posta-app/install` ricontrolla l'impronta su una copia sua e installa. Se non riesce apre la pagina delle versioni.
- `tests/package.sh` prova ogni pacchetto in Debian, Ubuntu, Fedora, openSUSE e Arch vuoti. La finestra della password non si può provare lì.

## Compilare e provare

Le prove girano solo su GitHub, con `release.yml`: ordine del codice (`tests/folders.py`), editor in un browser (`tests/editor.py`), `cargo test` su Linux e Windows, le schermate di `tests/steps.txt` contro `tests/fake_server.py` (i dati finti sono in `fake_data.py`) (artefatti `schermate-…`, da guardare), AppImage, pacchetti e installer. Con un'etichetta `vX.Y.Z` firma e pubblica, solo se è tutto verde.

- Ogni cosa nuova esce con le sue prove, accanto al codice, e con il suo passo in `tests/steps.txt` se si vede.
- Nomi che i programmi installati si aspettano, da non cambiare: `it.posta.app`, `posta-app`, `Posta`, `Posta-<versione>-setup.exe`.

## Regole

- **Changelog in due lingue** (regola dell'utente, 02/01/2027): ogni release ha le sue note in `NOTE.md`, prima in inglese, poi `---`, poi le stesse in italiano. Mai una lingua sola, mai note vecchie lasciate lì.
- **Reti private** (`tunnel/`, scelta dell'utente del 02/01/2027: WireGuard, OpenVPN e ZeroTier escono sempre insieme): un solo motore in Go per PC e Android, acceso da `tunnel.rs`; ci passa solo Posta. Se la rete non va non si va mai diretti, se non con l'interruttore. L'app Android lo compila da questa repo, al punto scritto in `TUNNEL_COMMIT` del suo `release.yml`: cambiato qui il motore, si aggiorna là. Di ZeroTier mai `nonfree/`.
- **L'installer di Windows si chiama `setup`**, mai `installa`: `Posta-<versione>-setup.exe` (lo decidono `scripts/windows.mjs` e `release.yml`). Le app installate prendono il nome da `ultima.txt`, quindi il cambio dalla 1.34.0 non le tocca.
- **I rami si cancellano appena finiti**: quando le modifiche sono su `main` e le prove sono verdi si elimina il ramo, su GitHub e in locale. Prima si controlla che non contenga lavoro che su `main` manca.
- **Scudo arancione o rosso: aprendo la mail l'avviso con i motivi compare da solo**, senza toccare niente. Vale per sito, Android e PC, e per ogni esito diverso da `ok`; con il verde resta chiuso dietro lo scudo. Chi legge lo può chiudere, ma riaprendo la mail ricompare. È stato chiesto più volte: non tornare a mostrarlo solo per il rosso. Qui lo decide `opens_by_itself` in `window/app/reading.rs`, con la sua prova.
- **I loghi accanto alle mail non si tolgono**: in «Tutte le caselle» ogni riga dell'elenco ha, in fondo alla riga dell'oggetto, il logo del servizio della casella nel suo colore (sito: `LogoMono` in `MessageList.tsx`; PC: `r.logo` in `ui/mail.slint`; Android: `Logos.mono` in `MessageList.kt`), e a sinistra la foto o il logo del mittente. Vale per sito, Android e PC, uguali. Sul PC mancava (c'era solo una riga colorata) e l'utente l'ha chiesto il 29/12/2026: chi tocca l'elenco confronta le foto delle schermate con il sito prima di pubblicare.
- Commenti in inglese; testi in italiano dentro `tr!` e `T.t`, con inglese e tedesco. README nelle due lingue.
- Il server in uso non si mostra né si suggerisce: l'indirizzo si scrive a mano.
- **Niente scorciatoie da un tasto solo** (`j`, `k`, `r`, `a`, `f`, `e`, `u`, `s`, `x`, `c`, `#`, `/`): l'utente non le ha mai chieste e le ha fatte togliere nella 1.21.3. Restano solo frecce, Canc, Esc, F5 e quelle con Ctrl (`App::icon_button`).
- Niente segreti, indirizzi veri o dati personali nel codice, nelle prove e nei commit.
