// The text being written. The page forbids every script (its CSP): this one is added by the program, not by the message.
(() => {
  if (window.top !== window || window.posta) return;
  const say = (t, v) => window.ipc.postMessage(JSON.stringify({ t, v: v ?? '' }));
  let first = null,
    timer = 0,
    F = null,
    R = null,
    seen = '',
    picture = null,
    given = null;
  const body = () => document.body;
  const now = () => body().innerHTML;
  const changed = () => {
    clearTimeout(timer);
    timer = setTimeout(() => say('html', now()), 250);
  };
  const signature = () => body().querySelector('.posta-firma,[data-firma]');
  // Where the cursor is and how the text there looks, for the bar. Elsewhere, as in a question, the bar stays as it was.
  const look = () => {
    const l = F.look();
    if (!l) return;
    F.remember();
    const i = F.image();
    l.place = i ? Pictures.placeOf(body(), i) : '';
    l.alt = i?.alt ?? '';
    const t = JSON.stringify(l);
    if (t !== seen) {
      seen = t;
      say('aspetto', l);
    }
  };
  // The browser says a selection has moved a moment later: a command right after it takes the new one all the same.
  const back = () => {
    if (F.look()) F.remember();
    F.restore();
  };
  // Above the signature, or above the message quoted, or at the end.
  const above = (x) => {
    const c = signature() ?? body().querySelector('blockquote[type=cite]')?.previousElementSibling ?? null;
    if (c && c.parentNode) c.parentNode.insertBefore(x, c);
    else body().append(x);
  };
  const piece = (h) => {
    const t = document.createElement('template');
    t.innerHTML = h;
    return t.content;
  };
  // A menu or a question drawn over the text (src/panel.rs). Outside the body: it never ends up in the message.
  let panel = null;
  const answer = (id) => {
    if (!panel) return;
    picture = null;
    const v = {};
    for (const i of panel.r.querySelectorAll('input[name]')) v[i.name] = i.value;
    const { n, o } = panel;
    panel = null;
    o.remove();
    say('scelto', { n, id, v });
  };
  const panelKey = (e) => {
    // In the panels of a signature the keys do what they always do.
    if (panel.r.querySelector('.in')) {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      return answer('');
    }
    const l = [...panel.r.querySelectorAll('input,[data-id]')],
      q = l.indexOf(panel.r.activeElement);
    const step =
      e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey) ? 1 : e.key === 'ArrowUp' || e.key === 'Tab' ? -1 : 0;
    // The arrows change a date or a time.
    if (e.key === 'Escape') answer('');
    else if (e.key === 'Enter' && l[q]?.name) answer(panel.r.querySelector('.first')?.dataset.id ?? '');
    else if (step && !(l[q]?.name && l[q].type !== 'text')) l[(q + step + l.length) % l.length]?.focus();
    else return;
    e.preventDefault();
  };
  // Something about the picture chosen, which stays chosen.
  const onPicture = (f) => {
    back();
    const i = F.image();
    if (!i) return;
    f(i);
    if (i.isConnected) F.choose(i);
    R.show();
    changed();
    look();
  };
  // A picture asked of the program: only it can open the files of the computer.
  const askPicture = (most) =>
    new Promise((ok) => {
      picture = ok;
      say('scegliFoto');
    })
      .then((src) => src && Pictures.lighten(src, most))
      .catch(() => {
        say('illeggibile');
        return '';
      });
  window.posta = {
    // `k`: how many pixels of the screen one of the window takes; `x`: where the button is, in those of the window.
    openPanel(n, k, x, h) {
      panel?.o.remove();
      const o = document.createElement('posta-pannello'),
        r = o.attachShadow({ mode: 'open' });
      o.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647';
      r.innerHTML = h;
      const z = k / devicePixelRatio,
        m = r.querySelector('.m');
      r.querySelector('.z').style.zoom = z;
      if (m) m.style.left = `${Math.max(8, Math.min(x, document.documentElement.clientWidth / z - 308))}px`;
      r.addEventListener('click', (e) => {
        const b = e.target.closest('[data-id]');
        if (b) answer(b.dataset.id);
        else if (!e.target.closest('.m,.x')) answer('');
      });
      document.documentElement.append(o);
      panel = { n, o, r };
      r.querySelector('input,[data-id]')?.focus();
    },
    choose(id) {
      answer(id);
    },
    read(n) {
      say('letto', { n, html: now() });
    },
    focus() {
      back();
    },
    // The page of a signature: `kind` is layout or social, `h` the empty panel.
    openDesign(n, k, h, kind, d) {
      this.openPanel(n, k, 0, h);
      SignaturePanels(kind, panel.r.querySelector('.in'), d, askPicture, (design) => {
        clearTimeout(timer);
        say('html', now());
        say('disegno', design);
        answer('fatto');
      });
    },
    pictureChosen(src) {
      picture?.(src);
      picture = null;
    },
    // `most`: no wider than this (0: as it is). `start`: how wide it is seen at first (0: as it comes).
    async insertImage(src, most, start) {
      try {
        src = await Pictures.lighten(src, most);
      } catch {
        return say('illeggibile');
      }
      back();
      const i = await F.insertImage(src);
      if (!i) return;
      if (start && i.naturalWidth > start) F.resize(start, i);
      F.choose(i);
      R.show();
      changed();
      look();
    },
    placePicture(how) {
      onPicture((i) => Pictures.place(body(), i, how));
    },
    describePicture(t) {
      onPicture((i) => {
        i.alt = t;
      });
    },
    removePicture() {
      onPicture((i) => Pictures.removePicture(body(), i));
    },
    // One of the things `Formatting` does, by name.
    async format(c, a) {
      back();
      await F[c](...a);
      changed();
      look();
    },
    style(c, v) {
      back();
      if (c === 'cita')
        document.execCommand(
          'formatBlock',
          false,
          getSelection().anchorNode?.parentElement?.closest('blockquote:not([type=cite]):not([style*="margin"])')
            ? 'div'
            : 'blockquote',
        );
      else if (c === 'link' && getSelection().isCollapsed) {
        const a = document.createElement('a');
        a.href = v;
        a.textContent = v;
        document.execCommand('insertHTML', false, a.outerHTML);
      } else document.execCommand(c === 'link' ? 'createLink' : c, false, v ?? null);
      changed();
      look();
    },
    // Changed by hand, it stays: unless it was chosen (`always`).
    setSignature(h, always) {
      const f = signature();
      if (!always && (f ? f.innerHTML !== first : first !== null)) return;
      if (f) f.replaceWith(piece(h));
      else if (h) above(piece(h));
      first = signature()?.innerHTML ?? null;
      clearTimeout(timer);
      say(always ? 'html' : 'firmata', now());
    },
    insert(h) {
      above(piece(h));
      changed();
    },
    // The text written so far, for the assistant; and what it proposes, in its place.
    writtenSoFar() {
      say('mio', Assistant.writtenSoFar(body()));
    },
    rewrite(t) {
      Assistant.putText(body(), t);
      changed();
      this.focus();
    },
    // The same without asking, unless one went on writing since `was`; and one's own text back, `sure` if it was changed after.
    rewriteIf(t, was) {
      if (Assistant.writtenSoFar(body()) !== was) return say('riscritto', false);
      const b = now();
      this.rewrite(t);
      given = [b, now()];
      say('riscritto', true);
    },
    putBack(sure) {
      if (!given) return;
      if (!sure && now() !== given[1]) return say('rimettere');
      body().innerHTML = given[0];
      given = null;
      changed();
      this.focus();
    },
    // A ready-made reply, where one was writing.
    insertReply(h) {
      back();
      const r = getSelection(),
        l = Assistant.putHtml(body(), h, r.rangeCount && body().contains(r.anchorNode) ? r.getRangeAt(0) : null);
      changed();
      if (l) getSelection().collapse(l, l.childNodes.length);
    },
    removeLink(u) {
      for (const a of [...body().querySelectorAll('a')])
        if (a.getAttribute('href') === u) (a.closest('[data-file]') ?? a).remove();
      changed();
    },
  };
  const ready = () => {
    const b = body();
    b.contentEditable = 'true';
    b.spellcheck = true;
    b.style.cssText = 'outline:none;min-height:85vh';
    first = signature()?.innerHTML ?? null;
    document.execCommand('defaultParagraphSeparator', false, 'p');
    F = new Formatting(b);
    R = new Pictures.PictureFrame(b, F, window.postaWords?.['Trascina per spostare l’immagine'] ?? '');
    b.addEventListener('input', () => {
      F.settle();
      changed();
      if (F.image()) look();
    });
    document.addEventListener('selectionchange', look);
    // Our own look must not go away with the message: the style is on the body, and only what is inside it is sent.
    b.addEventListener('paste', (e) => {
      const f = [...(e.clipboardData?.files ?? [])].filter((x) => x.type.startsWith('image/'));
      if (!f.length || e.clipboardData.types.includes('text/html')) return;
      e.preventDefault();
      for (const x of f) {
        const r = new FileReader();
        r.onload = () => {
          document.execCommand('insertHTML', false, `<img src="${r.result}">`);
          changed();
        };
        r.readAsDataURL(x);
      }
    });
    b.addEventListener('click', (e) => {
      if (e.target.closest?.('a')) e.preventDefault();
      if (e.target.tagName === 'IMG') {
        F.choose(e.target);
        R.show();
        look();
      }
    });
    addEventListener(
      'keydown',
      (e) => {
        if (panel) return panelKey(e);
        if (e.key === 'Tab' && !e.ctrlKey && !e.altKey && F.tab(e.shiftKey)) return e.preventDefault();
        const c = e.ctrlKey && !e.altKey,
          k = e.key.toLowerCase();
        const q =
          c && k === 'enter'
            ? 'invia'
            : c && k === 's'
              ? 'bozza'
              : c && k === 'k'
                ? 'link'
                : k === 'escape'
                  ? 'chiudi'
                  : k === 'f5' || (c && (k === 'r' || k === 'p'))
                    ? 'niente'
                    : '';
        if (!q) return;
        e.preventDefault();
        if (q !== 'niente') say('tasto', q);
      },
      true,
    );
    say('pronto', now());
  };
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', ready);
  else ready();
})();
