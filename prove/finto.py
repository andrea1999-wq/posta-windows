#!/usr/bin/env python3
"""A pretend Posta server with invented mail, to try the program without a real one: python3 prove/finto.py [port].
Any name and password will do. It keeps what one does (read, starred, moved) until it's closed. Its texts are made up."""
import json, sys, time, datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, parse_qs, unquote

ORA = time.time()
def iso(s): return datetime.datetime.fromtimestamp(s, datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.000Z')
CHI = [('Ada Lovelace', 'ada@example.com'), ('Bottega Verdi', 'novita@bottega.example'), ('Ida Neri', 'ida@example.org'), ('Trasporti Rapidi', 'spedizioni@trasporti.example'), ('Marco Galli', 'marco@example.net'), ('Banca Esempio', 'avvisi@banca.example')]
OGG = [('Programma di sabato', 'Ci vediamo alle dieci davanti alla stazione, poi si prosegue a piedi fino al lago.'), ('Le novità di dicembre', 'Tre idee per la tavola delle feste e la spedizione gratuita fino a domenica.'), ('Preventivo per la cucina', 'Ti allego il preventivo aggiornato con le misure nuove del piano.'), ('Il tuo pacco è in consegna', 'Il corriere passerà oggi tra le 14 e le 18.'), ('Re: Libro in prestito', 'Certo, tienilo pure fino a gennaio, non ho fretta.'), ('Estratto conto disponibile', 'Il documento di novembre è pronto nella tua area riservata.')]
IO = {'id': 'u1', 'name': 'Prova', 'username': 'prova', 'manager': True, 'preferences': {'theme': 'light', 'accent': 'blue', 'language': None, 'markReadOnOpen': True, 'blockTrackers': True, 'alwaysShowImages': False, 'contactPhotos': True, 'askTracking': False, 'undoSendSeconds': 10, 'signature': 'Prova', 'signatures': {}}}
CASELLE = [{'id': 'casa', 'name': 'Casa', 'email': 'prova@example.com', 'color': '#0a64f0', 'provider': 'imap'}, {'id': 'lavoro', 'name': 'Lavoro', 'email': 'prova@lavoro.example', 'color': '#c2570c', 'provider': 'imap'}]
USI = [('INBOX', 'Posta in arrivo', None), ('Sent', 'Sent', 'sent'), ('Drafts', 'Drafts', 'drafts'), ('Archive', 'Archive', 'archive'), ('Junk', 'Junk', 'junk'), ('Trash', 'Trash', 'trash'), ('Viaggi', 'Viaggi', None)]
MAIL = []
for n in range(60):
    c, (o, t) = CHI[n % 6], OGG[n % 6]
    MAIL.append({'accountId': 'casa' if n % 3 else 'lavoro', 'folder': 'INBOX', 'uid': 1000 - n, 'uidValidity': '1', 'messageId': f'<{n}@example>', 'inReplyTo': None, 'references': [], 'subject': o, 'from': [{'name': c[0], 'address': c[1], 'photo': ''}], 'to': [{'name': 'Prova', 'address': 'prova@example.com'}],
                 'date': iso(ORA - n * 9000), 'arrived': int((ORA - n * 9000) * 1000), 'snippet': t, 'seen': n > 4 or n == 2, 'flagged': n in (2, 8), 'answered': n == 5, 'draft': False, 'hasAttachments': n % 6 == 2, 'size': 4000, 'category': 'newsletter' if n % 6 == 1 else 'person'})
HTML = {1: '<table width="100%" style="background:#f3efe6"><tr><td align="center"><table width="560" style="background:#ffffff;font-family:sans-serif"><tr><td style="background:#1f5c43;color:#ffffff;padding:28px;font-size:26px;text-align:center">Bottega Verdi</td></tr><tr><td style="padding:28px;color:#333333;font-size:16px;line-height:1.5"><h2>Le novità di dicembre</h2>Tre idee per la tavola delle feste e la spedizione gratuita fino a domenica.<p><a href="https://bottega.example/" style="background:#1f5c43;color:#ffffff;padding:12px 24px;text-decoration:none">Guarda le idee</a></p></td></tr></table></td></tr></table>'}
CHIESTE = []

class R(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def log_message(self, *a): pass
    def di(self, v, stato=200, **testate):
        b = v if isinstance(v, bytes) else json.dumps(v).encode()
        self.send_response(stato); self.send_header('content-length', str(len(b)))
        for k, x in testate.items(): self.send_header(k.replace('_', '-'), x)
        self.end_headers(); self.wfile.write(b)
    def corpo(self):
        b = self.rfile.read(int(self.headers.get('content-length') or 0))
        try: return json.loads(b)
        except ValueError: return {'grezzo': b.decode('utf-8', 'replace')}
    def trova(self, v): return [m for m in MAIL if m['accountId'] == v.get('accountId') and m['folder'] == v.get('folder') and m['uid'] in ([v['uid']] if 'uid' in v else v.get('uids', []))]
    def tutto(self):
        u = urlparse(self.path); p = unquote(u.path); d = {k: x[0] for k, x in parse_qs(u.query).items()}; met = self.command
        v = self.corpo() if met != 'GET' else {}
        CHIESTE.append((met, p, v))
        if p == '/chieste': return self.di([[a, b, c] for a, b, c in CHIESTE])
        if p == '/auth/methods': return self.di({'password': True, 'registration': False})
        if p == '/auth/password/login': return self.di({'ok': True}, set_cookie='posta=prova; Path=/; HttpOnly')
        if 'posta=prova' not in (self.headers.get('cookie') or ''): return self.di({'error': 'Accesso scaduto'}, 401)
        if p == '/api/me': return self.di(IO)
        if p == '/api/preferences': IO['preferences'].update(v); return self.di(IO['preferences'])
        if p == '/api/accounts': return self.di(CASELLE)
        if p == '/api/folders': return self.di([{'accountId': c['id'], 'folders': [{'path': a, 'name': b, 'delimiter': '/', 'parentPath': '', 'specialUse': s, 'selectable': True, 'unread': sum(not m['seen'] for m in MAIL if m['accountId'] == c['id'] and m['folder'] == a), 'total': 1} for a, b, s in USI]} for c in CASELLE])
        if p == '/api/messages':
            usi = {'\\Sent': 'Sent', '\\Junk': 'Junk', '\\Trash': 'Trash', '\\Drafts': 'Drafts'}; f = d.get('folder', 'INBOX'); q = d.get('q', '').lower()
            l = [m for m in MAIL if (not d.get('accountId') or m['accountId'] == d['accountId']) and (m['flagged'] if f == '\\Flagged' else m['folder'] == usi.get(f, f)) and not (d.get('unread') and m['seen']) and (not q or q.split(':')[-1] in (m['subject'] + m['snippet'] + m['from'][0]['name'] + m['from'][0]['address']).lower())]
            da = int(d.get('cursor') or 0)
            return self.di({'messages': l[da:da + 25], 'related': [], 'cursor': str(da + 25) if len(l) > da + 25 else None, 'errors': [], 'pending': []})
        if p == '/api/messages/actions':
            a = v.get('action') or v; toccati = [m for r in v.get('messages', []) for m in self.trova(r)]; via = {'archive': 'Archive', 'delete': 'Trash', 'move': a.get('destination')}
            undo = []
            for m in toccati:
                if a['type'] == 'seen': m['seen'] = a['value']
                elif a['type'] == 'flagged': m['flagged'] = a['value']
                elif a['type'] in via: undo.append({'accountId': m['accountId'], 'folder': via[a['type']], 'uids': [m['uid']], 'uidValidity': '1', 'restoreTo': m['folder']}); m['folder'] = via[a['type']]
            return self.di({'undo': undo})
        if p == '/api/message':
            l = self.trova({'accountId': d.get('accountId'), 'folder': d.get('folder'), 'uid': int(d.get('uid', 0))})
            if not l: return self.di({'error': 'Il messaggio non è più qui.', 'stale': True}, 404)
            m = l[0]; n = 1000 - m['uid']; h = HTML.get(n % 6)
            return self.di({**m, 'cc': [], 'bcc': [], 'replyTo': [], 'text': m['snippet'] + '\n\nA presto!\n' + m['from'][0]['name'], 'html': h, 'css': '', 'htmlStyle': 'designed' if h else None, 'remoteContentBlocked': 2 if h else 0, 'remoteContentLoaded': False, 'senderDomain': {'domain': m['from'][0]['address'].split('@')[1], 'display': m['from'][0]['address'].split('@')[1]}, 'attachments': [{'filename': 'preventivo.pdf', 'mimeType': 'application/pdf', 'size': 182000, 'index': 0, 'inline': False}] if m['hasAttachments'] else [], **({'unsubscribe': {'kind': 'clic', 'host': 'bottega.example'}} if h else {})})
        if p == '/api/message/check': return self.di({'verdict': 'ok', 'notes': []})
        if p == '/api/attachment': return self.di(b'%PDF-1.4 prova')
        if p == '/api/topics': return self.di({'on': True, 'topics': [{'id': 't1', 'name': 'Acquisti', 'unread': 1, 'description': 'Ordini e spedizioni'}]})
        if p == '/api/starred/unread': return self.di({'unread': 1})
        if p == '/api/searches': return self.di(['da:ada@example.com', 'preventivo'])
        if p == '/api/recipients': return self.di([{'name': a, 'address': b} for a, b in CHI if d.get('q', '').lower() in (a + b).lower()])
        if p == '/api/send-limit': return self.di({'bytes': 25 << 20})
        if p == '/api/send': return self.di({'queued': {'id': 'o1', 'sendAt': iso(time.time() + 10), 'scheduled': False}})
        if p == '/api/drafts': return self.di({'draft': None})
        if p == '/api/2fa': return self.di({'enabled': False})
        if p == '/api/calendars': return self.di({'calendars': [{'id': 'c1', 'name': 'Personale', 'color': '#0a64f0', 'readOnly': False, 'visible': True, 'sourceId': 's1'}], 'sources': [{'id': 's1', 'name': 'Prova', 'kind': 'caldav'}]})
        if p == '/api/events':
            g = datetime.date.today()
            def e(n, d, a, b, t): x = (g + datetime.timedelta(days=d)).isoformat(); return {'id': n, 'calendarId': 'c1', 'title': t, 'start': f'{x}T{a}:00.000Z', 'end': f'{x}T{b}:00.000Z', 'allDay': False, 'location': '', 'description': ''}
            return self.di({'events': [e('1', 0, '09:00', '10:00', 'Riunione'), e('2', 1, '14:00', '15:30', 'Dentista'), e('3', 3, '18:00', '20:00', 'Cena con Ida')], 'errors': []})
        if p == '/api/notifications':
            self.send_response(200); self.send_header('content-type', 'text/event-stream'); self.send_header('connection', 'close'); self.end_headers()
            try:
                self.wfile.write(b'event: pronto\ndata: 1\n\n'); self.wfile.flush()
                while True: time.sleep(50); self.wfile.write(b':\n\n'); self.wfile.flush()
            except OSError: return
        if p == '/api/avatar': return self.di({'error': 'no'}, 404)
        if p == '/auth/logout': return self.di({'ok': True}, set_cookie='posta=; Max-Age=0; Path=/')
        return self.di([] if met == 'GET' else {'ok': True})
    do_GET = do_POST = do_PUT = do_DELETE = tutto

if __name__ == '__main__': ThreadingHTTPServer(('127.0.0.1', int(sys.argv[1]) if len(sys.argv) > 1 else 8099), R).serve_forever()
