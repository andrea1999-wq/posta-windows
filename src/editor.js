// The text being written. The page forbids every script (its CSP): this one is added by the program, not by the message.
(() => {
  if (window.top !== window || window.posta) return;
  const di = (t, v) => window.ipc.postMessage(JSON.stringify({ t, v: v ?? '' }));
  let firma0 = null, timer = 0, dove = null;
  const corpo = () => document.body;
  const ora = () => corpo().innerHTML;
  const cambiato = () => { clearTimeout(timer); timer = setTimeout(() => di('html', ora()), 250); };
  const firma = () => corpo().querySelector('[data-firma]');
  const scelta = () => { const s = getSelection(); if (s.rangeCount && corpo().contains(s.anchorNode)) dove = s.getRangeAt(0).cloneRange(); };
  const torna = () => { corpo().focus(); if (!dove) return; const s = getSelection(); s.removeAllRanges(); s.addRange(dove); };
  // Above the signature, or above the message quoted, or at the end.
  const sopra = (x) => {
    const c = firma() ?? corpo().querySelector('blockquote[type=cite]')?.previousElementSibling ?? null;
    if (c && c.parentNode) c.parentNode.insertBefore(x, c); else corpo().append(x);
  };
  const pezzo = (h) => { const t = document.createElement('template'); t.innerHTML = h; return t.content; };
  window.posta = {
    leggi(n) { di('letto', { n, html: ora() }); },
    fuoco() { torna(); },
    stile(c, v) {
      torna();
      if (c === 'cita') document.execCommand('formatBlock', false, getSelection().anchorNode?.parentElement?.closest('blockquote:not([type=cite])') ? 'div' : 'blockquote');
      else if (c === 'link' && getSelection().isCollapsed) { const a = document.createElement('a'); a.href = v; a.textContent = v; document.execCommand('insertHTML', false, a.outerHTML); }
      else document.execCommand(c === 'link' ? 'createLink' : c, false, v ?? null);
      cambiato();
    },
    // Changed by hand, it stays.
    firma(h) { const f = firma(); if (f ? f.innerHTML !== firma0 : firma0 !== null) return; if (f) f.replaceWith(pezzo(h)); else if (h) sopra(pezzo(h)); firma0 = firma()?.innerHTML ?? null; cambiato(); },
    metti(h) { sopra(pezzo(h)); cambiato(); },
    togliLink(u) { for (const a of [...corpo().querySelectorAll('a')]) if (a.getAttribute('href') === u) (a.closest('[data-file]') ?? a).remove(); cambiato(); },
  };
  const pronto = () => {
    const b = corpo(); b.contentEditable = 'true'; b.spellcheck = true; b.style.cssText = 'outline:none;min-height:85vh';
    firma0 = firma()?.innerHTML ?? null;
    document.execCommand('defaultParagraphSeparator', false, 'p');
    b.addEventListener('input', cambiato);
    document.addEventListener('selectionchange', scelta);
    // Our own look must not go away with the message: the style is on the body, and only what is inside it is sent.
    b.addEventListener('paste', (e) => {
      const f = [...(e.clipboardData?.files ?? [])].filter((x) => x.type.startsWith('image/'));
      if (!f.length || e.clipboardData.types.includes('text/html')) return;
      e.preventDefault();
      for (const x of f) { const r = new FileReader(); r.onload = () => { document.execCommand('insertHTML', false, `<img src="${r.result}">`); cambiato(); }; r.readAsDataURL(x); }
    });
    b.addEventListener('click', (e) => { if (e.target.closest?.('a')) e.preventDefault(); });
    addEventListener('keydown', (e) => {
      const c = e.ctrlKey && !e.altKey, k = e.key.toLowerCase();
      const q = c && k === 'enter' ? 'invia' : c && k === 's' ? 'bozza' : c && k === 'k' ? 'link' : k === 'escape' ? 'chiudi' : k === 'f5' || (c && (k === 'r' || k === 'p')) ? 'niente' : '';
      if (!q) return;
      e.preventDefault(); if (q !== 'niente') di('tasto', q);
    }, true);
    di('pronto', ora());
  };
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', pronto); else pronto();
})();
