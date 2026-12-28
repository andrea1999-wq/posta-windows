A native app for Windows and Linux, a much better calendar, large files as links

- **Windows and Linux**: the app is new, native in Rust, from the work of [vinciraia99](https://github.com/vinciraia99). It draws its own screens instead of showing the web page. For Linux there are now `.deb`, `.rpm` and Arch packages next to the AppImage. **You sign in again once.** The key of what it keeps on the PC is locked by Windows for your user, or kept in the system's keyring on Linux.
- **Calendar**: reminders, invitations with yes, maybe or no, drag events to move or lengthen them, search, join an online meeting, open the place on the map. A message can become an appointment, with title, day and time suggested from its text.
- **Large files**: what doesn't fit in a message goes to your Google Drive or OneDrive and is sent as a link.
- **More people on one server**: an owner, managers, and limits for mailboxes, messages a day and space.
- **Faster**: the server keeps an encrypted copy of the latest messages on disk, 150 MB unless you choose otherwise (`POSTA_CACHE_MB`, 0 to turn it off). It stays out of the backups.
- **Replies** keep the pictures of the message you answer.
- **Settings** in coloured sections, the same everywhere.
- **Also**: the people index is now encrypted; search with `mailbox:`; notifications reach the phone even with Posta open on the PC; the server says clearly when its database comes from a newer version.

Version 0.38.0 came out only for the server and the interface: this one is for everybody.

After this update the server can't go back to 0.37 with the same data: make a backup first. To send large files, whoever runs the server turns on the Google Drive API ([how](https://github.com/andrea1999-wq/posta-api#google-and-microsoft-sign-in-optional)).

---

Un'app nativa per Windows e Linux, un calendario molto migliore, i file grandi con un link

- **Windows e Linux**: l'app è nuova, nativa in Rust, dal lavoro di [vinciraia99](https://github.com/vinciraia99). Disegna da sé le sue schermate invece di mostrare la pagina web. Per Linux ci sono ora i pacchetti `.deb`, `.rpm` e Arch accanto all'AppImage. **L'accesso si rifà una volta.** La chiave di ciò che tiene sul PC la protegge Windows per il tuo utente, oppure sta nel portachiavi del sistema su Linux.
- **Calendario**: promemoria, inviti con sì, forse o no, eventi da trascinare per spostarli o allungarli, ricerca, ingresso nelle riunioni online, luogo sulla mappa. Da un messaggio si crea un appuntamento, con titolo, giorno e ora proposti dal testo.
- **File grandi**: ciò che non entra in un messaggio va sul proprio Google Drive o OneDrive e parte come link.
- **Più persone sullo stesso server**: un proprietario, dei gestori e limiti per caselle, messaggi al giorno e spazio.
- **Più veloce**: il server tiene su disco una copia cifrata degli ultimi messaggi, 150 MB se non si sceglie altro (`POSTA_CACHE_MB`, 0 per spegnerla). Resta fuori dalle copie di sicurezza.
- **Le risposte** mantengono le immagini del messaggio a cui si risponde.
- **Impostazioni** in sezioni colorate, uguali ovunque.
- **Inoltre**: l'indice delle persone ora è cifrato; si cerca con `casella:`; gli avvisi arrivano al telefono anche con Posta aperta sul PC; il server dice chiaramente quando il suo database viene da una versione più nuova.

La 0.38.0 è uscita solo per il server e l'interfaccia: questa è per tutti.

Dopo questo aggiornamento il server non può tornare alla 0.37 con gli stessi dati: prima si fa una copia. Per mandare i file grandi, chi gestisce il server accende la Google Drive API ([come](https://github.com/andrea1999-wq/posta-api#accesso-con-google-e-microsoft-facoltativo)).
