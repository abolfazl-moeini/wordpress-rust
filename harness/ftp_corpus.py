"""Offline scripts shared by the pinned PemFTP subclass and the Rust vectors."""

SOURCE = 'wp-admin/includes/class-ftp.php'
SCRIPT = 'harness/php/ftp-golden.php'
PREFIX = 'ftp_base::'


def program(args=(), replies=(), **state):
    return {'calls': [list(args)], 'replies': list(replies), **state}


def reply(code, text=''):
    return [code, text]


def command(args=()):
    return [program(args, [reply(250)]), program(args, [reply(550)]), program(args, [None])]


def listing(args):
    return [
        program(args, [reply(150), reply(226)], data='first\r\n\nsecond name\rthird'),
        program(args, [reply(150), reply(226)], data=''),
        program(args, [reply(150), reply(226)], data=False),
        program(args, [reply(150), reply(421)], data='ignored'),
        program(args, [reply(150), None], data='ignored'),
        program(args, [reply(250)]),
        program(args, [reply(550)]),
        program(args, [None]),
        program(args, prepare=False),
    ]


FEAT = '211-Features\r\n SIZE\r\n REST STREAM\r\n UTF8\r\n211 End\r\n'
EXISTS = [
    program(['example'], [reply(350), reply(226)]),
    program(['example'], [reply(550), reply(426), reply(226)]),
    program(['example'], [reply(350), reply(500)]),
    program(['example'], [None]),
]

PROGRAMS = {
    'SendMSG': [
        {'calls': [[], ['line'], ['no line', False], ['é'], ['0']]},
        program(['quiet'], verbose=False),
    ],
    'SetType': [{'calls': [[], [0], [1], [88], [-1]]}, program([88], verbose=False)],
    '_settype': [
        program([1]),
        program([1], [reply(200)], ready=True),
        program([1], [reply(500)], ready=True),
        program([1], [None], ready=True, current_type=0),
        {'calls': [[1], [1], [], [88]], 'replies': [reply(200), reply(200)], 'ready': True},
    ],
    'Passive': [
        {'calls': [[], [False], [True], [None]]},
        {'calls': [[], [False], [], [True]], 'port_available': True},
    ],
    'SetTimeout': [
        {'calls': [[45], [], [-1]]},
        program([12], connected=True),
        program([12], connected=True, timeout_ok=False),
    ],
    'quit': [
        program(),
        program(connected=True),
        program(replies=[reply(221)], connected=True, ready=True),
        program(replies=[reply(500)], connected=True, ready=True),
        program([True], [reply(500)], connected=True, ready=True),
        program([True], [None], connected=True, ready=True),
        program(replies=[None], connected=True, ready=True),
    ],
    'login': [
        program(replies=[reply(230), reply(211, FEAT)]),
        program(['user', 'example'], [reply(331), reply(230), reply(211, FEAT)]),
        program(['user'], [reply(332), reply(230), reply(500)]),
        program(replies=[reply(230)], features=[['SIZE', []]]),
        program(replies=[reply(530)]),
        program(replies=[reply(331), reply(530)]),
        program(replies=[None]),
        program(replies=[reply(331), None]),
    ],
    'pwd': [
        program(replies=[reply(257, '257 "/a path" is current\r\n')]),
        program(replies=[reply(257, '257 "/a""b" trailing')]),
        program(replies=[reply(257, '257 ""')]),
        program(replies=[reply(250, 'unformatted')]),
        *command()[1:],
    ],
    'cdup': command(),
    'chdir': command(['a path']),
    'rmdir': command(['a path']),
    'mkdir': command(['a path']),
    'rename': [
        program(['from', 'to'], [reply(350), reply(250)]),
        program(['from', 'to'], [reply(350), reply(550)]),
        program(['from', 'to'], [reply(350), None]),
        *command(['from', 'to']),
    ],
    'filesize': [
        program(['file']),
        *[program(['file'], [reply(213, message)], features=[['SIZE', []]])
          for message in ('213 00042 bytes', '213 0', '213  42', 'unformatted')],
        program(['file'], [reply(550)], features=[['SIZE', []]]),
        program(['file'], [None], features=[['SIZE', []]]),
    ],
    'abort': [
        *command(),
        program(replies=[reply(426), reply(226)]),
        program(replies=[reply(426), reply(500)]),
        program(replies=[reply(426), None]),
    ],
    'systype': [
        program(replies=[reply(215, '215 UNIX Type: L8')]),
        program(replies=[reply(215, '215  UNIX Type: L8')]),
        *command()[1:],
    ],
    'delete': command(['a path']),
    'site': [*command(['HELP']), program(['HELP', 'custom'], [reply(200)])],
    'chmod': [*command(['a path', 0o755]), program(['file', 0], [reply(200)])],
    'restore': [
        program(['12']),
        program(['12'], features=[['REST', ['STREAM']]], current_type=0),
        *[program(['12'], [response], features=[['REST', ['STREAM']]], current_type=1)
          for response in (reply(350), reply(501), None)],
    ],
    'features': [
        program(replies=[reply(211, FEAT)]),
        program(replies=[reply(211, '211-begin\r\n SIZE a  b\r\nSIZE c\n \n211 End')]),
        program(replies=[reply(211)], features=[['SIZE', []]]),
        program(replies=[reply(500)], features=[['SIZE', []]]),
        program(replies=[None]),
    ],
    'rawlist': [*listing(['folder name', '-la']), program(['0', '0'], [reply(250)])],
    'nlist': [*listing(['folder name', '-a']), program(replies=[reply(250)])],
    'is_exists': EXISTS,
    'file_exists': EXISTS,
    '_checkCode': [program(code=code) for code in [-1, 0, 1, 199, 399, 400, 550]],
    '_list': [*listing([' -a folder', 'NLST', 'test']), program(replies=[reply(250)])],
    'PushError': [
        {'calls': [['one', 'reason'], ['two', 'message', 'detail'], ['three', '', '0']]},
        program(['one', 'reason', False], verbose=False),
    ],
    'PopError': [
        program(),
        {'calls': [[], [], []], 'errors': [['one', 'first'], ['two', 'last', 'detail']]},
    ],
}

GOLDENS = {PREFIX + method: (SOURCE, len(programs)) for method, programs in PROGRAMS.items()}


def programs_for(function):
    return PROGRAMS[function.removeprefix(PREFIX)]
