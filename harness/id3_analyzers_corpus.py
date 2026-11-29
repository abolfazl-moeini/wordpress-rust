"""Differential vectors for 8 getID3 analyzer modules (Batch 1):
- wp-includes/ID3/module.tag.id3v1.php       (getid3_id3v1)
- wp-includes/ID3/module.tag.lyrics3.php     (getid3_lyrics3)
- wp-includes/ID3/module.tag.apetag.php      (getid3_apetag)
- wp-includes/ID3/module.audio.dts.php       (getid3_dts)
- wp-includes/ID3/module.audio.ac3.php       (getid3_ac3)
- wp-includes/ID3/module.audio.flac.php      (getid3_flac)
- wp-includes/ID3/module.audio.ogg.php       (getid3_ogg)
- wp-includes/ID3/module.audio-video.flv.php (getid3_flv)
"""

import base64
import struct

ID3V1_SRC = 'wp-includes/ID3/module.tag.id3v1.php'
LYRICS3_SRC = 'wp-includes/ID3/module.tag.lyrics3.php'
APETAG_SRC = 'wp-includes/ID3/module.tag.apetag.php'
DTS_SRC = 'wp-includes/ID3/module.audio.dts.php'
AC3_SRC = 'wp-includes/ID3/module.audio.ac3.php'
FLAC_SRC = 'wp-includes/ID3/module.audio.flac.php'
OGG_SRC = 'wp-includes/ID3/module.audio.ogg.php'
FLV_SRC = 'wp-includes/ID3/module.audio-video.flv.php'


def _pad(b: bytes, n: int, fill: bytes = b'\x00') -> bytes:
    return (b + fill * n)[:n]


def _make_id3v1(title=b'My Title', artist=b'My Artist', album=b'My Album',
                year=b'2024', comment=b'Nice track', track=None, genre=17, fill=b'\x00'):
    if track is not None:
        c = _pad(comment, 28, fill) + b'\x00' + bytes([track])
    else:
        c = _pad(comment, 30, fill)
    return (
        b'TAG'
        + _pad(title, 30, fill)
        + _pad(artist, 30, fill)
        + _pad(album, 30, fill)
        + _pad(year, 4, fill)
        + c
        + bytes([genre])
    )


def _make_lyrics3_v1(lyrics: bytes, with_id3v1: bool = True) -> bytes:
    body = b'A' * 5200 + b'LYRICSBEGIN' + lyrics + b'LYRICSEND'
    if with_id3v1:
        body += _make_id3v1()
    return body


def _make_lyrics3_v2(fields: list[tuple[bytes, bytes]], with_id3v1: bool = True) -> bytes:
    inner = b'LYRICSBEGIN'
    for fid, data in fields:
        inner += fid + f'{len(data):05d}'.encode('ascii') + data
    size_str = f'{len(inner):06d}'.encode('ascii')
    body = b'AUDIO' * 40 + inner + size_str + b'LYRICS200'
    if with_id3v1:
        body += _make_id3v1()
    return body


def _make_apetag(items: list[tuple[bytes, bytes, int]], version: int = 2000,
                 with_header: bool = True, with_id3v1: bool = False) -> bytes:
    # item: (key, value, flags_uint32)
    body = b''
    for k, v, flags in items:
        body += struct.pack('<II', len(v), flags) + k + b'\x00' + v
    tag_size = len(body) + 32  # includes footer, excludes header
    footer_flags = (0x80000000 if with_header else 0) | 0x00000000  # bit 29 = 0 => footer
    footer = b'APETAGEX' + struct.pack('<IIII', version, tag_size, len(items), footer_flags) + b'\x00' * 8
    header = b''
    if with_header:
        header_flags = 0x80000000 | 0x20000000  # has header + is header
        header = b'APETAGEX' + struct.pack('<IIII', version, tag_size, len(items), header_flags) + b'\x00' * 8
    out = b'AUDIO' * 40 + header + body + footer
    if with_id3v1:
        out += _make_id3v1()
    return out


# Minimal 1x1 PNG bytes for COVERART / APE cover / FLAC picture tests
MINI_PNG = (
    b'\x89PNG\r\n\x1a\n'
    b'\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde'
    b'\x00\x00\x00\x0cIDATx\x9cc\xf8\xcf\xc0\x00\x00\x03\x01\x01\x00\x18\xdd\x8d\xb0'
    b'\x00\x00\x00\x00IEND\xaeB`\x82'
)


