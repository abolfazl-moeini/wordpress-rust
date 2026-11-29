"""Differential vectors for wp-includes/ID3/getid3.php and tag modules (41 symbols)."""
import struct

GETID3_SRC = 'wp-includes/ID3/getid3.php'
APETAG_SRC = 'wp-includes/ID3/module.tag.apetag.php'
LYRICS3_SRC = 'wp-includes/ID3/module.tag.lyrics3.php'
ID3V1_SRC = 'wp-includes/ID3/module.tag.id3v1.php'
ID3V2_SRC = 'wp-includes/ID3/module.tag.id3v2.php'


def _synchsafe(n: int) -> bytes:
    return bytes([(n >> 21) & 0x7F, (n >> 14) & 0x7F, (n >> 7) & 0x7F, n & 0x7F])


def _make_id3v1(title=b'Song Title', artist=b'The Artist', album=b'Best Album',
                year=b'2025', comment=b'Nice track', track=None, genre=17, pad=b'\x00') -> bytes:
    t = (title + pad * 30)[:30]
    a = (artist + pad * 30)[:30]
    al = (album + pad * 30)[:30]
    y = (year + pad * 4)[:4]
    if track is not None:
        c = (comment + pad * 28)[:28] + b'\x00' + bytes([track])
    else:
        c = (comment + pad * 30)[:30]
    return b'TAG' + t + a + al + y + c + bytes([genre])


def _make_apetag(items, with_header=True) -> bytes:
    body = b''
    for key, val, flags in items:
        body += struct.pack('<II', len(val), flags) + key.encode('ascii') + b'\x00' + val
    tagsize = len(body) + 32  # items + footer
    footer_flags = (0x80000000 if with_header else 0)
    footer = b'APETAGEX' + struct.pack('<IIII', 2000, tagsize, len(items), footer_flags) + b'\x00' * 8
    if with_header:
        header_flags = 0x80000000 | 0x20000000
        header = b'APETAGEX' + struct.pack('<IIII', 2000, tagsize, len(items), header_flags) + b'\x00' * 8
        return header + body + footer
    return body + footer


def _make_lyrics3v2(fields) -> bytes:
    body = b'LYRICSBEGIN'
    for name, val in fields:
        bval = val.encode('latin1') if isinstance(val, str) else val
        body += name.encode('ascii') + f'{len(bval):05d}'.encode('ascii') + bval
    lsz = f'{len(body):06d}'.encode('ascii')
    return body + lsz + b'LYRICS200'


def _id3v2_frame(ver, fid: bytes, payload: bytes, flags=0) -> bytes:
    if ver == 2:
        sz = bytes([(len(payload) >> 16) & 0xFF, (len(payload) >> 8) & 0xFF, len(payload) & 0xFF])
        return fid + sz + payload
    sz = struct.pack('>I', len(payload)) if ver == 3 else _synchsafe(len(payload))
    return fid + sz + struct.pack('>H', flags) + payload


def _make_id3v2(ver, frames_bytes: bytes, flags=0, padding=0, footer=False) -> bytes:
    body = frames_bytes + b'\x00' * padding
    total_sz = len(body) + (10 if footer else 0)
    hdr = b'ID3' + bytes([ver, 0, flags]) + _synchsafe(total_sz)
    if footer:
        ftr = b'3DI' + bytes([ver, 0, flags]) + _synchsafe(total_sz)
        return hdr + body + ftr
    return hdr + body


_APE_SAMPLE = b'\x00' * 32 + _make_apetag([
    ('Title', b'Hello APE', 0),
    ('Artist', b'Alice\x00Bob', 0),
    ('TrackNumber', b'3', 0),
    ('replaygain_track_gain', b'-07.50000 dB', 0),
    ('replaygain_track_peak', b'0.988547', 0),
    ('replaygain_album_gain', b'+01.25000', 0),
    ('replaygain_album_peak', b'0.850000', 0),
    ('mp3gain_undo', b'+002,-002,N', 0),
    ('mp3gain_minmax', b'054,210', 0),
    ('mp3gain_album_minmax', b'040,220', 0),
    ('WebLink', b'https://example.org', 4),  # external locator (contents_raw=2 -> bit1..2 = 0b10 -> 4)
], with_header=True)

