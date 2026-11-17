"""Harness instance: one isolated reference/target pair per checkout and fixture family.

Several agents work in separate git worktrees at the same time. Each (worktree,
fixture family) pair owns its databases, its PHP reference server, its Rust
server port and its scratch directory, so one run can never change the state
another run is comparing. Only the MySQL server process, downloaded tools, the
Python environment and the generated credentials are shared.

The main checkout with the smoke family keeps the original names and ports
(`wprs_reference`, `wprs_test`, 8081, 8080, `harness/.local`).

The site URL stored in every database is the same logical address
(`http://127.0.0.1:8081`). Instances listen on their own ports and the harness
sends that logical `Host` header, so responses and committed golden data do not
depend on which instance produced them.
"""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import socket
import subprocess

ROOT = Path(__file__).resolve().parents[1]
FAMILIES = ('smoke', 'unit', 'scale')
HOST = '127.0.0.1:8081'
SITE_URL = 'http://' + HOST
MYSQL_PORT = 3307
FIRST_INSTANCE_PORT = 8100


def _main_checkout():
    result = subprocess.run(['git', '-C', str(ROOT), 'rev-parse', '--path-format=absolute',
                             '--git-common-dir'], text=True, capture_output=True)
    if result.returncode:
        return ROOT
    return Path(result.stdout.strip()).parent


MAIN_CHECKOUT = _main_checkout()


def _shared():
    override = os.environ.get('WPRS_HARNESS_SHARED')
    if override:
        return Path(override).resolve()
    local = ROOT / 'harness/.local'
    if local.exists():
        return local.resolve()
    return MAIN_CHECKOUT / 'harness/.local'


SHARED = _shared()
FAMILY = os.environ.get('WPRS_FAMILY', 'smoke')
if FAMILY not in FAMILIES:
    raise RuntimeError(f'Unknown fixture family {FAMILY!r}; expected one of {", ".join(FAMILIES)}')
CHECKOUT = os.environ.get('WPRS_INSTANCE') or (
    'main' if ROOT == MAIN_CHECKOUT else 'w' + hashlib.sha1(str(ROOT).encode()).hexdigest()[:8])
if not re.fullmatch(r'[a-z0-9]{1,24}', CHECKOUT):
    raise RuntimeError('WPRS_INSTANCE must be 1-24 lowercase letters or digits')
NAME = CHECKOUT if FAMILY == 'smoke' else f'{CHECKOUT}_{FAMILY}'
LEGACY = NAME == 'main'
DIR = SHARED if LEGACY else SHARED / 'instances' / NAME
REFERENCE_DB = 'wprs_reference' if LEGACY else 'wprs_reference_' + NAME
TARGET_DB = 'wprs_test' if LEGACY else 'wprs_test_' + NAME
SITE = DIR / 'wordpress'

# The pinned WordPress source is ignored by git. A new worktree reads the main
# checkout's verified copy through a link; nothing ever writes to it.
_reference = ROOT / 'reference/wordpress'
if not _reference.exists() and (MAIN_CHECKOUT / 'reference/wordpress').is_dir():
    try:
        _reference.symlink_to((MAIN_CHECKOUT / 'reference/wordpress').resolve())
    except FileExistsError:
        pass

# PHP oracle scripts and child processes read these instead of fixed names.
os.environ.update(WPRS_HARNESS_SHARED=str(SHARED), WPRS_INSTANCE_DIR=str(DIR),
                  WPRS_REFERENCE_DB=REFERENCE_DB, WPRS_TARGET_DB=TARGET_DB)


def _free(port):
    with socket.socket() as sock:
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            sock.bind(('127.0.0.1', port))
        except OSError:
            return False
    return True


def ports():
    """(reference PHP port, Rust target port). Allocated once per instance."""
    if LEGACY:
        return 8081, 8080
    record = DIR / 'instance.json'
    if record.exists():
        saved = json.loads(record.read_text())
        return saved['reference_port'], saved['wprs_port']
    DIR.mkdir(parents=True, exist_ok=True)
    with (SHARED / 'instances' / '.lock').open('w') as lock:
        # Serialise allocation so two new worktrees cannot pick the same pair.
        fcntl.flock(lock, fcntl.LOCK_EX)
        if record.exists():
            saved = json.loads(record.read_text())
            return saved['reference_port'], saved['wprs_port']
        taken = set()
        for other in (SHARED / 'instances').glob('*/instance.json'):
            saved = json.loads(other.read_text())
            taken.update((saved['reference_port'], saved['wprs_port']))
        port = FIRST_INSTANCE_PORT
        while port in taken or port + 1 in taken or not _free(port) or not _free(port + 1):
            port += 2
            if port > 8998:
                raise RuntimeError('No free harness port pair below 9000')
        record.write_text(json.dumps({'checkout': str(ROOT), 'family': FAMILY,
                                      'reference_port': port, 'wprs_port': port + 1}, indent=2) + '\n')
        return port, port + 1


def reference_base():
    return f'http://127.0.0.1:{ports()[0]}'


def wprs_base():
    return f'http://127.0.0.1:{ports()[1]}'


def wprs_listen():
    return f'127.0.0.1:{ports()[1]}'