def _pack_bits(pairs: list[tuple[int, int]]) -> bytes:
    bits = ''.join(format(val & ((1 << width) - 1), f'0{width}b') for val, width in pairs)
    if len(bits) % 8:
        bits += '0' * (8 - len(bits) % 8)
    return bytes(int(bits[i:i + 8], 2) for i in range(0, len(bits), 8))


def _make_dts(encoding: int = 0, crc_present: int = 0, bitrate_idx: int = 24,
              sample_freq_idx: int = 13, chan_arr: int = 9, bps_idx: int = 2,
              sw_ver: int = 7, dialnorm: int = 4, matroska: bool = False) -> bytes:
    fields = [
        (1, 1),                # frame_type
        (31, 5),               # deficit_samples
        (crc_present, 1),      # crc_present
        (15, 7),               # pcm_sample_blocks
        (2012, 14),            # frame_byte_size
        (chan_arr, 6),         # channel_arrangement
        (sample_freq_idx, 4),  # sample_frequency
        (bitrate_idx, 5),      # bitrate
        (0, 1),                # embedded_downmix
        (1, 1),                # dynamicrange
        (0, 1),                # timestamp
        (0, 1),                # auxdata
        (1, 1),                # hdcd
        (2, 3),                # extension_audio
        (0, 1),                # extended_coding
        (1, 1),                # audio_sync_insertion
        (2, 2),                # lfe_effects
        (1, 1),                # predictor_history
    ]
    if crc_present:
        fields.append((0xABCD, 16))
    fields.extend([
        (1, 1),                # mri_perfect_reconst
        (sw_ver, 4),           # encoder_soft_version
        (1, 2),                # copy_history
        (bps_idx, 2),          # bits_per_sample
        (0, 1),                # surround_es
        (1, 1),                # front_sum_diff
        (0, 1),                # surround_sum_diff
        (dialnorm, 4),         # dialog_normalization
    ])
    payload_bits = ''.join(format(v & ((1 << w) - 1), f'0{w}b') for v, w in fields)
    if matroska:
        if len(payload_bits) % 8:
            payload_bits += '0' * (8 - len(payload_bits) % 8)
        raw = bytes(int(payload_bits[i:i + 8], 2) for i in range(0, len(payload_bits), 8))
        return raw + b'\x00' * 100

    syncwords = [
        b'\x7F\xFE\x80\x01',
        b'\xFE\x7F\x01\x80',
        b'\x1F\xFF\xE8\x00',
        b'\xFF\x1F\x00\xE8',
    ]
    if encoding in (0, 1):
        full_bits = '0' * 0 + payload_bits
        # pad to 16-bit words
        if len(full_bits) % 16:
            full_bits += '0' * (16 - len(full_bits) % 16)
        words = [bytes([int(full_bits[i:i + 8], 2), int(full_bits[i + 8:i + 16], 2)])
                 for i in range(0, len(full_bits), 16)]
        if encoding == 1:
            words = [w[::-1] for w in words]
        return syncwords[encoding] + b''.join(words) + b'\x00' * 256
    else:
        # 14-bit words packed into 16-bit words (2 high bits = 00)
        # Note: syncword itself occupies first 2 16-bit words (28 bits + 4 bits? No, getid3 skips 32 bits of $fhBS!)
        # Actually getid3 starts readBinDataOffset = 32 on $fhBS where each 2-byte word contributes 14 bits.
        # So the first 4 bytes (syncword) contribute 28 bits; we need 4 padding bits before payload_bits!
        padded = '0000' + payload_bits
        if len(padded) % 14:
            padded += '0' * (14 - len(padded) % 14)
        words = []
        for i in range(0, len(padded), 14):
            w16 = '00' + padded[i:i + 14]
            wb = bytes([int(w16[:8], 2), int(w16[8:], 2)])
            if encoding == 3:
                wb = wb[::-1]
            words.append(wb)
        return syncwords[encoding] + b''.join(words) + b'\x00' * 256


