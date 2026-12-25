const $ = (id) => document.getElementById(id);
async function prova() {
  $('ok').disabled = true;
  $('esito').textContent = '';
  try {
    $('esito').textContent = await window.__TAURI_INTERNALS__.invoke('sblocca');
  } catch (x) {
    $('esito').textContent = String(x);
  } finally {
    $('ok').disabled = false;
  }
}
$('ok').addEventListener('click', prova);
prova();
