// The text being written. The page forbids every script (its CSP): this one is added by the program, not by the message.
(() => {
  if (window.top !== window || window.posta) return;
  const di = (t, v) => window.ipc.postMessage(JSON.stringify({ t, v: v ?? '' }));
  let firma0 = null, timer = 0, F = null, R = null, visto = '', foto = null, messo = null;
  const corpo = () => document.body;
  const ora = () => corpo().innerHTML;
  const cambiato = () => { clearTimeout(timer); timer = setTimeout(() => di('html', ora()), 250); };
  const firma = () => corpo().querySelector('.posta-firma,[data-firma]');
  // Where the cursor is and how the text there looks, for the bar. Elsewhere, as in a question, the bar stays as it was.
  const scelta = () => { const l = F.look(); if (!l) return; F.remember(); const i = F.image(); l.place = i ? Pictures.placeOf(corpo(), i) : ''; l.alt = i?.alt ?? ''; const t = JSON.stringify(l); if (t !== visto) { visto = t; di('aspetto', l); } };
  // The browser says a selection has moved a moment later: a command right after it takes the new one all the same.
  const torna = () => { if (F.look()) F.remember(); F.restore(); };
  // Above the signature, or above the message quoted, or at the end.
  const sopra = (x) => {
    const c = firma() ?? corpo().querySelector('blockquote[type=cite]')?.previousElementSibling ?? null;
    if (c && c.parentNode) c.parentNode.insertBefore(x, c); else corpo().append(x);
  };
  const pezzo = (h) => { const t = document.createElement('template'); t.innerHTML = h; return t.content; };
  // A menu or a question drawn over the text (src/panel.rs). Outside the body: it never ends up in the message.
  let pannello = null;
  const risposta = (id) => {
    if (!pannello) return;
    foto = null; const v = {}; for (const i of pannello.r.querySelectorAll('input[name]')) v[i.name] = i.value;
    const { n, o } = pannello; pannello = null; o.remove(); di('scelto', { n, id, v });
  };
  const tastoPannello = (e) => {
    // In the panels of a signature the keys do what they always do.
    if (pannello.r.querySelector('.in')) { if (e.key !== 'Escape') return; e.preventDefault(); return risposta(''); }
    const l = [...pannello.r.querySelectorAll('input,[data-id]')], q = l.indexOf(pannello.r.activeElement);
    const passo = e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey) ? 1 : e.key === 'ArrowUp' || e.key === 'Tab' ? -1 : 0;
    // The arrows change a date or a time.
    if (e.key === 'Escape') risposta('');
    else if (e.key === 'Enter' && l[q]?.name) risposta(pannello.r.querySelector('.first')?.dataset.id ?? '');
    else if (passo && !(l[q]?.name && l[q].type !== 'text')) l[(q + passo + l.length) % l.length]?.focus();
    else return;
    e.preventDefault();
  };
  // Something about the picture chosen, which stays chosen.
  const suFoto = (f) => { torna(); const i = F.image(); if (!i) return; f(i); if (i.isConnected) F.choose(i); R.show(); cambiato(); scelta(); };
  // A picture asked of the program: only it can open the files of the computer.
  const chiediFoto = (most) => new Promise((ok) => { foto = ok; di('scegliFoto'); }).then((src) => src && Pictures.lighten(src, most)).catch(() => { di('illeggibile'); return ''; });
  window.posta = {
    // `k`: how many pixels of the screen one of the window takes; `x`: where the button is, in those of the window.
    pannello(n, k, x, h) {
      pannello?.o.remove();
      const o = document.createElement('posta-pannello'), r = o.attachShadow({ mode: 'open' });
      o.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647'; r.innerHTML = h;
      const z = k / devicePixelRatio, m = r.querySelector('.m');
      r.querySelector('.z').style.zoom = z;
      if (m) m.style.left = `${Math.max(8, Math.min(x, document.documentElement.clientWidth / z - 308))}px`;
      r.addEventListener('click', (e) => { const b = e.target.closest('[data-id]'); if (b) risposta(b.dataset.id); else if (!e.target.closest('.m,.x')) risposta(''); });
      document.documentElement.append(o); pannello = { n, o, r };
      r.querySelector('input,[data-id]')?.focus();
    },
    scegli(id) { risposta(id); },
    leggi(n) { di('letto', { n, html: ora() }); },
    fuoco() { torna(); },
    // The page of a signature: `kind` is layout or social, `h` the empty panel.
    disegno(n, k, h, kind, d) {
      this.pannello(n, k, 0, h);
      SignaturePanels(kind, pannello.r.querySelector('.in'), d, chiediFoto, (design) => { clearTimeout(timer); di('html', ora()); di('disegno', design); risposta('fatto'); });
    },
    scelta(src) { foto?.(src); foto = null; },
    // `most`: no wider than this (0: as it is). `start`: how wide it is seen at first (0: as it comes).
    async immagine(src, most, start) {
      try { src = await Pictures.lighten(src, most); } catch { return di('illeggibile'); }
      torna(); const i = await F.insertImage(src); if (!i) return;
      if (start && i.naturalWidth > start) F.resize(start, i);
      F.choose(i); R.show(); cambiato(); scelta();
    },
    posto(come) { suFoto((i) => Pictures.place(corpo(), i, come)); },
    descrizione(t) { suFoto((i) => { i.alt = t; }); },
    togliFoto() { suFoto((i) => Pictures.removePicture(corpo(), i)); },
    // One of the things `Formatting` does, by name.
    async forma(c, a) { torna(); await F[c](...a); cambiato(); scelta(); },
    stile(c, v) {
      torna();
      if (c === 'cita') document.execCommand('formatBlock', false, getSelection().anchorNode?.parentElement?.closest('blockquote:not([type=cite]):not([style*="margin"])') ? 'div' : 'blockquote');
      else if (c === 'link' && getSelection().isCollapsed) { const a = document.createElement('a'); a.href = v; a.textContent = v; document.execCommand('insertHTML', false, a.outerHTML); }
      else document.execCommand(c === 'link' ? 'createLink' : c, false, v ?? null);
      cambiato(); scelta();
    },
    // Changed by hand, it stays: unless it was chosen (`sempre`).
    firma(h, sempre) { const f = firma(); if (!sempre && (f ? f.innerHTML !== firma0 : firma0 !== null)) return; if (f) f.replaceWith(pezzo(h)); else if (h) sopra(pezzo(h)); firma0 = firma()?.innerHTML ?? null; clearTimeout(timer); di(sempre ? 'html' : 'firmata', ora()); },
    metti(h) { sopra(pezzo(h)); cambiato(); },
    // The text written so far, for the assistant; and what it proposes, in its place.
    mio() { di('mio', Assistant.writtenSoFar(corpo())); },
    riscrivi(t) { Assistant.putText(corpo(), t); cambiato(); this.fuoco(); },
    // The same without asking, unless one went on writing since `was`; and one's own text back, `sure` if it was changed after.
    riscriviSe(t, was) {
      if (Assistant.writtenSoFar(corpo()) !== was) return di('riscritto', false);
      const b = ora(); this.riscrivi(t); messo = [b, ora()]; di('riscritto', true);
    },
    rimetti(sure) {
      if (!messo) return;
      if (!sure && ora() !== messo[1]) return di('rimettere');
      corpo().innerHTML = messo[0]; messo = null; cambiato(); this.fuoco();
    },
    // A ready-made reply, where one was writing.
    pronta(h) { torna(); const r = getSelection(), l = Assistant.putHtml(corpo(), h, r.rangeCount && corpo().contains(r.anchorNode) ? r.getRangeAt(0) : null); cambiato(); if (l) getSelection().collapse(l, l.childNodes.length); },
    togliLink(u) { for (const a of [...corpo().querySelectorAll('a')]) if (a.getAttribute('href') === u) (a.closest('[data-file]') ?? a).remove(); cambiato(); },
  };
  const pronto = () => {
    const b = corpo(); b.contentEditable = 'true'; b.spellcheck = true; b.style.cssText = 'outline:none;min-height:85vh';
    firma0 = firma()?.innerHTML ?? null;
    document.execCommand('defaultParagraphSeparator', false, 'p');
    F = new Formatting(b); R = new Pictures.PictureFrame(b, F, window.postaWords?.['Trascina per spostare l’immagine'] ?? '');
    b.addEventListener('input', () => { F.settle(); cambiato(); if (F.image()) scelta(); });
    document.addEventListener('selectionchange', scelta);
    // Our own look must not go away with the message: the style is on the body, and only what is inside it is sent.
    b.addEventListener('paste', (e) => {
      const f = [...(e.clipboardData?.files ?? [])].filter((x) => x.type.startsWith('image/'));
      if (!f.length || e.clipboardData.types.includes('text/html')) return;
      e.preventDefault();
      for (const x of f) { const r = new FileReader(); r.onload = () => { document.execCommand('insertHTML', false, `<img src="${r.result}">`); cambiato(); }; r.readAsDataURL(x); }
    });
    b.addEventListener('click', (e) => { if (e.target.closest?.('a')) e.preventDefault(); if (e.target.tagName === 'IMG') { F.choose(e.target); R.show(); scelta(); } });
    addEventListener('keydown', (e) => {
      if (pannello) return tastoPannello(e);
      if (e.key === 'Tab' && !e.ctrlKey && !e.altKey && F.tab(e.shiftKey)) return e.preventDefault();
      const c = e.ctrlKey && !e.altKey, k = e.key.toLowerCase();
      const q = c && k === 'enter' ? 'invia' : c && k === 's' ? 'bozza' : c && k === 'k' ? 'link' : k === 'escape' ? 'chiudi' : k === 'f5' || (c && (k === 'r' || k === 'p')) ? 'niente' : '';
      if (!q) return;
      e.preventDefault(); if (q !== 'niente') di('tasto', q);
    }, true);
    di('pronto', ora());
  };
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', pronto); else pronto();
})();
