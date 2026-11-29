"""Golden corpus for wp-includes/ID3/module.audio-video.{quicktime,matroska}.php."""

import struct

GOLDEN_SCRIPT = 'harness/php/getid3-containers-golden.php'


def _atom(name: bytes, payload: bytes) -> bytes:
    return struct.pack('>I', 8 + len(payload)) + name + payload


def _make_qt_mp4() -> bytes:
    ftyp = _atom(b'ftyp', b'isom' + struct.pack('>I', 512) + b'isom')

    # mvhd (100 bytes payload): ver=0, flags=0, create=3600000000, mod=3600000000,
    # timescale=1000, duration=5000 (5.0s), rate=1.0, vol=1.0, identity matrix
    mvhd_p = (
        struct.pack('>IIIIII', 0, 3600000000, 3600000000, 1000, 5000, 0x00010000)
        + struct.pack('>H', 0x0100)
        + b'\x00' * 10
        + struct.pack('>IIIIIIIII', 0x00010000, 0, 0, 0, 0x00010000, 0, 0, 0, 0x40000000)
        + struct.pack('>IIIIIII', 0, 0, 0, 0, 0, 0, 2)
    )
    mvhd = _atom(b'mvhd', mvhd_p)

    # tkhd (84 bytes payload): enabled=1, 640x480, 90deg rotation matrix (0,1,65535,0)
    tkhd_p = (
        struct.pack('>IIIIIIQ', 0x00000003, 3600000000, 3600000000, 1, 0, 5000, 0)
        + struct.pack('>HHHH', 0, 0, 0x0100, 0)
        + struct.pack('>IIIIIIIII', 0, 0x00010000, 0, 0xFFFF0000, 0, 0, 0, 0, 0x40000000)
        + struct.pack('>II', 640 << 16, 480 << 16)
    )
    tkhd = _atom(b'tkhd', tkhd_p)

    # mdhd (24 bytes): timescale=30000, duration=150000 (5s), lang=0 (English), quality=0
    mdhd = _atom(b'mdhd', struct.pack('>IIIIIHH', 0, 3600000000, 3600000000, 30000, 150000, 0, 0))
    # hdlr
    hdlr = _atom(b'hdlr', struct.pack('>I', 0) + b'mhlr' + b'vide' + b'appl' + struct.pack('>II', 0, 0) + b'\x05Video')
    # stts: 150 samples * duration 1000 (30 fps)
    stts = _atom(b'stts', struct.pack('>IIII', 0, 1, 150, 1000))
    stbl = _atom(b'stbl', stts)
    minf = _atom(b'minf', stbl)
    mdia = _atom(b'mdia', mdhd + hdlr + minf)
    trak = _atom(b'trak', tkhd + mdia)

    # iods: ver=0, flags=0, tag=0x10, len=7, od_id=1, od=0xFF, sc=0xFF, ap=0x29, vp=0x15, gp=0xFF
    iods = _atom(b'iods', struct.pack('>IBBHBBBBB', 0, 0x10, 7, 1, 0xFF, 0xFF, 0x29, 0x15, 0xFF))

    # udta -> meta -> ilst -> ©nam, trkn, tmpo
    data_title = _atom(b'data', struct.pack('>II', 1, 0) + b'QuickTime Movie')
    atom_title = _atom(b'\xa9nam', data_title)
    data_trkn = _atom(b'data', struct.pack('>IIHHHH', 0, 0, 0, 3, 12, 0))
    atom_trkn = _atom(b'trkn', data_trkn)
    data_tmpo = _atom(b'data', struct.pack('>IIH', 21, 0, 128))
    atom_tmpo = _atom(b'tmpo', data_tmpo)
    ilst = _atom(b'ilst', atom_title + atom_trkn + atom_tmpo)
    # Note: meta atom in QuickTimeParseAtom calls QuicktimeParseContainerAtom($atom_data, ...)
    # starting at byte 0 of $atom_data (so no 4-byte version prefix before ilst, or 4-byte 0x00000000 skipped if >12 bytes!)
    meta = _atom(b'meta', b'\x00\x00\x00\x00' + ilst)
    udta = _atom(b'udta', meta)

    moov = _atom(b'moov', mvhd + trak + iods + udta)
    mdat = _atom(b'mdat', b'\xAA' * 1000)
    return ftyp + moov + mdat


