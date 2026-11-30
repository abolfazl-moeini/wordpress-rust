"""Differential vectors for 8 wp-includes/ID3/ audio/video modules (44 symbols)."""
import struct

AC3_SRC = 'wp-includes/ID3/module.audio.ac3.php'
DTS_SRC = 'wp-includes/ID3/module.audio.dts.php'
FLAC_SRC = 'wp-includes/ID3/module.audio.flac.php'
OGG_SRC = 'wp-includes/ID3/module.audio.ogg.php'
FLV_SRC = 'wp-includes/ID3/module.audio-video.flv.php'
MP3_SRC = 'wp-includes/ID3/module.audio.mp3.php'
RIFF_SRC = 'wp-includes/ID3/module.audio-video.riff.php'
ASF_SRC = 'wp-includes/ID3/module.audio-video.asf.php'


def _bits_to_bytes(bitstr: str) -> bytes:
    pad = (-len(bitstr)) % 8
    bitstr += '0' * pad
    return bytes(int(bitstr[i:i + 8], 2) for i in range(0, len(bitstr), 8))


# 1. AC-3: syncword 0x0B77 + crc1(16) + fscod(2)=0(48k) + frmsizecod(6)=18(192kbps) + bsid(5)=8 + bsmod(3)=0 + acmod(3)=7(3/2) + cmixlev(2)=1 + surmixlev(2)=1 + lfeon(1)=1 + dialnorm(5)=27 + compr(1)=0 + langcod(1)=0 + audprodinfo(1)=1 + mixlevel(5)=10 + roomtyp(2)=1 + dialnorm2(5)=27 + compr2(1)=0 + langcod2(1)=0 + audprodinfo2(1)=0 + copyright(1)=1 + original(1)=1 + timecod(2)=0 + addbsi(1)=0
_AC3_BSI = (
    '0000000000000000'  # crc1
    + '00'              # fscod = 0 (48000 Hz)
    + '010010'          # frmsizecod = 18 (192000 bps)
    + '01000'           # bsid = 8
    + '000'             # bsmod = 0
    + '111'             # acmod = 7 (3/2)
    + '01'              # cmixlev = 1
    + '01'              # surmixlev = 1
    + '1'               # lfeon = 1
    + '11011'           # dialnorm = 27
    + '0'               # compr = 0
    + '0'               # langcod = 0
    + '1'               # audprodinfo = 1
    + '01010'           # mixlevel = 10 -> 90dB
    + '01'              # roomtyp = 1
    + '11011'           # dialnorm2 = 27
    + '000'             # compr2, langcod2, audprodinfo2
    + '11'              # copyright=1, original=1
    + '00'              # timecod1=0
    + '0'               # addbsi=0
)
_AC3_SAMPLE = b'\x0B\x77' + _bits_to_bytes(_AC3_BSI) + b'\x00' * 128

# 2. DTS: syncword 7F FE 80 01 + header bits
_DTS_BITS = (
    '1'                 # frame_type = 1
    + '11111'           # deficit_samples = 31
    + '0'               # crc_present = 0
    + '0001111'         # pcm_sample_blocks = 15
    + '00011111010000'  # frame_byte_size = 2000
    + '001001'          # channel_arrangement = 9 (5 channels)
    + '1101'            # sample_frequency = 13 (48000 Hz)
    + '11000'           # bitrate = 24 (1536000 bps)
    + '00000'           # 5 flags
    + '000'             # extension_audio = 0
    + '00'              # extended_coding, audio_sync_insertion
    + '10'              # lfe_effects = 2
    + '1'               # predictor_history = 1
    + '0'               # mri_perfect_reconst = 0
    + '0111'            # encoder_soft_version = 7
    + '01'              # copy_history = 1
    + '10'              # bits_per_sample = 2 (24-bit)
    + '000'             # surround_es, front_sum_diff, surround_sum_diff
    + '0100'            # dialog_normalization = 4
)
_DTS_SAMPLE = b'\x7F\xFE\x80\x01' + _bits_to_bytes(_DTS_BITS) + b'\x00' * 1000


