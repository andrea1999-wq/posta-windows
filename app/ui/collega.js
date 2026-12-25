const $ = (id) => document.getElementById(id);
const chiama = (comando, dati) => window.__TAURI_INTERNALS__.invoke(comando, dati);
/** Certificato mostrato e in attesa di conferma: vale solo per quell'indirizzo. */
let visto = null;

chiama('indirizzo_attuale').then((x) => { if (x) $('indirizzo').value = x; });
const pulisci = () => { visto = null; $('certificato').hidden = true; $('esito').textContent = ''; $('ok').textContent = tr('Collega'); };
$('indirizzo').addEventListener('input', pulisci);
$('modulo').addEventListener('submit', async (e) => {
  e.preventDefault();
  const indirizzo = $('indirizzo').value;
  const chiave = visto?.indirizzo === indirizzo ? visto.chiave : null;
  $('ok').disabled = true;
  $('esito').textContent = '';
  try {
    const r = await chiama('collega', { indirizzo, chiave });
    if (r) {
      visto = { indirizzo, chiave: r.chiave };
      $('impronta').textContent = r.impronta;
      $('certificato').hidden = false;
      $('ok').textContent = tr('È il mio server, collega');
    }
  } catch (x) {
    pulisci();
    $('esito').textContent = String(x);
  } finally {
    $('ok').disabled = false;
  }
});
