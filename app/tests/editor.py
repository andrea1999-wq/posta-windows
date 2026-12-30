"""Tries src/writing/editor.js in a real browser: python with Playwright, from the root of the repo."""
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

JS = "\n".join(Path(f"src/writing/{x}.js").read_text() for x in ("formatting", "pictures", "signatures", "signature_panels", "assistant", "editor"))
CSS = Path("src/writing/pictures.css").read_text()
PAGINA = """<!doctype html><html><head><meta charset="utf-8"><style>""" + CSS + """</style><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'none'"></head><body>
<p><br></p><div class="posta-firma">-- <br>Ada</div><p>Il 3, Ida ha scritto:</p><blockquote type="cite"><p>ciao <a href="https://example.com/">qui</a></p><script>window.rotto=1</script></blockquote></body></html>"""

def messaggi(p, tipo): return [json.loads(m)["v"] for m in p.evaluate("window.detti") if json.loads(m)["t"] == tipo]
def testo(p): p.evaluate("posta.leggi(1)"); return messaggi(p, "letto")[-1]["html"]

with sync_playwright() as w:
    b = w.chromium.launch(channel="chrome" if Path("/usr/bin/google-chrome").exists() else None); c = b.new_context(); p = c.new_page()
    c.add_init_script("window.detti=[];window.ipc={postMessage:m=>window.detti.push(m)};" + JS)
    p.route("**/*", lambda r: r.fulfill(body=PAGINA, content_type="text/html"))
    p.goto("http://prova.test/")
    assert len(messaggi(p, "pronto")) == 1 and "posta-firma" in messaggi(p, "pronto")[0]
    assert p.evaluate("window.rotto") is None, "gli script della mail non partono"
    p.click("body > p"); p.keyboard.type("Ciao a tutti")
    p.wait_for_timeout(350); assert "Ciao a tutti" in messaggi(p, "html")[-1]
    # A word in bold, then a link on another.
    p.keyboard.press("Control+Shift+ArrowLeft"); p.evaluate("posta.stile('bold')"); assert "<b>tutti</b>" in testo(p), testo(p)
    p.evaluate("posta.stile('link','https://a.b/')"); assert 'href="https://a.b/"' in testo(p)
    p.evaluate("posta.metti('<div data-file=\"\"><a href=\"https://d/1\">x</a> (3 MB)</div>')")
    h = testo(p); assert h.index("data-file") < h.index("posta-firma"), h
    p.evaluate("posta.togliLink('https://d/1')"); assert "data-file" not in testo(p)
    p.evaluate("posta.firma('<div class=\"posta-firma\">-- <br>Ugo</div>')"); h = testo(p); assert "Ugo" in h and "Ada" not in h
    p.evaluate("posta.firma('')"); assert "posta-firma" not in testo(p)
    # None at the start of this turn: it goes above the quote. Changed by hand, it stays.
    p.evaluate("posta.firma('<div class=\"posta-firma\">-- <br>Eva</div>')")
    h = testo(p)
    assert h.index("Eva") < h.index("ha scritto"), h
    p.evaluate("document.querySelector('.posta-firma').append(' mia')"); p.evaluate("posta.firma('')"); assert "Eva" in testo(p)
    # The bar: what it does to the text, and what it shows of it. The rest is tried in the repo of the site.
    p.evaluate("posta.firma('')"); p.evaluate("document.body.innerHTML='<p id=a>ciao mondo</p>'"); p.click("#a")
    p.keyboard.press("Control+A"); p.evaluate("posta.forma('size',[23])"); assert "font-size: 23px" in testo(p), testo(p)
    p.evaluate("posta.forma('font',['Georgia'])"); v = messaggi(p, "aspetto")[-1]; assert (v["size"], v["font"]) == (23, "Georgia"), v
    p.evaluate("posta.pannello(7,1,0,'<div class=z><div class=\"m top\"><button data-id=x>x</button></div></div>')"); p.evaluate("posta.scegli('x')")
    p.evaluate("posta.forma('color',['#d32f2f'])"); assert "rgb(211, 47, 47)" in testo(p), "dopo un menu la selezione resta"
    p.keyboard.press("End"); p.evaluate("posta.forma('table',[2,2])"); assert testo(p).count("<td") == 4 and messaggi(p, "aspetto")[-1]["table"]
    for _ in range(4): p.keyboard.press("Tab")
    assert testo(p).count("<td") == 6, "Tab dopo l'ultima cella aggiunge una riga"
    # A picture: its frame, a corner pulled, where it stands, and moving it. The rest is tried in the repo of the site.
    FOTO = "(() => { const c = document.createElement('canvas'); c.width = 300; c.height = 150; c.getContext('2d').fillRect(0, 0, 300, 150); return c.toDataURL('image/png'); })()"
    p.evaluate("document.body.innerHTML='<p id=a>uno</p><p id=b>due</p>'"); p.click("#a"); p.keyboard.press("End")
    p.evaluate(f"posta.immagine({FOTO}, 200, 120)"); p.wait_for_timeout(300)
    v = messaggi(p, "aspetto")[-1]; assert (v["image"], v["place"]) == (120, "left"), v
    assert p.evaluate("document.querySelector('img').naturalWidth") == 200 and "picture-frame" not in testo(p)
    p.evaluate("posta.posto('center')"); assert messaggi(p, "aspetto")[-1]["place"] == "center"
    p.evaluate("posta.posto('left')"); p.evaluate("scrollTo(0, 0)")
    r = p.locator("img").bounding_box(); f = p.locator(".picture-frame").bounding_box(); assert abs(r["x"] - f["x"]) < 4 and abs(r["y"] - f["y"]) < 4, (r, f)
    x, y = r["x"] + r["width"], r["y"] + r["height"]; p.mouse.move(x, y); p.mouse.down(); p.mouse.move(x + 40, y + 10, steps=4); p.mouse.up()
    assert 'width="160"' in testo(p), testo(p)
    r = p.locator("img").bounding_box(); g = p.locator("#b").bounding_box()
    p.mouse.move(r["x"] + 20, r["y"] + 20); p.mouse.down(); p.mouse.move(g["x"] + 5, g["y"] + g["height"] - 2, steps=6); p.mouse.up()
    h = testo(p); assert h.index("due") < h.index("<img"), h
    p.evaluate("posta.descrizione('Un <gatto>')"); assert 'alt="Un &lt;gatto&gt;"' in testo(p) or 'alt="Un <gatto>"' in testo(p)
    p.evaluate("posta.togliFoto()"); assert "<img" not in testo(p)
    # The panels of a signature. In the shadow of the page, which the locators of Playwright see through.
    GUSCIO = "'<div class=\"z q\"><div class=\"x wide\"><div class=\"in\"></div><button data-id=\"\">Chiudi</button></div></div>'"
    D = "{design: {}, name: 'Ada', email: 'ada@example.com', templates: [{id: 't', name: 'Mio', html: '<b>modello</b>', design: null}], widest: 800}"
    p.evaluate("document.body.innerHTML='<div><br></div>'"); p.evaluate(f"posta.disegno(8, 1, {GUSCIO}, 'layout', {D})")
    p.fill("posta-pannello input[title='Ruolo']", "Direttrice"); p.locator("posta-pannello .card", has_text="Con una riga colorata").click()
    h = testo(p); assert "Direttrice" in h and "mailto:ada@example.com" in h and "border-left" in h, h
    d = messaggi(p, "disegno")[-1]; assert (d["details"]["role"], d["style"]["layout"]) == ("Direttrice", "bar") and messaggi(p, "scelto")[-1]["n"] == 8
    p.evaluate(f"posta.disegno(9, 1, {GUSCIO}, 'social', {D})"); p.select_option("posta-pannello select[title='Aggiungi un’icona']", "instagram")
    p.fill("posta-pannello .link input", "@ada"); p.locator("posta-pannello button", has_text="Metti nella firma").click()
    h = testo(p); assert "https://instagram.com/ada" in h and "Direttrice" in h and "data:image/png" in h, h
    # What is written isn't thrown away without asking.
    p.evaluate(f"posta.disegno(10, 1, {GUSCIO}, 'layout', {D})"); p.locator("posta-pannello .card", has_text="Mio").click(); assert "Direttrice" in testo(p)
    p.locator("posta-pannello button", has_text="Sostituisci").click(); assert "modello" in testo(p) and "Direttrice" not in testo(p)
    p.evaluate(f"posta.disegno(11, 1, {GUSCIO}, 'layout', {D})"); p.keyboard.press("Escape"); assert messaggi(p, "scelto")[-1] == {"n": 11, "id": "", "v": {}}, messaggi(p, "scelto")[-1]
    p.keyboard.press("Control+Enter"); p.keyboard.press("Escape"); assert messaggi(p, "tasto") == ["invia", "chiudi"]
    # For the assistant: only one's own words, and what it proposes takes their place. Links to big files, signature and quote stay.
    p.evaluate("""document.body.innerHTML='<p>uno</p><p>due<br>tre <img src="data:image/gif;base64,R0lGODlhAQABAAAAACw="></p><div data-file=""><a href="https://d/1">x</a></div><div class="posta-firma">Ada</div><p>Il 3:</p><blockquote type="cite"><p>altri</p></blockquote>'""")
    p.evaluate("posta.mio()"); assert messaggi(p, "mio")[-1] == "uno\ndue\ntre", messaggi(p, "mio")
    p.evaluate("posta.riscrivi('Ciao <b>\\nriga\\n\\nfine')"); h = testo(p)
    assert "<p>Ciao &lt;b&gt;<br>riga</p><p>fine</p>" in h and "uno" not in h and "<img" in h and h.index("fine") < h.index("<img") < h.index("https://d/1") < h.index("Ada") < h.index("altri"), h
    p.evaluate("document.body.innerHTML='<p>Solo</p>'"); p.evaluate("posta.riscrivi('Nuovo')"); assert testo(p) == "<p>Nuovo</p>", testo(p)
    # Straight in, only if one didn't go on writing; and back, asking first if it was changed after.
    p.evaluate("document.body.innerHTML='<p>Mio</p>'"); p.evaluate("posta.riscriviSe('Suo', 'Altro')"); assert messaggi(p, "riscritto")[-1] is False and testo(p) == "<p>Mio</p>"
    p.evaluate("posta.riscriviSe('Suo', 'Mio')"); assert messaggi(p, "riscritto")[-1] is True and testo(p) == "<p>Suo</p>", testo(p)
    p.evaluate("posta.rimetti()"); assert testo(p) == "<p>Mio</p>" and not messaggi(p, "rimettere"); p.evaluate("posta.rimetti()"); assert testo(p) == "<p>Mio</p>"
    p.evaluate("posta.riscriviSe('Suo', 'Mio')"); p.evaluate("document.body.append('!')"); p.evaluate("posta.rimetti()"); assert len(messaggi(p, "rimettere")) == 1 and "Suo" in testo(p)
    p.evaluate("posta.rimetti(true)"); assert testo(p) == "<p>Mio</p>"
    # A ready-made reply: in place of the empty line, then where one is writing, never in the signature or in the quote.
    p.evaluate("document.body.innerHTML='<p><br></p><div class=\"posta-firma\">Ada</div><blockquote type=\"cite\"><p>altri</p></blockquote>'"); p.evaluate("posta.pronta('<div>Pronta</div>')")
    h = testo(p); assert h.startswith("<div>Pronta</div><div class=\"posta-firma\">Ada</div>") and "altri" in h, h
    p.evaluate("document.body.innerHTML='<p>uno</p><p>due</p><div class=\"posta-firma\">Ada</div>'"); p.evaluate("getSelection().collapse(document.body.firstChild.firstChild, 2)"); p.evaluate("posta.pronta('<div>Pronta</div>')")
    h = testo(p); assert "<p>uno</p><div>Pronta</div><p>due</p>" in h, h
    b.close()
print("editore: tutto bene")
