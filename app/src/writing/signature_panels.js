// The two panels of a signature, inside the page of the text: one's details with the ready layouts, and the icons of the services.
// As LayoutPanel.tsx and SocialPanel.tsx on the site, without React; what is drawn comes from `signatures.js`.
const SignaturePanels = (() => {
  const {
    DETAILS,
    STYLE,
    FIELDS,
    LAYOUTS,
    SOCIAL,
    NETWORKS,
    drawSignature,
    linkOf,
    networkName,
    socialHtml,
    putSocial,
  } = Signatures;
  const OWN_ICON = 192;
  const tr = (t, ...v) => v.reduce((s, x, i) => s.replace(`{${i}}`, x), window.postaWords?.[t] ?? t);
  const make = (tag, props, ...inside) => {
    const e = Object.assign(document.createElement(tag), props);
    e.append(...inside.filter((x) => x));
    return e;
  };
  const button = (t, onclick, more = '') =>
    make('button', { type: 'button', className: `b ${more}`, onclick }, make('span', { textContent: t }));
  const row = (...l) => make('div', { className: 'row' }, ...l);
  const title = (t) => make('h3', { textContent: t });
  const input = (label, value, onto, props = {}) => {
    const e = make('input', {
      type: 'text',
      value,
      placeholder: label,
      title: label,
      maxLength: 200,
      spellcheck: false,
      ...props,
    });
    e.addEventListener('input', () => onto(e.value));
    return e;
  };
  const number = (label, now, from, to, onto) =>
    make(
      'label',
      { textContent: label },
      input(
        '',
        now,
        (t) => {
          const n = Math.round(Number(t));
          if (t.trim() && n >= from && n <= to) onto(n);
        },
        { type: 'number', min: from, max: to },
      ),
    );
  const select = (label, entries, now, onto) => {
    const e = make('select', { title: label }, ...entries.map(([v, t]) => new Option(t, v)));
    e.value = now;
    e.addEventListener('change', () => onto(e.value));
    return e;
  };
  const colors = (automatic, now, onto) =>
    make(
      'div',
      { className: 'c' },
      ...TINTS.map((c) => {
        const b = make('button', { type: 'button', title: c, onclick: () => onto(c) });
        b.style.background = c;
        return b;
      }),
      input('', now || TINTS[0], onto, { type: 'color', title: tr('Altro…') }),
      button(automatic, () => onto(''), 'small'),
    );
  // Cleaned by the server, or made here from escaped texts.
  const preview = (html) => {
    const e = make('div', { className: 'pre', inert: true });
    e.innerHTML = html;
    return e;
  };

  /** `d`: design, account, templates, widest. `ask`: a picture from the computer. `use`: puts it in the signature, and closes. */
  function layouts(box, d, ask, use) {
    const { design } = d;
    const details = { ...DETAILS, name: d.name, email: d.email, ...design.details };
    const style = { ...STYLE, ...design.style };
    let picture = document.body.querySelector('img:not(.posta-social img)')?.src ?? '';
    const icons = socialHtml({ ...SOCIAL, ...design.social });
    const shown = make('div', { className: 'cards' });
    const card = (name, html, onclick) =>
      make(
        'button',
        { type: 'button', className: 'card', onclick },
        preview(html),
        make('span', { textContent: name }),
      );
    const draw = () =>
      shown.replaceChildren(
        ...Object.entries(LAYOUTS).map(([layout, l]) => {
          const html = drawSignature(details, { ...style, layout }, picture, icons);
          return card(l.name, html, () => use(html, { ...design, details, style: { ...style, layout } }));
        }),
      );
    const photo = row();
    const drawPhoto = () => {
      photo.replaceChildren(
        ...[
          button(picture ? tr('Cambia foto') : tr('Aggiungi foto'), async () => {
            const src = await ask(d.widest);
            if (src) {
              picture = src;
              drawPhoto();
              draw();
            }
          }),
          picture &&
            button(tr('Togli foto'), () => {
              picture = '';
              drawPhoto();
              draw();
            }),
          picture &&
            number(tr('Larghezza della foto'), style.photo, 16, 600, (n) => {
              style.photo = n;
              draw();
            }),
        ].filter((x) => x),
      );
    };
    drawPhoto();
    draw();
    box.append(
      ...[
        d.templates.length && title(tr('I tuoi modelli')),
        d.templates.length &&
          make(
            'div',
            { className: 'cards' },
            ...d.templates.map((t) => card(t.name, t.html, () => use(t.html, t.design ?? {}))),
          ),
        title(tr('I tuoi dati')),
        make(
          'div',
          { className: 'two' },
          ...FIELDS.map(([k, label]) =>
            input(k === 'greeting' ? tr('Saluto, per esempio “Cordiali saluti”') : label, details[k], (t) => {
              details[k] = t;
              draw();
            }),
          ),
        ),
        photo,
        title(tr('Aspetto')),
        row(
          select(
            tr('Carattere'),
            [['', tr('Carattere normale')], ...Object.keys(FONTS).map((f) => [f, f])],
            style.font,
            (f) => {
              style.font = f;
              draw();
            },
          ),
          number(tr('Grandezza del testo'), style.size, 8, 40, (n) => {
            style.size = n;
            draw();
          }),
        ),
        colors(tr('Automatico'), style.color, (c) => {
          style.color = c || STYLE.color;
          draw();
        }),
        title(tr('Scegli la disposizione')),
        shown,
        make('p', {
          textContent: tr('Premine una per metterla nella firma: poi cambi tutto quello che vuoi, a mano.'),
        }),
      ].filter((x) => x),
    );
  }

  function social(box, d, ask, use) {
    const set = structuredClone({ ...SOCIAL, ...d.design.social });
    const links = make('div', {}),
      shown = make('div', {});
    const show = () => shown.replaceChildren(...[socialHtml(set)].filter((h) => h).map(preview));
    const small = (t, hint, disabled, onclick) =>
      make('button', {
        type: 'button',
        className: 'small',
        textContent: t,
        title: hint,
        ariaLabel: hint,
        disabled,
        onclick,
      });
    const draw = () => {
      links.replaceChildren(
        ...set.links.map((l, n) => {
          const move = (by) => () => {
            set.links.splice(n + by, 0, ...set.links.splice(n, 1));
            draw();
          };
          const hint =
            l.kind === 'phone' || l.kind === 'whatsapp'
              ? tr('Numero con il prefisso, per esempio +39')
              : NETWORKS[l.kind] && !NETWORKS[l.kind].line
                ? tr('Nome utente o indirizzo')
                : tr('Indirizzo§web');
          const to = input(
            hint,
            l.to,
            (t) => {
              l.to = t;
              to.classList.toggle('no', !!t.trim() && !linkOf(l));
              show();
            },
            { maxLength: 500 },
          );
          return make(
            'div',
            { className: 'link' },
            make('b', { textContent: networkName(l.kind) }),
            row(
              to,
              input(
                tr('Nome che si legge'),
                l.title ?? '',
                (t) => {
                  l.title = t;
                  show();
                },
                { maxLength: 60 },
              ),
              l.kind === 'own' &&
                button(
                  l.icon ? tr('Cambia icona') : tr('Scegli icona'),
                  async () => {
                    const src = await ask(OWN_ICON);
                    if (src) {
                      l.icon = src;
                      draw();
                    }
                  },
                  'small',
                ),
              small('↑', tr('Sposta prima'), n === 0, move(-1)),
              small('↓', tr('Sposta dopo'), n === set.links.length - 1, move(1)),
              small('×', tr('Togli'), false, () => {
                set.links.splice(n, 1);
                draw();
              }),
            ),
          );
        }),
      );
      show();
    };
    const add = select(
      tr('Aggiungi un’icona'),
      [['', tr('Aggiungi un’icona')], ...[...Object.keys(NETWORKS), 'own'].map((k) => [k, networkName(k)])],
      '',
      (kind) => {
        add.value = '';
        if (kind) {
          set.links.push({ kind, to: '' });
          draw();
        }
      },
    );
    draw();
    box.append(
      links,
      add,
      title(tr('Aspetto')),
      row(
        select(
          tr('Forma delle icone'),
          [
            ['circle', tr('Tonde')],
            ['square', tr('Quadrate')],
            ['plain', tr('Solo il simbolo')],
          ],
          set.shape,
          (x) => {
            set.shape = x;
            show();
          },
        ),
        number(tr('Grandezza'), set.size, 12, 96, (n) => {
          set.size = n;
          show();
        }),
        number(tr('Distanza'), set.gap, 0, 60, (n) => {
          set.gap = n;
          show();
        }),
      ),
      colors(tr('Di ognuno il suo'), set.color, (c) => {
        set.color = c;
        show();
      }),
      shown,
      button(tr('Metti nella firma'), () => use(socialHtml(set), { ...d.design, social: set }), 'first'),
    );
  }

  /** Before throwing away what is written. */
  const sure = (box) =>
    new Promise((ok) => {
      const q = make(
        'div',
        { className: 'sure' },
        title(tr('Sostituire quello che c’è nella firma?')),
        row(
          button(tr('Sostituisci'), () => ok(true), 'first'),
          button(tr('Annulla'), () => {
            q.remove();
            ok(false);
          }),
        ),
      );
      box.prepend(q);
      q.scrollIntoView();
      q.querySelector('button').focus();
    });
  /** `kind`: layout or social. `done` gets the new design. */
  return (kind, box, d, ask, done) => {
    const body = document.body;
    if (kind === 'social')
      return social(box, d, ask, (html, design) => {
        putSocial(body, html);
        done(design);
      });
    layouts(box, d, ask, async (html, design) => {
      if ((body.textContent.trim() || body.querySelector('img')) && !(await sure(box))) return;
      body.innerHTML = html;
      done(design);
    });
  };
})();