# 3. FLAC with STREAMINFO + APPLICATION + SEEKTABLE + VORBIS_COMMENT + CUESHEET + PICTURE + audio payload
def _flac_block(btype: int, data: bytes, last: bool = False) -> bytes:
    hdr = bytes([(0x80 if last else 0) | (btype & 0x7F)]) + struct.pack('>I', len(data))[1:]
    return hdr + data


# STREAMINFO (34 bytes): sr=44100 (20b), ch=2 -> 1 (3b), bps=16 -> 15 (5b), samples=441000 (36b)
_SI_BITS = f'{44100:020b}{1:03b}{15:05b}{441000:036b}'
_FLAC_SI = struct.pack('>HH', 4096, 4096) + b'\x00\x00\x10' + b'\x00\x10\x00' + _bits_to_bytes(_SI_BITS) + bytes.fromhex('0123456789abcdef0123456789abcdef')
_FLAC_APP = struct.pack('>I', 0x46746F6C) + b'custom'
_FLAC_SEEK = struct.pack('>QQH', 0, 0, 4096) + b'\xFF' * 8 + b'\x00' * 10
_VC_VENDOR = b'reference libFLAC 1.4.3'
_VC_COMMENTS = [b'TITLE=Flac Song', b'ARTIST=Flac Band', b'REPLAYGAIN_TRACK_GAIN=-3.5 dB']
_FLAC_VC = struct.pack('<I', len(_VC_VENDOR)) + _VC_VENDOR + struct.pack('<I', len(_VC_COMMENTS)) + b''.join(struct.pack('<I', len(c)) + c for c in _VC_COMMENTS)
_FLAC_CUE = (b'1234567890123' + b'\x00' * 115) + struct.pack('>Q', 88200) + bytes([0x80]) + b'\x00' * 258 + bytes([1]) + struct.pack('>QB', 0, 1) + b'USRC17607839' + bytes([0x80]) + b'\x00' * 13 + bytes([1]) + struct.pack('>QB', 0, 1) + b'\x00' * 3
_FLAC_PIC = struct.pack('>II', 3, 9) + b'image/png' + struct.pack('>I', 5) + b'Front' + struct.pack('>IIIII', 1, 1, 24, 0, 4) + b'\x89PNG'
_FLAC_SAMPLE = (
    b'fLaC'
    + _flac_block(0, _FLAC_SI)
    + _flac_block(2, _FLAC_APP)
    + _flac_block(3, _FLAC_SEEK)
    + _flac_block(4, _FLAC_VC)
    + _flac_block(5, _FLAC_CUE)
    + _flac_block(6, _FLAC_PIC, last=True)
    + b'\xAA' * 2048
)


# 4. Ogg Vorbis & Ogg Opus
def _ogg_page(flags: int, granule: int, serial: int, seq: int, payload: bytes) -> bytes:
    segs = []
    rem = len(payload)
    while rem >= 255:
        segs.append(255)
        rem -= 255
    segs.append(rem)
    return (
        b'OggS'
        + bytes([0, flags])
        + struct.pack('<QIII', granule, serial, seq, 0)
        + bytes([len(segs)])
        + bytes(segs)
        + payload
    )


_VORBIS_ID = b'\x01vorbis' + struct.pack('<IBIIII', 0, 2, 44100, 0xFFFFFFFF, 128000, 0xFFFFFFFF) + bytes([0xB8, 1])
_VORBIS_VEND = b'Xiph.Org libVorbis I 20200704'
_VORBIS_CMTS = [b'TITLE=Ogg Tune', b'ARTIST=Vorbis', b'REPLAYGAIN_TRACK_PEAK=0.95']
_VORBIS_HDR2 = b'\x03vorbis' + struct.pack('<I', len(_VORBIS_VEND)) + _VORBIS_VEND + struct.pack('<I', len(_VORBIS_CMTS)) + b''.join(struct.pack('<I', len(c)) + c for c in _VORBIS_CMTS) + b'\x01'
_OGG_VORBIS = (
    _ogg_page(0x02, 0, 1, 0, _VORBIS_ID)
    + _ogg_page(0x00, 0, 1, 1, _VORBIS_HDR2)
    + _ogg_page(0x04, 441000, 1, 2, b'\x00' * 100)
)

