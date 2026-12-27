# Posta per PC (repo privata)

Programma nativo in Rust con Slint per il server Posta, su Windows e Linux. Solo il testo delle mail sta in una WebView: quella che legge è senza script, quella che scrive ha solo `src/editore.js`.

## Le repo

| Nostra | Che cos'è |
|---|---|
| `vinciraia99/posta-windows`, questa | Il programma per PC, riscrittura di `andrea1999-wq/posta-windows` (Tauri) |
| `vinciraia99/posta-webui` | Il server (`server/`) e la pagina web (`webui/`), modello per aspetto e comportamento |
| `vinciraia99/posta-android` | L'app Android, in Kotlin |

Il programma si adegua agli altri due. Deve reggere un server più vecchio, che a una richiesta nuova risponde 404.

| Qui | Copia da |
|---|---|
| `temi.rs` | `webui/web/src/themes.ts` |
| `fornitori.rs`, `caselle.rs` | `webui/web/src/accountForm.ts`, `AccountsDialog.tsx` |
| `filtri.rs` | `server/src/query.rs`, `webui/web/src/filters.ts`: si cambiano insieme, nelle tre lingue |
| `documento.rs`, `buio.rs` | `webui/shared/srcdoc.ts` e i colori scuri |
| `scrivi.rs`, `destinatari.rs` | `Composer.tsx`, `replies.ts`, `recipients.ts` |
| `carico.rs` | `bigFiles.ts` |
| `testi/en.json`, `testi/de.json` | `webui/web/src/i18n/`; i testi solo nostri in `testi/pc.json` |

## Com'è fatto

- `ui/*.slint`: finestra, elenco, lettura (`posta.slint`), scrittura (`scrivi.slint`), pagine a schede (`foglio.slint`).
- `app.rs`: stato e comandi. `foglio.rs`: motore delle pagine a schede; una pagina è una funzione `fn(&Rc<App>)` che si ridisegna da capo, quello che si scrive resta in `foglio::v`.
- Le WebView stanno sempre sopra il resto: `mail-visibile` e `editor-visibile` le nascondono quando un menu, una domanda o un foglio le copre.
- Quello che gira su altri fili torna alla finestra con `App::fai` o `poi`; le chiusure devono essere `Send`, quindi niente `Rc`.
- Dati in `it.posta.pc` (`POSTA_PC_DATI` per provarne un'altra). Si scrive in locale solo cifrato.

## Compilare e provare

Mai sul Raspberry: fa tutto GitHub Actions.

- `controllo.yml`: solo se compila, sui due sistemi, in pochi minuti.
- `app.yml`: prove, programma, e le schermate di `prove/passi.txt` fotografate contro `prove/finto.py` (artefatti `foto-windows` e `foto-linux`: vanno guardate).
- `release.yml`: installer (`pacchetti/installer.nsi`), AppImage, prova d'installazione; con `pubblica` anche la release con `ultima.txt` firmata.
- `prove/editore.py`: `editore.js` in un browser vero, con Playwright, anche in locale.
- Ogni cosa nuova esce con le sue prove, accanto al codice.

La chiave degli aggiornamenti è nel segreto `POSTA_CHIAVE_AGGIORNAMENTI` e in `~/chiavi/posta-windows`; quella pubblica nella variabile `POSTA_AGG_FIRMA`. Se si perde, i programmi installati non si aggiornano più.

## Regole

- Commenti in inglese; testi in italiano dentro `tr!` e `T.t`, con inglese e tedesco. README nelle due lingue.
- Il server in uso non si mostra né si suggerisce: l'indirizzo si scrive a mano.
- Niente segreti, indirizzi veri o dati personali nel codice, nelle prove e nei commit.
