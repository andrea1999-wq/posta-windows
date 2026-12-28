"""Tries src/writing/editor.js in a real browser: python with Playwright, from the root of the repo."""
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

JS = Path("src/writing/formatting.js").read_text() + "\n" + Path("src/writing/editor.js").read_text()
PAGINA = """<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'none'"></head><body>
<p><br></p><div data-firma="">-- <br>Ada</div><p>Il 3, Ida ha scritto:</p><blockquote type="cite"><p>ciao <a href="https://example.com/">qui</a></p><script>window.rotto=1</script></blockquote></body></html>"""

def messaggi(p, tipo): return [json.loads(m)["v"] for m in p.evaluate("window.detti") if json.loads(m)["t"] == tipo]
def testo(p): p.evaluate("posta.leggi(1)"); return messaggi(p, "letto")[-1]["html"]

with sync_playwright() as w:
    b = w.chromium.launch(channel="chrome" if Path("/usr/bin/google-chrome").exists() else None); c = b.new_context(); p = c.new_page()
    c.add_init_script("window.detti=[];window.ipc={postMessage:m=>window.detti.push(m)};" + JS)
    p.route("**/*", lambda r: r.fulfill(body=PAGINA, content_type="text/html"))
    p.goto("http://prova.test/")
    assert len(messaggi(p, "pronto")) == 1 and "data-firma" in messaggi(p, "pronto")[0]
    assert p.evaluate("window.rotto") is None, "gli script della mail non partono"
    p.click("body > p"); p.keyboard.type("Ciao a tutti")
    p.wait_for_timeout(350); assert "Ciao a tutti" in messaggi(p, "html")[-1]
    # A word in bold, then a link on another.
    p.keyboard.press("Control+Shift+ArrowLeft"); p.evaluate("posta.stile('bold')"); assert "<b>tutti</b>" in testo(p), testo(p)
    p.evaluate("posta.stile('link','https://a.b/')"); assert 'href="https://a.b/"' in testo(p)
    p.evaluate("posta.metti('<div data-file=\"\"><a href=\"https://d/1\">x</a> (3 MB)</div>')")
    h = testo(p); assert h.index("data-file") < h.index("data-firma"), h
    p.evaluate("posta.togliLink('https://d/1')"); assert "data-file" not in testo(p)
    p.evaluate("posta.firma('<div data-firma=\"\">-- <br>Ugo</div>')"); h = testo(p); assert "Ugo" in h and "Ada" not in h
    p.evaluate("posta.firma('')"); assert "data-firma" not in testo(p)
    # None at the start of this turn: it goes above the quote. Changed by hand, it stays.
    p.evaluate("posta.firma('<div data-firma=\"\">-- <br>Eva</div>')")
    h = testo(p)
    assert h.index("Eva") < h.index("ha scritto"), h
    p.evaluate("document.querySelector('[data-firma]').append(' mia')"); p.evaluate("posta.firma('')"); assert "Eva" in testo(p)
    # The bar: what it does to the text, and what it shows of it. The rest is tried in the repo of the site.
    p.evaluate("posta.firma('')"); p.evaluate("document.body.innerHTML='<p id=a>ciao mondo</p>'"); p.click("#a")
    p.keyboard.press("Control+A"); p.evaluate("posta.forma('size',[23])"); assert "font-size: 23px" in testo(p), testo(p)
    p.evaluate("posta.forma('font',['Georgia'])"); v = messaggi(p, "aspetto")[-1]; assert (v["size"], v["font"]) == (23, "Georgia"), v
    p.evaluate("posta.pannello(7,1,0,'<div class=z><div class=\"m top\"><button data-id=x>x</button></div></div>')"); p.evaluate("posta.scegli('x')")
    p.evaluate("posta.forma('color',['#d32f2f'])"); assert "rgb(211, 47, 47)" in testo(p), "dopo un menu la selezione resta"
    p.keyboard.press("End"); p.evaluate("posta.forma('table',[2,2])"); assert testo(p).count("<td") == 4 and messaggi(p, "aspetto")[-1]["table"]
    for _ in range(4): p.keyboard.press("Tab")
    assert testo(p).count("<td") == 6, "Tab dopo l'ultima cella aggiunge una riga"
    p.evaluate("posta.forma('insertImage',['data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7'])"); p.wait_for_timeout(200)
    p.evaluate("document.querySelector('img').click()"); assert messaggi(p, "foto") == [1]
    p.evaluate("posta.forma('resize',[250])"); assert 'width="250"' in testo(p), testo(p)
    p.keyboard.press("Control+Enter"); p.keyboard.press("Escape"); assert messaggi(p, "tasto") == ["invia", "chiudi"]
    b.close()
print("editore: tutto bene")
