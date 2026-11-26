"""Offline differential suites for remaining ftp_base, ftp_pure, and ftp_sockets methods."""

SCRIPT = 'harness/php/ftp-ext-golden.php'

FTP_BASE_SOURCE = 'wp-admin/includes/class-ftp.php'
FTP_PURE_SOURCE = 'wp-admin/includes/class-ftp-pure.php'
FTP_SOCKETS_SOURCE = 'wp-admin/includes/class-ftp-sockets.php'


def base_prog(args=(), replies=(), **state):
    return {'calls': [list(args)], 'replies': list(replies), **state}


def reply(code, text=''):
    return [code, text]


FEAT = '211-Features\r\n SIZE\r\n MDTM\r\n REST STREAM\r\n211 End\r\n'

BASE_PROGRAMS = {
    'ftp_base::__construct': [
        base_prog([]),
        base_prog([True, True, True]),
        base_prog([False, True, False]),
    ],
    'ftp_base::ftp_base': [
        base_prog([]),
        base_prog([True]),
    ],
    'ftp_base::SetUmask': [
        {'calls': [[], [0o022], [0o077], [0]]},
        base_prog([0o022], verbose=False),
    ],
    'ftp_base::SetServer': [
        base_prog(['127.0.0.1']),
        base_prog(['127.0.0.1', 2121, False]),
        base_prog(['127.0.0.1', '21']),
        base_prog(['0.0.0.0', 21]),
        base_prog(['not_an_ip_address', 21]),
        base_prog(
            ['127.0.0.1', 2121, True],
            [reply(221), reply(220, '220 hi\r\n'), reply(215, '215 UNIX Type: L8'), reply(211, FEAT)],
            connected=True,
            ready=True,
            connect_ok=True,
        ),
        base_prog(
            ['127.0.0.1', 2121, True],
            [reply(500)],
            connected=True,
            ready=True,
            connect_ok=False,
        ),
    ],
    'ftp_base::connect': [
        base_prog([], ready=True),
        base_prog(['not_an_ip']),
        base_prog([], host='127.0.0.1', fullhost='localhost', port=21, connect_ok=False),
        base_prog(
            ['127.0.0.1'],
            [reply(220, '220 Ready\r\n'), reply(215, '215 UNIX Type: L8'), reply(211, FEAT)],
            connect_ok=True,
        ),
        base_prog(
            ['127.0.0.1'],
            [reply(120, '120 Soon\r\n'), reply(220, '220 Ready\r\n'), reply(215, '215 Windows_NT'), reply(500)],
            connect_ok=True,
        ),
        base_prog(
            ['127.0.0.1'],
            [reply(220, '220 Ready\r\n'), reply(215, '215 MacOS'), reply(500)],
            connect_ok=True,
        ),
        base_prog(
            ['127.0.0.1'],
            [reply(220, '220 Ready\r\n'), reply(500), reply(500)],
            connect_ok=True,
        ),
        base_prog(['127.0.0.1'], [reply(421)], connect_ok=True),
        base_prog(['127.0.0.1'], [None], connect_ok=True),
    ],
    'ftp_base::parselisting': [
        base_prog(['-rw-r--r-- 1 user group 1234 Jan 05 2024 hello.txt']),
        base_prog(['drwxr-xr-x 2 root wheel 4096 Dec 31 23:59 my dir name']),
        base_prog(['lrwxrwxrwx 1 user group 11 Mar 15 2023 link -> target']),
        base_prog(['-rw-r--r-- 1 user group 512 2024-06-15 14:30 iso.txt']),
        base_prog(['total 42']),
        base_prog(['']),
        base_prog(['05-14-24  02:30PM       <DIR>          Windows Dir'], os_remote='w'),
        base_prog(['12-01-99  09:05AM                 2048 legacy.dat'], os_remote='w'),
        base_prog(['not a windows line'], os_remote='w'),
    ],
    'ftp_base::mdtm': [
        base_prog(['file.txt']),
        base_prog(['file.txt'], [reply(213, '213 20240615143045\r\n')], features=[['MDTM', []]]),
        base_prog(['file.txt'], [reply(550)], features=[['MDTM', []]]),
        base_prog(['file.txt'], [None], features=[['MDTM', []]]),
    ],
    'ftp_base::fget': [
        base_prog(['file.txt', 0], [reply(150), reply(226)], data='hello world'),
        base_prog(['file.bin', 0], [reply(150), reply(226)], data='binarydata'),
        base_prog(
            ['file.bin', 3],
            [reply(350), reply(150), reply(226)],
            data='XYZ',
            can_restore=True,
            current_type=1,
            features=[['REST', ['STREAM']]],
            initial_fp='abcdef',
        ),
        base_prog(['file.txt', 0], prepare=False),
        base_prog(['file.txt', 0], [reply(550)]),
        base_prog(['file.txt', 0], [reply(150), reply(426)], data='partial'),
    ],
    'ftp_base::get': [
        base_prog(['remote.txt', '$TMP/out.txt', 0], [reply(150), reply(226)], data='downloaded'),
        base_prog(
            ['remote.bin', '$TMP/existing.bin', 0],
            [reply(150), reply(226)],
            data='newbytes',
            files={'existing.bin': 'old'},
        ),
        base_prog(['remote.txt', '$TMP/no_such_dir/out.txt', 0]),
        base_prog(['remote.txt', '$TMP/fail.txt', 0], prepare=False),
        base_prog(['remote.txt', '$TMP/fail2.txt', 0], [reply(550)]),
    ],
    'ftp_base::fput': [
        base_prog(['remote.txt', 0], [reply(150), reply(226)], initial_fp='upload text'),
        base_prog(
            ['remote.bin', 4],
            [reply(350), reply(150), reply(226)],
            initial_fp='0123456789',
            can_restore=True,
            current_type=1,
            features=[['REST', ['STREAM']]],
        ),
        base_prog(['remote.txt', 0], prepare=False, initial_fp='x'),
        base_prog(['remote.txt', 0], [reply(550)], initial_fp='x'),
        base_prog(['remote.txt', 0], [reply(150), reply(426)], initial_fp='x'),
    ],
    'ftp_base::put': [
        base_prog(['$TMP/missing.txt', 'remote.txt', 0]),
        base_prog(
            ['$TMP/send.txt', 'remote.txt', 0],
            [reply(150), reply(226)],
            files={'send.txt': 'payload'},
        ),
        base_prog(
            ['$TMP/send.bin', 'remote.bin', 0],
            [reply(550)],
            files={'send.bin': 'abc'},
        ),
        base_prog(
            ['$TMP/send.txt', 'remote.txt', 0],
            prepare=False,
            files={'send.txt': 'abc'},
        ),
    ],
    'ftp_base::mput': [
        base_prog(['$TMP/missing', 'dest', False]),
        base_prog(
            ['$TMP/one.txt', 'dest/one.txt', False],
            [reply(150), reply(226)],
            files={'one.txt': 'single'},
        ),
        base_prog(
            ['$TMP/empty_dir', 'dest', False],
            [reply(350), reply(226)],
            files={'empty_dir': None},
        ),
        base_prog(
            ['$TMP/tree', 'dest', False],
            [reply(550), reply(226), reply(257), reply(150), reply(226)],
            files={'tree/a.txt': 'alpha'},
        ),
    ],
    'ftp_base::mget': [
        base_prog(['rem', '$TMP/out', False], [reply(550)]),
        base_prog(['rem', '$TMP/out', False], [reply(150), reply(226)], data=''),
        base_prog(
            ['rem', '$TMP/no_parent/out', False],
            [reply(150), reply(226)],
            data='-rw-r--r-- 1 u g 5 Jan 05 2024 a.txt\r\n',
        ),
        base_prog(
            ['rem', '$TMP/out', False],
            [reply(150), reply(226)],
            data='drwxr-xr-x 2 u g 40 Jan 05 2024 .\r\ndrwxr-xr-x 2 u g 40 Jan 05 2024 ..\r\n',
        ),
        base_prog(
            ['rem', '$TMP/out', False],
            [reply(150), reply(226), reply(550)],
            data='-rw-r--r-- 1 u g 5 Jan 05 2024 a.txt\r\n',
        ),
    ],
    'ftp_base::mdel': [
        base_prog(['rem', False], [reply(550)]),
        base_prog(
            ['rem', False],
            [reply(150), reply(226), reply(250), reply(250)],
            data='-rw-r--r-- 1 u g 5 Jan 05 2024 a.txt\r\n',
        ),
        base_prog(
            ['rem', False],
            [reply(150), reply(226), reply(550), reply(550)],
            data='-rw-r--r-- 1 u g 5 Jan 05 2024 a.txt\r\n',
        ),
    ],
    'ftp_base::mmkdir': [
        base_prog(['', 0o755]),
        base_prog(['/', 0o755], [reply(550), reply(226)]),
        base_prog(['/a', 0o755], [reply(350), reply(226)]),
        base_prog(
            ['/a/b', 0o755],
            [reply(550), reply(226), reply(350), reply(226), reply(257), reply(200)],
        ),
    ],
    'ftp_base::dirlist': [
        base_prog(['rem'], [reply(550)]),
        base_prog(
            ['rem'],
            [reply(150), reply(226)],
            data='total 2\r\ndrwxr-xr-x 2 u g 40 Jan 05 2024 .\r\ndrwxr-xr-x 2 u g 40 Jan 05 2024 ..\r\n-rw-r--r-- 1 u g 10 Jan 05 2024 file.txt\r\n',
        ),
    ],
    'ftp_base::glob_regexp': [
        base_prog(['foo', 'foobar']),
        base_prog(['^foo$', 'foobar']),
        base_prog(['^foo$', '^foo$']),
        base_prog(['a/b', 'x/a/b/y']),
    ],
    'ftp_base::glob_pattern_match': [
        base_prog(['*.txt', '^.*.txt$']),
        base_prog(['a?b', 'axb']),
        base_prog(['plain', '^plain$']),
        base_prog(['a**b', 'ab']),
    ],
    'ftp_base::glob': [
        base_prog(['plain', ['^plain$', 'other']]),
        base_prog(['nomatch', ['a', 'b']]),
        base_prog(['$TMP/nope/file', None]),
    ],
}

