"""Tries src/writing/editor.js in a real browser: python with Playwright, from the root of the repo."""
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

JS = Path("src/writing/editor.js").read_text()
PAGINA = """<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'none'"></head><body>
<p><br></p><div data-firma="">-- <br>Ada</div><p>Il 3, Ida ha scritto:</p><blockquote type="cite"><p>ciao <a href="https://example.com/">qui</a></p><script>window.rotto=1</script></blockquote></body></html>"""

def messaggi(p, tipo): return [json.loads(m)["v"] for m in p.evaluate("window.detti") if json.loads(m)["t"] == tipo]
def testo(p): p.evaluate("posta.leggi(1)"); return messaggi(p, "letto")[-1]["html"]

with sync_playwright() as w:
    b = w.chromium.launch(); c = b.new_context(); p = c.new_page()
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
    p.keyboard.press("Control+Enter"); p.keyboard.press("Escape"); assert messaggi(p, "tasto") == ["invia", "chiudi"]
    b.close()
print("editore: tutto bene")