def _make_ac3_v8(fscod=0, frmsizecod=28, bsid=8, bsmod=0, acmod=7, lfeon=1,
                 compr=0x45, langcod=0x12, mixlevel=10, roomtyp=1,
                 timecod1_flag=3, addbsi=b'\xAA\xBB') -> bytes:
    fields = [
        (0x1234, 16),          # crc1
        (fscod, 2),            # fscod
        (frmsizecod, 6),       # frmsizecod
        (bsid, 5),             # bsid
        (bsmod, 3),            # bsmod
        (acmod, 3),            # acmod
    ]
    if acmod & 0x01:
        fields.append((1, 2))  # cmixlev
    if acmod & 0x04:
        fields.append((2, 2))  # surmixlev
    if acmod == 0x02:
        fields.append((2, 2))  # dsurmod
    fields.append((lfeon, 1))
    fields.append((27, 5))     # dialnorm
    if compr is not None:
        fields.append((1, 1))
        fields.append((compr, 8))
    else:
        fields.append((0, 1))
    if langcod is not None:
        fields.append((1, 1))
        fields.append((langcod, 8))
    else:
        fields.append((0, 1))
    if mixlevel is not None:
        fields.append((1, 1))
        fields.append((mixlevel, 5))
        fields.append((roomtyp, 2))
    else:
        fields.append((0, 1))
    fields.append((20, 5))     # dialnorm2
    fields.append((1, 1))      # compr2 flag
    fields.append((0x20, 8))   # compr2
    fields.append((1, 1))      # langcod2 flag
    fields.append((0x33, 8))   # langcod2
    fields.append((1, 1))      # audprodinfo2
    fields.append((12, 5))     # mixlevel2
    fields.append((2, 2))      # roomtyp2
    fields.append((1, 1))      # copyright
    fields.append((1, 1))      # original
    fields.append((timecod1_flag, 2))
    if timecod1_flag & 0x01:
        fields.append(((2 << 9) | (15 << 3) | 3, 14))
    if timecod1_flag & 0x02:
        fields.append(((5 << 11) | (12 << 6) | 30, 14))
    if addbsi:
        fields.append((1, 1))
        fields.append((len(addbsi) - 1, 6))
        for b in addbsi:
            fields.append((b, 8))
    else:
        fields.append((0, 1))
    body = _pack_bits(fields)
    return b'\x0B\x77' + body + b'\x00' * 120


def _make_eac3(strmtyp=0, substreamid=0, frmsiz=100, fscod=0, fscod2=1, numblkscod=3,
               acmod=7, lfeon=1, bsid=16, mixdef=1) -> bytes:
    fields = [
        (strmtyp, 2),
        (substreamid, 3),
        (frmsiz, 11),
        (fscod, 2),
    ]
    if fscod == 3:
        fields.append((fscod2, 2))
        eff_nblk = 3
    else:
        fields.append((numblkscod, 2))
        eff_nblk = numblkscod
    fields.extend([
        (acmod, 3),
        (lfeon, 1),
        (bsid, 5),
        (24, 5),   # dialnorm
        (1, 1),    # compr flag
        (0x11, 8), # compr
    ])
    if acmod == 0:
        fields.extend([(22, 5), (1, 1), (0x12, 8)])
    if strmtyp == 1:
        fields.extend([(1, 1), (0x55, 8)])
    fields.append((1, 1))  # mixmdat
    if acmod > 2:
        fields.append((2, 2))  # dmixmod
    if (acmod & 1) and acmod > 2:
        fields.extend([(3, 3), (4, 3)])
    if acmod & 4:
        fields.extend([(2, 3), (5, 3)])
    if lfeon:
        fields.extend([(1, 1), (10, 5)])
    if strmtyp == 0:
        fields.extend([(1, 1), (15, 6)])  # pgmscl
        if acmod == 0:
            fields.extend([(1, 1), (16, 6)])
        fields.extend([(1, 1), (17, 6)])  # extpgmscl
        fields.append((mixdef, 2))
        if mixdef == 1:
            fields.extend([(1, 1), (0, 1), (5, 3)])
        elif mixdef == 2:
            fields.append((0x345, 12))
        elif mixdef == 3:
            # mixdeflen = 5 => 8 * 7 = 56 bits total
            fields.extend([
                (5, 5),   # mixdeflen
                (1, 1),   # mixdata2
                (1, 1), (0, 1), (3, 3),
                (1, 1), (2, 4),  # extpgmlscl
                (0, 1),          # extpgmcscl
                (1, 1), (4, 4),  # extpgmrscl
                (0, 1),          # extpgmlsscl
                (0, 1),          # extpgmrsscl
                (0, 1),          # extpgmlfescl
                (1, 1), (5, 4),  # dmixscl
                (1, 1),          # addch
                (1, 1), (6, 4),  # extpgmaux1scl
                (0, 1),          # extpgmaux2scl
                (1, 1),          # mixdata3
                (7, 5),          # spchdat
                (1, 1),          # addspchdat
                (8, 5), (2, 2),
                (1, 1), (9, 5), (3, 3),
            ])
            fields.append((0, 64))  # plenty of trailing bits for mixdata + fill
        if acmod < 2:
            fields.extend([(1, 1), (0x40, 8), (12, 6)])
            if acmod == 0:
                fields.extend([(1, 1), (0x41, 8), (13, 6)])
        fields.append((1, 1))  # frmmixcfginfo
        if eff_nblk == 0:
            fields.append((11, 5))
        else:
            for _ in range(eff_nblk):
                fields.extend([(1, 1), (12, 5)])
    fields.extend([
        (1, 1),  # infomdat
        (0, 3),  # bsmod
        (1, 1),  # copyrightb
        (1, 1),  # origbs
    ])
    if acmod == 2:
        fields.extend([(1, 2), (2, 2)])
    if acmod >= 6:
        fields.append((1, 2))
    fields.extend([(1, 1), (14, 5), (1, 2), (1, 1)])  # audprodi
    if acmod == 0:
        fields.extend([(1, 1), (15, 5), (2, 2), (0, 1)])
    if fscod < 3:
        fields.append((1, 1))  # sourcefscod
    if strmtyp == 0 and eff_nblk != 3:
        fields.append((1, 1))  # convsync
    if strmtyp == 2:
        if eff_nblk == 3:
            fields.append((1, 1))  # blkid
        fields.append((20, 6))     # frmsizecod
    fields.extend([(1, 1), (1, 6), (0xCAFE, 16)])  # addbsi
    body = _pack_bits(fields)
    return b'\x0B\x77' + body + b'\x00' * 120


