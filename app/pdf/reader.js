// Reads an attached PDF inside Posta, as the site does (web/src/components/PdfReader.tsx, pdfDocument.ts, pdfZoom.ts). This page lives in
// a web view of its own, apart from the message. The programs a PDF may contain are never run, and nothing is asked of the network.
import { getDocument, GlobalWorkerOptions, TextLayer } from './lib/pdf.min.mjs';

const say = (t, more = {}) => window.ipc.postMessage(JSON.stringify({ t, ...more }));
const at = (u) => new URL(u, location.href).href;
const $ = (id) => document.getElementById(id);
const ZOOM = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4],
  GAP = 12,
  SHARPEST = 12_000_000;
const step = (z, up) => (up ? ZOOM.find((x) => x > z + 0.01) : ZOOM.findLast((x) => x < z - 0.01)) ?? z;
const box = $('pages'),
  info = await (await fetch('info.json')).json(),
  words = info.words;
let pdf = null,
  zoom = 1,
  base = 0,
  sheets = [];

for (const [k, v] of Object.entries(info.colors)) document.documentElement.style.setProperty(`--${k}`, v);
document.documentElement.style.colorScheme = info.dark ? 'dark' : 'light';
document.title = $('name').textContent = $('name').title = info.name;

function button(label, inside, act) {
  const b = document.createElement('button');
  b.title = label;
  b.ariaLabel = label;
  b.onclick = act;
  // The icons are ours, from the program.
  if (inside) b.innerHTML = inside;
  $('tools').append(b);
  return b;
}
const smaller = button(words.smaller, info.icons.smaller, () => enlarge(step(zoom, false)));
const much = button(words.whole, '', () => enlarge(1));
const bigger = button(words.bigger, info.icons.bigger, () => enlarge(step(zoom, true)));
button(words.save, info.icons.save, () => say('save'));
button(words.close, info.icons.close, () => say('close'));

function show(...l) {
  const d = document.createElement('div');
  d.className = 'word';
  d.append(...l);
  box.replaceChildren(d);
  return d;
}
function wait() {
  const s = document.createElement('div');
  s.className = 'spin';
  s.role = 'status';
  s.ariaLabel = words.opening;
  show(s);
}
function buttons() {
  much.textContent = `${Math.round(zoom * 100)}%`;
  much.disabled = !pdf;
  smaller.disabled = !pdf || zoom <= ZOOM[0];
  bigger.disabled = !pdf || zoom >= ZOOM.at(-1);
}
function which() {
  if (!pdf) return;
  const y = box.scrollTop + box.clientHeight / 3;
  let n = 0;
  while (n + 1 < sheets.length && sheets[n + 1].place.offsetTop - box.offsetTop <= y) n++;
  $('where').textContent = words.page.replace('{0}', n + 1).replace('{1}', sheets.length);
}
/** At zoom 1 the first page is as wide as the window, without becoming a poster on a large screen. A wider one gets smaller, instead of sticking out. */
function arrange() {
  if (!pdf) return;
  const room = Math.max(50, box.clientWidth - 2 * GAP);
  base = Math.min(room, 900) / sheets[0].w;
  for (const s of sheets) {
    const scale = Math.min(base, room / s.w) * zoom;
    Object.assign(s.place.style, { width: `${s.w * scale}px`, height: `${s.h * scale}px` });
    if (s.scale !== scale) {
      s.scale = scale;
      if (s.near) later(s);
    }
  }
  buttons();
  which();
}
/** What was in `x`, `y` stays there: the middle, or where the fingers are. */
function enlarge(z, x = box.clientWidth / 2, y = box.clientHeight / 2) {
  z = Math.min(ZOOM.at(-1), Math.max(ZOOM[0], z));
  if (!pdf || z === zoom) return;
  const k = z / zoom,
    top = box.scrollTop,
    left = box.scrollLeft;
  zoom = z;
  arrange();
  box.scrollTop = (top + y) * k - y;
  box.scrollLeft = (left + x) * k - x;
}