_OPUS_ID = b'OpusHead' + struct.pack('<BBHI', 1, 2, 312, 48000) + b'\x00\x00\x00'
_OPUS_VEND = b'libopus 1.4'
_OPUS_TAGS = b'OpusTags' + struct.pack('<I', len(_OPUS_VEND)) + _OPUS_VEND + struct.pack('<I', 1) + struct.pack('<I', 11) + b'TITLE=Opus1'
_OGG_OPUS = (
    _ogg_page(0x02, 0, 2, 0, _OPUS_ID)
    + _ogg_page(0x00, 0, 2, 1, _OPUS_TAGS)
    + _ogg_page(0x04, 480000, 2, 2, b'\x00' * 100)
)


# 5. FLV with onMetaData + audio tag + H263 video tag
def _flv_tag(ttype: int, ts_ms: int, payload: bytes, prev_size: int) -> bytes:
    return (
        struct.pack('>I', prev_size)
        + bytes([ttype])
        + struct.pack('>I', len(payload))[1:]
        + struct.pack('>I', ts_ms)[1:]
        + b'\x00\x00\x00\x00'
        + payload
    )


def _amf_str(s: str) -> bytes:
    b = s.encode('ascii')
    return struct.pack('>H', len(b)) + b


_AMF_META = (
    b'\x02' + _amf_str('onMetaData')
    + b'\x08' + struct.pack('>I', 4)
    + _amf_str('duration') + b'\x00' + struct.pack('>d', 12.5)
    + _amf_str('width') + b'\x00' + struct.pack('>d', 640.0)
    + _amf_str('height') + b'\x00' + struct.pack('>d', 360.0)
    + _amf_str('framerate') + b'\x00' + struct.pack('>d', 25.0)
    + b'\x00\x00\x09'
)
_FLV_AUDIO_TAG = bytes([(2 << 4) | (3 << 2) | (1 << 1) | 1]) + b'\x00' * 15  # MP3, 44kHz, 16-bit, stereo
_FLV_VIDEO_TAG = bytes([(1 << 4) | 2]) + b'\x00\x00\x00\x01\x00' + b'\x00' * 15  # H263, PictureSizeType=2 (352x288)
_T1 = _flv_tag(18, 0, _AMF_META, 0)
_T2 = _flv_tag(8, 100, _FLV_AUDIO_TAG, len(_AMF_META) + 11)
_T3 = _flv_tag(9, 2500, _FLV_VIDEO_TAG, len(_FLV_AUDIO_TAG) + 11)
_FLV_SAMPLE = b'FLV\x01\x05' + struct.pack('>I', 9) + _T1 + _T2 + _T3 + struct.pack('>I', len(_FLV_VIDEO_TAG) + 11)

# 6. MP3 CBR (MPEG1 Layer3 128kbps 44100Hz stereo -> frame size = 417 bytes, header = FF FB 90 00)
_MP3_FRAME_128 = b'\xFF\xFB\x90\x00' + b'\x00' * (417 - 4)
_MP3_CBR = _MP3_FRAME_128 * 6
# MP3 VBR with Xing header in frame 0 (Xing at offset 36 for MPEG1 stereo)
_XING_PAYLOAD = b'Xing' + struct.pack('>III', 0x03, 100, 41700)
_MP3_XING_F0 = b'\xFF\xFB\x90\x00' + b'\x00' * 32 + _XING_PAYLOAD
_MP3_XING_F0 += b'\x00' * (417 - len(_MP3_XING_F0))
_MP3_XING = _MP3_XING_F0 + _MP3_FRAME_128 * 5
# Free-format MP3 (bitrate index 0: FF FB 00 00) with 200-byte frames
_MP3_FREE = (b'\xFF\xFB\x00\x00' + b'\x11' * 196) * 4