def _flac_block(block_type: int, data: bytes, last: bool = False) -> bytes:
    b0 = (0x80 if last else 0x00) | (block_type & 0x7F)
    return bytes([b0]) + len(data).to_bytes(3, 'big') + data


def _flac_streaminfo(sr=44100, channels=2, bps=16, samples=441000, sig=None) -> bytes:
    if sig is None:
        sig = bytes(range(1, 17))
    packed = _pack_bits([
        (sr, 20),
        (channels - 1, 3),
        (bps - 1, 5),
        (samples, 36),
    ])
    return struct.pack('>HH', 4096, 4096) + (16).to_bytes(3, 'big') + (16384).to_bytes(3, 'big') + packed + sig


def _vorbis_comment_payload(vendor: bytes, comments: list[bytes]) -> bytes:
    out = struct.pack('<I', len(vendor)) + vendor + struct.pack('<I', len(comments))
    for c in comments:
        out += struct.pack('<I', len(c)) + c
    return out


def _flac_picture_payload(typeid=3, mime=b'image/png', descr=b'Front', w=1, h=1, depth=24, colors=0, data=MINI_PNG) -> bytes:
    return (
        struct.pack('>II', typeid, len(mime)) + mime
        + struct.pack('>I', len(descr)) + descr
        + struct.pack('>IIIII', w, h, depth, colors, len(data)) + data
    )


def _flac_cuesheet_payload() -> bytes:
    mcn = _pad(b'1234567890123', 128, b'\x00')
    lead_in = struct.pack('>Q', 88200)
    flags = bytes([0x80]) + b'\x00' * 258
    num_tracks = bytes([1])
    # track 1
    tr = (
        struct.pack('>QB', 0, 1)
        + b'USRC17607839'
        + bytes([0xC0])
        + b'\x00' * 13
        + bytes([2])
        + struct.pack('>QB', 0, 1) + b'\x00' * 3
        + struct.pack('>QB', 44100, 2) + b'\x00' * 3
    )
    return mcn + lead_in + flags + num_tracks + tr


def _flac_seektable_payload() -> bytes:
    p1 = struct.pack('>QQH', 0, 0, 4096)
    p2 = struct.pack('>QQH', 4096, 1200, 4096)
    ph = b'\xFF' * 8 + b'\x00' * 10
    return p1 + p2 + ph


def _make_flac_full() -> bytes:
    si = _flac_block(0, _flac_streaminfo())
    pad = _flac_block(1, b'\x00' * 16)
    app1 = _flac_block(2, b'ATCH' + b'hello')
    app2 = _flac_block(2, b'ZZZZ' + b'world')
    seek = _flac_block(3, _flac_seektable_payload())
    vc = _flac_block(4, _vorbis_comment_payload(
        b'reference libFLAC 1.4.3',
        [b'TITLE=FLAC Song', b'ARTIST=Tester', b'REPLAYGAIN_TRACK_GAIN=-6.5 dB', b'REPLAYGAIN_TRACK_PEAK=0.95'],
    ))
    cue = _flac_block(5, _flac_cuesheet_payload())
    pic1 = _flac_block(6, _flac_picture_payload(3, b'image/png', b'Cover', 1, 1, 24, 0, MINI_PNG))
    pic2 = _flac_block(6, _flac_picture_payload(4, b'-->', b'URL', 0, 0, 0, 0, b'https://example.test/c.png'), last=True)
    return b'fLaC' + si + pad + app1 + app2 + seek + vc + cue + pic1 + pic2 + b'\xFF' * 200


