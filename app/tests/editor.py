"""Tries src/writing/editor.js in a real browser: python with Playwright, from the root of the repo."""

import json
from pathlib import Path
from playwright.sync_api import sync_playwright

JS = "\n".join(
    Path(f"src/writing/{x}.js").read_text()
    for x in ("formatting", "pictures", "signatures", "signature_panels", "assistant", "editor")
)
CSS = Path("src/writing/pictures.css").read_text()
PAGE = (
    """<!doctype html><html><head><meta charset="utf-8"><style>"""
    + CSS
    + """</style><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'none'"></head><body>
<p><br></p><div class="posta-firma">-- <br>Ada</div><p>Il 3, Ida ha scritto:</p><blockquote type="cite"><p>ciao <a href="https://example.com/">qui</a></p><script>window.broken=1</script></blockquote></body></html>"""
)


def messages(p, kind):
    return [json.loads(m)["v"] for m in p.evaluate("window.said") if json.loads(m)["t"] == kind]


def text(p):
    p.evaluate("posta.read(1)")
    return messages(p, "letto")[-1]["html"]


with sync_playwright() as w:
    b = w.chromium.launch(channel="chrome" if Path("/usr/bin/google-chrome").exists() else None)
    c = b.new_context()
    p = c.new_page()
    c.add_init_script("window.said=[];window.ipc={postMessage:m=>window.said.push(m)};" + JS)
    p.route("**/*", lambda r: r.fulfill(body=PAGE, content_type="text/html"))
    p.goto("http://prova.test/")
    assert len(messages(p, "pronto")) == 1 and "posta-firma" in messages(p, "pronto")[0]
    assert p.evaluate("window.broken") is None, "gli script della mail non partono"
    p.click("body > p")
    p.keyboard.type("Ciao a tutti")
    p.wait_for_timeout(350)
    assert "Ciao a tutti" in messages(p, "html")[-1]
    # A word in bold, then a link on another.
    p.keyboard.press("Control+Shift+ArrowLeft")
    p.evaluate("posta.style('bold')")
    assert "<b>tutti</b>" in text(p), text(p)
    p.evaluate("posta.style('link','https://a.b/')")
    assert 'href="https://a.b/"' in text(p)
    p.evaluate("posta.insert('<div data-file=\"\"><a href=\"https://d/1\">x</a> (3 MB)</div>')")
    h = text(p)
    assert h.index("data-file") < h.index("posta-firma"), h
    p.evaluate("posta.removeLink('https://d/1')")
    assert "data-file" not in text(p)
    p.evaluate("posta.setSignature('<div class=\"posta-firma\">-- <br>Ugo</div>')")
    h = text(p)
    assert "Ugo" in h and "Ada" not in h
    p.evaluate("posta.setSignature('')")
    assert "posta-firma" not in text(p)
    # None at the start of this turn: it goes above the quote. Changed by hand, it stays.
    p.evaluate("posta.setSignature('<div class=\"posta-firma\">-- <br>Eva</div>')")
    h = text(p)
    assert h.index("Eva") < h.index("ha scritto"), h
    p.evaluate("document.querySelector('.posta-firma').append(' mia')")
    p.evaluate("posta.setSignature('')")
    assert "Eva" in text(p)
    # The bar: what it does to the text, and what it shows of it. The rest is tried in the repo of the site.
    p.evaluate("posta.setSignature('')")
    p.evaluate("document.body.innerHTML='<p id=a>ciao mondo</p>'")
    p.click("#a")
    p.keyboard.press("Control+A")
    p.evaluate("posta.format('size',[23])")
    assert "font-size: 23px" in text(p), text(p)
    p.evaluate("posta.format('font',['Georgia'])")
    v = messages(p, "aspetto")[-1]
    assert (v["size"], v["font"]) == (23, "Georgia"), v
    p.evaluate("posta.openPanel(7,1,0,'<div class=z><div class=\"m top\"><button data-id=x>x</button></div></div>')")
    p.evaluate("posta.choose('x')")
    p.evaluate("posta.format('color',['#d32f2f'])")
    assert "rgb(211, 47, 47)" in text(p), "dopo un menu la selezione resta"
    p.keyboard.press("End")
    p.evaluate("posta.format('table',[2,2])")
    assert text(p).count("<td") == 4 and messages(p, "aspetto")[-1]["table"]
    for _ in range(4):
        p.keyboard.press("Tab")
    assert text(p).count("<td") == 6, "Tab dopo l'ultima cella aggiunge una riga"
    # A picture: its frame, a corner pulled, where it stands, and moving it. The rest is tried in the repo of the site.
    PICTURE = "(() => { const c = document.createElement('canvas'); c.width = 300; c.height = 150; c.getContext('2d').fillRect(0, 0, 300, 150); return c.toDataURL('image/png'); })()"
    p.evaluate("document.body.innerHTML='<p id=a>uno</p><p id=b>due</p>'")
    p.click("#a")
    p.keyboard.press("End")
    p.evaluate(f"posta.insertImage({PICTURE}, 200, 120)")
    p.wait_for_timeout(300)
    v = messages(p, "aspetto")[-1]
    assert (v["image"], v["place"]) == (120, "left"), v
    assert p.evaluate("document.querySelector('img').naturalWidth") == 200 and "picture-frame" not in text(p)
    p.evaluate("posta.placePicture('center')")
    assert messages(p, "aspetto")[-1]["place"] == "center"
    p.evaluate("posta.placePicture('left')")
    p.evaluate("scrollTo(0, 0)")
    r = p.locator("img").bounding_box()
    f = p.locator(".picture-frame").bounding_box()
    assert abs(r["x"] - f["x"]) < 4 and abs(r["y"] - f["y"]) < 4, (r, f)
    x, y = r["x"] + r["width"], r["y"] + r["height"]
    p.mouse.move(x, y)
    p.mouse.down()
    p.mouse.move(x + 40, y + 10, steps=4)
    p.mouse.up()
    assert 'width="160"' in text(p), text(p)
    r = p.locator("img").bounding_box()
    g = p.locator("#b").bounding_box()
    p.mouse.move(r["x"] + 20, r["y"] + 20)
    p.mouse.down()
    p.mouse.move(g["x"] + 5, g["y"] + g["height"] - 2, steps=6)
    p.mouse.up()
    h = text(p)
    assert h.index("due") < h.index("<img"), h
    p.evaluate("posta.describePicture('Un <gatto>')")
    assert 'alt="Un &lt;gatto&gt;"' in text(p) or 'alt="Un <gatto>"' in text(p)
    p.evaluate("posta.removePicture()")
    assert "<img" not in text(p)
    # The panels of a signature. In the shadow of the page, which the locators of Playwright see through.
    SHELL = "'<div class=\"z q\"><div class=\"x wide\"><div class=\"in\"></div><button data-id=\"\">Chiudi</button></div></div>'"
    D = "{design: {}, name: 'Ada', email: 'ada@example.com', templates: [{id: 't', name: 'Mio', html: '<b>modello</b>', design: null}], widest: 800}"
    p.evaluate("document.body.innerHTML='<div><br></div>'")
    p.evaluate(f"posta.openDesign(8, 1, {SHELL}, 'layout', {D})")
    p.fill("posta-pannello input[title='Ruolo']", "Direttrice")
    p.locator("posta-pannello .card", has_text="Con una riga colorata").click()
    h = text(p)
    assert "Direttrice" in h and "mailto:ada@example.com" in h and "border-left" in h, h
    d = messages(p, "disegno")[-1]
    assert (d["details"]["role"], d["style"]["layout"]) == ("Direttrice", "bar") and messages(p, "scelto")[-1]["n"] == 8
    p.evaluate(f"posta.openDesign(9, 1, {SHELL}, 'social', {D})")
    p.select_option("posta-pannello select[title='Aggiungi un’icona']", "instagram")
    p.fill("posta-pannello .link input", "@ada")
    p.locator("posta-pannello button", has_text="Metti nella firma").click()
    h = text(p)
    assert "https://instagram.com/ada" in h and "Direttrice" in h and "data:image/png" in h, h
    # What is written isn't thrown away without asking.
    p.evaluate(f"posta.openDesign(10, 1, {SHELL}, 'layout', {D})")
    p.locator("posta-pannello .card", has_text="Mio").click()
    assert "Direttrice" in text(p)
    p.locator("posta-pannello button", has_text="Sostituisci").click()
    assert "modello" in text(p) and "Direttrice" not in text(p)
    p.evaluate(f"posta.openDesign(11, 1, {SHELL}, 'layout', {D})")
    p.keyboard.press("Escape")
    assert messages(p, "scelto")[-1] == {"n": 11, "id": "", "v": {}}, messages(p, "scelto")[-1]
    p.keyboard.press("Control+Enter")
    p.keyboard.press("Escape")
    assert messages(p, "tasto") == ["invia", "chiudi"]
    # For the assistant: only one's own words, and what it proposes takes their place. Links to big files, signature and quote stay.
    p.evaluate(
        """document.body.innerHTML='<p>uno</p><p>due<br>tre <img src="data:image/gif;base64,R0lGODlhAQABAAAAACw="></p><div data-file=""><a href="https://d/1">x</a></div><div class="posta-firma">Ada</div><p>Il 3:</p><blockquote type="cite"><p>altri</p></blockquote>'"""
    )
    p.evaluate("posta.writtenSoFar()")
    assert messages(p, "mio")[-1] == "uno\ndue\ntre", messages(p, "mio")
    p.evaluate("posta.rewrite('Ciao <b>\\nriga\\n\\nfine')")
    h = text(p)
    assert (
        "<p>Ciao &lt;b&gt;<br>riga</p><p>fine</p>" in h
        and "uno" not in h
        and "<img" in h
        and h.index("fine") < h.index("<img") < h.index("https://d/1") < h.index("Ada") < h.index("altri")
    ), h
    p.evaluate("document.body.innerHTML='<p>Solo</p>'")
    p.evaluate("posta.rewrite('Nuovo')")
    assert text(p) == "<p>Nuovo</p>", text(p)
    # Straight in, only if one didn't go on writing; and back, asking first if it was changed after.
    p.evaluate("document.body.innerHTML='<p>Mio</p>'")
    p.evaluate("posta.rewriteIf('Suo', 'Altro')")
    assert messages(p, "riscritto")[-1] is False and text(p) == "<p>Mio</p>"
    p.evaluate("posta.rewriteIf('Suo', 'Mio')")
    assert messages(p, "riscritto")[-1] is True and text(p) == "<p>Suo</p>", text(p)
    p.evaluate("posta.putBack()")
    assert text(p) == "<p>Mio</p>" and not messages(p, "rimettere")
    p.evaluate("posta.putBack()")
    assert text(p) == "<p>Mio</p>"
    p.evaluate("posta.rewriteIf('Suo', 'Mio')")
    p.evaluate("document.body.append('!')")
    p.evaluate("posta.putBack()")
    assert len(messages(p, "rimettere")) == 1 and "Suo" in text(p)
    p.evaluate("posta.putBack(true)")
    assert text(p) == "<p>Mio</p>"
    # A ready-made reply: in place of the empty line, then where one is writing, never in the signature or in the quote.
    p.evaluate(
        "document.body.innerHTML='<p><br></p><div class=\"posta-firma\">Ada</div><blockquote type=\"cite\"><p>altri</p></blockquote>'"
    )
    p.evaluate("posta.insertReply('<div>Pronta</div>')")
    h = text(p)
    assert h.startswith("<div>Pronta</div><div class=\"posta-firma\">Ada</div>") and "altri" in h, h
    p.evaluate("document.body.innerHTML='<p>uno</p><p>due</p><div class=\"posta-firma\">Ada</div>'")
    p.evaluate("getSelection().collapse(document.body.firstChild.firstChild, 2)")
    p.evaluate("posta.insertReply('<div>Pronta</div>')")
    h = text(p)
    assert "<p>uno</p><div>Pronta</div><p>due</p>" in h, h
    b.close()
print("editore: tutto bene")