/** A moment of calm: zooming quickly must not draw every step. */
function later(s) {
  clearTimeout(s.timer);
  s.timer = setTimeout(() => draw(s).catch(() => {}), 60);
}
async function draw(s) {
  s.stop?.();
  let off = false,
    turn,
    text;
  s.stop = () => {
    off = true;
    turn?.cancel();
    text?.cancel();
  };
  const page = (s.page ??= await pdf.getPage(s.n + 1));
  const real = page.getViewport({ scale: 1 });
  // On its first look, a page says how big it really is.
  if (Math.abs(real.width - s.w) > 0.5 || Math.abs(real.height - s.h) > 0.5) {
    s.w = real.width;
    s.h = real.height;
    arrange();
  }
  if (off) return;
  const scale = s.scale,
    view = page.getViewport({ scale }),
    canvas = document.createElement('canvas');
  const d = Math.min(
    Math.max(1, devicePixelRatio || 1),
    3,
    Math.sqrt(SHARPEST / Math.max(1, view.width * view.height)),
  );
  canvas.width = Math.max(1, Math.floor(view.width * d));
  canvas.height = Math.max(1, Math.floor(view.height * d));
  turn = page.render({ canvas, viewport: view, transform: d === 1 ? undefined : [d, 0, 0, d, 0, 0] });
  await turn.promise;
  if (off) return;
  const lines = document.createElement('div'),
    links = document.createElement('div');
  lines.className = 'textLayer';
  links.className = 'links';
  // What was there, at another size, stays until the new one is ready.
  s.place.replaceChildren(canvas, lines, links);
  say('drawn', { n: s.n + 1 });
  s.place.style.setProperty('--total-scale-factor', String(scale));
  text = new TextLayer({ textContentSource: page.streamTextContent(), container: lines, viewport: view });
  await text.render();
  for (const a of await page.getAnnotations()) {
    if (off) return;
    if (a.subtype !== 'Link' || !(a.url || a.dest)) continue;
    const [x1, y1] = view.convertToViewportPoint(a.rect[0], a.rect[1]),
      [x2, y2] = view.convertToViewportPoint(a.rect[2], a.rect[3]);
    const l = document.createElement('a');
    Object.assign(l.style, {
      left: `${Math.min(x1, x2)}px`,
      top: `${Math.min(y1, y2)}px`,
      width: `${Math.abs(x2 - x1)}px`,
      height: `${Math.abs(y2 - y1)}px`,
    });
    l.href = '#';
    if (a.url) {
      const u = String(a.url);
      if (!/^(https?|mailto):/i.test(u)) continue;
      l.title = u;
      l.onclick = (e) => {
        e.preventDefault();
        say('link', { u });
      };
    } else
      l.onclick = (e) => {
        e.preventDefault();
        go(a.dest).catch(() => {});
      };
    links.append(l);
  }
}
async function go(dest) {
  const l = typeof dest === 'string' ? await pdf.getDestination(dest) : dest;
  const p = Array.isArray(l) ? l[0] : null;
  sheets[typeof p === 'number' ? p : await pdf.getPageIndex(p)]?.place.scrollIntoView({ block: 'start' });
}
/** Drawn when it comes near, forgotten when it goes away, or a long document would fill the memory. */
const nearby = new IntersectionObserver(
  (l) => {
    for (const x of l) {
      const s = sheets[Number(x.target.dataset.n)];
      s.near = x.isIntersecting;
      if (s.near) later(s);
      else {
        clearTimeout(s.timer);
        s.stop?.();
        s.place.replaceChildren();
        s.page?.cleanup();
      }
    }
  },
  { root: box, rootMargin: '100% 0px' },
);

box.addEventListener('scroll', which);
new ResizeObserver(arrange).observe(box);
addEventListener(
  'keydown',
  (e) => {
    const k = e.key.toLowerCase(),
      ctrl = e.ctrlKey || e.metaKey;
    if (k === 'escape') {
      e.preventDefault();
      say('close');
    } else if (ctrl && ['+', '=', '-', '0'].includes(k)) {
      e.preventDefault();
      enlarge(k === '0' ? 1 : step(zoom, k !== '-'));
    } else if (ctrl && k === 's') {
      e.preventDefault();
      say('save');
    }
    // Only the pages in sight are drawn: printing would leave the others white. And a reload would lose the place.
    else if ((ctrl && (k === 'p' || k === 'r')) || k === 'f5') e.preventDefault();
  },
  true,
);
// A pinch on a touchpad arrives as a wheel with Ctrl held; a mouse wheel moves by much bigger steps.
addEventListener(
  'wheel',
  (e) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    const r = box.getBoundingClientRect();
    enlarge(
      zoom * Math.exp(-Math.max(-25, Math.min(25, e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY)) / 100),
      e.clientX - r.left,
      e.clientY - r.top,
    );
  },
  { passive: false, capture: true },
);
addEventListener('contextmenu', (e) => {
  if (!getSelection()?.toString() && e.target.tagName !== 'INPUT') e.preventDefault();
});

buttons();
wait();
box.focus();
try {
  GlobalWorkerOptions.workerSrc = at('lib/pdf.worker.min.mjs');
  const data = await (await fetch('file')).arrayBuffer();
  const job = getDocument({
    data,
    cMapUrl: at('lib/cmaps/'),
    standardFontDataUrl: at('lib/standard_fonts/'),
    wasmUrl: at('lib/wasm/'),
    useWasm: false,
    enableXfa: false,
  });
  job.onPassword = (tell, why) => {
    const f = document.createElement('form'),
      l = document.createElement('label'),
      i = document.createElement('input'),
      b = document.createElement('button');
    l.textContent = why === 2 ? words.wrong : words.locked;
    l.htmlFor = i.id = 'key';
    i.type = 'password';
    i.autocomplete = 'off';
    b.textContent = words.open;
    f.className = 'word';
    f.append(l, i, b);
    f.onsubmit = (e) => {
      e.preventDefault();
      wait();
      tell(i.value);
    };
    box.replaceChildren(f);
    i.focus();
  };
  const doc = await job.promise,
    first = (await doc.getPage(1)).getViewport({ scale: 1 });
  sheets = Array.from({ length: doc.numPages }, (_, n) => {
    const place = document.createElement('div');
    place.className = 'page';
    place.dataset.n = n;
    place.role = 'group';
    place.ariaLabel = words.page.replace('{0}', n + 1).replace('{1}', doc.numPages);
    return { n, w: first.width, h: first.height, place };
  });
  pdf = doc;
  box.replaceChildren(...sheets.map((s) => s.place));
  arrange();
  for (const s of sheets) nearby.observe(s.place);
  box.focus();
} catch (e) {
  show(words.broken);
  say('broken', { why: String(e?.message ?? e) });
}