PURE_PROGRAMS = {
    'ftp_pure::__construct': [
        {'op': '__construct', 'args': []},
        {'op': '__construct', 'args': [True, True]},
    ],
    'ftp_pure::_settimeout': [
        {'op': '_settimeout', 'connected': True, 'timeout': 5},
    ],
    'ftp_pure::_connect': [
        {'op': '_connect', 'server': 'listen'},
        {'op': '_connect', 'server': 'refuse'},
    ],
    'ftp_pure::_readmsg': [
        {'op': '_readmsg', 'connected': False, 'action': 'test'},
        {'op': '_readmsg', 'connected': True, 'wire': '220 Welcome\r\n', 'local_echo': True},
        {'op': '_readmsg', 'connected': True, 'wire': '211-First\r\n middle\r\n211 End\r\n'},
        {'op': '_readmsg', 'connected': True, 'wire': ''},
    ],
    'ftp_pure::_exec': [
        {'op': '_exec', 'ready': False, 'cmd': 'NOOP', 'action': 'noop'},
        {'op': '_exec', 'ready': True, 'cmd': 'NOOP', 'action': 'noop', 'wire': '200 OK\r\n', 'local_echo': True},
    ],
    'ftp_pure::_data_prepare': [
        {'op': '_data_prepare', 'ready': False, 'mode': 0},
        {'op': '_data_prepare', 'ready': True, 'passive': False, 'current_type': 0, 'mode': 0},
        {'op': '_data_prepare', 'ready': True, 'passive': True, 'current_type': 0, 'mode': 0, 'pasv': 'ok'},
    ],
    'ftp_pure::_data_read': [
        {'op': '_data_read', 'passive': False, 'mode': 0},
        {'op': '_data_read', 'passive': True, 'mode': 0, 'payload': 'a\r\nb\rc\n'},
        {'op': '_data_read', 'passive': True, 'mode': 1, 'payload': 'a\r\nb\rc\n'},
    ],
    'ftp_pure::_data_write': [
        {'op': '_data_write', 'passive': False, 'mode': 0, 'payload': 'x'},
        {'op': '_data_write', 'passive': True, 'mode': 0, 'payload': 'a\r\nb\nc'},
        {'op': '_data_write', 'passive': True, 'mode': 1, 'payload': 'a\r\nb\nc'},
    ],
    'ftp_pure::_data_write_block': [
        {'op': '_data_write_block', 'mode': 0, 'payload': 'line1\r\nline2\r'},
        {'op': '_data_write_block', 'mode': 1, 'payload': 'line1\r\nline2\r'},
    ],
    'ftp_pure::_data_close': [
        {'op': '_data_close'},
    ],
    'ftp_pure::_quit': [
        {'op': '_quit', 'connected': False, 'force': False},
        {'op': '_quit', 'connected': True, 'force': False},
        {'op': '_quit', 'connected': True, 'force': True},
    ],
}

