#!/usr/bin/env python3
"""A pretend Posta server with invented mail, to try the program without a real one: python3 tests/fake_server.py [port].
Any name and password will do. It keeps what one does (read, starred, moved) until it's closed. Its texts are in fake_data.py.
"""

import datetime
import json
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlparse

from fake_data import (
    ANSWERS,
    ENCLOSED,
    FIXED,
    FOLDERS,
    HEAVY,
    HTML,
    WRONG,
    MAIL,
    MAILBOXES,
    ME,
    NOTICES,
    NOW,
    PDF,
    PEC,
    PEOPLE,
    REQUESTS,
    SAVED,
    SIGNATURES,
    TURNED_OFF,
    UNSUBSCRIBED,
    iso,
    notice,
)


class R(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'

    def log_message(self, *a):
        pass

    def reply(self, v, status=200, **headers):
        b = v if isinstance(v, bytes) else json.dumps(v).encode()
        self.send_response(status)
        self.send_header('content-length', str(len(b)))
        for k, x in headers.items():
            self.send_header(k.replace('_', '-'), x)
        self.end_headers()
        self.wfile.write(b)

    def body(self):
        b = self.rfile.read(int(self.headers.get('content-length') or 0))
        try:
            return json.loads(b)
        except ValueError:
            return {'grezzo': b.decode('utf-8', 'replace')}

    def find(self, v):
        return [
            m
            for m in MAIL
            if m['accountId'] == v.get('accountId')
            and m['folder'] == v.get('folder')
            and m['uid'] in ([v['uid']] if 'uid' in v else v.get('uids', []))
        ]

    def respond(self):
        u = urlparse(self.path)
        p = unquote(u.path)
        d = {k: x[0] for k, x in parse_qs(u.query).items()}
        method = self.command
        v = self.body() if method != 'GET' else {}
        REQUESTS.append((method, p, v))
        if p == '/api/prova-spento':
            TURNED_OFF[:] = [1] if v.get('off') else []
            return self.reply({'ok': True})
        if TURNED_OFF:
            self.close_connection = True
            return
        if p == '/chieste':
            return self.reply([[a, b, c] for a, b, c in REQUESTS])
        if p == '/auth/methods':
            return self.reply({'password': True, 'registration': False})
        if p == '/auth/password/login':
            return self.reply({'ok': True}, set_cookie='posta=prova; Path=/; HttpOnly')
        if 'posta=prova' not in (self.headers.get('cookie') or ''):
            return self.reply({'error': 'Accesso scaduto'}, 401)
        if p == '/api/me':
            return self.reply(ME)
        if p == '/api/preferences':
            ME['preferences'].update(v)
            return self.reply(ME['preferences'])
        if p == '/api/accounts':
            return self.reply(MAILBOXES)
        if p.endswith('/sound'):
            ME['preferences']['accountSounds'] = {**ME['preferences']['accountSounds'], p.split('/')[3]: v['sound']}
            return self.reply(ME['preferences'])
        if p == '/api/folders':
            return self.reply(
                [
                    {
                        'accountId': c['id'],
                        'folders': [
                            {
                                'path': a,
                                'name': b,
                                'delimiter': '/',
                                'parentPath': '',
                                'specialUse': s,
                                'selectable': True,
                                'unread': sum(
                                    not m['seen'] for m in MAIL if m['accountId'] == c['id'] and m['folder'] == a
                                ),
                                'total': 1,
                            }
                            for a, b, s in FOLDERS
                        ],
                    }
                    for c in MAILBOXES
                ]
            )
        if p == '/api/messages':
            special = {'\\Sent': 'Sent', '\\Junk': 'Junk', '\\Trash': 'Trash', '\\Drafts': 'Drafts'}
            f = d.get('folder', 'INBOX')
            q = d.get('q', '').lower()
            l = [
                m
                for m in MAIL
                if (not d.get('accountId') or m['accountId'] == d['accountId'])
                and (m['flagged'] if f == '\\Flagged' else m['folder'] == special.get(f, f))
                and not (d.get('unread') and m['seen'])
                and (
                    not q
                    or q.split(':')[-1]
                    in (m['subject'] + m['snippet'] + m['from'][0]['name'] + m['from'][0]['address']).lower()
                )
            ]
            start = int(d.get('cursor') or 0)
            return self.reply(
                {
                    'messages': l[start : start + 25],
                    'related': [],
                    'cursor': str(start + 25) if len(l) > start + 25 else None,
                    'errors': [],
                    'pending': [],
                }
            )
        if p == '/api/tracked/open':
            m = next(
                (
                    m
                    for m in MAIL
                    if m['accountId'] == d.get('accountId')
                    and m['messageId'] == d.get('messageId')
                    and m['folder'] == 'Sent'
                ),
                None,
            )
            return (
                self.reply({'url': f"/mail/{m['accountId']}/Sent?open={m['accountId']}.1.{m['uid']}"})
                if m
                else self.reply({'error': 'Questo messaggio non c’è più'}, 404)
            )
        if p == '/api/messages/actions':
            a = v.get('action') or v
            touched = [m for r in v.get('messages', []) for m in self.find(r)]
            place = {'archive': 'Archive', 'delete': 'Trash', 'move': a.get('destination')}
            undo = []
            for m in touched:
                if a['type'] == 'seen':
                    m['seen'] = a['value']
                elif a['type'] == 'flagged':
                    m['flagged'] = a['value']
                elif a['type'] in place:
                    undo.append(
                        {
                            'accountId': m['accountId'],
                            'folder': place[a['type']],
                            'uids': [m['uid']],
                            'uidValidity': '1',
                            'restoreTo': m['folder'],
                        }
                    )
                    m['folder'] = place[a['type']]
            return self.reply({'undo': undo})
        if p == '/api/attachment/message':
            return self.reply(ENCLOSED)
        if p in ('/api/message', '/api/offline/message'):
            l = self.find({'accountId': d.get('accountId'), 'folder': d.get('folder'), 'uid': int(d.get('uid', 0))})
            if not l:
                return self.reply({'error': 'Il messaggio non è più qui.', 'stale': True}, 404)
            m = l[0]
            n = 1000 - m['uid']
            h = HTML.get(n % 6)
            if n == 1:
                h += HEAVY
            gone = {'unsubscribedAt': iso(time.time())} if m['from'][0]['address'] in UNSUBSCRIBED else {}
            return self.reply(
                {
                    **m,
                    **gone,
                    'cc': (
                        [
                            {'name': 'Ida Neri', 'address': 'ida@example.org'},
                            {'name': '', 'address': 'studio@example.net'},
                        ]
                        if h
                        else []
                    ),
                    'bcc': [],
                    'replyTo': [],
                    'text': m['snippet'] + '\n\nA presto!\n' + m['from'][0]['name'],
                    'html': h,
                    'css': '',
                    'htmlStyle': 'designed' if h else None,
                    'remoteContentBlocked': 2 if h else 0,
                    'trackers': (
                        {'count': 1, 'names': ['Mailchimp'], 'blocked': True, 'passed': [], 'allowedBy': None}
                        if h
                        else None
                    ),
                    'remoteContentLoaded': False,
                    'senderDomain': {
                        'domain': m['from'][0]['address'].split('@')[1],
                        'display': m['from'][0]['address'].split('@')[1],
                    },
                    'attachments': (
                        [
                            {
                                'filename': 'preventivo.pdf',
                                'mimeType': 'application/pdf',
                                'size': 182000,
                                'index': 0,
                                'inline': False,
                            },
                            {
                                'filename': 'IT01234567890_00012.xml',
                                'mimeType': 'application/xml',
                                'size': 5400,
                                'index': 1,
                                'inline': False,
                                'invoice': True,
                            },
                        ]
                        if m['hasAttachments']
                        else (
                            []
                            if h
                            else [
                                {
                                    'filename': 'invito.ics',
                                    'mimeType': 'text/calendar',
                                    'size': 900,
                                    'index': 0,
                                    'inline': False,
                                }
                            ]
                        )
                    ),
                    **({'unsubscribe': {'kind': 'clic', 'host': 'bottega.example'}} if h else {}),
                    **(PEC if m['uid'] == 30 else {}),
                }
            )
        if p in ('/api/message/check', '/api/message/check/wrong'):
            if 'wrong' in v:
                (WRONG.add if v['wrong'] else WRONG.discard)(v['uid'])
            said = v['uid'] in WRONG
            text = 'Il mittente non è verificato.'
            return self.reply(
                {
                    'verdict': 'ok' if said else 'warning',
                    'notes': [{'level': 'info' if said else 'warning', 'text': text}],
                    'reported': said,
                }
                if HTML.get((1000 - v['uid']) % 6)
                else {'verdict': 'ok', 'notes': [], 'reported': False}
            )
        if p == '/api/attachment/invoice':
            return self.reply(
                {
                    'warning': 'Posta mostra che cosa c’è scritto nel file.',
                    'invoices': [
                        {
                            'title': 'Fattura 12/2026',
                            'date': '3 dicembre 2026',
                            'format': 'FatturaPA',
                            'signed': True,
                            'total': '1.220,00 €',
                            'sections': [
                                {
                                    'title': 'Chi vende',
                                    'rows': [
                                        {'label': 'Nome', 'value': 'Bottega Verdi S.r.l.'},
                                        {'label': 'Partita IVA', 'value': 'IT01234567890'},
                                    ],
                                },
                                {
                                    'title': 'Voci',
                                    'lines': True,
                                    'rows': [
                                        {
                                            'label': 'Piano della cucina in rovere',
                                            'note': '2 × 500,00 € · IVA 22%',
                                            'value': '1.000,00 €',
                                        }
                                    ],
                                },
                                {
                                    'title': 'Totali',
                                    'rows': [
                                        {'label': 'Imponibile', 'value': '1.000,00 €'},
                                        {'label': 'IVA', 'value': '220,00 €'},
                                        {'label': 'Totale', 'value': '1.220,00 €'},
                                    ],
                                },
                            ],
                        }
                    ],
                }
            )
        if p == '/api/attachment':
            return self.reply(PDF)
        if p == '/api/topics':
            return self.reply(
                {
                    'available': True,
                    'on': True,
                    'preparing': False,
                    'removed': 0,
                    'suggestions': [{'name': 'Banca Esempio', 'words': '@banca.example'}],
                    'topics': [
                        {'id': 't1', 'name': 'Acquisti', 'unread': 1, 'total': 12, 'hidden': False, 'rules': []}
                    ],
                }
            )
        if p == '/api/starred/unread':
            return self.reply({'unread': 1})
        if p == '/api/searches':
            return self.reply(['da:ada@example.com', 'preventivo'])
        if p == '/api/recipients':
            return self.reply(
                [{'name': a, 'address': b} for a, b in PEOPLE if d.get('q', '').lower() in (a + b).lower()]
            )
        if p == '/api/send-limit':
            return self.reply({'files': 18 << 20})
        if p == '/api/send':
            return self.reply({'queued': {'id': 'o1', 'sendAt': iso(time.time() + 10), 'scheduled': False}})
        if p == '/api/office/mine':
            return self.reply({'instead': [], 'below': ['Fiera di maggio']})
        if p == '/api/writing-help':
            return self.reply(
                {'id': 'h1', 'prompt': 'Usa il connettore Posta: leggi la richiesta h1.', 'url': 'about:blank'}
            )
        if p == '/api/writing-help/h1':
            return self.reply(
                {'ok': True}
                if method == 'DELETE'
                else {'id': 'h1', 'state': 'done', 'text': 'Buongiorno,\n\nva bene giovedì alle 10.', 'by': 'Claude'}
            )
        if p.startswith('/api/replies/') and p.endswith('/text'):
            return self.reply(
                {
                    'html': f"<div>Buongiorno {v['to'].split('@')[0].split(' ')[0]},</div><div><br></div><div>ecco il preventivo richiesto.</div>",
                    'text': '',
                }
            )
        if p == '/api/drafts':
            return self.reply({'draft': None})
        if p.startswith('/api/autosaves/'):
            if method == 'PUT':
                SAVED[p] = v
            elif method == 'DELETE':
                SAVED.pop(p, None)
            elif p not in SAVED:
                return self.reply({'error': 'Non c’è più'}, 404)
            else:
                return self.reply(SAVED[p])
            return self.reply({'ok': True})
        if p in FIXED and method == 'GET':
            return self.reply(FIXED[p])
        if p.startswith('/api/signatures'):
            if method == 'GET':
                return self.reply(SIGNATURES)
            n = p.rsplit('/', 1)[-1]
            place = next((i for i, x in enumerate(SIGNATURES) if x['id'] == n), len(SIGNATURES))
            if method == 'DELETE':
                SIGNATURES.pop(place)
                return self.reply({'ok': True})
            SIGNATURES[place : place + 1] = [{**v, 'id': n if method == 'PUT' else f'f{len(SIGNATURES) + 1}'}]
            return self.reply(SIGNATURES[place])
        if p == '/api/places':
            return self.reply(
                {
                    'available': True,
                    'places': [
                        {
                            'title': 'Colosseo',
                            'detail': 'Piazza del Colosseo, 00184 Roma',
                            'address': 'Colosseo, Piazza del Colosseo, 00184 Roma',
                        }
                    ],
                }
            )
        if p == '/api/message/event':
            return self.reply(
                {
                    'title': 'Programma di sabato',
                    'start': iso(NOW + 200000),
                    'end': iso(NOW + 203600),
                    'allDay': False,
                    'location': 'Stazione',
                    'description': '',
                }
            )
        if p == '/api/invite/answer':
            ANSWERS.append(v['answer'])
            return self.reply({'added': 1, 'updated': 0, 'removed': 0})
        if p == '/api/invite/file/keep':
            return self.reply({'added': 1, 'updated': 0, 'removed': 0})
        if p in ('/api/invite', '/api/invite/file'):
            if method == 'POST' and p == '/api/invite':
                return self.reply({'added': 1, 'updated': 0, 'removed': 0})
            return self.reply(
                {
                    'checked': 'saved' in d or v.get('saved') is True,
                    'events': [
                        {
                            'uid': 'i1',
                            'title': 'Riunione del progetto',
                            'start': iso(NOW + 90000),
                            'end': iso(NOW + 93600),
                            'allDay': False,
                            'location': 'Via Roma 1, Torino',
                            'description': '',
                            'recurring': False,
                            'organizer': 'ida@example.org',
                            'guests': [],
                            'join': 'https://meet.example.com/abc',
                            'cancelled': False,
                            'asks': True,
                            'reply': None,
                            'answer': ANSWERS[-1] if ANSWERS else '',
                            'saved': None,
                        }
                    ],
                }
            )
        if p in ('/api/events', '/api/events/search') and method == 'GET':
            g = datetime.date.today()

            def e(n, d, a, b, t, **x):
                f = (
                    lambda h: datetime.datetime.combine(g + datetime.timedelta(days=d), datetime.time.fromisoformat(h))
                    .astimezone(datetime.timezone.utc)
                    .strftime('%Y-%m-%dT%H:%M:%SZ')
                )
                return {
                    'calendarId': 'c1',
                    'href': f'/{n}.ics',
                    'etag': None,
                    'editable': True,
                    'uid': n,
                    'title': t,
                    'start': f(a),
                    'end': f(b),
                    'allDay': False,
                    'location': '',
                    'description': '',
                    'tentative': False,
                    'recurring': False,
                    'repeat': None,
                    'repeatUntil': None,
                    'recurrenceId': None,
                    'organizer': None,
                    'attendees': [],
                    'guests': [],
                    'reminders': [30],
                    'join': None,
                    **x,
                }

            all_day = {
                'allDay': True,
                'start': (g + datetime.timedelta(days=2)).isoformat(),
                'end': (g + datetime.timedelta(days=4)).isoformat(),
                'calendarId': 'c2',
                'editable': False,
            }
            return self.reply(
                {
                    'events': [
                        e(
                            '1',
                            0,
                            '09:00',
                            '10:00',
                            'Riunione',
                            location='Sala grande',
                            attendees=['ida@example.org'],
                            guests=[{'address': 'ida@example.org', 'name': 'Ida Neri', 'state': 'accepted'}],
                            join='https://meet.example.com/abc',
                        ),
                        e('2', 0, '09:30', '11:00', 'Telefonata con Marco'),
                        e('3', 1, '14:00', '15:30', 'Dentista'),
                        e('4', 3, '18:00', '20:00', 'Cena con Ida', recurring=True, repeat='weekly'),
                        e(
                            '5',
                            2,
                            '00:00',
                            '00:00',
                            'Fiera del libro',
                            location='Padiglione 3',
                            description='Ticket: #1234\nKunde: Beispiel GmbH\n\nMail: ida@example.org',
                            **all_day,
                        ),
                    ],
                    'errors': [],
                }
            )
        if p == '/api/notifications':
            self.send_response(200)
            self.send_header('content-type', 'text/event-stream')
            self.send_header('connection', 'close')
            self.end_headers()
            try:
                self.wfile.write(b'event: pronto\ndata: 1\n\n')
                self.wfile.flush()
                sent = len(NOTICES)
                for turn in range(10**9):
                    time.sleep(0.2)
                    for n, a in enumerate(NOTICES[sent:], sent + 2):
                        self.wfile.write(f'event: avviso\ndata: {json.dumps({"id": n, "data": a})}\n\n'.encode())
                    sent = len(NOTICES)
                    if turn % 200 == 0:
                        self.wfile.write(b':\n\n')
                    self.wfile.flush()
            except OSError:
                return
        if p == '/api/prova-avviso':
            NOTICES.append(notice(v.get('how')))
            return self.reply({'ok': True})
        if p == '/api/avatar':
            return self.reply({'error': 'no'}, 404)
        if p == '/auth/logout':
            return self.reply({'ok': True}, set_cookie='posta=; Max-Age=0; Path=/')
        return self.reply([] if method == 'GET' else {'ok': True})

    do_GET = do_POST = do_PUT = do_DELETE = respond


if __name__ == '__main__':
    ThreadingHTTPServer(('127.0.0.1', int(sys.argv[1]) if len(sys.argv) > 1 else 8099), R).serve_forever()
