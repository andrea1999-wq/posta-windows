#!/usr/bin/env python3
"""A pretend Posta server with invented mail, to try the program without a real one: python3 tests/fake_server.py [port].
Any name and password will do. It keeps what one does (read, starred, moved) until it's closed. Its texts are made up."""
import json, sys, time, datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, parse_qs, unquote

ORA = time.time()
def iso(s): return datetime.datetime.fromtimestamp(s, datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.000Z')
CHI = [('Ada Lovelace', 'ada@example.com'), ('Bottega Verdi', 'novita@bottega.example'), ('Ida Neri', 'ida@example.org'), ('Trasporti Rapidi', 'spedizioni@trasporti.example'), ('Marco Galli', 'marco@example.net'), ('Banca Esempio', 'avvisi@banca.example')]
OGG = [('Programma di sabato', 'Ci vediamo alle dieci davanti alla stazione, poi si prosegue a piedi fino al lago.'), ('Le novità di dicembre', 'Tre idee per la tavola delle feste e la spedizione gratuita fino a domenica.'), ('Preventivo per la cucina', 'Ti allego il preventivo aggiornato con le misure nuove del piano.'), ('Il tuo pacco è in consegna', 'Il corriere passerà oggi tra le 14 e le 18.'), ('Re: Libro in prestito', 'Certo, tienilo pure fino a gennaio, non ho fretta.'), ('Estratto conto disponibile', 'Il documento di novembre è pronto nella tua area riservata.')]
IO = {'id': 'u1', 'name': 'Prova', 'username': 'prova', 'manager': True, 'role': 'owner', 'twoFactor': False, 'hasPassword': True, 'version': '1.30.0', 'oauth': ['microsoft'], 'accountDefaults': {}, 'preferences': {'accountSounds': {}, 'assistantDirect': True, 'calendarAlerts': {'enabled': True, 'content': 'full', 'timed': [30], 'allDay': [900], 'forAll': False, 'muted': [], 'lateMinutes': 15, 'refreshMinutes': 10}, 'inviteTarget': '', 'signatureUse': {'line': True, 'photo': 800, 'boxes': {'': {'fresh': 'f1', 'reply': None}}}, 'theme': 'light', 'accent': 'blue', 'language': None, 'markReadOnOpen': True, 'blockTrackers': True, 'alwaysShowImages': False, 'imagesEverywhere': False, 'contactPhotos': True, 'askTracking': False, 'smartInbox': True, 'pageSize': 50, 'spamFilter': True, 'notifyPeopleOnly': False, 'notificationContent': 'preview', 'undoSendSeconds': 10, 'signature': 'Prova', 'signatures': {}}}
CASELLE = [{'id': 'casa', 'name': 'Casa', 'email': 'prova@example.com', 'color': '#0a64f0', 'provider': 'imap', 'displayName': 'Prova Esempio', 'appendSent': True, 'oauth': None, 'imap': {'host': 'imap.gmail.com', 'port': 993, 'tls': 'tls', 'user': 'prova'}, 'smtp': {'host': 'smtp.example.com', 'port': 465, 'tls': 'tls', 'user': 'prova'}}, {'id': 'lavoro', 'name': 'Lavoro', 'email': 'prova@lavoro.example', 'color': '#c2570c', 'provider': 'imap', 'displayName': 'Prova Esempio', 'appendSent': True, 'oauth': None, 'imap': {'host': 'imap.example.com', 'port': 993, 'tls': 'tls', 'user': 'prova'}, 'smtp': {'host': 'smtp.example.com', 'port': 465, 'tls': 'tls', 'user': 'prova'}}]
USI = [('INBOX', 'Posta in arrivo', None), ('Sent', 'Sent', 'sent'), ('Drafts', 'Drafts', 'drafts'), ('Archive', 'Archive', 'archive'), ('Junk', 'Junk', 'junk'), ('Trash', 'Trash', 'trash'), ('Viaggi', 'Viaggi', None)]
MAIL = []
for n in range(60):
    c, (o, t) = CHI[n % 6], OGG[n % 6]
    MAIL.append({'accountId': 'casa' if n % 3 else 'lavoro', 'folder': 'INBOX', 'uid': 1000 - n, 'uidValidity': '1', 'messageId': f'<{n}@example>', 'inReplyTo': None, 'references': [], 'subject': o, 'from': [{'name': c[0], 'address': c[1], 'photo': ''}], 'to': [{'name': 'Prova', 'address': 'prova@example.com'}],
                 'date': iso(ORA - n * 9000), 'arrived': int((ORA - n * 9000) * 1000), 'snippet': t, 'seen': n > 4 or n == 2, 'flagged': n in (2, 8), 'answered': n == 5, 'draft': False, 'hasAttachments': n % 6 == 2, 'size': 4000, 'category': 'newsletter' if n % 6 == 1 else 'person'})
# One sent with the reading pixel: the list of those opens this very one, whose subject nobody could search for.
MAIL.append({**MAIL[2], 'accountId': 'casa', 'folder': 'Sent', 'uid': 31, 'messageId': '<1@x>', 'subject': '7', 'from': [{'name': 'Prova', 'address': 'prova@example.com'}], 'to': [{'name': 'Ida Neri', 'address': 'ida@example.org'}], 'seen': True, 'flagged': False, 'hasAttachments': False, 'reads': {'opens': 2, 'first': iso(ORA - 80000), 'last': iso(ORA - 4000), 'auto': False}})
# A conversation long enough to be summed up.
for n, (chi, t) in enumerate([(CHI[4], 'Quando ci vediamo per la fiera?'), (('Prova', 'prova@example.com'), 'Per me va bene giovedì.'), (CHI[4], 'Allora giovedì alle 15, porto io i cataloghi.')]):
    MAIL.append({**MAIL[4], 'accountId': 'casa', 'uid': 40 + n, 'messageId': f'<fiera{n}@x>', 'inReplyTo': f'<fiera{n - 1}@x>' if n else None, 'references': [f'<fiera{k}@x>' for k in range(n)], 'subject': ('Re: ' if n else '') + 'Stand alla fiera', 'from': [{'name': chi[0], 'address': chi[1], 'photo': ''}], 'date': iso(ORA - 800000 + n * 3000), 'arrived': int((ORA - 800000 + n * 3000) * 1000), 'snippet': t, 'seen': True, 'answered': False})
# Certified mail: the envelope of the provider, with the message inside as an attachment.
MAIL.append({**MAIL[4], 'accountId': 'casa', 'uid': 30, 'messageId': '<pec@x>', 'subject': 'POSTA CERTIFICATA: Convocazione', 'from': [{'name': 'Per conto di: studio@pec.example', 'address': 'posta-certificata@gestore.example'}], 'date': iso(ORA - 700000), 'arrived': int((ORA - 700000) * 1000), 'snippet': 'Messaggio di posta certificata', 'hasAttachments': True, 'seen': True})
PEC = {'pec': {'kind': 'message', 'receipt': ''}, 'text': 'Il giorno indicato il messaggio è stato inviato da studio@pec.example. Il messaggio originale è incluso in allegato.', 'html': None, 'htmlStyle': None, 'remoteContentBlocked': 0, 'trackers': None, 'attachments': [{'filename': 'postacert.eml', 'mimeType': 'message/rfc822', 'size': 9000, 'index': 0, 'part': '2', 'inline': False}, {'filename': 'daticert.xml', 'mimeType': 'application/xml', 'size': 900, 'index': 1, 'inline': False}]}
BUSTA = {'subject': 'Convocazione', 'text': 'Gentile cliente,\n\nl’assemblea è convocata per il 14 gennaio alle 18.\n\nLo studio', 'html': None, 'css': '', 'htmlStyle': None, 'remoteContentBlocked': 0, 'attachments': [{'filename': 'convocazione.pdf', 'mimeType': 'application/pdf', 'size': 52000, 'index': 0, 'inline': False}]}
# Turned off, it hangs up on everybody.
SPENTO = []
HTML = {1: '<table width="100%" style="background:#f3efe6"><tr><td align="center"><table width="560" style="background:#ffffff;font-family:sans-serif"><tr><td style="background:#1f5c43;color:#ffffff;padding:28px;font-size:26px;text-align:center">Bottega Verdi</td></tr><tr><td style="padding:28px;color:#333333;font-size:16px;line-height:1.5"><h2>Le novità di dicembre</h2>Tre idee per la tavola delle feste e la spedizione gratuita fino a domenica.<p><a href="https://bottega.example/" style="background:#1f5c43;color:#ffffff;padding:12px 24px;text-decoration:none">Guarda le idee</a></p></td></tr></table></td></tr></table>'}
# Heavier than the 2 MB WebView2 takes as a string. Only in the first newsletter: in all of them, the copy for when the server is away wouldn't be ready in time.
HEAVY = '<img alt="" style="display:none" src="data:image/png;base64,' + 'A' * 2400000 + '">'
CHIESTE = []; SALVATI = {}; TOLTI = set()
# What the real server sends for new mail: "una", or several together with "items" one by one; "letta" when it's read elsewhere.
AVVISI = []
def avviso(come):
    def uno(c, n, chi, o, t): return {'title': chi, 'body': f'{o}\n{t}', 'tag': f'{c}:{n}', 'url': f'/?open={c}.1.{n}', 'preview': True}
    if come == 'promemoria': return {'title': 'Riunione', 'body': 'fra 10 minuti · 28 dic 2026, 15:00 – 16:00', 'tag': 'evento:abc', 'url': '/calendar?day=2026-12-28', 'event': True, 'join': 'https://meet.example.com/x'}
    if come == 'letta': return {'type': 'clear', 'tags': ['casa:998']}
    if come == 'una': return {**uno('lavoro', 1000, 'Ada Lovelace', 'Nota sul motore', 'Ti mando gli appunti con la correzione alla tabella: manca solo l’ultima riga, la guardiamo insieme domani mattina?'), 'account': 'prova@lavoro.example'}
    l = [uno('casa', 999, 'Bottega Verdi', 'Le novità di dicembre', 'Tre idee per la tavola'), uno('casa', 998, 'Ida Neri', 'Preventivo', 'Ciao, ecco il preventivo.'), uno('casa', 997, 'Trasporti Rapidi', 'In consegna', 'Arriva oggi')]
    return {'title': '3 nuovi messaggi in Casa', 'body': 'riassunto', 'tag': 'casa:batch', 'url': '/', 'account': 'prova@example.com', 'items': l}
RISPOSTE = []
FIRME = [{'id': 'f1', 'name': 'Lavoro', 'html': '<table style="border-collapse:collapse"><tbody><tr><td style="padding:0 14px 0 0;border-right:3px solid #1c7ed6"><b style="color:#1c7ed6;font-size:17px">Ada Lovelace</b><br>Direttrice</td><td style="padding:0 0 0 14px">+39 02 1234567<br><a href="https://example.com">example.com</a></td></tr></tbody></table>', 'accountId': None, 'template': False, 'design': None},
         {'id': 'f2', 'name': 'Casa', 'html': '<div>Ciao, Ada</div>', 'accountId': 'casa', 'template': False, 'design': None}, {'id': 'f3', 'name': 'Bottega', 'html': '<div><i>La Bottega</i></div>', 'accountId': None, 'template': True, 'design': None}]
def agenda(n, nome, tinta, scrive): return {'id': n, 'name': nome, 'color': tinta, 'visible': True, 'writable': scrive}
def tre(t): return dict(zip(('accounts', 'sends', 'cache'), t))
def utente(n, nome, ruolo, visto, due, usa, limiti, me=False, own=(None, None, None)): return {'id': n, 'name': nome, 'role': ruolo, 'me': me, 'twoFactor': due, 'createdAt': iso(ORA - 9000000), 'lastSeen': visto and iso(ORA - visto), **tre(usa), 'limits': tre(limiti), 'ownLimits': tre(own)}
ALTRO = {
    '/api/calendars': [{'id': 's1', 'name': 'Prova', 'kind': 'caldav', 'host': 'cal.example.com', 'user': 'prova', 'calendars': [agenda('c1', 'Personale', '#0a64f0', True)]}, {'id': 's2', 'name': 'Eventi in città', 'kind': 'ics', 'host': 'citta.example', 'user': '', 'calendars': [agenda('c2', 'Eventi in città', '#bd4d08', False)]}],
    '/api/transfers': [{'id': 'e1', 'kind': 'export', 'state': 'running', 'accountId': 'casa', 'done': 1200, 'skipped': 0, 'failed': 0, 'percent': 42, 'error': None}, {'id': 'i1', 'kind': 'import', 'state': 'done', 'accountId': 'lavoro', 'done': 310, 'skipped': 12, 'failed': 1, 'percent': 100, 'error': None}],
    '/api/replies': {'own': [{'id': 'r1', 'name': 'Invio del preventivo', 'html': '<div>Buongiorno {{destinatario}},</div><div><br></div><div>ecco il preventivo richiesto.</div>'}, {'id': 'r2', 'name': 'Orari', 'html': '<div>Siamo aperti <b>dalle 9 alle 18</b>.</div>'}], 'shared': [{'id': 'r3', 'name': 'Assistenza', 'html': '<div>Abbiamo ricevuto la richiesta.</div>', 'accounts': ['casa']}]},
    '/api/away': {'own': {'on': True, 'from': '2026-12-24', 'until': '2027-01-06', 'subject': '', 'text': 'Sono via fino al 6 gennaio.', 'accounts': ['casa']}, 'office': [{'accountId': 'lavoro', 'away': {'on': True, 'from': None, 'until': None, 'subject': '', 'text': 'Chiuso per ferie.', 'accounts': []}}], 'active': [{'accountId': 'casa', 'office': False}, {'accountId': 'lavoro', 'office': True}]},
    '/api/awaited': {'messages': [{'id': 'w1', 'accountId': 'casa', 'messageId': '<1@x>', 'until': iso(ORA - 4000), 'late': True, 'subject': '7', 'to': [{'name': 'Ida Neri', 'address': 'ida@example.org'}], 'sentAt': iso(ORA - 260000)}, {'id': 'w2', 'accountId': 'lavoro', 'messageId': '<w2@x>', 'until': iso(ORA + 180000), 'late': False, 'subject': 'Offerta per la fiera', 'to': [{'name': '', 'address': 'marco@example.net'}], 'sentAt': iso(ORA - 80000)}]},
    '/api/awaited/w1/open': {'url': '/mail/casa/Sent?open=casa.1.31'},
    '/api/subscriptions': {'senders': [{'accountId': 'casa', 'address': 'novita@bottega.example', 'name': 'Bottega Verdi', 'count': 14, 'last': iso(ORA - 9000), 'message': None, 'unsubscribe': {'kind': 'click'}, 'unsubscribedAt': None}, {'accountId': 'casa', 'address': 'offerte@viaggi.example', 'name': 'Viaggi Esempio', 'count': 6, 'last': iso(ORA - 90000), 'message': None, 'unsubscribe': {'kind': 'mail', 'mailto': 'mailto:via@viaggi.example?subject=Cancellami'}, 'unsubscribedAt': iso(ORA - 900000)}], 'mailboxes': [{'accountId': 'casa', 'scanned': 900, 'total': 900, 'scanning': False, 'complete': True, 'limited': False, 'error': None}]},
    '/api/tracked': {'messages': [{'accountId': 'casa', 'messageId': '<1@x>', 'subject': '7', 'to': [{'name': 'Ida Neri', 'address': 'ida@example.org'}], 'sentAt': iso(ORA - 90000), 'reads': {'opens': 2, 'first': iso(ORA - 80000), 'last': iso(ORA - 4000)}}, {'accountId': 'casa', 'messageId': '<2@x>', 'subject': 'Auguri', 'to': [{'name': '', 'address': 'marco@example.net'}], 'sentAt': iso(ORA - 190000), 'reads': {'opens': 0}}]},
    '/api/outbox': [{'id': 'o7', 'accountId': 'casa', 'subject': 'Auguri di buon anno', 'to': [{'name': 'Ida Neri', 'address': 'ida@example.org'}], 'sendAt': iso(ORA + 90000), 'scheduled': True, 'state': 'waiting', 'attempts': 0, 'error': None}],
    '/api/users': {'limits': {'accounts': 5, 'sends': 200, 'cache': 50}, 'invites': [{'id': 'i1', 'note': 'Marco', 'createdAt': iso(ORA - 200000), 'expiresAt': iso(ORA + 404800)}], 'users': [
        utente('u1', 'prova', 'owner', 9000, True, (3, 12, 38 << 20), (0, 0, 0), me=True), utente('u2', 'ada', 'manager', 99000, True, (2, 170, 21 << 20), (5, 200, 50)),
        utente('u3', 'ida', 'user', 400000, False, (5, 3, 64 << 20), (5, 200, 0), own=(None, None, 0)), utente('u4', 'sam', 'user', None, False, (0, 0, 0), (5, 200, 50))]},
    '/api/2fa': {'enabled': False, 'recoveryCodes': 0}, '/api/passkeys': {'available': True, 'passkeys': [{'id': 'p1', 'name': 'Telefono', 'createdAt': iso(ORA - 9000000), 'lastUsed': iso(ORA - 9000)}]},
    '/api/sessions': [{'id': 'a', 'userAgent': 'Windows NT 10.0 PostaApp/1.13', 'ip': '192.0.2.1', 'lastUsed': iso(ORA), 'current': True}, {'id': 'b', 'userAgent': 'Linux; Android 16 PostaApp/1.13', 'ip': '192.0.2.7', 'lastUsed': iso(ORA - 9000), 'current': False}],
    '/api/security-events': [{'kind': 'login', 'at': iso(ORA - 9000), 'ip': '192.0.2.7', 'userAgent': 'Android PostaApp/1.13', 'detail': '', 'failed': False}, {'kind': 'wrong-password', 'at': iso(ORA - 99000), 'ip': '198.51.100.4', 'userAgent': 'Mozilla/5.0 (Windows NT 10.0) Firefox/140', 'detail': '', 'failed': True}],
    '/api/assistants': {'url': 'https://posta.example.com/mcp', 'tokens': [{'id': 'k1', 'name': 'Claude', 'scopes': ['mail:read', 'calendar:read'], 'accounts': None, 'expiresAt': None, 'lastUsed': None, 'lastIp': None}]}, '/api/assistants/activity': [],
    '/api/server/oauth': [{'provider': 'google', 'clientId': None, 'fixed': False, 'redirect': 'https://posta.example.com/auth/google/callback'}, {'provider': 'microsoft', 'clientId': '12345678-1234-1234-1234-1234567890ab', 'fixed': False, 'redirect': 'https://posta.example.com/auth/microsoft/callback'}],
    '/api/drives': {'drives': [{'id': 'd1', 'kind': 'google', 'email': 'prova@example.com'}], 'available': []}, '/api/drives/check': {'google': 'none'}, '/api/spam': {'spam': 14, 'ham': 220, 'errors': []},
    '/api/star-rules': [{'id': 'r1', 'all': True, 'conditions': [{'in': 'subject', 'words': 'fattura'}]}], '/api/pixel-allowed': ['novita@bottega.example'], '/api/image-domains': [{'domain': 'example.org', 'display': 'example.org'}],
}

def pdf(pagine):
    """A true PDF, with a link on the first page and a font it doesn't carry."""
    o = [b'<</Type/Catalog/Pages 2 0 R>>', None, b'<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>', b'<</Type/Annot/Subtype/Link/Rect[72 690 300 712]/Border[0 0 0]/A<</S/URI/URI(https://example.com/)>>>>']
    figli = []
    for n in range(pagine):
        s = f'BT /F 28 Tf 72 740 Td (Preventivo, pagina {n + 1}) Tj /F 14 Tf 0 -44 Td (Un collegamento, e poi del testo.) Tj ET'.encode()
        o += [b'<</Length %d>>stream\n%s\nendstream' % (len(s), s), b'<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F 3 0 R>>>>/Contents %d 0 R%s>>' % (len(o) + 1, b'/Annots[4 0 R]' if n == 0 else b'')]
        figli.append(b'%d 0 R' % len(o))
    o[1] = b'<</Type/Pages/Count %d/Kids[%s]>>' % (pagine, b' '.join(figli))
    b = b'%PDF-1.4\n'; dove = []
    for n, x in enumerate(o, 1): dove.append(len(b)); b += b'%d 0 obj%s endobj\n' % (n, x)
    x = len(b)
    return b + b'xref\n0 %d\n0000000000 65535 f \n' % (len(o) + 1) + b''.join(b'%010d 00000 n \n' % d for d in dove) + b'trailer<</Size %d/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF' % (len(o) + 1, x)
PDF = pdf(3)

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
        if p == '/api/prova-spento': SPENTO[:] = [1] if v.get('off') else []; return self.di({'ok': True})
        if SPENTO: self.close_connection = True; return
        if p == '/chieste': return self.di([[a, b, c] for a, b, c in CHIESTE])
        if p == '/auth/methods': return self.di({'password': True, 'registration': False})
        if p == '/auth/password/login': return self.di({'ok': True}, set_cookie='posta=prova; Path=/; HttpOnly')
        if 'posta=prova' not in (self.headers.get('cookie') or ''): return self.di({'error': 'Accesso scaduto'}, 401)
        if p == '/api/me': return self.di(IO)
        if p == '/api/preferences': IO['preferences'].update(v); return self.di(IO['preferences'])
        if p == '/api/accounts': return self.di(CASELLE)
        if p.endswith('/sound'):
            IO['preferences']['accountSounds'] = {**IO['preferences']['accountSounds'], p.split('/')[3]: v['sound']}
            return self.di(IO['preferences'])
        if p == '/api/folders': return self.di([{'accountId': c['id'], 'folders': [{'path': a, 'name': b, 'delimiter': '/', 'parentPath': '', 'specialUse': s, 'selectable': True, 'unread': sum(not m['seen'] for m in MAIL if m['accountId'] == c['id'] and m['folder'] == a), 'total': 1} for a, b, s in USI]} for c in CASELLE])
        if p == '/api/messages':
            usi = {'\\Sent': 'Sent', '\\Junk': 'Junk', '\\Trash': 'Trash', '\\Drafts': 'Drafts'}; f = d.get('folder', 'INBOX'); q = d.get('q', '').lower()
            l = [m for m in MAIL if (not d.get('accountId') or m['accountId'] == d['accountId']) and (m['flagged'] if f == '\\Flagged' else m['folder'] == usi.get(f, f)) and not (d.get('unread') and m['seen']) and (not q or q.split(':')[-1] in (m['subject'] + m['snippet'] + m['from'][0]['name'] + m['from'][0]['address']).lower())]
            da = int(d.get('cursor') or 0)
            return self.di({'messages': l[da:da + 25], 'related': [], 'cursor': str(da + 25) if len(l) > da + 25 else None, 'errors': [], 'pending': []})
        if p == '/api/tracked/open':
            m = next((m for m in MAIL if m['accountId'] == d.get('accountId') and m['messageId'] == d.get('messageId') and m['folder'] == 'Sent'), None)
            return self.di({'url': f"/mail/{m['accountId']}/Sent?open={m['accountId']}.1.{m['uid']}"}) if m else self.di({'error': 'Questo messaggio non c’è più'}, 404)
        if p == '/api/messages/actions':
            a = v.get('action') or v; toccati = [m for r in v.get('messages', []) for m in self.trova(r)]; via = {'archive': 'Archive', 'delete': 'Trash', 'move': a.get('destination')}
            undo = []
            for m in toccati:
                if a['type'] == 'seen': m['seen'] = a['value']
                elif a['type'] == 'flagged': m['flagged'] = a['value']
                elif a['type'] in via: undo.append({'accountId': m['accountId'], 'folder': via[a['type']], 'uids': [m['uid']], 'uidValidity': '1', 'restoreTo': m['folder']}); m['folder'] = via[a['type']]
            return self.di({'undo': undo})
        if p == '/api/attachment/message': return self.di(BUSTA)
        if p in ('/api/message', '/api/offline/message'):
            l = self.trova({'accountId': d.get('accountId'), 'folder': d.get('folder'), 'uid': int(d.get('uid', 0))})
            if not l: return self.di({'error': 'Il messaggio non è più qui.', 'stale': True}, 404)
            m = l[0]; n = 1000 - m['uid']; h = HTML.get(n % 6)
            if n == 1: h += HEAVY
            tolto = {'unsubscribedAt': iso(time.time())} if m['from'][0]['address'] in TOLTI else {}
            return self.di({**m, **tolto, 'cc': [{'name': 'Ida Neri', 'address': 'ida@example.org'}, {'name': '', 'address': 'studio@example.net'}] if h else [], 'bcc': [], 'replyTo': [], 'text': m['snippet'] + '\n\nA presto!\n' + m['from'][0]['name'], 'html': h, 'css': '', 'htmlStyle': 'designed' if h else None, 'remoteContentBlocked': 2 if h else 0, 'trackers': {'count': 1, 'names': ['Mailchimp'], 'blocked': True, 'passed': [], 'allowedBy': None} if h else None, 'remoteContentLoaded': False, 'senderDomain': {'domain': m['from'][0]['address'].split('@')[1], 'display': m['from'][0]['address'].split('@')[1]}, 'attachments': [{'filename': 'preventivo.pdf', 'mimeType': 'application/pdf', 'size': 182000, 'index': 0, 'inline': False}, {'filename': 'IT01234567890_00012.xml', 'mimeType': 'application/xml', 'size': 5400, 'index': 1, 'inline': False, 'invoice': True}] if m['hasAttachments'] else [] if h else [{'filename': 'invito.ics', 'mimeType': 'text/calendar', 'size': 900, 'index': 0, 'inline': False}], **({'unsubscribe': {'kind': 'clic', 'host': 'bottega.example'}} if h else {}), **(PEC if m['uid'] == 30 else {})})
        if p == '/api/message/check': return self.di({'verdict': 'warning', 'notes': [{'level': 'warning', 'text': 'Il mittente non è verificato.'}]} if HTML.get((1000 - v['uid']) % 6) else {'verdict': 'ok', 'notes': []})
        if p == '/api/attachment/invoice': return self.di({'warning': 'Posta mostra che cosa c’è scritto nel file.', 'invoices': [{'title': 'Fattura 12/2026', 'date': '3 dicembre 2026', 'format': 'FatturaPA', 'signed': True, 'total': '1.220,00 €', 'sections': [{'title': 'Chi vende', 'rows': [{'label': 'Nome', 'value': 'Bottega Verdi S.r.l.'}, {'label': 'Partita IVA', 'value': 'IT01234567890'}]}, {'title': 'Voci', 'lines': True, 'rows': [{'label': 'Piano della cucina in rovere', 'note': '2 × 500,00 € · IVA 22%', 'value': '1.000,00 €'}]}, {'title': 'Totali', 'rows': [{'label': 'Imponibile', 'value': '1.000,00 €'}, {'label': 'IVA', 'value': '220,00 €'}, {'label': 'Totale', 'value': '1.220,00 €'}]}]}]})
        if p == '/api/attachment': return self.di(PDF)
        if p == '/api/topics': return self.di({'available': True, 'on': True, 'preparing': False, 'removed': 0, 'suggestions': [{'name': 'Banca Esempio', 'words': '@banca.example'}], 'topics': [{'id': 't1', 'name': 'Acquisti', 'unread': 1, 'total': 12, 'hidden': False, 'rules': []}]})
        if p == '/api/starred/unread': return self.di({'unread': 1})
        if p == '/api/searches': return self.di(['da:ada@example.com', 'preventivo'])
        if p == '/api/recipients': return self.di([{'name': a, 'address': b} for a, b in CHI if d.get('q', '').lower() in (a + b).lower()])
        if p == '/api/send-limit': return self.di({'files': 18 << 20})
        if p == '/api/send': return self.di({'queued': {'id': 'o1', 'sendAt': iso(time.time() + 10), 'scheduled': False}})
        if p == '/api/office/mine': return self.di({'instead': [], 'below': ['Fiera di maggio']})
        if p == '/api/writing-help': return self.di({'id': 'h1', 'prompt': 'Usa il connettore Posta: leggi la richiesta h1.', 'url': 'about:blank'})
        if p == '/api/writing-help/h1': return self.di({'ok': True} if met == 'DELETE' else {'id': 'h1', 'state': 'done', 'text': 'Buongiorno,\n\nva bene giovedì alle 10.', 'by': 'Claude'})
        if p.startswith('/api/replies/') and p.endswith('/text'): return self.di({'html': f"<div>Buongiorno {v['to'].split('@')[0].split(' ')[0]},</div><div><br></div><div>ecco il preventivo richiesto.</div>", 'text': ''})
        if p == '/api/drafts': return self.di({'draft': None})
        if p.startswith('/api/autosaves/'):
            if met == 'PUT': SALVATI[p] = v
            elif met == 'DELETE': SALVATI.pop(p, None)
            elif p not in SALVATI: return self.di({'error': 'Non c’è più'}, 404)
            else: return self.di(SALVATI[p])
            return self.di({'ok': True})
        if p in ALTRO and met == 'GET': return self.di(ALTRO[p])
        if p.startswith('/api/signatures'):
            if met == 'GET': return self.di(FIRME)
            n = p.rsplit('/', 1)[-1]; via = next((i for i, x in enumerate(FIRME) if x['id'] == n), len(FIRME))
            if met == 'DELETE': FIRME.pop(via); return self.di({'ok': True})
            FIRME[via:via + 1] = [{**v, 'id': n if met == 'PUT' else f'f{len(FIRME) + 1}'}]; return self.di(FIRME[via])
        if p == '/api/places': return self.di({'available': True, 'places': [{'title': 'Colosseo', 'detail': 'Piazza del Colosseo, 00184 Roma', 'address': 'Colosseo, Piazza del Colosseo, 00184 Roma'}]})
        if p == '/api/message/event': return self.di({'title': 'Programma di sabato', 'start': iso(ORA + 200000), 'end': iso(ORA + 203600), 'allDay': False, 'location': 'Stazione', 'description': ''})
        if p == '/api/invite/answer': RISPOSTE.append(v['answer']); return self.di({'added': 1, 'updated': 0, 'removed': 0})
        if p == '/api/invite':
            if met == 'POST': return self.di({'added': 1, 'updated': 0, 'removed': 0})
            return self.di({'checked': 'saved' in d, 'events': [{'uid': 'i1', 'title': 'Riunione del progetto', 'start': iso(ORA + 90000), 'end': iso(ORA + 93600), 'allDay': False, 'location': 'Via Roma 1, Torino', 'description': '', 'recurring': False, 'organizer': 'ida@example.org', 'guests': [], 'join': 'https://meet.example.com/abc', 'cancelled': False, 'asks': True, 'reply': None, 'answer': RISPOSTE[-1] if RISPOSTE else '', 'saved': None}]})
        if p in ('/api/events', '/api/events/search') and met == 'GET':
            g = datetime.date.today()
            def e(n, d, a, b, t, **x):
                f = lambda h: datetime.datetime.combine(g + datetime.timedelta(days=d), datetime.time.fromisoformat(h)).astimezone(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
                return {'calendarId': 'c1', 'href': f'/{n}.ics', 'etag': None, 'editable': True, 'uid': n, 'title': t, 'start': f(a), 'end': f(b), 'allDay': False, 'location': '', 'description': '', 'tentative': False, 'recurring': False, 'repeat': None, 'repeatUntil': None, 'recurrenceId': None, 'organizer': None, 'attendees': [], 'guests': [], 'reminders': [30], 'join': None, **x}
            giorno = {'allDay': True, 'start': (g + datetime.timedelta(days=2)).isoformat(), 'end': (g + datetime.timedelta(days=4)).isoformat(), 'calendarId': 'c2', 'editable': False}
            return self.di({'events': [e('1', 0, '09:00', '10:00', 'Riunione', location='Sala grande', attendees=['ida@example.org'], guests=[{'address': 'ida@example.org', 'name': 'Ida Neri', 'state': 'accepted'}], join='https://meet.example.com/abc'), e('2', 0, '09:30', '11:00', 'Telefonata con Marco'), e('3', 1, '14:00', '15:30', 'Dentista'), e('4', 3, '18:00', '20:00', 'Cena con Ida', recurring=True, repeat='weekly'), e('5', 2, '00:00', '00:00', 'Fiera del libro', location='Padiglione 3', description='Ticket: #1234\nKunde: Beispiel GmbH\n\nMail: ida@example.org', **giorno)], 'errors': []})
        if p == '/api/notifications':
            self.send_response(200); self.send_header('content-type', 'text/event-stream'); self.send_header('connection', 'close'); self.end_headers()
            try:
                self.wfile.write(b'event: pronto\ndata: 1\n\n'); self.wfile.flush(); visti = len(AVVISI)
                for giro in range(10 ** 9):
                    time.sleep(0.2)
                    for n, a in enumerate(AVVISI[visti:], visti + 2): self.wfile.write(f'event: avviso\ndata: {json.dumps({"id": n, "data": a})}\n\n'.encode())
                    visti = len(AVVISI)
                    if giro % 200 == 0: self.wfile.write(b':\n\n')
                    self.wfile.flush()
            except OSError: return
        if p == '/api/prova-avviso': AVVISI.append(avviso(v.get('how'))); return self.di({'ok': True})
        if p == '/api/avatar': return self.di({'error': 'no'}, 404)
        if p == '/auth/logout': return self.di({'ok': True}, set_cookie='posta=; Max-Age=0; Path=/')
        return self.di([] if met == 'GET' else {'ok': True})
    do_GET = do_POST = do_PUT = do_DELETE = tutto

if __name__ == '__main__': ThreadingHTTPServer(('127.0.0.1', int(sys.argv[1]) if len(sys.argv) > 1 else 8099), R).serve_forever()