def _ogg_page(payload: bytes, seqno: int, granule: int = 0, flags: int = 0, serial: int = 0x12345678) -> bytes:
    segs = []
    rem = len(payload)
    while rem >= 255:
        segs.append(255)
        rem -= 255
    segs.append(rem)
    header = (
        b'OggS'
        + bytes([0, flags])
        + struct.pack('<QIII', granule, serial, seqno, 0xCAFEBABE)
        + bytes([len(segs)])
        + bytes(segs)
    )
    return header + payload


def _make_ogg_vorbis(vendor=b'Xiph.Org libVorbis I 2020', br_max=0, br_nom=128000, br_min=0,
                     extra_comments=None, granule=441000) -> bytes:
    id_pkt = (
        b'\x01vorbis'
        + struct.pack('<IBIIII', 0, 2, 44100, br_max, br_nom, br_min)
        + bytes([0xB8])  # small=2^8=256, large=2^11=2048
    )
    comments = [
        b'TITLE=Ogg Tune',
        b'ARTIST=Ogg Artist',
        b'REPLAYGAIN_ALBUM_GAIN=-7.2 dB',
        b'REPLAYGAIN_ALBUM_PEAK=0.98',
        b'REPLAYGAIN_TRACK_GAIN=-5.1 dB',
        b'REPLAYGAIN_TRACK_PEAK=0.91',
        b'REPLAYGAIN_REFERENCE_LOUDNESS=89.0 dB',
    ]
    if extra_comments:
        comments.extend(extra_comments)
    comment_pkt = b'\x03vorbis' + _vorbis_comment_payload(vendor, comments) + b'\x01'
    p0 = _ogg_page(id_pkt, 0, granule=0, flags=2)
    p1 = _ogg_page(comment_pkt, 1, granule=0, flags=0)
    p2 = _ogg_page(b'\xAA' * 120, 2, granule=granule, flags=4)
    return p0 + p1 + p2


def _make_ogg_opus(version=1, channels=2, whatsapp_eos=False) -> bytes:
    head = b'OpusHead' + struct.pack('<BBHIHB', version, channels, 312, 48000, 0, 0)
    tags = b'OpusTags' + _vorbis_comment_payload(b'libopus 1.4', [b'TITLE=Opus Track'])
    p0 = _ogg_page(head, 0, granule=0, flags=2)
    p1 = _ogg_page(tags, 1, granule=0, flags=0)
    p2 = _ogg_page(b'\xBB' * 80, 2, granule=96000, flags=0 if whatsapp_eos else 4)
    if whatsapp_eos:
        p3 = _ogg_page(b'', 3, granule=0xFFFFFFFFFFFFFFFF, flags=4)
        return p0 + p1 + p2 + p3
    return p0 + p1 + p2


def _make_ogg_speex(vbr=1) -> bytes:
    head = (
        b'Speex   '
        + _pad(b'1.2.1', 20, b' ')
        + struct.pack('<13I', 1, 80, 16000, 1, 4, 1, 24000, 320, vbr, 1, 0, 0, 0)
    )
    tags = _vorbis_comment_payload(b'Encoded with Speex 1.2', [b'TITLE=Speex Clip'])
    p0 = _ogg_page(head, 0, granule=0, flags=2)
    p1 = _ogg_page(tags, 1, granule=0, flags=0)
    p2 = _ogg_page(b'\xCC' * 64, 2, granule=32000, flags=4)
    return p0 + p1 + p2


def _make_ogg_theora() -> bytes:
    # 7 magic + 3 ver + 4 mb + 6 res + 2 pic_off + 8 fr + 6 pa + 1 cs + 3 br + 2 flags = 42 bytes
    flags = (48 << 10) | (6 << 5) | (0 << 3) | 0
    head = (
        b'\x80theora'
        + bytes([3, 2, 1])
        + struct.pack('>HH', 40, 30)
        + (640).to_bytes(3, 'big') + (480).to_bytes(3, 'big')
        + bytes([0, 0])
        + struct.pack('>II', 30000, 1001)
        + (1).to_bytes(3, 'big') + (1).to_bytes(3, 'big')
        + bytes([1])
        + (500000).to_bytes(3, 'big')
        + struct.pack('>H', flags)
    )
    p0 = _ogg_page(head, 0, granule=0, flags=2)
    p1 = _ogg_page(b'\x81theora' + b'\x00' * 16, 1, granule=0, flags=4)
    return p0 + p1


