// I testi delle finestre nella lingua giusta: il programma li mette qui prima di caricare la pagina (src/lingua.rs).
const { lingua, testi } = window.POSTA_TESTI ?? { lingua: 'it', testi: {} };
const tr = (k) => testi[k] ?? k;
document.documentElement.lang = lingua;
for (const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); w.nextNode();) {
  const t = testi[w.currentNode.data.trim()];
  if (t) w.currentNode.data = t;
}