_APE_BEFORE_ID3V1 = b'\x00' * 16 + _make_apetag([
    ('Album', b'Before V1', 0),
    ('replaygain_track_gain', b'badgain', 0),
], with_header=False) + _make_id3v1()

_APE_HEADER_SAMPLE = b'APETAGEX' + struct.pack('<IIII', 2000, 128, 3, 0xA0000001) + b'\x00' * 8

_L3_V2_WITH_ID3V1 = b'\xAA' * 64 + _make_lyrics3v2([
    ('IND', '110'),
    ('ETT', 'Extended Song Title'),
    ('EAR', 'Extended Artist'),
    ('EAL', 'Extended Album'),
    ('INF', 'Some info'),
    ('AUT', 'Lyricist'),
    ('IMG', 'cover.jpg||Front Cover||[00:15]\r\nback.jpg||Back'),
    ('LYR', '[00:10]First line\r\n[00:20][01:05]Chorus line\r\n[00:10]Same sec'),
]) + _make_id3v1()

_L3_V2_NO_ID3V1 = b'\xBB' * 200 + _make_lyrics3v2([
    ('ETT', 'Solo L3'),
    ('LYR', 'Plain unsynched lyrics'),
])

_L3_V1_WITH_ID3V1 = b'\xCC' * 5200 + b'LYRICSBEGIN' + b'Old v1 lyrics text' + b'LYRICSEND' + _make_id3v1()

_ID3V23_FULL = _make_id3v2(3, b''.join([
    _id3v2_frame(3, b'TIT2', b'\x00Hello World'),
    _id3v2_frame(3, b'TPE1', b'\x00Artist A\x00Artist B'),
    _id3v2_frame(3, b'TCON', b'\x00(17)Classic/Pop/Funk'),
    _id3v2_frame(3, b'TRCK', b'\x003/12'),
    _id3v2_frame(3, b'TXXX', b'\x00replaygain_track_gain\x00-6.5 dB'),
    _id3v2_frame(3, b'WXXX', b'\x00Homepage\x00https://example.com'),
    _id3v2_frame(3, b'WCOM', b'https://shop.example.com'),
    _id3v2_frame(3, b'COMM', b'\x00engShortDesc\x00Comment body here'),
    _id3v2_frame(3, b'USLT', b'\x00engLyricDesc\x00La la la'),
    _id3v2_frame(3, b'PCNT', struct.pack('>I', 42)),
    _id3v2_frame(3, b'POPM', b'user@example.com\x00' + bytes([200]) + struct.pack('>I', 7)),
    _id3v2_frame(3, b'PRIV', b'com.example\x00\x01\x02\x03'),
    _id3v2_frame(3, b'UFID', b'http://musicbrainz.org\x00abc123'),
    _id3v2_frame(3, b'RGAD', struct.pack('>fHH', 0.95, 0x2500, 0x4600)),
]), flags=0, padding=16) + b'\x00' * 16

_ID3V24_FOOTER = _make_id3v2(4, b''.join([
    _id3v2_frame(4, b'TIT2', b'\x03UTF8 Title \xc3\xa9'),
    _id3v2_frame(4, b'TDRC', b'\x032026-11-30'),
    _id3v2_frame(4, b'TCON', b'\x0313\x00Synthwave'),
]), flags=0x10, padding=0, footer=True) + b'\x00' * 16

_ID3V22_SIMPLE = _make_id3v2(2, b''.join([
    _id3v2_frame(2, b'TT2', b'\x00V22 Title'),
    _id3v2_frame(2, b'TP1', b'\x00V22 Artist'),
    _id3v2_frame(2, b'TCO', b'\x00(8)'),
    _id3v2_frame(2, b'COM', b'\x00engDesc\x00V22 comment'),
]), flags=0, padding=8) + b'\x00' * 16

