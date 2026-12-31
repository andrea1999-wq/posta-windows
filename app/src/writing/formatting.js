// Made from `writing/formatting.ts` of posta-webui by `packaging/from_site.py`: changed there, not here (see CLAUDE.md).
/**
 * What the writing bar does to the text: fonts, sizes, colours, alignment, titles, tables and pictures.
 *
 * It works on any `contentEditable` element and draws nothing. The PC program uses this very file, turned into
 * JavaScript (`src/writing/formatting.js` there), so a message comes out the same from both.
 *
 * The browser's own commands do the work, so Ctrl+Z keeps working. What they can't do (a size in pixels, going back
 * to the plain look) is asked with a stand-in value, corrected right after on the elements they made.
 */
/** Only those every computer and phone has, or replaces with a similar one. */
const FONTS = {
    Arial: 'Arial, Helvetica, sans-serif',
    Verdana: 'Verdana, Geneva, sans-serif',
    Tahoma: 'Tahoma, Geneva, sans-serif',
    'Trebuchet MS': '"Trebuchet MS", Helvetica, sans-serif',
    Georgia: 'Georgia, serif',
    'Times New Roman': '"Times New Roman", Times, serif',
    'Courier New': '"Courier New", Courier, monospace',
};
/** The sizes proposed. Any other can be typed, between the two limits. */
const SIZES = [10, 12, 13, 15, 18, 24, 32, 48];
const SMALLEST = 6;
const LARGEST = 120;
/** Readable on white and on black: whoever receives the message may have either. */
const TINTS = [
    '#d32f2f',
    '#e8590c',
    '#b7791f',
    '#2f9e44',
    '#0c8599',
    '#1c7ed6',
    '#7048e8',
    '#d6336c',
    '#868e96',
    '#000000',
];
const MARKERS = ['#fff176', '#ffcc80', '#b2f2bb', '#a5d8ff', '#fcc2d7', '#d0bfff', '#dee2e6'];
const WIDTHS = [200, 400, 600];
/** Under a marker the text is dark in every theme, or white letters would vanish on yellow. */
const INK = 'rgb(32, 33, 36)';
const NO_FONT = 'posta-none';
const NO_COLOR = 'rgb(1, 2, 3)';
const CELL = 'border:1px solid #adb5bd;padding:6px 9px;min-width:40px;vertical-align:top';
/** A size typed by hand, or null if it isn't one. */
function readSize(t) {
    const n = Math.round(Number(t.trim().replace(',', '.')));
    return t.trim() && Number.isFinite(n) ? Math.min(LARGEST, Math.max(SMALLEST, n)) : null;
}
function tableHtml(rows, columns) {
    const cells = `<td style="${CELL}"><br></td>`.repeat(columns);
    return `<table style="border-collapse:collapse;width:100%"><tbody>${`<tr>${cells}</tr>`.repeat(rows)}</tbody></table>`;
}
class Formatting {
    /** The last place of the cursor in the text: the bar takes the keyboard away from it. */
    range = null;
    /** A size chosen with nothing selected: it holds for the next letters. */
    waiting = null;
    root;
    constructor(root) {
        this.root = root;
    }
    get doc() {
        return this.root.ownerDocument;
    }
    run(command, value, css = true) {
        this.doc.execCommand('styleWithCSS', false, String(css));
        this.doc.execCommand(command, false, value);
        // The command may have replaced the elements the old place was in.
        this.remember();
    }
    /** For what changes without a command of the browser: whoever saves the message has to know. */
    changed() {
        this.root.dispatchEvent(new Event('input', { bubbles: true }));
    }
    /** To call when the selection moves. */
    remember() {
        const s = this.doc.getSelection();
        if (s?.rangeCount && this.root.contains(s.anchorNode))
            this.range = s.getRangeAt(0).cloneRange();
    }
    /** The keyboard goes back to the text, where it was. */
    restore() {
        const range = this.range;
        this.root.focus({ preventScroll: true });
        if (!range || !this.root.contains(range.startContainer))
            return;
        const s = this.doc.getSelection();
        s.removeAllRanges();
        s.addRange(range);
    }
    here() {
        const n = this.doc.getSelection()?.focusNode;
        if (!n || !this.root.contains(n))
            return null;
        return n.nodeType === 1 ? n : n.parentElement;
    }
    /** How the text at the cursor looks, or null if the cursor is elsewhere. */
    look() {
        const e = this.here();
        if (!e)
            return null;
        const css = this.doc.defaultView.getComputedStyle(e);
        const first = css.fontFamily.split(',')[0].replace(/["']/g, '').trim().toLowerCase();
        // Only if chosen: a plain text stays "plain" even where the program itself is written in Arial.
        const chosen = css.fontFamily !== this.doc.defaultView.getComputedStyle(this.root).fontFamily;
        const is = (c) => this.doc.queryCommandState(c);
        const title = e.closest('h1, h2');
        const align = css.textAlign.replace('-webkit-', '');
        const image = this.image();
        return {
            font: (chosen && Object.keys(FONTS).find((f) => f.toLowerCase() === first)) || '',
            size: Math.round(parseFloat(css.fontSize)),
            bold: is('bold'),
            italic: is('italic'),
            underline: is('underline'),
            strike: is('strikeThrough'),
            align: align === 'center' || align === 'right' || align === 'justify' ? align : 'left',
            block: title && this.root.contains(title) ? title.tagName.toLowerCase() : 'text',
            table: !!this.cell(),
            image: image && this.width(image),
        };
    }
    // ---- letters ----
    /** One of FONTS, or '' to go back to the plain one. */
    font(name) {
        this.run('fontName', FONTS[name] ?? NO_FONT);
        this.settle();
    }
    /** In pixels; null: the plain one. */
    size(size) {
        this.waiting = { size, old: new WeakSet(this.root.querySelectorAll('font[size="7"]')) };
        // Text already as large as "7" would be left alone: it's made small first.
        this.run('fontSize', '1', false);
        this.run('fontSize', '7', false);
        this.settle();
    }
    /** `#rrggbb`; null: the plain one, which follows the theme of whoever reads. */
    color(color) {
        this.run('foreColor', color ?? NO_COLOR);
        this.settle();
    }
    marker(color) {
        this.run('hiliteColor', color ?? NO_COLOR);
        this.settle();
    }
    /** Puts right what the browser made with the stand-in values. To call at every change of the text too. */
    settle() {
        const w = this.waiting;
        if (w) {
            for (const f of this.root.querySelectorAll('font[size="7"]')) {
                if (w.old.has(f))
                    continue;
                f.removeAttribute('size');
                if (w.size !== null)
                    f.style.fontSize = `${w.size}px`;
                this.waiting = null;
            }
        }
        for (const e of this.root.querySelectorAll(`[style*="${NO_FONT}"], [style*="${NO_COLOR}"], [style*="background-color"]`)) {
            const s = e.style;
            if (s.fontFamily.includes(NO_FONT))
                s.removeProperty('font-family');
            if (s.color === NO_COLOR)
                s.removeProperty('color');
            if (s.backgroundColor === NO_COLOR) {
                s.removeProperty('background-color');
                if (s.color === INK)
                    s.removeProperty('color');
            }
            else if (MARKED.has(s.backgroundColor) && !s.color && this.plain(e))
                s.color = INK;
            if (!e.getAttribute('style'))
                e.removeAttribute('style');
        }
    }
    /** Written in the colour of the theme. */
    plain(e) {
        const w = this.doc.defaultView;
        return w.getComputedStyle(e).color === w.getComputedStyle(this.root).color;
    }
    // ---- lines ----
    align(to) {
        this.run({ left: 'justifyLeft', center: 'justifyCenter', right: 'justifyRight', justify: 'justifyFull' }[to]);
    }
    indent(more) {
        this.run(more ? 'indent' : 'outdent');
    }
    /** Asked twice, a title goes back to being text. */
    block(to) {
        const now = this.look()?.block ?? 'text';
        this.run('formatBlock', to === 'text' || to === now ? 'div' : to);
    }
    line() {
        this.run('insertHorizontalRule');
        this.roomAfter(this.root.querySelector(':scope > hr:last-child'));
    }
    /** Without a line below, one couldn't go on writing after a table or a separator. */
    roomAfter(e) {
        if (!e || e.nextSibling)
            return;
        const p = this.doc.createElement('div');
        p.append(this.doc.createElement('br'));
        e.after(p);
    }
    // ---- tables ----
    /** The cell of the cursor. Those of a message quoted aren't tables to work on: they're how it was laid out. */
    cell() {
        const c = this.here()?.closest('td, th');
        return c && this.root.contains(c) && !c.closest('blockquote[type="cite"]') ? c : null;
    }
    enter(c) {
        if (!c)
            return;
        this.doc.getSelection().collapse(c, 0);
        this.remember();
    }
    table(rows, columns) {
        const old = new Set(this.root.querySelectorAll('table'));
        this.run('insertHTML', tableHtml(rows, columns));
        const t = [...this.root.querySelectorAll('table')].find((x) => !old.has(x));
        if (!t)
            return;
        this.roomAfter(t);
        this.enter(t.rows[0]?.cells[0]);
        this.changed();
    }
    changeTable(what) {
        const c = this.cell();
        const row = c?.closest('tr');
        const t = c?.closest('table');
        if (!c || !row || !t)
            return;
        const n = c.cellIndex;
        const empty = (x) => {
            const y = x.cloneNode(false);
            y.append(this.doc.createElement('br'));
            return y;
        };
        if (what === 'row+') {
            const r = row.cloneNode(false);
            r.append(...[...row.cells].map(empty));
            row.after(r);
            this.enter(r.cells[n]);
        }
        else if (what === 'column+') {
            for (const r of t.rows) {
                const x = r.cells[Math.min(n, r.cells.length - 1)];
                x?.after(empty(x));
            }
            this.enter(row.cells[n + 1]);
        }
        else {
            if (what === 'row-')
                row.remove();
            if (what === 'column-')
                for (const r of [...t.rows])
                    r.cells[n]?.remove();
            const left = [...t.rows].find((r) => r.cells.length);
            if (what === 'table-' || !left) {
                this.roomAfter(t);
                const next = t.nextSibling;
                t.remove();
                this.doc.getSelection().collapse(next, 0);
                this.remember();
            }
            else
                this.enter(left.cells[Math.min(n, left.cells.length - 1)]);
        }
        this.changed();
    }
    /** The Tab key goes from cell to cell, and after the last one adds a row. False: we aren't in a table. */
    tab(back) {
        const c = this.cell();
        const t = c?.closest('table');
        if (!c || !t)
            return false;
        const all = [...t.rows].flatMap((r) => [...r.cells]);
        const next = all[all.indexOf(c) + (back ? -1 : 1)];
        if (next)
            this.enter(next);
        else if (!back) {
            this.changeTable('row+');
            this.enter(t.rows[t.rows.length - 1]?.cells[0]);
        }
        return true;
    }
    // ---- pictures ----
    /** The picture chosen: the only thing in the selection. */
    image() {
        const s = this.doc.getSelection();
        const r = s?.rangeCount ? s.getRangeAt(0) : null;
        if (!r ||
            r.startContainer !== r.endContainer ||
            r.endOffset !== r.startOffset + 1 ||
            !this.root.contains(r.startContainer))
            return null;
        const n = r.startContainer.childNodes[r.startOffset];
        return n?.nodeName === 'IMG' ? n : null;
    }
    choose(image) {
        const r = this.doc.createRange();
        r.selectNode(image);
        const s = this.doc.getSelection();
        s.removeAllRanges();
        s.addRange(r);
        this.remember();
    }
    width(image) {
        return Math.round(parseFloat(image.style.width) || Number(image.getAttribute('width')) || image.naturalWidth);
    }
    /** `src` is a `data:` address. A large picture starts as wide as a page; it's still sent whole. */
    async insertImage(src) {
        const old = new Set(this.root.querySelectorAll('img'));
        const x = this.doc.createElement('img');
        x.src = src;
        x.alt = '';
        x.style.maxWidth = '100%';
        this.run('insertHTML', x.outerHTML);
        const image = [...this.root.querySelectorAll('img')].find((i) => !old.has(i));
        if (!image)
            return null;
        await image.decode().catch(() => { });
        const page = WIDTHS[WIDTHS.length - 1];
        if (image.naturalWidth > page)
            this.resize(page, image);
        return image;
    }
    /** In pixels; null: as large as it is. The attribute is for Outlook, which doesn't read the style. */
    resize(width, image = this.image()) {
        if (!image)
            return;
        image.removeAttribute('height');
        image.style.height = 'auto';
        image.style.maxWidth = '100%';
        if (width === null) {
            image.style.removeProperty('width');
            image.removeAttribute('width');
        }
        else {
            image.style.width = `${width}px`;
            image.setAttribute('width', String(width));
        }
        this.changed();
    }
}
const rgb = (h) => `rgb(${[1, 3, 5].map((n) => parseInt(h.slice(n, n + 2), 16)).join(', ')})`;
const MARKED = new Set(MARKERS.map(rgb));