def _make_ogg_skeleton() -> bytes:
    fishead = b'fishead\x00' + struct.pack('<HHQQQQ', 3, 0, 0, 1000, 0, 1000) + b'\x00' * 20
    fisbone = b'fisbone\x00' + struct.pack('<IIIQQQIB', 44, 0x12345678, 3, 44100, 1, 0, 2, 0) + b'\x00' * 3
    p0 = _ogg_page(fishead, 0, granule=0, flags=2)
    p1 = _ogg_page(fisbone, 0, granule=0, flags=0)
    p2 = _ogg_page(b'\xDD' * 32, 1, granule=44100, flags=4)
    return p0 + p1 + p2


def _make_ogg_flac() -> bytes:
    si = _flac_streaminfo()
    p0_body = b'\x7FFLAC' + bytes([1, 0]) + struct.pack('>H', 1) + b'fLaC' + struct.pack('>I', len(si)) + si
    vc = _flac_block(4, _vorbis_comment_payload(b'libFLAC', [b'TITLE=OggFlac']), last=True)
    p0 = _ogg_page(p0_body, 0, granule=0, flags=2)
    p1 = _ogg_page(vc, 1, granule=0, flags=0)
    p2 = _ogg_page(b'\xEE' * 64, 2, granule=88200, flags=4)
    return p0 + p1 + p2


def _amf_str(s: bytes) -> bytes:
    return struct.pack('>H', len(s)) + s


def _amf_double(f: float) -> bytes:
    return b'\x00' + struct.pack('>d', f)


def _flv_tag(tag_type: int, timestamp: int, payload: bytes, prev_size: int) -> bytes:
    return (
        struct.pack('>I', prev_size)
        + bytes([tag_type])
        + len(payload).to_bytes(3, 'big')
        + timestamp.to_bytes(3, 'big')
        + b'\x00\x00\x00\x00'
        + payload
    )