PROGRAMS = {
    'getID3::analyze': [
        {'op': 'basics'},
        {'op': 'openfile_errors'},
        {'op': 'analyze_unknown_and_hash', 'hex': (b'UNKN0123456789ABCDEF' * 13).hex()},
        {
            'op': 'tags_and_calculations',
            'info': {
                'encoding': 'UTF-8',
                'filesize': 100000,
                'avdataoffset': 0,
                'avdataend': 100000,
                'fileformat': 'mp3',
                'audio': {
                    'dataformat': 'mp3',
                    'channels': 2,
                    'sample_rate': 44100,
                    'bitrate': 128000,
                },
                'video': {
                    'dataformat': 'mp4',
                    'resolution_x': 640,
                    'resolution_y': 480,
                    'bits_per_sample': 24,
                    'frame_rate': 30,
                    'fourcc': 'XVID',
                },
                'id3v1': {
                    'encoding': 'ISO-8859-1',
                    'comments': {
                        'title': ['  Hello & World  '],
                        'artist': ['Tester'],
                    },
                },
                'replay_gain': {
                    'track': {'adjustment': -6.5, 'peak': 0.95},
                    'album': {'adjustment': -5.0, 'peak': 0.99},
                },
            },
        },
    ],
    'getid3_apetag::Analyze': [
        {
            'op': 'helpers',
            'flags': [0, 0x80000000, 0xE0000007, 0x00000003, 0x00000005],
            'ctypes': [0, 1, 2, 3, 4, -1],
            'keys': ['Title', 'ARTIST', 'Album', 'UnknownKey', 'ISRC', 'cover art (front)'],
            'header_hex': _APE_HEADER_SAMPLE.hex(),
        },
        {'op': 'analyze', 'hex': _APE_SAMPLE.hex()},
        {'op': 'analyze', 'hex': _APE_BEFORE_ID3V1.hex()},
        {'op': 'analyze', 'hex': (b'\x00' * 256).hex()},
    ],
    'getid3_lyrics3::Analyze': [
        {
            'op': 'helpers',
            'timestamps': ['[00:00]', '[02:35]', '[99:59]', '02:35', '[1:23]', 'bad'],
            'bools': ['1', '0', '', '2', 'true'],
            'lyr': '[00:05]Hello\r\n[00:12][00:05]Again\r\nNo time',
        },
        {'op': 'analyze', 'hex': _L3_V2_WITH_ID3V1.hex()},
        {'op': 'analyze', 'hex': _L3_V2_NO_ID3V1.hex()},
        {'op': 'analyze', 'hex': _L3_V1_WITH_ID3V1.hex()},
    ],
    'getid3_id3v1::Analyze': [
        {'hex': (b'\x00' * 128 + _make_id3v1(track=5)).hex()},
        {'hex': (b'\x00' * 64 + _make_id3v1(comment=b'Space padded', pad=b' ', genre=255)).hex()},
        {'hex': (_make_id3v1(title=b'Dup1') + _make_id3v1(title=b'Dup2')).hex()},
        {'hex': (b'\x00' * 50).hex()},
    ],
    'getid3_id3v2::Analyze': [
        {
            'op': 'helpers',
            'majorversion': 3,
            'genres': [
                '(17)',
                '(4)Eurodisco',
                '(51)(39)',
                '(55)((I think...)',
                'Rock/Pop/Funk/Jazz',
                'Heavy Metal;Thrash Metal',
            ],
            'deunsynch_hex': b'\xFF\x00\xE0\xFF\x00\x00\x12\xFF\x01'.hex(),
        },
        {'op': 'analyze', 'hex': _ID3V23_FULL.hex()},
        {'op': 'analyze', 'hex': _ID3V24_FOOTER.hex()},
        {'op': 'analyze', 'hex': _ID3V22_SIMPLE.hex()},
    ],
}

GOLDEN_SCRIPT = 'harness/php/getid3-tags-golden.php'

GOLDENS = {
    'getID3::analyze': (GETID3_SRC, len(PROGRAMS['getID3::analyze'])),
    'getid3_apetag::Analyze': (APETAG_SRC, len(PROGRAMS['getid3_apetag::Analyze'])),
    'getid3_lyrics3::Analyze': (LYRICS3_SRC, len(PROGRAMS['getid3_lyrics3::Analyze'])),
    'getid3_id3v1::Analyze': (ID3V1_SRC, len(PROGRAMS['getid3_id3v1::Analyze'])),
    'getid3_id3v2::Analyze': (ID3V2_SRC, len(PROGRAMS['getid3_id3v2::Analyze'])),
}


def programs_for(function):
    return PROGRAMS[function]