def _ebml_size(n: int) -> bytes:
    if n < 0x7F:
        return bytes([0x80 | n])
    if n < 0x3FFF:
        return struct.pack('>H', 0x4000 | n)
    return struct.pack('>I', 0x10000000 | n)


def _ebml(raw_id: bytes, payload: bytes) -> bytes:
    return raw_id + _ebml_size(len(payload)) + payload


def _make_mkv(include_duration: bool = True) -> bytes:
    # EBML header: 1A 45 DF A3
    ebml_hdr = _ebml(
        b'\x1A\x45\xDF\xA3',
        _ebml(b'\x42\x86', b'\x01')          # EBMLVersion = 1
        + _ebml(b'\x42\xF7', b'\x01')        # EBMLReadVersion = 1
        + _ebml(b'\x42\xF2', b'\x04')        # EBMLMaxIDLength = 4
        + _ebml(b'\x42\xF3', b'\x08')        # EBMLMaxSizeLength = 8
        + _ebml(b'\x42\x82', b'matroska')    # DocType = 'matroska'
        + _ebml(b'\x42\x87', b'\x04')        # DocTypeVersion = 4
        + _ebml(b'\x42\x85', b'\x02'),       # DocTypeReadVersion = 2
    )

    # Info: 15 49 A9 66
    info_body = (
        _ebml(b'\x2A\xD7\xB1', struct.pack('>I', 1000000))  # TimecodeScale = 1ms
        + _ebml(b'\x4D\x80', b'wprs-muxer')                 # MuxingApp
        + _ebml(b'\x57\x41', b'wprs-writer')                # WritingApp
        + _ebml(b'\x7B\xA9', b'MKV Demo')                   # Title
        + _ebml(b'\x44\x61', struct.pack('>Q', 600_000_000_000_000_000))  # DateUTC
    )
    if include_duration:
        info_body += _ebml(b'\x44\x89', struct.pack('>f', 12500.0))  # Duration = 12.5s
    info_el = _ebml(b'\x15\x49\xA9\x66', info_body)

    # Tracks: 16 54 AE 6B (1 video track + 1 PCM audio track)
    v_track = _ebml(
        b'\xAE',
        _ebml(b'\xD7', b'\x01')                              # TrackNumber = 1
        + _ebml(b'\x73\xC5', b'\x01\x02\x03\x04')            # TrackUID
        + _ebml(b'\x83', b'\x01')                            # TrackType = 1 (Video)
        + _ebml(b'\x88', b'\x01')                            # FlagDefault = true
        + _ebml(b'\x23\xE3\x83', struct.pack('>I', 40000000)) # DefaultDuration = 25 fps
        + _ebml(b'\x86', b'V_VP8')                           # CodecID
        + _ebml(b'\x53\x6E', b'Main Video')                  # Name
        + _ebml(
            b'\xE0',
            _ebml(b'\xB0', struct.pack('>H', 1280))          # PixelWidth
            + _ebml(b'\xBA', struct.pack('>H', 720)),        # PixelHeight
        ),
    )
    a_track = _ebml(
        b'\xAE',
        _ebml(b'\xD7', b'\x02')                              # TrackNumber = 2
        + _ebml(b'\x73\xC5', b'\x05\x06\x07\x08')            # TrackUID
        + _ebml(b'\x83', b'\x02')                            # TrackType = 2 (Audio)
        + _ebml(b'\x88', b'\x01')                            # FlagDefault = true
        + _ebml(b'\x86', b'A_PCM/INT/LIT')                   # CodecID
        + _ebml(b'\x22\xB5\x9C', b'eng')                     # Language
        + _ebml(
            b'\xE1',
            _ebml(b'\xB5', struct.pack('>f', 48000.0))       # SamplingFrequency
            + _ebml(b'\x9F', b'\x02')                        # Channels
            + _ebml(b'\x62\x64', b'\x10'),                   # BitDepth = 16
        ),
    )
    tracks_el = _ebml(b'\x16\x54\xAE\x6B', v_track + a_track)

    # Tags: 12 54 C3 67
    simple_tag = _ebml(
        b'\x67\xC8',
        _ebml(b'\x45\xA3', b'ARTIST')
        + _ebml(b'\x44\x87', b'MKV Composer')
        + _ebml(b'\x44\x7A', b'eng')
        + _ebml(b'\x44\x84', b'\x01'),
    )
    targets = _ebml(b'\x63\xC0', _ebml(b'\x68\xCA', b'\x32'))  # TargetTypeValue = 50
    tags_el = _ebml(b'\x12\x54\xC3\x67', _ebml(b'\x73\x73', targets + simple_tag))

    # Two Clusters (timecode 1000ms and 6000ms) with SimpleBlocks
    sb1 = _ebml(b'\xA3', b'\x81\x00\x00\x80\x11\x22\x33\x44')  # track 1, tc 0, keyframe
    sb2 = _ebml(b'\xA3', b'\x82\x00\x0A\x00\x55\x66\x77\x88')  # track 2, tc 10
    cluster1 = _ebml(b'\x1F\x43\xB6\x75', _ebml(b'\xE7', struct.pack('>H', 1000)) + sb1 + sb2)
    cluster2 = _ebml(b'\x1F\x43\xB6\x75', _ebml(b'\xE7', struct.pack('>H', 6000)) + sb1)

    seg = _ebml(b'\x18\x53\x80\x67', info_el + tracks_el + tags_el + cluster1 + cluster2)
    return ebml_hdr + seg