def _make_flv(video_codec: int = 2, h263_size_type: int = 2, include_meta: bool = True,
              audio_header_byte: int = 0x2F) -> bytes:
    # FLV header: 'FLV', ver=1, flags=5 (audio+video), header_len=9
    out = b'FLV\x01\x05' + struct.pack('>I', 9)
    prev = 0
    if include_meta:
        # onMetaData ECMA array (type 8)
        entries = [
            (b'duration', _amf_double(12.5)),
            (b'width', _amf_double(640.0)),
            (b'height', _amf_double(360.0)),
            (b'framerate', _amf_double(29.97)),
            (b'audiodatarate', _amf_double(128.0)),
            (b'videodatarate', _amf_double(500.0)),
            (b'audiocodecid', _amf_double(2.0)),
            (b'videocodecid', _amf_double(float(video_codec))),
        ]
        amf = b'\x02' + _amf_str(b'onMetaData') + b'\x08' + struct.pack('>I', len(entries))
        for ek, ev in entries:
            amf += _amf_str(ek) + ev
        amf += b'\x00\x00\x09'
        out += _flv_tag(18, 0, amf, prev)
        prev = 11 + len(amf)

    # Audio tag
    audio_payload = bytes([audio_header_byte]) + b'\xAA' * 20
    out += _flv_tag(8, 1000, audio_payload, prev)
    prev = 11 + len(audio_payload)

    # Video tag
    if video_codec == 2:
        # H263: first byte is (frameType<<4)|2, followed by 11+ bytes where bytes[3..5]>>7 & 7 == h263_size_type
        # Note getid3 reads 16 bytes (including first payload byte as LastHeaderByte), then fread(11) for $FLVvideoHeader!
        vh = bytearray(16)
        val16 = (h263_size_type & 0x07) << 7
        vh[3] = (val16 >> 8) & 0xFF
        vh[4] = val16 & 0xFF
        if h263_size_type == 0:
            # x = (vh[4..6]>>7) & 0xFF, y = (vh[5..7]>>7) & 0xFF
            vh[4] |= (200 >> 1) & 0x7F
            vh[5] = ((200 & 1) << 7) | ((150 >> 1) & 0x7F)
            vh[6] = (150 & 1) << 7
        elif h263_size_type == 1:
            # 16-bit x in vh[4..7]>>7, y in vh[6..9]>>7
            vh[4] = 0
            vh[5] = (320 >> 1) & 0xFF
            vh[6] = ((320 & 1) << 7)
            vh[7] = (240 >> 1) & 0xFF
            vh[8] = ((240 & 1) << 7)
        video_payload = bytes([0x10 | 2]) + bytes(vh)
    elif video_codec == 5:
        # VP6FLV_ALPHA: vh[6..8] & 0xFF << 3, vh[7..9] & 0xFF << 3
        vh = bytearray(16)
        vh[7] = 40  # x = 40 << 3 = 320
        vh[8] = 30  # y = 30 << 3 = 240
        video_payload = bytes([0x10 | 5]) + bytes(vh)
    elif video_codec == 7:
        # H264 AVC sequence header with real SPS (Baseline profile 66, 320x240)
        # AvcReader skips 16 bits, reads profile(8)=66, skips 8, level(8)=30,
        # ue(0), ue(0), pic_order_type=ue(0), ue(0), ue(1), skip(1),
        # width_mbs=ue(19) (20*16=320), height_units=ue(14) (15*16=240), frame_mbs_only=1, skip(1), crop=0, skip(1)
        def ue(n):
            v = n + 1
            b = bin(v)[2:]
            return '0' * (len(b) - 1) + b
        sps_bits = (
            '00000000' + '01100111'  # 16 skipped
            + format(66, '08b')      # profile
            + '00000000'             # constraints
            + format(30, '08b')      # level
            + ue(0) + ue(0) + ue(0) + ue(0) + ue(1) + '0'
            + ue(19) + ue(14) + '1' + '0' + '0' + '0'
        )
        if len(sps_bits) % 8:
            sps_bits += '0' * (8 - len(sps_bits) % 8)
        sps = bytes(int(sps_bits[i:i + 8], 2) for i in range(0, len(sps_bits), 8))
        # AVCDecoderConfigurationRecord: pkt_type(1)=0, cts(3)=0, cfgVer(1)=1, prof(1)=66, compat(1)=0, lenM1(1)=3, numSPS(1)=0xE1, spsSize(2 LE!)
        vh = bytes([0, 0, 0, 0, 1, 66, 0, 3, 0xE1]) + struct.pack('<H', len(sps)) + sps
        video_payload = bytes([0x10 | 7]) + vh
    else:
        video_payload = bytes([0x10 | video_codec]) + b'\x00' * 16

    out += _flv_tag(9, 2500, video_payload, prev)
    prev = 11 + len(video_payload)
    # Trailing previous tag size
    out += struct.pack('>I', prev)
    return out