SOCKETS_PROGRAMS = {
    'ftp_sockets::__construct': [
        {'op': '__construct', 'args': []},
        {'op': '__construct', 'args': [True, True]},
    ],
    'ftp_sockets::_settimeout': [
        {'op': '_settimeout', 'connected': True, 'timeout': 5},
    ],
    'ftp_sockets::_connect': [
        {'op': '_connect', 'server': 'listen'},
        {'op': '_connect', 'server': 'refuse'},
    ],
    'ftp_sockets::_readmsg': [
        {'op': '_readmsg', 'connected': False, 'action': 'test'},
        {'op': '_readmsg', 'connected': True, 'wire': '220 Welcome\r\n', 'local_echo': True},
        {'op': '_readmsg', 'connected': True, 'wire': '211-First\r\n middle\r\n211 End\r\n'},
    ],
    'ftp_sockets::_exec': [
        {'op': '_exec', 'ready': False, 'cmd': 'NOOP', 'action': 'noop'},
        {'op': '_exec', 'ready': True, 'cmd': 'NOOP', 'action': 'noop', 'wire': '200 OK\r\n', 'local_echo': True},
    ],
    'ftp_sockets::_data_prepare': [
        {'op': '_data_prepare', 'ready': False, 'mode': 0},
        {'op': '_data_prepare', 'ready': True, 'passive': True, 'current_type': 0, 'mode': 0, 'pasv': 'ok'},
        {'op': '_data_prepare', 'ready': True, 'passive': False, 'current_type': 0, 'mode': 0, 'port_reply': '200 PORT ok\r\n'},
    ],
    'ftp_sockets::_data_read': [
        {'op': '_data_read', 'passive': True, 'mode': 0, 'payload': 'a\r\nb\rc\n'},
        {'op': '_data_read', 'passive': True, 'mode': 1, 'payload': 'a\r\nb\rc\n'},
        {'op': '_data_read', 'passive': False, 'mode': 0, 'payload': 'p\r\nq'},
    ],
    'ftp_sockets::_data_write': [
        {'op': '_data_write', 'passive': True, 'mode': 0, 'payload': 'a\r\nb\nc'},
        {'op': '_data_write', 'passive': True, 'mode': 1, 'payload': 'a\r\nb\nc'},
        {'op': '_data_write', 'passive': False, 'mode': 0, 'payload': 'p\r\nq'},
    ],
    'ftp_sockets::_data_write_block': [
        {'op': '_data_write_block', 'mode': 0, 'payload': 'line1\r\nline2\r'},
        {'op': '_data_write_block', 'mode': 1, 'payload': 'line1\r\nline2\r'},
    ],
    'ftp_sockets::_data_close': [
        {'op': '_data_close'},
    ],
    'ftp_sockets::_quit': [
        {'op': '_quit', 'connected': False},
        {'op': '_quit', 'connected': True},
    ],
}

PROGRAMS = {**BASE_PROGRAMS, **PURE_PROGRAMS, **SOCKETS_PROGRAMS}

GOLDENS = {
    **{name: (FTP_BASE_SOURCE, len(progs)) for name, progs in BASE_PROGRAMS.items()},
    **{name: (FTP_PURE_SOURCE, len(progs)) for name, progs in PURE_PROGRAMS.items()},
    **{name: (FTP_SOCKETS_SOURCE, len(progs)) for name, progs in SOCKETS_PROGRAMS.items()},
}


def programs_for(function):
    return PROGRAMS[function]
