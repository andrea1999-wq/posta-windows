"""What the pretend server knows: people, mailboxes, mail, calendars and settings, all made up."""

import datetime
import time

NOW = time.time()


def iso(s):
    return datetime.datetime.fromtimestamp(s, datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.000Z')


PEOPLE = [
    ('Ada Lovelace', 'ada@example.com'),
    ('Bottega Verdi', 'novita@bottega.example'),
    ('Ida Neri', 'ida@example.org'),
    ('Trasporti Rapidi', 'spedizioni@trasporti.example'),
    ('Marco Galli', 'marco@example.net'),
    ('Banca Esempio', 'avvisi@banca.example'),
]
SUBJECTS = [
    ('Programma di sabato', 'Ci vediamo alle dieci davanti alla stazione, poi si prosegue a piedi fino al lago.'),
    ('Le novità di dicembre', 'Tre idee per la tavola delle feste e la spedizione gratuita fino a domenica.'),
    ('Preventivo per la cucina', 'Ti allego il preventivo aggiornato con le misure nuove del piano.'),
    ('Il tuo pacco è in consegna', 'Il corriere passerà oggi tra le 14 e le 18.'),
    ('Re: Libro in prestito', 'Certo, tienilo pure fino a gennaio, non ho fretta.'),
    ('Estratto conto disponibile', 'Il documento di novembre è pronto nella tua area riservata.'),
]
ME = {
    'id': 'u1',
    'name': 'Prova',
    'username': 'prova',
    'manager': True,
    'role': 'owner',
    'twoFactor': False,
    'hasPassword': True,
    'version': '1.30.0',
    'oauth': ['microsoft'],
    'accountDefaults': {},
    'preferences': {
        'accountSounds': {},
        'assistantDirect': True,
        'calendarAlerts': {
            'enabled': True,
            'content': 'full',
            'timed': [30],
            'allDay': [900],
            'forAll': False,
            'muted': [],
            'lateMinutes': 15,
            'refreshMinutes': 10,
        },
        'inviteTarget': '',
        'signatureUse': {'line': True, 'photo': 800, 'boxes': {'': {'fresh': 'f1', 'reply': None}}},
        'theme': 'light',
        'accent': 'blue',
        'language': None,
        'markReadOnOpen': True,
        'blockTrackers': True,
        'alwaysShowImages': False,
        'imagesEverywhere': False,
        'contactPhotos': True,
        'askTracking': False,
        'smartInbox': True,
        'pageSize': 50,
        'spamFilter': True,
        'notifyPeopleOnly': False,
        'notificationContent': 'preview',
        'undoSendSeconds': 10,
        'signature': 'Prova',
        'signatures': {},
    },
}
MAILBOXES = [
    {
        'id': 'casa',
        'name': 'Casa',
        'email': 'prova@example.com',
        'color': '#0a64f0',
        'provider': 'imap',
        'displayName': 'Prova Esempio',
        'appendSent': True,
        'oauth': None,
        'imap': {'host': 'imap.gmail.com', 'port': 993, 'tls': 'tls', 'user': 'prova'},
        'smtp': {'host': 'smtp.example.com', 'port': 465, 'tls': 'tls', 'user': 'prova'},
    },
    {
        'id': 'lavoro',
        'name': 'Lavoro',
        'email': 'prova@lavoro.example',
        'color': '#c2570c',
        'provider': 'imap',
        'displayName': 'Prova Esempio',
        'appendSent': True,
        'oauth': None,
        'imap': {'host': 'imap.example.com', 'port': 993, 'tls': 'tls', 'user': 'prova'},
        'smtp': {'host': 'smtp.example.com', 'port': 465, 'tls': 'tls', 'user': 'prova'},
    },
]
FOLDERS = [
    ('INBOX', 'Posta in arrivo', None),
    ('Sent', 'Sent', 'sent'),
    ('Drafts', 'Drafts', 'drafts'),
    ('Archive', 'Archive', 'archive'),
    ('Junk', 'Junk', 'junk'),
    ('Trash', 'Trash', 'trash'),
    ('Viaggi', 'Viaggi', None),
]
MAIL = []
for n in range(60):
    c, (o, t) = PEOPLE[n % 6], SUBJECTS[n % 6]
    MAIL.append(
        {
            'accountId': 'casa' if n % 3 else 'lavoro',
            'folder': 'INBOX',
            'uid': 1000 - n,
            'uidValidity': '1',
            'messageId': f'<{n}@example>',
            'inReplyTo': None,
            'references': [],
            'subject': o,
            'from': [{'name': c[0], 'address': c[1], 'photo': ''}],
            'to': [{'name': 'Prova', 'address': 'prova@example.com'}],
            'date': iso(NOW - n * 9000),
            'arrived': int((NOW - n * 9000) * 1000),
            'snippet': t,
            'seen': n > 4 or n == 2,
            'flagged': n in (2, 8),
            'answered': n == 5,
            'draft': False,
            'hasAttachments': n % 6 == 2,
            'size': 4000,
            'category': 'newsletter' if n % 6 == 1 else 'person',
        }
    )
# One sent with the reading pixel: the list of those opens this very one, whose subject nobody could search for.
MAIL.append(
    {
        **MAIL[2],
        'accountId': 'casa',
        'folder': 'Sent',
        'uid': 31,
        'messageId': '<1@x>',
        'subject': '7',
        'from': [{'name': 'Prova', 'address': 'prova@example.com'}],
        'to': [{'name': 'Ida Neri', 'address': 'ida@example.org'}],
        'seen': True,
        'flagged': False,
        'hasAttachments': False,
        'reads': {'opens': 2, 'first': iso(NOW - 80000), 'last': iso(NOW - 4000), 'auto': False},
    }
)
# A conversation long enough to be summed up.
for n, (who, t) in enumerate(
    [
        (PEOPLE[4], 'Quando ci vediamo per la fiera?'),
        (('Prova', 'prova@example.com'), 'Per me va bene giovedì.'),
        (PEOPLE[4], 'Allora giovedì alle 15, porto io i cataloghi.'),
    ]
):
    MAIL.append(
        {
            **MAIL[4],
            'accountId': 'casa',
            'uid': 40 + n,
            'messageId': f'<fiera{n}@x>',
            'inReplyTo': f'<fiera{n - 1}@x>' if n else None,
            'references': [f'<fiera{k}@x>' for k in range(n)],
            'subject': ('Re: ' if n else '') + 'Stand alla fiera',
            'from': [{'name': who[0], 'address': who[1], 'photo': ''}],
            'date': iso(NOW - 800000 + n * 3000),
            'arrived': int((NOW - 800000 + n * 3000) * 1000),
            'snippet': t,
            'seen': True,
            'answered': False,
        }
    )
# Certified mail: the envelope of the provider, with the message inside as an attachment.
MAIL.append(
    {
        **MAIL[4],
        'accountId': 'casa',
        'uid': 30,
        'messageId': '<pec@x>',
        'subject': 'POSTA CERTIFICATA: Convocazione',
        'from': [{'name': 'Per conto di: studio@pec.example', 'address': 'posta-certificata@gestore.example'}],
        'date': iso(NOW - 700000),
        'arrived': int((NOW - 700000) * 1000),
        'snippet': 'Messaggio di posta certificata',
        'hasAttachments': True,
        'seen': True,
    }
)
PEC = {
    'pec': {'kind': 'message', 'receipt': ''},
    'text': 'Il giorno indicato il messaggio è stato inviato da studio@pec.example. Il messaggio originale è incluso in allegato.',
    'html': None,
    'htmlStyle': None,
    'remoteContentBlocked': 0,
    'trackers': None,
    'attachments': [
        {
            'filename': 'postacert.eml',
            'mimeType': 'message/rfc822',
            'size': 9000,
            'index': 0,
            'part': '2',
            'inline': False,
        },
        {'filename': 'daticert.xml', 'mimeType': 'application/xml', 'size': 900, 'index': 1, 'inline': False},
    ],
}
ENCLOSED = {
    'subject': 'Convocazione',
    'text': 'Gentile cliente,\n\nl’assemblea è convocata per il 14 gennaio alle 18.\n\nLo studio',
    'html': None,
    'css': '',
    'htmlStyle': None,
    'remoteContentBlocked': 0,
    'attachments': [
        {'filename': 'convocazione.pdf', 'mimeType': 'application/pdf', 'size': 52000, 'index': 0, 'inline': False}
    ],
}
# Turned off, it hangs up on everybody.
TURNED_OFF = []
HTML = {
    1: '<table width="100%" style="background:#f3efe6"><tr><td align="center"><table width="560" style="background:#ffffff;font-family:sans-serif"><tr><td style="background:#1f5c43;color:#ffffff;padding:28px;font-size:26px;text-align:center">Bottega Verdi</td></tr><tr><td style="padding:28px;color:#333333;font-size:16px;line-height:1.5"><h2>Le novità di dicembre</h2>Tre idee per la tavola delle feste e la spedizione gratuita fino a domenica.<p><a href="https://bottega.example/" style="background:#1f5c43;color:#ffffff;padding:12px 24px;text-decoration:none">Guarda le idee</a></p></td></tr></table></td></tr></table>'
}
# Heavier than the 2 MB WebView2 takes as a string. Only in the first newsletter: in all of them, the copy for when the server is away wouldn't be ready in time.
HEAVY = '<img alt="" style="display:none" src="data:image/png;base64,' + 'A' * 2400000 + '">'
REQUESTS = []
SAVED = {}
UNSUBSCRIBED = set()
# Messages whose warning was said to be wrong.
WRONG = set()
# What the real server sends for new mail: "una", or several together with "items" one by one; "letta" when it's read elsewhere.
NOTICES = []


def notice(kind):
    def one(c, n, who, o, t):
        return {'title': who, 'body': f'{o}\n{t}', 'tag': f'{c}:{n}', 'url': f'/?open={c}.1.{n}', 'preview': True}

    if kind == 'promemoria':
        return {
            'title': 'Riunione',
            'body': 'fra 10 minuti · 28 dic 2026, 15:00 – 16:00',
            'tag': 'evento:abc',
            'url': '/calendar?day=2026-12-28',
            'event': True,
            'join': 'https://meet.example.com/x',
        }
    if kind == 'letta':
        return {'type': 'clear', 'tags': ['casa:998']}
    if kind == 'una':
        return {
            **one(
                'lavoro',
                1000,
                'Ada Lovelace',
                'Nota sul motore',
                'Ti mando gli appunti con la correzione alla tabella: manca solo l’ultima riga, la guardiamo insieme domani mattina?',
            ),
            'account': 'prova@lavoro.example',
        }
    l = [
        one('casa', 999, 'Bottega Verdi', 'Le novità di dicembre', 'Tre idee per la tavola'),
        one('casa', 998, 'Ida Neri', 'Preventivo', 'Ciao, ecco il preventivo.'),
        one('casa', 997, 'Trasporti Rapidi', 'In consegna', 'Arriva oggi'),
    ]
    return {
        'title': '3 nuovi messaggi in Casa',
        'body': 'riassunto',
        'tag': 'casa:batch',
        'url': '/',
        'account': 'prova@example.com',
        'items': l,
    }


ANSWERS = []
SIGNATURES = [
    {
        'id': 'f1',
        'name': 'Lavoro',
        'html': '<table style="border-collapse:collapse"><tbody><tr><td style="padding:0 14px 0 0;border-right:3px solid #1c7ed6"><b style="color:#1c7ed6;font-size:17px">Ada Lovelace</b><br>Direttrice</td><td style="padding:0 0 0 14px">+39 02 1234567<br><a href="https://example.com">example.com</a></td></tr></tbody></table>',
        'accountId': None,
        'template': False,
        'design': None,
    },
    {
        'id': 'f2',
        'name': 'Casa',
        'html': '<div>Ciao, Ada</div>',
        'accountId': 'casa',
        'template': False,
        'design': None,
    },
    {
        'id': 'f3',
        'name': 'Bottega',
        'html': '<div><i>La Bottega</i></div>',
        'accountId': None,
        'template': True,
        'design': None,
    },
]


def calendar(n, name, color, writable):
    return {'id': n, 'name': name, 'color': color, 'visible': True, 'writable': writable}


def three(t):
    return dict(zip(('accounts', 'sends', 'cache'), t))


def user(n, name, role, last_seen, two_factor, usage, limits, me=False, own=(None, None, None)):
    return {
        'id': n,
        'name': name,
        'role': role,
        'me': me,
        'twoFactor': two_factor,
        'createdAt': iso(NOW - 9000000),
        'lastSeen': last_seen and iso(NOW - last_seen),
        **three(usage),
        'limits': three(limits),
        'ownLimits': three(own),
    }


FIXED = {
    '/api/calendars': [
        {
            'id': 's1',
            'name': 'Prova',
            'kind': 'caldav',
            'host': 'cal.example.com',
            'user': 'prova',
            'calendars': [calendar('c1', 'Personale', '#0a64f0', True)],
        },
        {
            'id': 's2',
            'name': 'Eventi in città',
            'kind': 'ics',
            'host': 'citta.example',
            'user': '',
            'calendars': [calendar('c2', 'Eventi in città', '#bd4d08', False)],
        },
    ],
    '/api/transfers': [
        {
            'id': 'e1',
            'kind': 'export',
            'state': 'running',
            'accountId': 'casa',
            'done': 1200,
            'skipped': 0,
            'failed': 0,
            'percent': 42,
            'error': None,
        },
        {
            'id': 'i1',
            'kind': 'import',
            'state': 'done',
            'accountId': 'lavoro',
            'done': 310,
            'skipped': 12,
            'failed': 1,
            'percent': 100,
            'error': None,
        },
    ],
    '/api/replies': {
        'own': [
            {
                'id': 'r1',
                'name': 'Invio del preventivo',
                'html': '<div>Buongiorno {{destinatario}},</div><div><br></div><div>ecco il preventivo richiesto.</div>',
            },
            {'id': 'r2', 'name': 'Orari', 'html': '<div>Siamo aperti <b>dalle 9 alle 18</b>.</div>'},
        ],
        'shared': [
            {
                'id': 'r3',
                'name': 'Assistenza',
                'html': '<div>Abbiamo ricevuto la richiesta.</div>',
                'accounts': ['casa'],
            }
        ],
    },
    '/api/away': {
        'own': {
            'on': True,
            'from': '2026-12-24',
            'until': '2027-01-06',
            'subject': '',
            'text': 'Sono via fino al 6 gennaio.',
            'accounts': ['casa'],
        },
        'office': [
            {
                'accountId': 'lavoro',
                'away': {
                    'on': True,
                    'from': None,
                    'until': None,
                    'subject': '',
                    'text': 'Chiuso per ferie.',
                    'accounts': [],
                },
            }
        ],
        'active': [{'accountId': 'casa', 'office': False}, {'accountId': 'lavoro', 'office': True}],
    },
    '/api/awaited': {
        'messages': [
            {
                'id': 'w1',
                'accountId': 'casa',
                'messageId': '<1@x>',
                'until': iso(NOW - 4000),
                'late': True,
                'subject': '7',
                'to': [{'name': 'Ida Neri', 'address': 'ida@example.org'}],
                'sentAt': iso(NOW - 260000),
            },
            {
                'id': 'w2',
                'accountId': 'lavoro',
                'messageId': '<w2@x>',
                'until': iso(NOW + 180000),
                'late': False,
                'subject': 'Offerta per la fiera',
                'to': [{'name': '', 'address': 'marco@example.net'}],
                'sentAt': iso(NOW - 80000),
            },
        ]
    },
    '/api/awaited/w1/open': {'url': '/mail/casa/Sent?open=casa.1.31'},
    '/api/subscriptions': {
        'senders': [
            {
                'accountId': 'casa',
                'address': 'novita@bottega.example',
                'name': 'Bottega Verdi',
                'count': 14,
                'last': iso(NOW - 9000),
                'message': None,
                'unsubscribe': {'kind': 'click'},
                'unsubscribedAt': None,
            },
            {
                'accountId': 'casa',
                'address': 'offerte@viaggi.example',
                'name': 'Viaggi Esempio',
                'count': 6,
                'last': iso(NOW - 90000),
                'message': None,
                'unsubscribe': {'kind': 'mail', 'mailto': 'mailto:via@viaggi.example?subject=Cancellami'},
                'unsubscribedAt': iso(NOW - 900000),
            },
        ],
        'mailboxes': [
            {
                'accountId': 'casa',
                'scanned': 900,
                'total': 900,
                'scanning': False,
                'complete': True,
                'limited': False,
                'error': None,
            }
        ],
    },
    '/api/tracked': {
        'messages': [
            {
                'accountId': 'casa',
                'messageId': '<1@x>',
                'subject': '7',
                'to': [{'name': 'Ida Neri', 'address': 'ida@example.org'}],
                'sentAt': iso(NOW - 90000),
                'reads': {'opens': 2, 'first': iso(NOW - 80000), 'last': iso(NOW - 4000)},
            },
            {
                'accountId': 'casa',
                'messageId': '<2@x>',
                'subject': 'Auguri',
                'to': [{'name': '', 'address': 'marco@example.net'}],
                'sentAt': iso(NOW - 190000),
                'reads': {'opens': 0},
            },
        ]
    },
    '/api/outbox': [
        {
            'id': 'o7',
            'accountId': 'casa',
            'subject': 'Auguri di buon anno',
            'to': [{'name': 'Ida Neri', 'address': 'ida@example.org'}],
            'sendAt': iso(NOW + 90000),
            'scheduled': True,
            'state': 'waiting',
            'attempts': 0,
            'error': None,
        }
    ],
    '/api/users': {
        'limits': {'accounts': 5, 'sends': 200, 'cache': 50},
        'invites': [{'id': 'i1', 'note': 'Marco', 'createdAt': iso(NOW - 200000), 'expiresAt': iso(NOW + 404800)}],
        'users': [
            user('u1', 'prova', 'owner', 9000, True, (3, 12, 38 << 20), (0, 0, 0), me=True),
            user('u2', 'ada', 'manager', 99000, True, (2, 170, 21 << 20), (5, 200, 50)),
            user('u3', 'ida', 'user', 400000, False, (5, 3, 64 << 20), (5, 200, 0), own=(None, None, 0)),
            user('u4', 'sam', 'user', None, False, (0, 0, 0), (5, 200, 50)),
        ],
    },
    '/api/2fa': {'enabled': False, 'recoveryCodes': 0},
    '/api/passkeys': {
        'available': True,
        'passkeys': [{'id': 'p1', 'name': 'Telefono', 'createdAt': iso(NOW - 9000000), 'lastUsed': iso(NOW - 9000)}],
    },
    '/api/sessions': [
        {
            'id': 'a',
            'userAgent': 'Windows NT 10.0 PostaApp/1.13',
            'ip': '192.0.2.1',
            'lastUsed': iso(NOW),
            'current': True,
        },
        {
            'id': 'b',
            'userAgent': 'Linux; Android 16 PostaApp/1.13',
            'ip': '192.0.2.7',
            'lastUsed': iso(NOW - 9000),
            'current': False,
        },
    ],
    '/api/security-events': [
        {
            'kind': 'login',
            'at': iso(NOW - 9000),
            'ip': '192.0.2.7',
            'userAgent': 'Android PostaApp/1.13',
            'detail': '',
            'failed': False,
        },
        {
            'kind': 'wrong-password',
            'at': iso(NOW - 99000),
            'ip': '198.51.100.4',
            'userAgent': 'Mozilla/5.0 (Windows NT 10.0) Firefox/140',
            'detail': '',
            'failed': True,
        },
    ],
    '/api/assistants': {
        'url': 'https://posta.example.com/mcp',
        'tokens': [
            {
                'id': 'k1',
                'name': 'Claude',
                'scopes': ['mail:read', 'calendar:read'],
                'accounts': None,
                'expiresAt': None,
                'lastUsed': None,
                'lastIp': None,
            }
        ],
    },
    '/api/assistants/activity': [],
    '/api/server/oauth': [
        {
            'provider': 'google',
            'clientId': None,
            'fixed': False,
            'redirect': 'https://posta.example.com/auth/google/callback',
        },
        {
            'provider': 'microsoft',
            'clientId': '12345678-1234-1234-1234-1234567890ab',
            'fixed': False,
            'redirect': 'https://posta.example.com/auth/microsoft/callback',
        },
    ],
    '/api/drives': {'drives': [{'id': 'd1', 'kind': 'google', 'email': 'prova@example.com'}], 'available': []},
    '/api/drives/check': {'google': 'none'},
    '/api/spam': {'spam': 14, 'ham': 220, 'errors': []},
    '/api/star-rules': [{'id': 'r1', 'all': True, 'conditions': [{'in': 'subject', 'words': 'fattura'}]}],
    '/api/pixel-allowed': ['novita@bottega.example'],
    '/api/image-domains': [{'domain': 'example.org', 'display': 'example.org'}],
}


def pdf(pages):
    """A true PDF, with a link on the first page and a font it doesn't carry."""
    o = [
        b'<</Type/Catalog/Pages 2 0 R>>',
        None,
        b'<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>',
        b'<</Type/Annot/Subtype/Link/Rect[72 690 300 712]/Border[0 0 0]/A<</S/URI/URI(https://example.com/)>>>>',
    ]
    children = []
    for n in range(pages):
        s = f'BT /F 28 Tf 72 740 Td (Preventivo, pagina {n + 1}) Tj /F 14 Tf 0 -44 Td (Un collegamento, e poi del testo.) Tj ET'.encode()
        o += [
            b'<</Length %d>>stream\n%s\nendstream' % (len(s), s),
            b'<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F 3 0 R>>>>/Contents %d 0 R%s>>'
            % (len(o) + 1, b'/Annots[4 0 R]' if n == 0 else b''),
        ]
        children.append(b'%d 0 R' % len(o))
    o[1] = b'<</Type/Pages/Count %d/Kids[%s]>>' % (pages, b' '.join(children))
    b = b'%PDF-1.4\n'
    offsets = []
    for n, x in enumerate(o, 1):
        offsets.append(len(b))
        b += b'%d 0 obj%s endobj\n' % (n, x)
    x = len(b)
    return (
        b
        + b'xref\n0 %d\n0000000000 65535 f \n' % (len(o) + 1)
        + b''.join(b'%010d 00000 n \n' % d for d in offsets)
        + b'trailer<</Size %d/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF' % (len(o) + 1, x)
    )


PDF = pdf(3)