PROGRAMS = {
    'getid3_dts::Analyze': [
        {'bytes': _make_dts(encoding=0, crc_present=0, bitrate_idx=24).hex()},
        {'bytes': _make_dts(encoding=1, crc_present=1, bitrate_idx=15, sw_ver=6, dialnorm=5).hex()},
        {'bytes': _make_dts(encoding=2, crc_present=0, bitrate_idx=12).hex()},
        {'bytes': _make_dts(encoding=3, crc_present=0, bitrate_idx=30).hex()},
        {'bytes': _make_dts(encoding=0, crc_present=0, bitrate_idx=31).hex()},
        {'bytes': _make_dts(matroska=True).hex(), 'call_module': 'matroska', 'string_mode': True},
        {'bytes': (b'BAD!' + b'\x00' * 32).hex()},
    ],
    'getid3_ac3::Analyze': [
        {'bytes': _make_ac3_v8(acmod=7, lfeon=1, timecod1_flag=3).hex()},
        {'bytes': _make_ac3_v8(fscod=1, frmsizecod=18, acmod=2, lfeon=0, compr=None, langcod=None, mixlevel=None, timecod1_flag=0, addbsi=b'').hex()},
        {'bytes': _make_ac3_v8(frmsizecod=40, acmod=1, lfeon=0, addbsi=b'').hex()},
        {'bytes': _make_eac3(strmtyp=0, fscod=0, numblkscod=3, acmod=7, lfeon=1, mixdef=1).hex()},
        {'bytes': _make_eac3(strmtyp=0, fscod=3, fscod2=1, acmod=0, lfeon=0, mixdef=3).hex()},
        {'bytes': _make_eac3(strmtyp=2, fscod=1, numblkscod=2, acmod=2, lfeon=1, mixdef=2).hex()},
        {'bytes': (b'\x0B\x77\x00\x00\x00' + bytes([20 << 3]) + b'\x00' * 100).hex()},
        {'bytes': (b'\x12\x34' + b'\x00' * 100).hex()},
        {'bytes': (b'\x12\x34' + _make_ac3_v8(acmod=2, lfeon=0, addbsi=b'')[2:]).hex(), 'call_module': 'matroska', 'string_mode': True},
    ],
    'getid3_flac::Analyze': [
        {'bytes': _make_flac_full().hex()},
        {'bytes': (b'fLaC' + _flac_block(0, _flac_streaminfo(sr=22050, channels=1, bps=8, samples=22050, sig=b'\x00' * 16), last=True) + b'\xAA' * 64).hex()},
        {'bytes': (b'fLaC' + _flac_block(0, _flac_streaminfo(sr=0, channels=2, bps=16, samples=100), last=True)).hex()},
        {'bytes': (b'fLaC' + _flac_block(1, b'', last=False) + _flac_block(0, _flac_streaminfo(), last=True) + b'\x00' * 32).hex()},
        {'bytes': (b'NOPE' + b'\x00' * 32).hex()},
        {'bytes': (_flac_block(0, _flac_streaminfo(), last=True)).hex(), 'call_module': 'matroska', 'string_mode': True, 'method': 'parseMETAdata'},
    ],
    'getid3_ogg::Analyze': [
        {'bytes': _make_ogg_vorbis(
            vendor=b'Xiph.Org libVorbis I 2020',
            br_max=0, br_nom=128000, br_min=0,
            extra_comments=[
                b'METADATA_BLOCK_PICTURE=' + base64.b64encode(_flac_picture_payload()),
                b'COVERART=' + base64.b64encode(MINI_PNG),
                b'COVERART=' + base64.b64encode(b'not-an-image'),
                b'',
                b'MALFORMED_NO_EQUALS',
            ],
        ).hex(), 'preset_illegal_tags': True},
        {'bytes': _make_ogg_vorbis(vendor=b'Xiph.Org libVorbis I', br_max=0xFFFFFFFF, br_nom=160000, br_min=0xFFFFFFFF).hex()},
        {'bytes': _make_ogg_vorbis(vendor=b'Encoded with CustomEncoder 1.0', br_max=0, br_nom=192000, br_min=0).hex()},
        {'bytes': _make_ogg_opus(whatsapp_eos=False).hex()},
        {'bytes': _make_ogg_opus(whatsapp_eos=True).hex()},
        {'bytes': _make_ogg_opus(version=99).hex()},
        {'bytes': _make_ogg_opus(channels=0).hex()},
        {'bytes': _make_ogg_speex(vbr=1).hex()},
        {'bytes': _make_ogg_speex(vbr=0).hex()},
        {'bytes': _make_ogg_theora().hex()},
        {'bytes': _make_ogg_skeleton().hex()},
        {'bytes': _make_ogg_flac().hex()},
        {'bytes': _ogg_page(b'UNKNOWN!', 0, flags=2).hex()},
        {'bytes': (b'X' * 40000).hex()},
    ],
    'getid3_flv::Analyze': [
        {'bytes': _make_flv(video_codec=2, h263_size_type=2, include_meta=True).hex()},
        {'bytes': _make_flv(video_codec=2, h263_size_type=0, include_meta=False).hex()},
        {'bytes': _make_flv(video_codec=2, h263_size_type=1, include_meta=False).hex()},
        {'bytes': _make_flv(video_codec=5, include_meta=False).hex()},
        {'bytes': _make_flv(video_codec=7, include_meta=True).hex()},
        {'bytes': (b'BAD\x01\x05\x00\x00\x00\x09').hex()},
    ],
}

# Self-registering: harness/runner.py discovers this corpus by GOLDEN_SCRIPT.
GOLDEN_SCRIPT = 'harness/php/id3-analyzers-golden.php'

GOLDENS = {
    'getid3_dts::Analyze': (DTS_SRC, len(PROGRAMS['getid3_dts::Analyze'])),
    'getid3_ac3::Analyze': (AC3_SRC, len(PROGRAMS['getid3_ac3::Analyze'])),
    'getid3_flac::Analyze': (FLAC_SRC, len(PROGRAMS['getid3_flac::Analyze'])),
    'getid3_ogg::Analyze': (OGG_SRC, len(PROGRAMS['getid3_ogg::Analyze'])),
    'getid3_flv::Analyze': (FLV_SRC, len(PROGRAMS['getid3_flv::Analyze'])),
}


def programs_for(function):
    return PROGRAMS[function]
