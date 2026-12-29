"""Tries src/reading/pinch.js in a real browser: python with Playwright, from the root of the repo."""
from pathlib import Path
from playwright.sync_api import sync_playwright

PAGE = """<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'none'"><style>html,body{margin:0!important}</style></head><body>
<posta-header><template shadowrootmode="open"><div id="h" style="height:120px">Header</div></template></posta-header><div style="position:relative!important;contain:layout!important;overflow-x:auto!important"><div data-zoom="1.1" style="box-sizing:border-box!important;margin:0 auto!important;padding:18px 24px 84px!important;zoom:1.1"><p id="t">Some words of the message, long enough to go on a second line in a narrow window, and then further.</p><div id="b" style="max-width:100%;width:900px;height:1500px;background:#ccc"></div><script>window.broken=1</script></div></div></body></html>"""
with sync_playwright() as w:
    b = w.chromium.launch(); p = b.new_page(viewport={'width': 500, 'height': 600})
    p.add_init_script(Path('src/reading/pinch.js').read_text())
    p.route('**/*', lambda r: r.fulfill(body=PAGE, content_type='text/html')); p.goto('http://prova.test/')
    s = p.context.new_cdp_session(p)
    size = lambda: p.evaluate("(()=>{const q=i=>document.getElementById(i).getBoundingClientRect(),h=document.querySelector('posta-header').shadowRoot.getElementById('h').getBoundingClientRect();return {b:q('b').width,top:q('b').top,left:q('b').left,h:h.width,hh:h.height,page:visualViewport.scale,dpr:devicePixelRatio,sw:document.documentElement.scrollWidth}})()")
    def wheel(d, ctrl=True): s.send('Input.dispatchMouseEvent', {'type': 'mouseWheel', 'x': 200, 'y': 400, 'deltaX': 0, 'deltaY': d, 'modifiers': 2 if ctrl else 0}); p.wait_for_timeout(120)
    assert p.evaluate('window.broken') is None, 'the message runs no scripts'
    a = size()
    for _ in range(4): wheel(-20)
    z = size(); k = z['b'] / a['b']
    assert 2.1 < k < 2.35, (a, z)
    assert (z['h'], z['hh'], z['page'], z['dpr'], z['sw']) == (a['h'], a['hh'], 1, a['dpr'], 500), 'only the message grows'
    assert abs((400 - z['top']) - (400 - a['top']) * k) < 60 and abs((200 - z['left']) - (200 - a['left']) * k) < 3, ('what is under the fingers stays there', a, z)
    p.keyboard.press('Control+0'); assert abs(size()['b'] - a['b']) < 1, 'back as it was'
    for _ in range(12): wheel(25)
    assert abs(size()['b'] / a['b'] - .5) < .02, 'not below half'
    p.keyboard.press('Control+0'); wheel(100, ctrl=False); assert p.evaluate('scrollY') > 0 and abs(size()['b'] - a['b']) < 1, 'the plain wheel scrolls'
    b.close()
print('ok')