PROGRAMS = {
    'getid3_quicktime::Analyze': [
        {
            'op': 'analyze',
            'return_atom_data': True,
            'hex': _make_qt_mp4().hex(),
        },
        {
            'op': 'helpers',
            'descr_hex': bytes([0x81, 0x05]).hex(),
            'loci_hex': b'San Francisco\x00rest'.hex(),
            'nonull_hex': b'Hello\x00'.hex(),
            'pascal_hex': b'\x05World'.hex(),
            'maybe_pascal_hex': b'\x04Test'.hex(),
            'maybe_null_hex': b'NullStr\x00'.hex(),
            'maybe_plain_hex': b'PlainStr'.hex(),
        },
    ],
    'getid3_matroska::Analyze': [
        {
            'op': 'analyze',
            'hide_clusters': False,
            'parse_whole_file': True,
            'hex': _make_mkv(include_duration=True).hex(),
        },
        {
            'op': 'analyze',
            'hide_clusters': True,
            'parse_whole_file': False,
            'hex': _make_mkv(include_duration=False).hex(),
        },
        {
            'op': 'helpers',
            'ebml_hex1': bytes([0x9A]).hex(),
            'ebml_hex2': bytes([0x42, 0x82]).hex(),
            'date_ns': 600_000_000_000_000_000,
        },
    ],
}


def cases(function):
    return PROGRAMS[function]


GOLDENS = {
    'getid3_quicktime::Analyze': (
        'wp-includes/ID3/module.audio-video.quicktime.php',
        len(PROGRAMS['getid3_quicktime::Analyze']),
    ),
    'getid3_matroska::Analyze': (
        'wp-includes/ID3/module.audio-video.matroska.php',
        len(PROGRAMS['getid3_matroska::Analyze']),
    ),
}
