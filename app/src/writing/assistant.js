// Made from `writing/assistant.ts` of posta-webui by `packaging/from_site.py`: changed there, not here (see CLAUDE.md).
const Assistant = (() => {
const tr = (t) => window.postaWords?.[t[0]] ?? t[0];
const escapeHtml = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
/** Where one's own text ends: the links to big files, the signature, or the quote with the line that introduces it. */
function edge(editor) {
    const quote = editor.querySelector(':scope > blockquote[type="cite"]');
    const ours = '[data-file], .posta-firma, [data-firma]';
    return [...editor.children].find((x) => x.matches(ours) || x.querySelector(ours)) ?? (quote && (quote.previousElementSibling ?? quote));
}
function mine(editor) {
    const end = edge(editor);
    const all = [...editor.childNodes];
    return end ? all.slice(0, all.indexOf(end)) : all;
}
/** What was written so far, as plain text: neither the signature nor other people's words. */
function writtenSoFar(editor) {
    return mine(editor)
        .map((n) => {
            const c = n.cloneNode(true);
            if (c instanceof Element) c.querySelectorAll('br').forEach((b) => b.replaceWith('\n'));
            return c.nodeName === 'BR' ? '' : (c.textContent ?? '');
        })
        .join('\n')
        .replace(/\n{3,}/g, '\n\n')
        .trim();
}
/** Plain text in place of one's own; pictures go under it, the signature and the quote stay where they are. */
function putText(editor, text) {
    const end = edge(editor);
    const old = mine(editor);
    const pictures = old.flatMap((n) => (n instanceof HTMLImageElement ? [n] : n instanceof Element ? [...n.querySelectorAll('img')] : []));
    const box = editor.ownerDocument.createElement('div');
    box.innerHTML = text.trim().split(/\n{2,}/).map((p) => `<p>${escapeHtml(p).replace(/\n/g, '<br>')}</p>`).join('');
    for (const i of pictures) {
        const p = editor.ownerDocument.createElement('p');
        p.append(i);
        box.append(p);
    }
    for (const n of old) n.remove();
    for (const n of [...box.childNodes]) editor.insertBefore(n, end);
}
return { writtenSoFar, putText };
})();
