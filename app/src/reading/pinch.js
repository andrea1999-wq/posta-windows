// Two fingers, on the screen or on the touchpad, enlarge the message and nothing else: header, buttons and window stay as they are.
// As web/src/pinch.ts. It's ours: the page's own policy still forbids any script to the message.
(() => {
  const MIN = 0.5,
    MAX = 4,
    within = (z) => Math.min(MAX, Math.max(MIN, z));
  let zoom = 1,
    touch = null;
  /** The message under our header, and the box it scrolls sideways in. */
  const parts = () => {
    const box = document.querySelector('posta-header')?.nextElementSibling;
    return box?.firstElementChild ? [box, box.firstElementChild] : null;
  };
  function put(z, x, y) {
    const p = parts();
    z = within(z);
    if (!p || z === zoom) return;
    const [box, mail] = p,
      base = Number(mail.dataset.zoom) || 1;
    // As wide as it was: it grows like under a lens, instead of wrapping again with the pictures as small as before.
    if (zoom === 1) mail.style.setProperty('width', box.clientWidth / base + 'px', 'important');
    if (z === 1) mail.style.removeProperty('width');
    const r = mail.getBoundingClientRect(),
      k = z / zoom,
      dx = x - r.left,
      dy = Math.max(0, y - r.top);
    zoom = z;
    mail.style.setProperty('zoom', String(base * z), 'important');
    // What was under the fingers stays there.
    box.scrollLeft += dx * (k - 1);
    scrollBy(0, dy * (k - 1));
  }
  const apart = (t) => Math.hypot(t[0].clientX - t[1].clientX, t[0].clientY - t[1].clientY);
  const o = { passive: false, capture: true };
  // A pinch on a touchpad arrives as a wheel with Ctrl held; a mouse wheel moves by much bigger steps.
  addEventListener(
    'wheel',
    (e) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      put(
        zoom * Math.exp(-Math.max(-25, Math.min(25, e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY)) / 100),
        e.clientX,
        e.clientY,
      );
    },
    o,
  );
  addEventListener(
    'touchstart',
    (e) => {
      touch = e.touches.length === 2 ? { apart: Math.max(1, apart(e.touches)), zoom } : null;
    },
    o,
  );
  addEventListener(
    'touchmove',
    (e) => {
      if (!touch || e.touches.length !== 2) return;
      e.preventDefault();
      const [a, b] = e.touches;
      put((touch.zoom * apart(e.touches)) / touch.apart, (a.clientX + b.clientX) / 2, (a.clientY + b.clientY) / 2);
    },
    o,
  );
  addEventListener(
    'touchend',
    () => {
      touch = null;
    },
    o,
  );
  addEventListener(
    'keydown',
    (e) => {
      if (!e.ctrlKey || e.altKey) return;
      const z = e.key === '+' || e.key === '=' ? zoom * 1.1 : e.key === '-' ? zoom / 1.1 : e.key === '0' ? 1 : null;
      if (z === null) return;
      e.preventDefault();
      put(Math.abs(z - 1) < 0.01 ? 1 : z, innerWidth / 2, innerHeight / 3);
    },
    o,
  );
})();
