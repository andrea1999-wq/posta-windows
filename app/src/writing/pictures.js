// Made from `writing/pictures.ts`, `writing/photo.ts`, `writing/pictureFrame.ts` of posta-webui by `packaging/from_site.py`: changed there, not here (see CLAUDE.md).
const Pictures = (() => {
/**
 * Where a picture stands in the text: on a line of its own, or with the text around it, and moving it elsewhere.
 *
 * Like `formatting.ts` it knows nothing of React, so the PC program can use it too. A message is text, not a sheet:
 * a picture can stand between two words or two lines, never at a free point, or the other programs would lose it.
 */
const BLOCKS = 'div, p, li, td, th, h1, h2, h3, h4, blockquote, center';
/** A block can't stand inside these: they are split in two. */
const SPLIT = /^(P|H[1-4])$/;
/** They stay even when empty. */
const FIXED = /^(TD|TH|LI)$/;
const MARGIN = { wrapLeft: '4px 14px 8px 0px', wrapRight: '4px 0px 8px 14px' };
/** What moves: the picture, with its link if that holds nothing else. */
function unit(image) {
    const a = image.closest('a');
    return a && !a.textContent.trim() && a.querySelectorAll('img').length === 1 ? a : image;
}
const things = (e) => e.querySelectorAll('img, table, hr').length;
const empty = (e) => !e.textContent.trim() && !things(e);
function blockOf(root, n) {
    const b = (n.nodeType === 1 ? n : n.parentElement)?.closest(BLOCKS);
    return b && root.contains(b) ? b : root;
}
/** The line that holds only this picture, if there is one. */
function lineOf(root, image) {
    const b = blockOf(root, unit(image).parentElement);
    return b !== root && !b.classList.contains('posta-firma') && !b.textContent.trim() && things(b) === 1 ? b : null;
}
/** Whoever saves the message has to know. */
const changed = (root) => root.dispatchEvent(new Event('input', { bubbles: true }));
function placeOf(root, image) {
    const side = image.style.float || image.getAttribute('align');
    if (side === 'left')
        return 'wrapLeft';
    if (side === 'right')
        return 'wrapRight';
    const at = lineOf(root, image)?.style.textAlign;
    return at === 'center' || at === 'right' ? at : 'left';
}
/** Takes the picture out of the text it stands in. */
function ownLine(root, image) {
    const u = unit(image);
    const b = blockOf(root, u.parentElement);
    const line = root.ownerDocument.createElement('div');
    if (b !== root && SPLIT.test(b.tagName)) {
        const r = root.ownerDocument.createRange();
        r.setStartAfter(u);
        r.setEnd(b, b.childNodes.length);
        const rest = b.cloneNode(false);
        rest.append(r.extractContents());
        b.after(line, rest);
        line.append(u);
        for (const x of [b, rest])
            if (empty(x))
                x.remove();
    }
    else {
        let top = u;
        while (top.parentElement !== b)
            top = top.parentElement;
        top.after(line);
        line.append(u);
        if (top !== u && empty(top))
            top.remove();
    }
    // Or one couldn't go on writing below.
    if (!line.nextSibling)
        line.after(newLine(root));
    return line;
}
function newLine(root) {
    const d = root.ownerDocument.createElement('div');
    d.append(root.ownerDocument.createElement('br'));
    return d;
}
/** The attributes are for Outlook, which doesn't read the style. */
function place(root, image, how) {
    image.style.removeProperty('float');
    image.style.removeProperty('margin');
    image.removeAttribute('align');
    let line = lineOf(root, image);
    if (how === 'wrapLeft' || how === 'wrapRight') {
        const side = how === 'wrapLeft' ? 'left' : 'right';
        image.style.setProperty('float', side);
        image.style.margin = MARGIN[how];
        image.setAttribute('align', side);
        // Alone on its line it would have nothing around: it joins the text below.
        const next = line?.nextElementSibling;
        if (line && next && /^(DIV|P)$/.test(next.tagName) && !next.classList.contains('posta-firma') && !things(next)) {
            next.prepend(unit(image));
            line.remove();
        }
        else if (line)
            alignLine(line, 'left');
    }
    else {
        line ??= ownLine(root, image);
        alignLine(line, how);
    }
    changed(root);
}
function alignLine(line, to) {
    if (to === 'left') {
        line.style.removeProperty('text-align');
        line.removeAttribute('align');
        if (!line.getAttribute('style'))
            line.removeAttribute('style');
    }
    else {
        line.style.textAlign = to;
        line.setAttribute('align', to);
    }
}
/** The place in the text under a point of the screen. */
function caretAt(doc, x, y) {
    const d = doc;
    const p = d.caretPositionFromPoint?.(x, y);
    if (!p)
        return doc.caretRangeFromPoint?.(x, y) ?? null;
    const r = doc.createRange();
    r.setStart(p.offsetNode, p.offset);
    return r;
}
/** Where the picture would go, dropped there. One with its own line goes between two lines, the others between two letters. */
function dropPoint(root, image, x, y) {
    const r = caretAt(root.ownerDocument, x, y);
    if (!r || !root.contains(r.startContainer) || unit(image).contains(r.startContainer))
        return null;
    const n = r.startContainer;
    if (/^(IMG|BR|HR)$/.test(n.nodeName))
        r.setStartBefore(n);
    r.collapse(true);
    const line = lineOf(root, image);
    if (!line || image.style.float)
        return r;
    const b = blockOf(root, r.startContainer);
    if (b === root || FIXED.test(b.tagName) || b === line)
        return r;
    const { top, height } = b.getBoundingClientRect();
    if (y < top + height / 2)
        r.setStartBefore(b);
    else
        r.setStartAfter(b);
    r.collapse(true);
    return r;
}
/** Moves it there, keeping how it stood. */
function moveTo(root, image, to) {
    const how = placeOf(root, image);
    const line = lineOf(root, image);
    to.insertNode(unit(image));
    if (line && empty(line)) {
        if (FIXED.test(line.tagName))
            line.replaceChildren(root.ownerDocument.createElement('br'));
        else
            line.remove();
    }
    root.normalize();
    if (line && !FIXED.test(line.tagName))
        place(root, image, how);
    else
        changed(root);
}
function removePicture(root, image) {
    const line = lineOf(root, image);
    unit(image).remove();
    if (line && empty(line))
        line.replaceChildren(root.ownerDocument.createElement('br'));
    changed(root);
}

/** A picture chosen from the computer, as an address that can stand in the text. */
const readPhoto = (x) => new Promise((ok, no) => {
    const r = new FileReader();
    r.onload = () => ok(r.result);
    r.onerror = () => no(r.error);
    r.readAsDataURL(x);
});
/** No wider than `most` pixels (0: as it is). GIFs stay as they are, or they would stop moving. */
async function lighten(src, most) {
    const image = new Image();
    image.src = src;
    await image.decode();
    if (!most || image.naturalWidth <= most || src.startsWith('data:image/gif'))
        return src;
    const canvas = document.createElement('canvas');
    canvas.width = most;
    canvas.height = Math.max(1, Math.round((image.naturalHeight * most) / image.naturalWidth));
    const pen = canvas.getContext('2d');
    pen.imageSmoothingQuality = 'high';
    pen.drawImage(image, 0, 0, canvas.width, canvas.height);
    // Only a photo can lose what is behind it: a logo keeps its transparent background.
    const small = src.startsWith('data:image/jpeg')
        ? canvas.toDataURL('image/jpeg', 0.88)
        : canvas.toDataURL('image/png');
    return small.length < src.length ? small : src;
}

/** Smaller than this it couldn't be grabbed any more. */
const SMALLEST_PICTURE = 16;
/** Pixels before a press becomes a move: a hand is never still. */
const STILL = 5;
/** How close to the edge the text starts to scroll. */
const EDGE = 40;
/**
 * The frame around the picture chosen: pull a corner to resize it, drag it (or its handle, with a finger) to move it.
 * Without React, so the PC program can use it. It stands next to the text, never inside it.
 */
class PictureFrame {
    host;
    box;
    size;
    mark;
    undo = [];
    image = null;
    busy = false;
    root;
    format;
    constructor(root, format, moveTitle) {
        this.root = root;
        this.format = format;
        this.host = root.parentElement;
        const make = (cls, into) => {
            const e = root.ownerDocument.createElement('span');
            e.className = cls;
            into?.append(e);
            return e;
        };
        this.box = make('picture-frame', this.host);
        this.mark = make('picture-drop', this.host);
        this.size = make('picture-size', this.box);
        this.box.hidden = this.mark.hidden = true;
        for (const corner of ['nw', 'ne', 'sw', 'se']) {
            const h = make(`picture-corner ${corner}`, this.box);
            this.on(h, 'pointerdown', (e) => this.image && this.resizing(e, this.image, corner.endsWith('e') ? 1 : -1));
        }
        const handle = make('picture-move', this.box);
        handle.title = moveTitle;
        this.on(handle, 'pointerdown', (e) => this.image && this.moving(e, this.image, 0));
        // A finger on the picture scrolls the page: it moves with the handle.
        this.on(root, 'pointerdown', (e) => {
            if (e.target instanceof HTMLImageElement && e.pointerType === 'mouse' && e.button === 0)
                this.moving(e, e.target, STILL);
        });
        this.on(root, 'dragstart', (e) => e.target instanceof HTMLImageElement && e.preventDefault());
        const show = () => this.show();
        this.on(root, 'input', show);
        this.on(root, 'load', show, true);
        this.on(root.ownerDocument, 'selectionchange', show);
        const grown = new ResizeObserver(show);
        grown.observe(root);
        this.undo.push(() => grown.disconnect());
    }
    on(where, name, what, capture = false) {
        where.addEventListener(name, what, capture);
        this.undo.push(() => where.removeEventListener(name, what, capture));
    }
    /** The window closes. */
    off() {
        for (const u of this.undo)
            u();
        this.box.remove();
        this.mark.remove();
    }
    /** Puts the frame around the picture chosen, or hides it. */
    show() {
        // While the size is typed the text has no selection: the frame stays where it was.
        const active = this.root.ownerDocument.activeElement;
        if (!this.busy && (active === this.root || !this.image?.isConnected))
            this.image = this.format.image();
        this.box.hidden = !this.image?.isConnected;
        if (!this.image || this.box.hidden)
            return;
        this.at(this.box, this.image.getBoundingClientRect());
        this.size.textContent = `${Math.round(this.image.getBoundingClientRect().width)} px`;
    }
    /** Where the host stands on the screen. In the PC program the text is the whole page, and it's the page that scrolls. */
    seen() {
        const page = this.root.ownerDocument.documentElement;
        return this.host === page ? { left: 0, top: 0, bottom: page.clientHeight } : this.host.getBoundingClientRect();
    }
    at(e, r) {
        const h = this.seen();
        e.style.left = `${r.left - h.left + this.host.scrollLeft}px`;
        e.style.top = `${r.top - h.top + this.host.scrollTop}px`;
        e.style.width = `${r.width}px`;
        e.style.height = `${r.height}px`;
    }
    /** From here on, until the button goes up. Escape gives up. */
    follow(e, move, end) {
        const w = this.root.ownerDocument.defaultView;
        const stop = (done) => {
            w.removeEventListener('pointermove', onMove);
            w.removeEventListener('pointerup', onUp);
            w.removeEventListener('pointercancel', onCancel);
            w.removeEventListener('keydown', onKey, true);
            this.busy = false;
            this.box.classList.remove('busy');
            end(done);
            this.show();
        };
        const onMove = (x) => x.pointerId === e.pointerId && move(x);
        const onUp = (x) => x.pointerId === e.pointerId && stop(true);
        const onCancel = (x) => x.pointerId === e.pointerId && stop(false);
        const onKey = (x) => {
            if (x.key !== 'Escape')
                return;
            // Not also the window being written in.
            x.preventDefault();
            x.stopPropagation();
            stop(false);
        };
        w.addEventListener('pointermove', onMove);
        w.addEventListener('pointerup', onUp);
        w.addEventListener('pointercancel', onCancel);
        w.addEventListener('keydown', onKey, true);
    }
    resizing(e, image, side) {
        e.preventDefault();
        const before = image.getAttribute('style');
        const start = image.getBoundingClientRect().width;
        const css = getComputedStyle(this.root);
        const most = this.root.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight);
        // In the middle it grows on both sides: twice, to stay under the finger.
        const pull = placeOf(this.root, image) === 'center' ? 2 : 1;
        let now = Math.round(start);
        this.busy = true;
        this.box.classList.add('busy');
        this.follow(e, (x) => {
            now = Math.round(Math.min(most, Math.max(SMALLEST_PICTURE, start + (x.clientX - e.clientX) * side * pull)));
            image.style.width = `${now}px`;
            image.style.height = 'auto';
            this.show();
        }, (done) => {
            if (done && now !== Math.round(start))
                this.format.resize(now, image);
            else if (before === null)
                image.removeAttribute('style');
            else
                image.setAttribute('style', before);
            this.format.choose(image);
        });
    }
    moving(e, image, still) {
        e.preventDefault();
        let to = null;
        let gone = false;
        this.follow(e, (x) => {
            if (!gone && Math.hypot(x.clientX - e.clientX, x.clientY - e.clientY) < still)
                return;
            if (!gone) {
                gone = this.busy = true;
                this.image = image;
                this.box.classList.add('busy');
                image.classList.add('picture-moving');
            }
            const h = this.seen();
            if (x.clientY < h.top + EDGE)
                this.host.scrollBy(0, -12);
            else if (x.clientY > h.bottom - EDGE)
                this.host.scrollBy(0, 12);
            to = dropPoint(this.root, image, x.clientX, x.clientY);
            this.show();
            this.point(to);
        }, (done) => {
            image.classList.remove('picture-moving');
            if (!image.classList.length)
                image.removeAttribute('class');
            this.mark.hidden = true;
            if (done && gone && to)
                moveTo(this.root, image, to);
            this.root.focus({ preventScroll: true });
            this.format.choose(image);
        });
    }
    /** A line where the picture would go: upright between two letters, lying between two lines. */
    point(to) {
        this.mark.hidden = !to;
        if (!to)
            return;
        const letter = to.getClientRects()[0];
        if (letter && to.startContainer.nodeType === 3)
            return this.at(this.mark, { left: letter.left - 1, top: letter.top, width: 2, height: letter.height });
        const n = to.startContainer.childNodes;
        const [next, prev] = [n[to.startOffset], n[to.startOffset - 1]];
        const e = next instanceof HTMLElement ? next : prev instanceof HTMLElement ? prev : this.root;
        const r = e.getBoundingClientRect();
        this.at(this.mark, {
            left: r.left,
            top: e === next ? r.top - 1 : r.bottom - 1,
            width: Math.max(r.width, 24),
            height: 2,
        });
    }
}
return { unit, placeOf, place, caretAt, dropPoint, moveTo, removePicture, readPhoto, lighten, PictureFrame };
})();