# 7. RIFF WAV (PCM 44100Hz 16-bit stereo + LIST/INFO + data)
_WAV_FMT = struct.pack('<HHIIHH', 1, 2, 44100, 44100 * 4, 4, 16)
_WAV_INFO_INAM = b'INAM' + struct.pack('<I', 10) + b'Wave Song\x00'
_WAV_INFO = b'LIST' + struct.pack('<I', 4 + len(_WAV_INFO_INAM)) + b'INFO' + _WAV_INFO_INAM
_WAV_DATA = b'data' + struct.pack('<I', 44100 * 4) + b'\x00' * 64  # test small data chunk
_WAV_DATA_REAL = b'data' + struct.pack('<I', 1764) + b'\x00' * 1764
_WAV_BODY = b'WAVE' + b'fmt ' + struct.pack('<I', len(_WAV_FMT)) + _WAV_FMT + _WAV_INFO + _WAV_DATA_REAL
_WAV_SAMPLE = b'RIFF' + struct.pack('<I', len(_WAV_BODY)) + _WAV_BODY

# AMV header (284 bytes)
_AMV_SAMPLE = (
    b'hdrlamvh\x38\x00\x00\x00'
    + struct.pack('<I', 40000)       # us_per_frame -> 25 fps
    + b'\x00' * 28
    + struct.pack('<IIIII', 160, 120, 25, 1, 0)
    + struct.pack('<BBH', 30, 2, 0)  # 2m30s = 150s
    + b'LIST\x00\x00\x00\x00strlstrh\x38\x00\x00\x00' + b'\x00' * 56
    + b'strf\x24\x00\x00\x00' + b'\x00' * 36
    + b'LIST\x00\x00\x00\x00strlstrh\x30\x00\x00\x00' + b'\x00' * 48
    + b'strf\x14\x00\x00\x00'
    + struct.pack('<HHIIHHHH', 1, 1, 22050, 44100, 2, 16, 0, 0)
)
# WavPack v3 header (28 bytes)
_WAVPACK_HDR = struct.pack('<HHHHIII', 3, 16, 0x0011, 0, 44100, 0x12345678, 0x9ABCDEF0) + b'.wvc' + bytes([0, 1, 2, 3])


# 8. ASF with File Properties + Stream Properties (Audio) + Header Extension + Content Description
def _guid(s: str) -> bytes:
    p = s.split('-')
    return (
        struct.pack('<IHH', int(p[0], 16), int(p[1], 16), int(p[2], 16))
        + bytes.fromhex(p[3] + p[4])
    )


_ASF_FPO_BODY = (
    _guid('11111111-2222-3333-4444-555555555555')
    + struct.pack('<QQQQQQIIII', 20000, 132000000000000000, 10, 120000000, 100000000, 2000, 2, 2000, 2000, 16000)
)
_ASF_FPO = _guid('8CABDCA1-A947-11CF-8EE4-00C00C205365') + struct.pack('<Q', 24 + len(_ASF_FPO_BODY)) + _ASF_FPO_BODY

_ASF_SP_BODY = (
    _guid('F8699E40-5B4D-11CF-A8FD-00805F5C442B')
    + _guid('20FB5700-5B55-11CF-A8FD-00805F5C442B')
    + struct.pack('<QIIHI', 0, len(_WAV_FMT), 0, 1, 0)
    + _WAV_FMT
)
_ASF_SP = _guid('B7DC0791-A9B7-11CF-8EE6-00C00C205365') + struct.pack('<Q', 24 + len(_ASF_SP_BODY)) + _ASF_SP_BODY

_ASF_EXT_STREAM_BODY = struct.pack('<QQIIIIIIIIHHQHH', 0, 100000000, 128000, 5000, 0, 128000, 5000, 0, 4096, 3, 1, 0, 400000, 0, 0)
_ASF_EXT_STREAM = _guid('14E6A5CB-C672-4332-8399-A96952065B5A') + struct.pack('<Q', 24 + len(_ASF_EXT_STREAM_BODY)) + _ASF_EXT_STREAM_BODY
_ASF_HEO_BODY = _guid('ABD3D211-A9BA-11CF-8EE6-00C00C205365') + struct.pack('<HI', 6, len(_ASF_EXT_STREAM)) + _ASF_EXT_STREAM
_ASF_HEO = _guid('5FBF03B5-A92E-11CF-8EE3-00C00C205365') + struct.pack('<Q', 24 + len(_ASF_HEO_BODY)) + _ASF_HEO_BODY

