"""The harness's fixed clock (harness/NORMALISE.md, "Fixed clock").

harness/clock/fixed_clock.c is preloaded into this instance's PHP reference
server and into the wprs servers a check script starts. Both then read their
wall clock from one 32-byte record in the instance directory:

    now = base + (real - anchor) / divisor

step() sets base to the current whole second and slows the clock by DIVISOR,
so the two servers stamp the same second however long a step takes. It waits
for a second boundary only when the previous step began in the same second,
and not at all for a step that writes nothing dated (distinct=False).
release() returns to the real clock.

When the shim cannot be built or the reference server was not started with
it, active() is false and step() falls back to waiting for the next second
boundary, as the check scripts did before.
"""
import atexit
import hashlib
import mmap
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import instance

SOURCE = Path(__file__).resolve().parent / 'clock/fixed_clock.c'
RECORD = struct.Struct('<qqqq')  # seq, base_ns, anchor_ns, divisor
DIVISOR = 1000
FIXED_MILLISECOND = -1
DARWIN = sys.platform == 'darwin'
PRELOAD = 'DYLD_INSERT_LIBRARIES' if DARWIN else 'LD_PRELOAD'
# Recorded by harness/native when it starts the reference server with the shim.
MARKER = instance.DIR / 'php.clock'


def enabled():
    return os.environ.get('WPRS_FIXED_CLOCK', '1') != '0'


def _digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()[:16]


def _cache():
    directory = instance.SHARED / 'clock'
    directory.mkdir(parents=True, exist_ok=True)
    return directory


def library():
    """The shim built for this source, shared by every instance; None if it cannot be built."""
    if not enabled():
        return None
    target = _cache() / f"fixed_clock-{_digest(SOURCE)}.{'dylib' if DARWIN else 'so'}"
    if not target.exists():
        temporary = target.with_suffix(f'.{os.getpid()}.tmp')
        command = ['cc', '-O2', '-Wall', '-o', str(temporary), str(SOURCE)]
        command[1:1] = ['-dynamiclib'] if DARWIN else ['-shared', '-fPIC']
        if not DARWIN:
            command.append('-ldl')
        if subprocess.run(command, capture_output=True).returncode:
            temporary.unlink(missing_ok=True)
            return None
        temporary.replace(target)
    return target


def php(binary):
    """A PHP binary that honours the preload. macOS refuses DYLD_INSERT_LIBRARIES
    for a hardened-runtime binary such as Herd's PHP, so use an ad-hoc signed
    copy."""
    if not DARWIN or library() is None:
        return binary
    source = Path(binary).resolve()
    copy = _cache() / f'{source.name}-{_digest(source)}'
    if not copy.exists():
        temporary = copy.with_name(copy.name + f'.{os.getpid()}.tmp')
        shutil.copy2(source, temporary)
        for args in (['--remove-signature'], ['-s', '-', '-f']):
            if subprocess.run(['codesign', *args, str(temporary)], capture_output=True).returncode:
                temporary.unlink(missing_ok=True)
                return binary
        temporary.replace(copy)
    return str(copy)


def path():
    return instance.DIR / 'clock.bin'


def env():
    """Environment additions for a server process that follows the clock."""
    shim = library()
    if shim is None:
        return {}
    if not path().exists():
        reset()
    return {'WPRS_CLOCK_FILE': str(path()), PRELOAD: str(shim)}


def marker():
    """What harness/native records for a reference server that follows the clock."""
    shim = library()
    return f'{shim}\n{path()}\n' if shim else ''


def active():
    try:
        return bool(marker()) and MARKER.read_text() == marker()
    except OSError:
        return False


def _write(base_ns, anchor_ns, divisor):
    with path().open('r+b') as handle, mmap.mmap(handle.fileno(), RECORD.size) as record:
        seq = RECORD.unpack_from(record)[0]
        seq += 1 if seq % 2 == 0 else 2
        struct.pack_into('<q', record, 0, seq)
        RECORD.pack_into(record, 0, seq, base_ns, anchor_ns, divisor)
        struct.pack_into('<q', record, 0, seq + 1)


def reset():
    """A record that reads as the real clock."""
    path().parent.mkdir(parents=True, exist_ok=True)
    temporary = path().with_suffix(f'.{os.getpid()}.tmp')
    temporary.write_bytes(RECORD.pack(0, 0, 0, 0))
    temporary.replace(path())


_stepped = False


def _base():
    with path().open('rb') as handle:
        return RECORD.unpack(handle.read(RECORD.size))[1]


def step(distinct=True, same_millisecond=False):
    """Start a comparison step: both servers read the same whole second, and
    a later step than any before it (as waiting for a second boundary did:
    MySQL orders rows with equal dates arbitrarily). distinct=False lets a
    step that writes nothing dated share the previous step's second instead
    of waiting for the next one. same_millisecond=True starts on a fresh
    second and holds both servers within its first millisecond so millisecond
    timestamps (such as Customizer's initialServerTimestamp) match even when
    one server takes over a real second. The clock never runs ahead of real time."""
    global _stepped
    if not active():
        time.sleep(1.05 - time.time() % 1)
        return
    now = time.time_ns()
    second = 1_000_000_000
    previous = _base()
    if (distinct or same_millisecond) and now - now % second <= previous:
        time.sleep((previous + second - now) / second)
        now = max(time.time_ns(), previous + second)
    divisor = FIXED_MILLISECOND if same_millisecond else DIVISOR
    _write(now - now % second, now, divisor)
    if not _stepped:
        _stepped = True
        atexit.register(release)


def release():
    """Back to the real clock (each server process still never reads an
    earlier time than it already has)."""
    if path().exists():
        _write(_base(), 0, 0)