_ASF_T = 'ASF Song\x00'.encode('utf-16le')
_ASF_A = 'ASF Artist\x00'.encode('utf-16le')
_ASF_CD_BODY = struct.pack('<HHHHH', len(_ASF_T), len(_ASF_A), 0, 0, 0) + _ASF_T + _ASF_A
_ASF_CD = _guid('75B22633-668E-11CF-A6D9-00AA0062CE6C') + struct.pack('<Q', 24 + len(_ASF_CD_BODY)) + _ASF_CD_BODY

_ASF_HDR_OBJS = _ASF_FPO + _ASF_SP + _ASF_HEO + _ASF_CD
_ASF_SAMPLE = _guid('75B22630-668E-11CF-A6D9-00AA0062CE6C') + struct.pack('<QIBB', 30 + len(_ASF_HDR_OBJS), 4, 1, 2) + _ASF_HDR_OBJS

_WMPIC_DATA = bytes([3]) + struct.pack('<I', 4) + 'image/png\x00'.encode('utf-16le') + 'Cover\x00'.encode('utf-16le') + b'FAKE'

PROGRAMS = {
    'getid3_ac3::Analyze': [
        {'hex': _AC3_SAMPLE.hex()},
        {'hex': (b'\x00\x00' + b'\x00' * 32).hex()},
    ],
    'getid3_dts::Analyze': [
        {'hex': _DTS_SAMPLE.hex()},
        {'hex': (b'\x00\x00\x00\x00' + b'\x00' * 32).hex()},
    ],
    'getid3_flac::Analyze': [
        {'hex': _FLAC_SAMPLE.hex()},
        {'hex': (b'NOFL' + b'\x00' * 32).hex()},
    ],
    'getid3_ogg::Analyze': [
        {'hex': _OGG_VORBIS.hex()},
        {'hex': _OGG_OPUS.hex()},
    ],
    'getid3_flv::Analyze': [
        {'hex': _FLV_SAMPLE.hex()},
        {'hex': (b'NOTF' + b'\x00' * 32).hex()},
    ],
    'getid3_mp3::Analyze': [
        {'op': 'analyze', 'hex': _MP3_CBR.hex()},
        {'op': 'analyze', 'hex': _MP3_XING.hex()},
        {'op': 'bruteforce', 'hex': _MP3_CBR.hex()},
        {'op': 'freeformat', 'hex': _MP3_FREE.hex()},
    ],
    'getid3_riff::Analyze': [
        {'op': 'analyze', 'hex': _WAV_SAMPLE.hex()},
        {'op': 'amv', 'hex': _AMV_SAMPLE.hex()},
        {'op': 'wavpack', 'hex': _WAVPACK_HDR.hex()},
        {'op': 'riffdata', 'hex': _WAV_SAMPLE.hex()},
    ],
    'getid3_asf::Analyze': [
        {'op': 'analyze', 'hex': _ASF_SAMPLE.hex()},
        {'op': 'helpers', 'trim_hex': '  Hello ASF  \x00'.encode('utf-16le').hex(), 'wmpic_hex': _WMPIC_DATA.hex()},
    ],
}

GOLDEN_SCRIPT = 'harness/php/getid3-av-golden.php'

GOLDENS = {
    'getid3_ac3::Analyze': (AC3_SRC, len(PROGRAMS['getid3_ac3::Analyze'])),
    'getid3_dts::Analyze': (DTS_SRC, len(PROGRAMS['getid3_dts::Analyze'])),
    'getid3_flac::Analyze': (FLAC_SRC, len(PROGRAMS['getid3_flac::Analyze'])),
    'getid3_ogg::Analyze': (OGG_SRC, len(PROGRAMS['getid3_ogg::Analyze'])),
    'getid3_flv::Analyze': (FLV_SRC, len(PROGRAMS['getid3_flv::Analyze'])),
    'getid3_mp3::Analyze': (MP3_SRC, len(PROGRAMS['getid3_mp3::Analyze'])),
    'getid3_riff::Analyze': (RIFF_SRC, len(PROGRAMS['getid3_riff::Analyze'])),
    'getid3_asf::Analyze': (ASF_SRC, len(PROGRAMS['getid3_asf::Analyze'])),
}


def programs_for(function):
    return PROGRAMS[function]
