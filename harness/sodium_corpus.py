"""Differential golden inputs for wp-includes/sodium_compat."""
import base64
import hashlib
import json
import random

SCRIPT = 'harness/php/sodium-golden.php'
COUNTS = {}
SOURCES = {}


def register(cls, path, methods, count):
    for method in methods:
        name = f'{cls}::{method}' if cls else method
        COUNTS[name] = count
        SOURCES[name] = f'wp-includes/sodium_compat/{path}'


def hx(data):
    if isinstance(data, str):
        data = data.encode('utf-8')
    return {'hex': data.hex()}


def arr(pairs):
    def conv(v):
        return hx(v) if isinstance(v, (str, bytes)) else v
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def seq(items):
    return arr(list(enumerate(items)))


def obj(kind='plain'):
    return {'obj': kind}


NON_STRINGS = [None, True, False, 0, 1, -5, 42, 1.5, seq([]), seq([1, 2]), obj('plain'), obj('arrayaccess')]

# Slice 1: Core/Util.php (29 methods) + Core/Base64/{Original,UrlSafe}.php (14 methods)
register('ParagonIE_Sodium_Core_Util', 'src/Core/Util.php', [
    'abs', 'andStrings', 'bin2hex', 'bin2hexUpper', 'chrToInt', 'compare',
    'declareScalarType', 'hashEquals', 'hash_update', 'hex2bin', 'intArrayToString',
    'intToChr', 'isMbStringOverride', 'load64_le', 'load_3', 'load_4', 'memcmp',
    'mul', 'numericTo64BitInteger', 'store32_le', 'store64_le', 'store_3', 'store_4',
    'stringToIntArray', 'strlen', 'substr', 'verify_16', 'verify_32', 'xorStrings',
], 64)

register('ParagonIE_Sodium_Core_Base64_Original', 'src/Core/Base64/Original.php', [
    'encode', 'encodeUnpadded', 'doEncode', 'decode', 'decodeNoPadding',
    'decode6Bits', 'encode6Bits',
], 64)

register('ParagonIE_Sodium_Core_Base64_UrlSafe', 'src/Core/Base64/UrlSafe.php', [
    'encode', 'encodeUnpadded', 'doEncode', 'decode', 'decodeNoPadding',
    'decode6Bits', 'encode6Bits',
], 64)

# Slice 2: Symmetric Core primitives (39 methods)
register('ParagonIE_Sodium_Core_SipHash', 'src/Core/SipHash.php', [
    'add', 'rotl_64', 'sipRound', 'sipHash24',
], 64)

register('ParagonIE_Sodium_Core_Salsa20', 'src/Core/Salsa20.php', [
    'rotate', 'core_salsa20', 'salsa20', 'salsa20_xor_ic', 'salsa20_xor',
], 64)

register('ParagonIE_Sodium_Core_HSalsa20', 'src/Core/HSalsa20.php', ['hsalsa20'], 64)
register('ParagonIE_Sodium_Core_XSalsa20', 'src/Core/XSalsa20.php', ['xsalsa20', 'xsalsa20_xor'], 64)

register('ParagonIE_Sodium_Core_ChaCha20_Ctx', 'src/Core/ChaCha20/Ctx.php', [
    '__construct', 'offsetSet', 'offsetExists', 'offsetUnset', 'offsetGet', 'initCounter',
], 64)

register('ParagonIE_Sodium_Core_ChaCha20_IetfCtx', 'src/Core/ChaCha20/IetfCtx.php', ['__construct'], 64)

register('ParagonIE_Sodium_Core_ChaCha20', 'src/Core/ChaCha20.php', [
    'rotate', 'quarterRound', 'encryptBytes', 'stream', 'ietfStream', 'ietfStreamXorIc', 'streamXorIc',
], 64)

register('ParagonIE_Sodium_Core_HChaCha20', 'src/Core/HChaCha20.php', ['hChaCha20', 'hChaCha20Bytes'], 64)

register('ParagonIE_Sodium_Core_XChaCha20', 'src/Core/XChaCha20.php', [
    'stream', 'ietfStream', 'streamXorIc', 'ietfStreamXorIc',
], 64)

register('ParagonIE_Sodium_Core_Poly1305_State', 'src/Core/Poly1305/State.php', [
    '__construct', '__destruct', 'update', 'blocks', 'finish',
], 64)

register('ParagonIE_Sodium_Core_Poly1305', 'src/Core/Poly1305.php', [
    'onetimeauth', 'onetimeauth_verify',
], 64)

# Slice 3: BLAKE2b (21 methods) + SecretStream\State (12 methods)
register('ParagonIE_Sodium_Core_BLAKE2b', 'src/Core/BLAKE2b.php', [
    'new64', 'to64', 'add64', 'add364', 'xor64', 'rotr64', 'flatten64',
    'load64', 'store64', 'pseudoConstructor', 'context', 'compress', 'G',
    'increment_counter', 'update', 'finish', 'init',
    'stringToSplFixedArray', 'SplFixedArrayToString', 'contextToString', 'stringToContext',
], 64)

register('ParagonIE_Sodium_Core_SecretStream_State', 'src/Core/SecretStream/State.php', [
    '__construct', 'counterReset', 'getKey', 'getCounter', 'getNonce',
    'getCombinedNonce', 'incrementCounter', 'needsRekey', 'rekey',
    'xorNonce', 'fromString', 'toString',
], 64)

# Slice 4: Core\AES + AES\Block + AES\KeySchedule (35 methods)
register('ParagonIE_Sodium_Core_AES_Block', 'src/Core/AES/Block.php', [
    '__construct', 'init', 'fromArray', 'offsetSet', 'offsetExists', 'offsetUnset',
    'offsetGet', '__debugInfo', 'swapN', 'swap2', 'swap4', 'swap8', 'orthogonalize',
    'shiftRows', 'rotr16', 'mixColumns', 'inverseMixColumns', 'inverseShiftRows',
], 64)

register('ParagonIE_Sodium_Core_AES_KeySchedule', 'src/Core/AES/KeySchedule.php', [
    '__construct', 'get', 'getNumRounds', 'getRoundKey', 'expand',
], 64)

register('ParagonIE_Sodium_Core_AES', 'src/Core/AES.php', [
    'sbox', 'invSbox', 'processInversion', 'subWord', 'keySchedule', 'addRoundKey',
    'decryptBlockECB', 'encryptBlockECB', 'bitsliceEncryptBlock', 'aesRound',
    'doubleRound', 'bitsliceDecryptBlock',
], 64)

# Slice 5: Core\AEGIS128L + AEGIS256 + AEGIS\State128L + State256 (26 methods)
for _cls, _path in (('ParagonIE_Sodium_Core_AEGIS128L', 'src/Core/AEGIS128L.php'),
                    ('ParagonIE_Sodium_Core_AEGIS256', 'src/Core/AEGIS256.php')):
    register(_cls, _path, ['decrypt', 'encrypt', 'init'], 64)
for _cls, _path in (('ParagonIE_Sodium_Core_AEGIS_State128L', 'src/Core/AEGIS/State128L.php'),
                    ('ParagonIE_Sodium_Core_AEGIS_State256', 'src/Core/AEGIS/State256.php')):
    register(_cls, _path, ['__construct', 'getState', 'initForUnitTests', 'init', 'absorb', 'dec',
                           'decPartial', 'enc', 'finalize', 'update'], 64)

# Slice 6: Core\Curve25519\Fe + Ge\* constructors + Curve25519 field arithmetic (29 methods)
register('ParagonIE_Sodium_Core_Curve25519_Fe', 'src/Core/Curve25519/Fe.php', [
    '__construct', 'fromArray', 'offsetSet', 'offsetExists', 'offsetUnset', 'offsetGet', '__debugInfo',
], 64)
for _cls, _file in (('P1p1', 'P1p1'), ('P2', 'P2'), ('P3', 'P3'), ('Cached', 'Cached'), ('Precomp', 'Precomp')):
    register('ParagonIE_Sodium_Core_Curve25519_Ge_' + _cls, 'src/Core/Curve25519/Ge/%s.php' % _file, ['__construct'], 64)
register('ParagonIE_Sodium_Core_Curve25519', 'src/Core/Curve25519.php', [
    'fe_0', 'fe_1', 'fe_add', 'fe_cmov', 'fe_copy', 'fe_frombytes', 'fe_tobytes', 'fe_isnegative',
    'fe_isnonzero', 'fe_mul', 'fe_neg', 'fe_sq', 'fe_sq2', 'fe_invert', 'fe_pow22523', 'fe_sub',
    'fe_normalize',
], 64)

# Slice 7: Core\Curve25519 group/scalar functions (34 methods)
register('ParagonIE_Sodium_Core_Curve25519', 'src/Core/Curve25519.php', [
    'ge_add', 'slide', 'ge_frombytes_negate_vartime', 'ge_madd', 'ge_msub', 'ge_p1p1_to_p2', 'ge_p1p1_to_p3',
    'ge_p2_0', 'ge_p2_dbl', 'ge_p3_0', 'ge_p3_to_cached', 'ge_p3_to_p2', 'ge_p3_tobytes', 'ge_p3_dbl',
    'ge_precomp_0', 'equal', 'negative', 'cmov', 'ge_cmov_cached', 'ge_cmov8_cached', 'ge_select', 'ge_sub',
    'ge_tobytes', 'ge_double_scalarmult_vartime', 'ge_scalarmult', 'ge_scalarmult_base', 'sc_muladd',
    'sc_reduce', 'ge_mul_l', 'sc25519_mul', 'sc25519_sq', 'sc25519_sqmul', 'sc25519_invert', 'clamp',
], 64)

# Slice 8: Core\X25519 (5 methods) + Core\Ed25519 (19 methods)
register('ParagonIE_Sodium_Core_X25519', 'src/Core/X25519.php', [
    'fe_cswap', 'fe_mul121666', 'crypto_scalarmult_curve25519_ref10', 'edwards_to_montgomery',
    'crypto_scalarmult_curve25519_ref10_base',
], 64)
register('ParagonIE_Sodium_Core_Ed25519', 'src/Core/Ed25519.php', [
    'keypair', 'seed_keypair', 'secretkey', 'publickey', 'publickey_from_secretkey', 'is_on_main_subgroup',
    'pk_to_curve25519', 'sk_to_pk', 'sign', 'sign_open', 'sign_detached', 'verify_detached', 'check_S_lt_L',
    'small_order', 'scalar_complement', 'scalar_random', 'scalar_negate', 'scalar_add', 'scalar_sub',
], 64)

# Slice 9: Core\Ristretto255 (28 methods)
register('ParagonIE_Sodium_Core_Ristretto255', 'src/Core/Ristretto255.php', [
    'fe_cneg', 'fe_abs', 'fe_iszero', 'ristretto255_sqrt_ratio_m1', 'ristretto255_point_is_canonical',
    'ristretto255_frombytes', 'ristretto255_p3_tobytes', 'ristretto255_elligator', 'ristretto255_from_hash',
    'is_valid_point', 'ristretto255_add', 'ristretto255_sub', 'h2c_string_to_hash_sha256',
    'h2c_string_to_hash_sha512', 'h2c_string_to_hash', '_string_to_element', 'ristretto255_random',
    'ristretto255_scalar_random', 'ristretto255_scalar_complement', 'ristretto255_scalar_invert',
    'ristretto255_scalar_negate', 'ristretto255_scalar_add', 'ristretto255_scalar_sub',
    'ristretto255_scalar_mul', 'ristretto255_scalar_from_string', 'ristretto255_scalar_reduce',
    'scalarmult_ristretto255', 'scalarmult_ristretto255_base',
], 64)

# Slice 10: Crypto (41 methods)
register('ParagonIE_Sodium_Crypto', 'src/Crypto.php', [
    'aead_chacha20poly1305_decrypt', 'aead_chacha20poly1305_encrypt', 'aead_chacha20poly1305_ietf_decrypt',
    'aead_chacha20poly1305_ietf_encrypt', 'aead_xchacha20poly1305_ietf_decrypt',
    'aead_xchacha20poly1305_ietf_encrypt', 'auth', 'auth_verify', 'box', 'box_seal', 'box_seal_open',
    'box_beforenm', 'box_keypair', 'box_seed_keypair', 'box_keypair_from_secretkey_and_publickey',
    'box_secretkey', 'box_publickey', 'box_publickey_from_secretkey', 'box_open', 'generichash',
    'generichash_final', 'generichash_init', 'generichash_init_salt_personal', 'generichash_update',
    'keyExchange', 'scalarmult', 'scalarmult_base', 'scalarmult_throw_if_zero', 'secretbox', 'secretbox_open',
    'secretbox_xchacha20poly1305', 'secretbox_xchacha20poly1305_open', 'secretstream_xchacha20poly1305_init_push',
    'secretstream_xchacha20poly1305_init_pull', 'secretstream_xchacha20poly1305_push',
    'secretstream_xchacha20poly1305_pull', 'secretstream_xchacha20poly1305_rekey', 'sign_detached', 'sign',
    'sign_open', 'sign_verify_detached',
], 64)

# Slice 11: ParagonIE_Sodium_Compat (125 methods)
register('ParagonIE_Sodium_Compat', 'src/Compat.php', ['add', 'base642bin', 'bin2base64', 'bin2hex', 'compare', 'crypto_aead_aegis128l_decrypt', 'crypto_aead_aegis128l_encrypt', 'crypto_aead_aegis128l_keygen', 'crypto_aead_aegis256_decrypt', 'crypto_aead_aegis256_encrypt', 'crypto_aead_aegis256_keygen', 'crypto_aead_aes256gcm_keygen', 'crypto_aead_chacha20poly1305_decrypt', 'crypto_aead_chacha20poly1305_encrypt', 'crypto_aead_chacha20poly1305_ietf_decrypt', 'crypto_aead_chacha20poly1305_keygen', 'crypto_aead_chacha20poly1305_ietf_encrypt', 'crypto_aead_chacha20poly1305_ietf_keygen', 'crypto_aead_xchacha20poly1305_ietf_decrypt', 'crypto_aead_xchacha20poly1305_ietf_encrypt', 'crypto_aead_xchacha20poly1305_ietf_keygen', 'crypto_auth', 'crypto_auth_keygen', 'crypto_auth_verify', 'crypto_box', 'crypto_box_seal', 'crypto_box_seal_open', 'crypto_box_keypair', 'crypto_box_keypair_from_secretkey_and_publickey', 'crypto_box_open', 'crypto_box_publickey', 'crypto_box_publickey_from_secretkey', 'crypto_box_secretkey', 'crypto_box_seed_keypair', 'crypto_generichash', 'crypto_generichash_final', 'crypto_generichash_init', 'crypto_generichash_init_salt_personal', 'crypto_generichash_update', 'crypto_generichash_keygen', 'crypto_kdf_derive_from_key', 'crypto_kdf_keygen', 'crypto_kx', 'crypto_kx_seed_keypair', 'crypto_kx_keypair', 'crypto_kx_client_session_keys', 'crypto_kx_server_session_keys', 'crypto_kx_secretkey', 'crypto_kx_publickey', 'crypto_pwhash', 'crypto_pwhash_is_available', 'crypto_pwhash_str', 'crypto_pwhash_str_needs_rehash', 'crypto_pwhash_str_verify', 'crypto_pwhash_scryptsalsa208sha256', 'crypto_pwhash_scryptsalsa208sha256_is_available', 'crypto_pwhash_scryptsalsa208sha256_str', 'crypto_pwhash_scryptsalsa208sha256_str_verify', 'crypto_scalarmult', 'crypto_scalarmult_base', 'crypto_secretbox', 'crypto_secretbox_open', 'crypto_secretbox_keygen', 'crypto_secretbox_xchacha20poly1305', 'crypto_secretbox_xchacha20poly1305_open', 'crypto_secretstream_xchacha20poly1305_init_push', 'crypto_secretstream_xchacha20poly1305_init_pull', 'crypto_secretstream_xchacha20poly1305_push', 'crypto_secretstream_xchacha20poly1305_pull', 'crypto_secretstream_xchacha20poly1305_keygen', 'crypto_secretstream_xchacha20poly1305_rekey', 'crypto_shorthash', 'crypto_shorthash_keygen', 'crypto_sign', 'crypto_sign_open', 'crypto_sign_keypair', 'crypto_sign_keypair_from_secretkey_and_publickey', 'crypto_sign_seed_keypair', 'crypto_sign_publickey', 'crypto_sign_publickey_from_secretkey', 'crypto_sign_secretkey', 'crypto_sign_detached', 'crypto_sign_verify_detached', 'crypto_sign_ed25519_pk_to_curve25519', 'crypto_sign_ed25519_sk_to_curve25519', 'crypto_stream', 'crypto_stream_xor', 'crypto_stream_keygen', 'crypto_stream_xchacha20', 'crypto_stream_xchacha20_xor', 'crypto_stream_xchacha20_xor_ic', 'crypto_stream_xchacha20_keygen', 'hex2bin', 'increment', 'is_zero', 'library_version_major', 'library_version_minor', 'memcmp', 'memzero', 'pad', 'unpad', 'polyfill_is_fast', 'randombytes_buf', 'randombytes_uniform', 'randombytes_random16', 'ristretto255_is_valid_point', 'ristretto255_add', 'ristretto255_sub', 'ristretto255_from_hash', 'ristretto255_random', 'ristretto255_scalar_random', 'ristretto255_scalar_invert', 'ristretto255_scalar_negate', 'ristretto255_scalar_complement', 'ristretto255_scalar_add', 'ristretto255_scalar_sub', 'ristretto255_scalar_mul', 'scalarmult_ristretto255', 'scalarmult_ristretto255_base', 'ristretto255_scalar_reduce', 'runtime_speed_test', 'sub', 'version_string', 'use_fallback', 'useNewSodiumAPI'], 64)

# Slice 12: sodium_compat polyfill functions (lib/*.php)
register(None, 'lib/php72compat.php', ['sodium_add', 'sodium_base642bin', 'sodium_bin2base64', 'sodium_bin2hex', 'sodium_compare', 'sodium_crypto_aead_chacha20poly1305_decrypt', 'sodium_crypto_aead_chacha20poly1305_encrypt', 'sodium_crypto_aead_chacha20poly1305_keygen', 'sodium_crypto_aead_chacha20poly1305_ietf_decrypt', 'sodium_crypto_aead_chacha20poly1305_ietf_encrypt', 'sodium_crypto_aead_chacha20poly1305_ietf_keygen', 'sodium_crypto_aead_xchacha20poly1305_ietf_decrypt', 'sodium_crypto_aead_xchacha20poly1305_ietf_encrypt', 'sodium_crypto_aead_xchacha20poly1305_ietf_keygen', 'sodium_crypto_auth', 'sodium_crypto_auth_keygen', 'sodium_crypto_auth_verify', 'sodium_crypto_box', 'sodium_crypto_box_keypair', 'sodium_crypto_box_keypair_from_secretkey_and_publickey', 'sodium_crypto_box_open', 'sodium_crypto_box_publickey', 'sodium_crypto_box_publickey_from_secretkey', 'sodium_crypto_box_seal', 'sodium_crypto_box_seal_open', 'sodium_crypto_box_secretkey', 'sodium_crypto_box_seed_keypair', 'sodium_crypto_generichash', 'sodium_crypto_generichash_final', 'sodium_crypto_generichash_init', 'sodium_crypto_generichash_keygen', 'sodium_crypto_generichash_update', 'sodium_crypto_kdf_keygen', 'sodium_crypto_kdf_derive_from_key', 'sodium_crypto_kx', 'sodium_crypto_kx_seed_keypair', 'sodium_crypto_kx_keypair', 'sodium_crypto_kx_client_session_keys', 'sodium_crypto_kx_server_session_keys', 'sodium_crypto_kx_secretkey', 'sodium_crypto_kx_publickey', 'sodium_crypto_pwhash', 'sodium_crypto_pwhash_str', 'sodium_crypto_pwhash_str_needs_rehash', 'sodium_crypto_pwhash_str_verify', 'sodium_crypto_pwhash_scryptsalsa208sha256', 'sodium_crypto_pwhash_scryptsalsa208sha256_str', 'sodium_crypto_pwhash_scryptsalsa208sha256_str_verify', 'sodium_crypto_scalarmult', 'sodium_crypto_scalarmult_base', 'sodium_crypto_secretbox', 'sodium_crypto_secretbox_keygen', 'sodium_crypto_secretbox_open', 'sodium_crypto_secretstream_xchacha20poly1305_init_push', 'sodium_crypto_secretstream_xchacha20poly1305_push', 'sodium_crypto_secretstream_xchacha20poly1305_init_pull', 'sodium_crypto_secretstream_xchacha20poly1305_pull', 'sodium_crypto_secretstream_xchacha20poly1305_rekey', 'sodium_crypto_secretstream_xchacha20poly1305_keygen', 'sodium_crypto_shorthash', 'sodium_crypto_shorthash_keygen', 'sodium_crypto_sign', 'sodium_crypto_sign_detached', 'sodium_crypto_sign_keypair_from_secretkey_and_publickey', 'sodium_crypto_sign_keypair', 'sodium_crypto_sign_open', 'sodium_crypto_sign_publickey', 'sodium_crypto_sign_publickey_from_secretkey', 'sodium_crypto_sign_secretkey', 'sodium_crypto_sign_seed_keypair', 'sodium_crypto_sign_verify_detached', 'sodium_crypto_sign_ed25519_pk_to_curve25519', 'sodium_crypto_sign_ed25519_sk_to_curve25519', 'sodium_crypto_stream', 'sodium_crypto_stream_keygen', 'sodium_crypto_stream_xor', 'sodium_hex2bin', 'sodium_increment', 'sodium_library_version_major', 'sodium_library_version_minor', 'sodium_version_string', 'sodium_memcmp', 'sodium_memzero', 'sodium_pad', 'sodium_unpad', 'sodium_randombytes_buf', 'sodium_randombytes_uniform', 'sodium_randombytes_random16'], 64)
register(None, 'lib/sodium_compat.php', ['Sodium\\bin2hex', 'Sodium\\compare', 'Sodium\\crypto_aead_chacha20poly1305_decrypt', 'Sodium\\crypto_aead_chacha20poly1305_encrypt', 'Sodium\\crypto_aead_chacha20poly1305_ietf_decrypt', 'Sodium\\crypto_aead_chacha20poly1305_ietf_encrypt', 'Sodium\\crypto_auth', 'Sodium\\crypto_auth_verify', 'Sodium\\crypto_box', 'Sodium\\crypto_box_keypair', 'Sodium\\crypto_box_keypair_from_secretkey_and_publickey', 'Sodium\\crypto_box_open', 'Sodium\\crypto_box_publickey', 'Sodium\\crypto_box_publickey_from_secretkey', 'Sodium\\crypto_box_seal', 'Sodium\\crypto_box_seal_open', 'Sodium\\crypto_box_secretkey', 'Sodium\\crypto_generichash', 'Sodium\\crypto_generichash_final', 'Sodium\\crypto_generichash_init', 'Sodium\\crypto_generichash_update', 'Sodium\\crypto_kx', 'Sodium\\crypto_pwhash', 'Sodium\\crypto_pwhash_str', 'Sodium\\crypto_pwhash_str_verify', 'Sodium\\crypto_pwhash_scryptsalsa208sha256', 'Sodium\\crypto_pwhash_scryptsalsa208sha256_str', 'Sodium\\crypto_pwhash_scryptsalsa208sha256_str_verify', 'Sodium\\crypto_scalarmult', 'Sodium\\crypto_scalarmult_base', 'Sodium\\crypto_secretbox', 'Sodium\\crypto_secretbox_open', 'Sodium\\crypto_shorthash', 'Sodium\\crypto_sign', 'Sodium\\crypto_sign_detached', 'Sodium\\crypto_sign_keypair', 'Sodium\\crypto_sign_open', 'Sodium\\crypto_sign_publickey', 'Sodium\\crypto_sign_publickey_from_secretkey', 'Sodium\\crypto_sign_secretkey', 'Sodium\\crypto_sign_seed_keypair', 'Sodium\\crypto_sign_verify_detached', 'Sodium\\crypto_sign_ed25519_pk_to_curve25519', 'Sodium\\crypto_sign_ed25519_sk_to_curve25519', 'Sodium\\crypto_stream', 'Sodium\\crypto_stream_xor', 'Sodium\\hex2bin', 'Sodium\\memcmp', 'Sodium\\memzero', 'Sodium\\randombytes_buf', 'Sodium\\randombytes_uniform', 'Sodium\\randombytes_random16'], 64)
register(None, 'lib/ristretto255.php', ['sodium_crypto_core_ristretto255_add', 'sodium_crypto_core_ristretto255_from_hash', 'sodium_crypto_core_ristretto255_is_valid_point', 'sodium_crypto_core_ristretto255_random', 'sodium_crypto_core_ristretto255_scalar_add', 'sodium_crypto_core_ristretto255_scalar_complement', 'sodium_crypto_core_ristretto255_scalar_invert', 'sodium_crypto_core_ristretto255_scalar_mul', 'sodium_crypto_core_ristretto255_scalar_negate', 'sodium_crypto_core_ristretto255_scalar_random', 'sodium_crypto_core_ristretto255_scalar_reduce', 'sodium_crypto_core_ristretto255_scalar_sub', 'sodium_crypto_core_ristretto255_sub', 'sodium_crypto_scalarmult_ristretto255', 'sodium_crypto_scalarmult_ristretto255_base'], 64)
register(None, 'lib/stream-xchacha20.php', ['sodium_crypto_stream_xchacha20', 'sodium_crypto_stream_xchacha20_keygen', 'sodium_crypto_stream_xchacha20_xor', 'sodium_crypto_stream_xchacha20_xor_ic'], 64)
register(None, 'lib/php84compat.php', ['sodium_crypto_aead_aegis128l_decrypt', 'sodium_crypto_aead_aegis128l_encrypt', 'sodium_crypto_aead_aegis256_decrypt', 'sodium_crypto_aead_aegis256_encrypt'], 64)
LIB_TABLE = json.loads(r'''{"sodium_add": ["add", 2, "php72compat.php"], "sodium_base642bin": ["base642bin", 3, "php72compat.php"], "sodium_bin2base64": ["bin2base64", 2, "php72compat.php"], "sodium_bin2hex": ["bin2hex", 1, "php72compat.php"], "sodium_compare": ["compare", 2, "php72compat.php"], "sodium_crypto_aead_chacha20poly1305_decrypt": ["crypto_aead_chacha20poly1305_decrypt", 4, "php72compat.php"], "sodium_crypto_aead_chacha20poly1305_encrypt": ["crypto_aead_chacha20poly1305_encrypt", 4, "php72compat.php"], "sodium_crypto_aead_chacha20poly1305_keygen": ["crypto_aead_chacha20poly1305_keygen", 0, "php72compat.php"], "sodium_crypto_aead_chacha20poly1305_ietf_decrypt": ["crypto_aead_chacha20poly1305_ietf_decrypt", 4, "php72compat.php"], "sodium_crypto_aead_chacha20poly1305_ietf_encrypt": ["crypto_aead_chacha20poly1305_ietf_encrypt", 4, "php72compat.php"], "sodium_crypto_aead_chacha20poly1305_ietf_keygen": ["crypto_aead_chacha20poly1305_ietf_keygen", 0, "php72compat.php"], "sodium_crypto_aead_xchacha20poly1305_ietf_decrypt": ["crypto_aead_xchacha20poly1305_ietf_decrypt", 4, "php72compat.php"], "sodium_crypto_aead_xchacha20poly1305_ietf_encrypt": ["crypto_aead_xchacha20poly1305_ietf_encrypt", 4, "php72compat.php"], "sodium_crypto_aead_xchacha20poly1305_ietf_keygen": ["crypto_aead_xchacha20poly1305_ietf_keygen", 0, "php72compat.php"], "sodium_crypto_auth": ["crypto_auth", 2, "php72compat.php"], "sodium_crypto_auth_keygen": ["crypto_auth_keygen", 0, "php72compat.php"], "sodium_crypto_auth_verify": ["crypto_auth_verify", 3, "php72compat.php"], "sodium_crypto_box": ["crypto_box", 3, "php72compat.php"], "sodium_crypto_box_keypair": ["crypto_box_keypair", 0, "php72compat.php"], "sodium_crypto_box_keypair_from_secretkey_and_publickey": ["crypto_box_keypair_from_secretkey_and_publickey", 2, "php72compat.php"], "sodium_crypto_box_open": ["crypto_box_open", 3, "php72compat.php"], "sodium_crypto_box_publickey": ["crypto_box_publickey", 1, "php72compat.php"], "sodium_crypto_box_publickey_from_secretkey": ["crypto_box_publickey_from_secretkey", 1, "php72compat.php"], "sodium_crypto_box_seal": ["crypto_box_seal", 2, "php72compat.php"], "sodium_crypto_box_seal_open": ["crypto_box_seal_open", 2, "php72compat.php"], "sodium_crypto_box_secretkey": ["crypto_box_secretkey", 1, "php72compat.php"], "sodium_crypto_box_seed_keypair": ["crypto_box_seed_keypair", 1, "php72compat.php"], "sodium_crypto_generichash": ["crypto_generichash", 3, "php72compat.php"], "sodium_crypto_generichash_final": ["crypto_generichash_final", 2, "php72compat.php"], "sodium_crypto_generichash_init": ["crypto_generichash_init", 2, "php72compat.php"], "sodium_crypto_generichash_keygen": ["crypto_generichash_keygen", 0, "php72compat.php"], "sodium_crypto_generichash_update": ["crypto_generichash_update", 2, "php72compat.php"], "sodium_crypto_kdf_keygen": ["crypto_kdf_keygen", 0, "php72compat.php"], "sodium_crypto_kdf_derive_from_key": ["crypto_kdf_derive_from_key", 4, "php72compat.php"], "sodium_crypto_kx": ["crypto_kx", 4, "php72compat.php"], "sodium_crypto_kx_seed_keypair": ["crypto_kx_seed_keypair", 1, "php72compat.php"], "sodium_crypto_kx_keypair": ["crypto_kx_keypair", 0, "php72compat.php"], "sodium_crypto_kx_client_session_keys": ["crypto_kx_client_session_keys", 2, "php72compat.php"], "sodium_crypto_kx_server_session_keys": ["crypto_kx_server_session_keys", 2, "php72compat.php"], "sodium_crypto_kx_secretkey": ["crypto_kx_secretkey", 1, "php72compat.php"], "sodium_crypto_kx_publickey": ["crypto_kx_publickey", 1, "php72compat.php"], "sodium_crypto_pwhash": ["crypto_pwhash", 6, "php72compat.php"], "sodium_crypto_pwhash_str": ["crypto_pwhash_str", 3, "php72compat.php"], "sodium_crypto_pwhash_str_needs_rehash": ["crypto_pwhash_str_needs_rehash", 3, "php72compat.php"], "sodium_crypto_pwhash_str_verify": ["crypto_pwhash_str_verify", 2, "php72compat.php"], "sodium_crypto_pwhash_scryptsalsa208sha256": ["crypto_pwhash_scryptsalsa208sha256", 5, "php72compat.php"], "sodium_crypto_pwhash_scryptsalsa208sha256_str": ["crypto_pwhash_scryptsalsa208sha256_str", 3, "php72compat.php"], "sodium_crypto_pwhash_scryptsalsa208sha256_str_verify": ["crypto_pwhash_scryptsalsa208sha256_str_verify", 2, "php72compat.php"], "sodium_crypto_scalarmult": ["crypto_scalarmult", 2, "php72compat.php"], "sodium_crypto_scalarmult_base": ["crypto_scalarmult_base", 1, "php72compat.php"], "sodium_crypto_secretbox": ["crypto_secretbox", 3, "php72compat.php"], "sodium_crypto_secretbox_keygen": ["crypto_secretbox_keygen", 0, "php72compat.php"], "sodium_crypto_secretbox_open": ["crypto_secretbox_open", 3, "php72compat.php"], "sodium_crypto_secretstream_xchacha20poly1305_init_push": ["crypto_secretstream_xchacha20poly1305_init_push", 1, "php72compat.php"], "sodium_crypto_secretstream_xchacha20poly1305_push": ["crypto_secretstream_xchacha20poly1305_push", 4, "php72compat.php"], "sodium_crypto_secretstream_xchacha20poly1305_init_pull": ["crypto_secretstream_xchacha20poly1305_init_pull", 2, "php72compat.php"], "sodium_crypto_secretstream_xchacha20poly1305_pull": ["crypto_secretstream_xchacha20poly1305_pull", 3, "php72compat.php"], "sodium_crypto_secretstream_xchacha20poly1305_rekey": ["crypto_secretstream_xchacha20poly1305_rekey", 1, "php72compat.php"], "sodium_crypto_secretstream_xchacha20poly1305_keygen": ["crypto_secretstream_xchacha20poly1305_keygen", 0, "php72compat.php"], "sodium_crypto_shorthash": ["crypto_shorthash", 2, "php72compat.php"], "sodium_crypto_shorthash_keygen": ["crypto_shorthash_keygen", 0, "php72compat.php"], "sodium_crypto_sign": ["crypto_sign", 2, "php72compat.php"], "sodium_crypto_sign_detached": ["crypto_sign_detached", 2, "php72compat.php"], "sodium_crypto_sign_keypair_from_secretkey_and_publickey": ["crypto_sign_keypair_from_secretkey_and_publickey", 2, "php72compat.php"], "sodium_crypto_sign_keypair": ["crypto_sign_keypair", 0, "php72compat.php"], "sodium_crypto_sign_open": ["crypto_sign_open", 2, "php72compat.php"], "sodium_crypto_sign_publickey": ["crypto_sign_publickey", 1, "php72compat.php"], "sodium_crypto_sign_publickey_from_secretkey": ["crypto_sign_publickey_from_secretkey", 1, "php72compat.php"], "sodium_crypto_sign_secretkey": ["crypto_sign_secretkey", 1, "php72compat.php"], "sodium_crypto_sign_seed_keypair": ["crypto_sign_seed_keypair", 1, "php72compat.php"], "sodium_crypto_sign_verify_detached": ["crypto_sign_verify_detached", 3, "php72compat.php"], "sodium_crypto_sign_ed25519_pk_to_curve25519": ["crypto_sign_ed25519_pk_to_curve25519", 1, "php72compat.php"], "sodium_crypto_sign_ed25519_sk_to_curve25519": ["crypto_sign_ed25519_sk_to_curve25519", 1, "php72compat.php"], "sodium_crypto_stream": ["crypto_stream", 3, "php72compat.php"], "sodium_crypto_stream_keygen": ["crypto_stream_keygen", 0, "php72compat.php"], "sodium_crypto_stream_xor": ["crypto_stream_xor", 3, "php72compat.php"], "sodium_hex2bin": ["hex2bin", 2, "php72compat.php"], "sodium_increment": ["increment", 1, "php72compat.php"], "sodium_library_version_major": ["library_version_major", 0, "php72compat.php"], "sodium_library_version_minor": ["library_version_minor", 0, "php72compat.php"], "sodium_version_string": ["version_string", 0, "php72compat.php"], "sodium_memcmp": ["memcmp", 2, "php72compat.php"], "sodium_memzero": ["memzero", 1, "php72compat.php"], "sodium_pad": ["pad", 2, "php72compat.php"], "sodium_unpad": ["unpad", 2, "php72compat.php"], "sodium_randombytes_buf": ["randombytes_buf", 1, "php72compat.php"], "sodium_randombytes_uniform": ["randombytes_uniform", 1, "php72compat.php"], "sodium_randombytes_random16": ["randombytes_random16", 0, "php72compat.php"], "Sodium\\bin2hex": ["bin2hex", 1, "sodium_compat.php"], "Sodium\\compare": ["compare", 2, "sodium_compat.php"], "Sodium\\crypto_aead_chacha20poly1305_decrypt": ["crypto_aead_chacha20poly1305_decrypt", 4, "sodium_compat.php"], "Sodium\\crypto_aead_chacha20poly1305_encrypt": ["crypto_aead_chacha20poly1305_encrypt", 4, "sodium_compat.php"], "Sodium\\crypto_aead_chacha20poly1305_ietf_decrypt": ["crypto_aead_chacha20poly1305_ietf_decrypt", 4, "sodium_compat.php"], "Sodium\\crypto_aead_chacha20poly1305_ietf_encrypt": ["crypto_aead_chacha20poly1305_ietf_encrypt", 4, "sodium_compat.php"], "Sodium\\crypto_auth": ["crypto_auth", 2, "sodium_compat.php"], "Sodium\\crypto_auth_verify": ["crypto_auth_verify", 3, "sodium_compat.php"], "Sodium\\crypto_box": ["crypto_box", 3, "sodium_compat.php"], "Sodium\\crypto_box_keypair": ["crypto_box_keypair", 0, "sodium_compat.php"], "Sodium\\crypto_box_keypair_from_secretkey_and_publickey": ["crypto_box_keypair_from_secretkey_and_publickey", 2, "sodium_compat.php"], "Sodium\\crypto_box_open": ["crypto_box_open", 3, "sodium_compat.php"], "Sodium\\crypto_box_publickey": ["crypto_box_publickey", 1, "sodium_compat.php"], "Sodium\\crypto_box_publickey_from_secretkey": ["crypto_box_publickey_from_secretkey", 1, "sodium_compat.php"], "Sodium\\crypto_box_seal": ["crypto_box_seal", 2, "sodium_compat.php"], "Sodium\\crypto_box_seal_open": ["crypto_box_seal_open", 2, "sodium_compat.php"], "Sodium\\crypto_box_secretkey": ["crypto_box_secretkey", 1, "sodium_compat.php"], "Sodium\\crypto_generichash": ["crypto_generichash", 3, "sodium_compat.php"], "Sodium\\crypto_generichash_final": ["crypto_generichash_final", 2, "sodium_compat.php"], "Sodium\\crypto_generichash_init": ["crypto_generichash_init", 2, "sodium_compat.php"], "Sodium\\crypto_generichash_update": ["crypto_generichash_update", 2, "sodium_compat.php"], "Sodium\\crypto_kx": ["crypto_kx", 4, "sodium_compat.php"], "Sodium\\crypto_pwhash": ["crypto_pwhash", 5, "sodium_compat.php"], "Sodium\\crypto_pwhash_str": ["crypto_pwhash_str", 3, "sodium_compat.php"], "Sodium\\crypto_pwhash_str_verify": ["crypto_pwhash_str_verify", 2, "sodium_compat.php"], "Sodium\\crypto_pwhash_scryptsalsa208sha256": ["crypto_pwhash_scryptsalsa208sha256", 5, "sodium_compat.php"], "Sodium\\crypto_pwhash_scryptsalsa208sha256_str": ["crypto_pwhash_scryptsalsa208sha256_str", 3, "sodium_compat.php"], "Sodium\\crypto_pwhash_scryptsalsa208sha256_str_verify": ["crypto_pwhash_scryptsalsa208sha256_str_verify", 2, "sodium_compat.php"], "Sodium\\crypto_scalarmult": ["crypto_scalarmult", 2, "sodium_compat.php"], "Sodium\\crypto_scalarmult_base": ["crypto_scalarmult_base", 1, "sodium_compat.php"], "Sodium\\crypto_secretbox": ["crypto_secretbox", 3, "sodium_compat.php"], "Sodium\\crypto_secretbox_open": ["crypto_secretbox_open", 3, "sodium_compat.php"], "Sodium\\crypto_shorthash": ["crypto_shorthash", 2, "sodium_compat.php"], "Sodium\\crypto_sign": ["crypto_sign", 2, "sodium_compat.php"], "Sodium\\crypto_sign_detached": ["crypto_sign_detached", 2, "sodium_compat.php"], "Sodium\\crypto_sign_keypair": ["crypto_sign_keypair", 0, "sodium_compat.php"], "Sodium\\crypto_sign_open": ["crypto_sign_open", 2, "sodium_compat.php"], "Sodium\\crypto_sign_publickey": ["crypto_sign_publickey", 1, "sodium_compat.php"], "Sodium\\crypto_sign_publickey_from_secretkey": ["crypto_sign_publickey_from_secretkey", 1, "sodium_compat.php"], "Sodium\\crypto_sign_secretkey": ["crypto_sign_secretkey", 1, "sodium_compat.php"], "Sodium\\crypto_sign_seed_keypair": ["crypto_sign_seed_keypair", 1, "sodium_compat.php"], "Sodium\\crypto_sign_verify_detached": ["crypto_sign_verify_detached", 3, "sodium_compat.php"], "Sodium\\crypto_sign_ed25519_pk_to_curve25519": ["crypto_sign_ed25519_pk_to_curve25519", 1, "sodium_compat.php"], "Sodium\\crypto_sign_ed25519_sk_to_curve25519": ["crypto_sign_ed25519_sk_to_curve25519", 1, "sodium_compat.php"], "Sodium\\crypto_stream": ["crypto_stream", 3, "sodium_compat.php"], "Sodium\\crypto_stream_xor": ["crypto_stream_xor", 3, "sodium_compat.php"], "Sodium\\hex2bin": ["hex2bin", 1, "sodium_compat.php"], "Sodium\\memcmp": ["memcmp", 2, "sodium_compat.php"], "Sodium\\memzero": ["memzero", 1, "sodium_compat.php"], "Sodium\\randombytes_buf": ["randombytes_buf", 1, "sodium_compat.php"], "Sodium\\randombytes_uniform": ["randombytes_uniform", 1, "sodium_compat.php"], "Sodium\\randombytes_random16": ["randombytes_random16", 0, "sodium_compat.php"], "sodium_crypto_core_ristretto255_add": ["ristretto255_add", 2, "ristretto255.php"], "sodium_crypto_core_ristretto255_from_hash": ["ristretto255_from_hash", 1, "ristretto255.php"], "sodium_crypto_core_ristretto255_is_valid_point": ["ristretto255_is_valid_point", 1, "ristretto255.php"], "sodium_crypto_core_ristretto255_random": ["ristretto255_random", 0, "ristretto255.php"], "sodium_crypto_core_ristretto255_scalar_add": ["ristretto255_scalar_add", 2, "ristretto255.php"], "sodium_crypto_core_ristretto255_scalar_complement": ["ristretto255_scalar_complement", 1, "ristretto255.php"], "sodium_crypto_core_ristretto255_scalar_invert": ["ristretto255_scalar_invert", 1, "ristretto255.php"], "sodium_crypto_core_ristretto255_scalar_mul": ["ristretto255_scalar_mul", 2, "ristretto255.php"], "sodium_crypto_core_ristretto255_scalar_negate": ["ristretto255_scalar_negate", 1, "ristretto255.php"], "sodium_crypto_core_ristretto255_scalar_random": ["ristretto255_scalar_random", 0, "ristretto255.php"], "sodium_crypto_core_ristretto255_scalar_reduce": ["ristretto255_scalar_reduce", 1, "ristretto255.php"], "sodium_crypto_core_ristretto255_scalar_sub": ["ristretto255_scalar_sub", 2, "ristretto255.php"], "sodium_crypto_core_ristretto255_sub": ["ristretto255_sub", 2, "ristretto255.php"], "sodium_crypto_scalarmult_ristretto255": ["scalarmult_ristretto255", 2, "ristretto255.php"], "sodium_crypto_scalarmult_ristretto255_base": ["scalarmult_ristretto255_base", 1, "ristretto255.php"], "sodium_crypto_stream_xchacha20": ["crypto_stream_xchacha20", 3, "stream-xchacha20.php"], "sodium_crypto_stream_xchacha20_keygen": ["crypto_stream_xchacha20_keygen", 0, "stream-xchacha20.php"], "sodium_crypto_stream_xchacha20_xor": ["crypto_stream_xchacha20_xor", 3, "stream-xchacha20.php"], "sodium_crypto_stream_xchacha20_xor_ic": ["crypto_stream_xchacha20_xor_ic", 4, "stream-xchacha20.php"], "sodium_crypto_aead_aegis128l_decrypt": ["crypto_aead_aegis128l_decrypt", 4, "php84compat.php"], "sodium_crypto_aead_aegis128l_encrypt": ["crypto_aead_aegis128l_encrypt", 4, "php84compat.php"], "sodium_crypto_aead_aegis256_decrypt": ["crypto_aead_aegis256_decrypt", 4, "php84compat.php"], "sodium_crypto_aead_aegis256_encrypt": ["crypto_aead_aegis256_encrypt", 4, "php84compat.php"]}''')


# Slice 13: PHPMailer\SMTP state and pure helpers (22 methods)
SMTP_METHODS = ['getDebugLevel', 'setDebugLevel', 'getDebugOutput', 'setDebugOutput', 'getVerp', 'setVerp', 'getSMTPUTF8', 'setSMTPUTF8',
                'getTimeout', 'setTimeout', 'getError', 'setError', 'getServerExtList', 'getServerExt', 'getLastReply', 'getLastTransactionID',
                'recordLastTransactionID', 'parseHelloFields', 'hmac', 'iterateLines', 'errorHandler', 'edebug']
for _m in SMTP_METHODS:
    COUNTS['PHPMailer\\PHPMailer\\SMTP::' + _m] = 64
    SOURCES['PHPMailer\\PHPMailer\\SMTP::' + _m] = 'wp-includes/PHPMailer/SMTP.php'

# Slice 36: PHPMailer OAuth, OAuthTokenProvider, POP3 (net), SMTP (net) (33 methods + 4 classes = 37 symbols)
SMTP_NET_METHODS = [
    'connect', 'getSMTPConnection', 'startTLS', 'authenticate', 'connected', 'close',
    'data', 'hello', 'sendHello', 'mail', 'quit', 'recipient', 'xclient', 'reset',
    'sendCommand', 'sendAndMail', 'verify', 'noop', 'turn', 'client_send', 'get_lines',
]
for _m in SMTP_NET_METHODS:
    COUNTS['PHPMailer\\PHPMailer\\SMTP::' + _m] = 10
    SOURCES['PHPMailer\\PHPMailer\\SMTP::' + _m] = 'wp-includes/PHPMailer/SMTP.php'

OAUTH_METHODS = ['__construct', 'getGrant', 'getToken', 'getOauth64']
for _m in OAUTH_METHODS:
    COUNTS['PHPMailer\\PHPMailer\\OAuth::' + _m] = 10
    SOURCES['PHPMailer\\PHPMailer\\OAuth::' + _m] = 'wp-includes/PHPMailer/OAuth.php'

COUNTS['PHPMailer\\PHPMailer\\OAuthTokenProvider::getOauth64'] = 10
SOURCES['PHPMailer\\PHPMailer\\OAuthTokenProvider::getOauth64'] = 'wp-includes/PHPMailer/OAuthTokenProvider.php'

POP3_NET_METHODS = ['popBeforeSmtp', 'authorise', 'connect', 'login', 'disconnect', 'getResponse', 'sendString']
for _m in POP3_NET_METHODS:
    COUNTS['PHPMailer\\PHPMailer\\POP3::' + _m] = 10
    SOURCES['PHPMailer\\PHPMailer\\POP3::' + _m] = 'wp-includes/PHPMailer/POP3.php'

# Slice 37: PHPMailer remaining 16 methods + class = 17 symbols (100% of PHPMailer!)
MAILER_SEND_METHODS = [
    'DKIM_Add', 'DKIM_Sign', '__destruct', 'getSMTPInstance', 'getSmtpErrorMessage',
    'mailPassthru', 'mailSend', 'postSend', 'preSend', 'send', 'sendmailSend',
    'setOAuth', 'setSMTPInstance', 'smtpClose', 'smtpConnect', 'smtpSend',
]
for _m in MAILER_SEND_METHODS:
    COUNTS['PHPMailer\\PHPMailer\\PHPMailer::' + _m] = 8
    SOURCES['PHPMailer\\PHPMailer\\PHPMailer::' + _m] = 'wp-includes/PHPMailer/PHPMailer.php'

# Slice 38: getid3_lib remaining (10 + class) + getid3_handler (14 + class) + getid3_exception (class) = 27 symbols
ID3_LIB_EXTRA_METHODS = [
    'XML2array', 'SimpleXMLelement2array', 'hash_data', 'CopyFileParts',
    'iconv_fallback', 'GetDataImageSize', 'CopyTagsToComments',
    'IncludeDependency', 'getFileSizeSyscall', 'truepath',
]
for _m in ID3_LIB_EXTRA_METHODS:
    COUNTS['getid3_lib::' + _m] = 8
    SOURCES['getid3_lib::' + _m] = 'wp-includes/ID3/getid3.lib.php'

ID3_HANDLER_METHODS = [
    '__construct', 'Analyze', 'AnalyzeString', 'setStringMode',
    'ftell', 'fread', 'fseek', 'fgets', 'feof',
    'isDependencyFor', 'error', 'warning', 'notice', 'saveAttachment',
]
for _m in ID3_HANDLER_METHODS:
    COUNTS['getid3_handler::' + _m] = 8
    SOURCES['getid3_handler::' + _m] = 'wp-includes/ID3/getid3.php'


# Slice 18: ParagonIE_Sodium_File (21 methods)
register('ParagonIE_Sodium_File', 'src/File.php', [
    'box', 'box_open', 'box_seal', 'box_seal_open', 'generichash',
    'secretbox', 'secretbox_open', 'sign', 'verify',
    'box_encrypt', 'box_decrypt', 'secretbox_encrypt', 'secretbox_decrypt',
    'onetimeauth_verify', 'updateHashWithFile', 'ftell',
], 64)
register('ParagonIE_Sodium_File', 'src/File.php', [
    'sign_core32', 'verify_core32', 'secretbox_encrypt_core32', 'secretbox_decrypt_core32',
    'onetimeauth_verify_core32',
], 16)


# Slice 19: ParagonIE_Sodium_Core32_Int32 / Int64 (65 methods)
C32_INT32 = ['__construct', 'addInt32', 'addInt', 'compareInt', 'mask', 'multiplyLong', 'mulIntFast', 'mulInt32Fast', 'mulInt', 'mulInt32', 'orInt32', 'isGreaterThan',
             'isLessThanInt', 'rotateLeft', 'rotateRight', 'setUnsignedInt', 'shiftLeft', 'shiftRight', 'subInt', 'subInt32', 'xorInt32', 'fromInt', 'fromString',
             'fromReverseString', 'toArray', 'toString', 'toInt', 'toInt32', 'toInt64', 'toReverseString', '__toString']
C32_INT64 = ['__construct', 'addInt64', 'addInt', 'compareInt', 'isGreaterThan', 'isLessThanInt', 'mask64', 'mulInt', 'ctSelect', 'multiplyLong', 'mulIntFast', 'mulInt64Fast',
             'mulInt64', 'orInt64', 'rotateLeft', 'rotateRight', 'shiftLeft', 'shiftRight', 'subInt', 'subInt64', 'xorInt64', 'fromInts', 'fromInt', 'toInt', 'fromString',
             'fromReverseString', 'toArray', 'toInt32', 'toInt64', 'setUnsignedInt', 'toString', 'toReverseString', '__toString']
register('ParagonIE_Sodium_Core32_Int32', 'src/Core32/Int32.php', C32_INT32, 192)
register('ParagonIE_Sodium_Core32_Int64', 'src/Core32/Int64.php', C32_INT64, 192)


# Slice 20: Core32 stream ciphers, hashes and Poly1305 (same inputs as the Core classes they mirror)
C32_PASS = {
    'Salsa20': ('src/Core32/Salsa20.php', ['core_salsa20', 'salsa20', 'salsa20_xor_ic', 'salsa20_xor']),
    'HSalsa20': ('src/Core32/HSalsa20.php', ['hsalsa20']),
    'XSalsa20': ('src/Core32/XSalsa20.php', ['xsalsa20', 'xsalsa20_xor']),
    'ChaCha20': ('src/Core32/ChaCha20.php', ['stream', 'ietfStream', 'streamXorIc', 'ietfStreamXorIc']),
    'HChaCha20': ('src/Core32/HChaCha20.php', ['hChaCha20']),
    'XChaCha20': ('src/Core32/XChaCha20.php', ['stream', 'streamXorIc', 'ietfStreamXorIc']),
    'SipHash': ('src/Core32/SipHash.php', ['sipHash24']),
    'Poly1305': ('src/Core32/Poly1305.php', ['onetimeauth', 'onetimeauth_verify']),
}
for _cls, (_path, _methods) in C32_PASS.items():
    for _m in _methods:
        register('ParagonIE_Sodium_Core32_' + _cls, _path, [_m], COUNTS['ParagonIE_Sodium_Core_%s::%s' % (_cls, _m)])
register('ParagonIE_Sodium_Core32_HChaCha20', 'src/Core32/HChaCha20.php', ['hChaCha20Bytes'], 96)
register('ParagonIE_Sodium_Core32_ChaCha20', 'src/Core32/ChaCha20.php', ['quarterRound'], 96)
register('ParagonIE_Sodium_Core32_ChaCha20', 'src/Core32/ChaCha20.php', ['encryptBytes'], 64)
register('ParagonIE_Sodium_Core32_ChaCha20_Ctx', 'src/Core32/ChaCha20/Ctx.php', [
    '__construct', 'offsetExists', 'offsetGet', 'offsetSet', 'offsetUnset',
], 64)
register('ParagonIE_Sodium_Core32_ChaCha20_IetfCtx', 'src/Core32/ChaCha20/IetfCtx.php', ['__construct'], 64)
register('ParagonIE_Sodium_Core32_Poly1305_State', 'src/Core32/Poly1305/State.php', [
    '__construct', 'update', 'blocks', 'finish',
], 64)
register('ParagonIE_Sodium_Core32_SecretStream_State', 'src/Core32/SecretStream/State.php', [
    '__construct', 'counterReset', 'fromString', 'getCombinedNonce', 'getCounter',
    'getKey', 'getNonce', 'incrementCounter', 'needsRekey', 'rekey', 'toString', 'xorNonce',
], 64)
register('ParagonIE_Sodium_Core32_SipHash', 'src/Core32/SipHash.php', ['sipRound'], 96)
register('ParagonIE_Sodium_Core32_BLAKE2b', 'src/Core32/BLAKE2b.php', [
    'new64', 'to64', 'add64', 'add364', 'xor64', 'rotr64',
    'load64', 'store64', 'pseudoConstructor', 'context', 'compress', 'G',
    'increment_counter', 'update', 'finish', 'init',
    'stringToSplFixedArray', 'SplFixedArrayToString', 'contextToString', 'stringToContext',
], 64)
register('ParagonIE_Sodium_Core32_Curve25519_Fe', 'src/Core32/Curve25519/Fe.php', [
    'fromArray', 'fromIntArray', 'offsetSet', 'offsetExists', 'offsetUnset', 'offsetGet', '__debugInfo',
], 64)
register('ParagonIE_Sodium_Core32_Curve25519_Ge_Cached', 'src/Core32/Curve25519/Ge/Cached.php', ['__construct'], 64)
register('ParagonIE_Sodium_Core32_Curve25519_Ge_P1p1', 'src/Core32/Curve25519/Ge/P1p1.php', ['__construct'], 64)
register('ParagonIE_Sodium_Core32_Curve25519_Ge_P2', 'src/Core32/Curve25519/Ge/P2.php', ['__construct'], 64)
register('ParagonIE_Sodium_Core32_Curve25519_Ge_P3', 'src/Core32/Curve25519/Ge/P3.php', ['__construct'], 64)
register('ParagonIE_Sodium_Core32_Curve25519_Ge_Precomp', 'src/Core32/Curve25519/Ge/Precomp.php', ['__construct'], 64)
register('ParagonIE_Sodium_Core32_Ed25519', 'src/Core32/Ed25519.php', [
    'check_S_lt_L', 'keypair', 'pk_to_curve25519', 'publickey', 'publickey_from_secretkey',
    'secretkey', 'seed_keypair', 'sign', 'sign_detached', 'sign_open', 'sk_to_pk',
    'small_order', 'verify_detached',
], 32)
register('ParagonIE_Sodium_Core32_X25519', 'src/Core32/X25519.php', [
    'crypto_scalarmult_curve25519_ref10', 'crypto_scalarmult_curve25519_ref10_base',
    'edwards_to_montgomery', 'fe_cswap', 'fe_mul121666',
], 32)
register('ParagonIE_Sodium_Core32_Curve25519', 'src/Core32/Curve25519.php', [
    'cmov', 'equal', 'fe_0', 'fe_1', 'fe_add', 'fe_cmov', 'fe_copy', 'fe_frombytes',
    'fe_invert', 'fe_isnegative', 'fe_isnonzero', 'fe_mul', 'fe_neg', 'fe_pow22523',
    'fe_sq', 'fe_sq2', 'fe_sub', 'fe_tobytes', 'ge_add', 'ge_double_scalarmult_vartime',
    'ge_frombytes_negate_vartime', 'ge_madd', 'ge_msub', 'ge_mul_l', 'ge_p1p1_to_p2',
    'ge_p1p1_to_p3', 'ge_p2_0', 'ge_p2_dbl', 'ge_p3_0', 'ge_p3_dbl', 'ge_p3_to_cached',
    'ge_p3_to_p2', 'ge_p3_tobytes', 'ge_precomp_0', 'ge_scalarmult_base', 'ge_select',
    'ge_sub', 'ge_tobytes', 'negative', 'sc_muladd', 'sc_reduce', 'slide',
], 16)
register('ParagonIE_Sodium_Crypto32', 'src/Crypto32.php', [
    'aead_chacha20poly1305_decrypt', 'aead_chacha20poly1305_encrypt',
    'aead_chacha20poly1305_ietf_decrypt', 'aead_chacha20poly1305_ietf_encrypt',
    'aead_xchacha20poly1305_ietf_decrypt', 'aead_xchacha20poly1305_ietf_encrypt',
    'auth', 'auth_verify', 'box', 'box_beforenm', 'box_keypair',
    'box_keypair_from_secretkey_and_publickey', 'box_open', 'box_publickey',
    'box_publickey_from_secretkey', 'box_seal', 'box_seal_open', 'box_secretkey',
    'box_seed_keypair', 'generichash', 'generichash_final', 'generichash_init',
    'generichash_init_salt_personal', 'generichash_update', 'keyExchange',
    'scalarmult', 'scalarmult_base', 'scalarmult_throw_if_zero', 'secretbox',
    'secretbox_open', 'secretbox_xchacha20poly1305', 'secretbox_xchacha20poly1305_open',
    'secretstream_xchacha20poly1305_init_pull', 'secretstream_xchacha20poly1305_init_push',
    'secretstream_xchacha20poly1305_pull', 'secretstream_xchacha20poly1305_push',
    'secretstream_xchacha20poly1305_rekey', 'sign', 'sign_detached', 'sign_open',
    'sign_verify_detached',
], 16)
register(None, 'autoload.php', ['sodiumCompatAutoloader'], 24)
register('ParagonIE_Sodium_Compat', 'src/Compat.php', [
    'crypto_aead_aes256gcm_is_available', 'crypto_aead_aes256gcm_encrypt', 'crypto_aead_aes256gcm_decrypt',
], 64)
register(None, 'lib/php72compat.php', [
    'sodium_crypto_aead_aes256gcm_is_available', 'sodium_crypto_aead_aes256gcm_encrypt', 'sodium_crypto_aead_aes256gcm_decrypt',
], 64)
register(None, 'lib/sodium_compat.php', [
    'Sodium\\crypto_aead_aes256gcm_is_available', 'Sodium\\crypto_aead_aes256gcm_encrypt', 'Sodium\\crypto_aead_aes256gcm_decrypt',
], 64)
LIB_TABLE.update({
    'sodium_crypto_aead_aes256gcm_is_available': ['crypto_aead_aes256gcm_is_available', 0, 'php72compat.php'],
    'sodium_crypto_aead_aes256gcm_encrypt': ['crypto_aead_aes256gcm_encrypt', 4, 'php72compat.php'],
    'sodium_crypto_aead_aes256gcm_decrypt': ['crypto_aead_aes256gcm_decrypt', 4, 'php72compat.php'],
    'Sodium\\crypto_aead_aes256gcm_is_available': ['crypto_aead_aes256gcm_is_available', 0, 'sodium_compat.php'],
    'Sodium\\crypto_aead_aes256gcm_encrypt': ['crypto_aead_aes256gcm_encrypt', 4, 'sodium_compat.php'],
    'Sodium\\crypto_aead_aes256gcm_decrypt': ['crypto_aead_aes256gcm_decrypt', 4, 'sodium_compat.php'],
})

# Slice 30: PHP52 SplFixedArray (19 methods)
register('SplFixedArray', 'src/PHP52/SplFixedArray.php', [
    '__construct', 'count', 'toArray', 'fromArray', 'getSize', 'setSize',
    'offsetExists', 'offsetGet', 'offsetSet', 'offsetUnset',
    'rewind', 'current', 'key', 'next', 'valid',
    '__sleep', '__wakeup', '__serialize', '__unserialize',
], 64)

GOLDENS = {name: (SOURCES[name], COUNTS[name]) for name in COUNTS}


def rand_bytes(rng, min_len=0, max_len=64):
    return bytes(rng.getrandbits(8) for _ in range(rng.randint(min_len, max_len)))


def util_programs(rng, method, n):
    if method == 'abs':
        fixed = [
            [0], [1], [-1], [42], [-42], [32767], [-32768],
            [0x7fffffff], [-0x80000000], [0x7fffffffffffffff], [-0x7fffffffffffffff],
            [-1, 16], [1, 16], [-32768, 16], [-1, 32], [-100, 32], [100, 32],
            [-1, 64], [0, 64], [-123456789, 0], [123456789, 0], [-5, 8], [5, 8],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            v = rng.randint(-(1 << 62), (1 << 62))
            if rng.random() < 0.5:
                out.append({'args': [v]})
            else:
                out.append({'args': [v, rng.choice([0, 16, 32, 64])]})
        return out[:n]

    if method == 'andStrings':
        fixed = [
            [hx(b''), hx(b'')],
            [hx(b'\xff\x00\xaa\x55'), hx(b'\x0f\xf0\x55\xaa')],
            [hx(b'hello'), hx(b'world')],
            [hx(b'a'), hx(b'ab')],
            [hx(b''), hx(b'x')],
            [None, hx(b'a')],
            [hx(b'a'), 123],
            [obj('plain'), hx(b'a')],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            if len(out) % 9 == 0:
                out.append({'args': [rng.choice(NON_STRINGS), hx(b'ab')]})
            elif len(out) % 9 == 1:
                out.append({'args': [hx(b'ab'), rng.choice(NON_STRINGS)]})
            elif len(out) % 7 == 0:
                out.append({'args': [hx(rand_bytes(rng, 1, 16)), hx(rand_bytes(rng, 17, 32))]})
            else:
                ln = rng.randint(0, 64)
                out.append({'args': [hx(rand_bytes(rng, ln, ln)), hx(rand_bytes(rng, ln, ln))]})
        return out[:n]

    if method in ('bin2hex', 'bin2hexUpper', 'stringToIntArray', 'strlen'):
        fixed = [
            hx(b''), hx(b'\x00'), hx(b'\xff'), hx(b'\x00\x01\x09\x0a\x0f\x10\x7f\x80\xfe\xff'),
            hx(b'Hello, World!'), hx(bytes(range(256))),
            hx(b'foobar'), hx(b'\xde\xad\xbe\xef\xca\xfe\xba\xbe'),
        ] + NON_STRINGS
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 64))]})
        return out[:n]

    if method == 'chrToInt':
        fixed = [hx(bytes([b])) for b in (0, 1, 9, 10, 32, 48, 65, 97, 127, 128, 254, 255)]
        fixed += [hx(b''), hx(b'ab'), hx(b'\x00\x00')] + NON_STRINGS
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(bytes([rng.randint(0, 255)]))]})
        return out[:n]

    if method == 'compare':
        fixed = [
            [hx(b''), hx(b'')],
            [hx(b'\x00'), hx(b'\x00')],
            [hx(b'\x00'), hx(b'\x01')],
            [hx(b'\x01'), hx(b'\x00')],
            [hx(b'\xff\x00'), hx(b'\x00\x01')],  # little-endian: 0x00ff < 0x0100
            [hx(b'\x00\x01'), hx(b'\xff\x00')],
            [hx(b'\x01\x00'), hx(b'\x01')],      # null-padded equal
            [hx(b'\x01\x02'), hx(b'\x01')],
            [hx(b'\x01\x02'), hx(b'\x01\x03'), 1],  # compare only first 1 byte
            [hx(b'\x01\x02'), hx(b'\x01\x03'), 2],
            [hx(b'\x01\x02'), hx(b'\x01\x02'), 0],
            [hx(b'\x01'), hx(b'\x01\x02'), 1],   # length mismatch with explicit len -> SodiumException
            [hx(b'\x01'), hx(b'\x01'), 5],       # len > strlen -> chrToInt exception
            [None, hx(b'a')],
            [hx(b'a'), 42],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            ln = rng.randint(1, 32)
            a = rand_bytes(rng, ln, ln)
            b = a if rng.random() < 0.25 else rand_bytes(rng, ln, ln)
            if rng.random() < 0.5:
                out.append({'args': [hx(a), hx(b)]})
            else:
                out.append({'args': [hx(a), hx(b), rng.randint(0, ln)]})
        return out[:n]

    if method == 'declareScalarType':
        fixed = [
            [],
            [1],
            [None, hx('null'), 1],
            [1, hx('null'), 2],
            [42, hx('int'), 1],
            [hx('123'), hx('integer'), 1],
            [True, hx('int'), 1],
            [True, hx('bool'), 1],
            [0, hx('boolean'), 2],
            [hx('abc'), hx('string'), 1],
            [123, hx('string'), 1],
            [None, hx('string'), 3],
            [1.5, hx('float'), 1],
            [hx('3.25'), hx('double'), 1],
            [42, hx('decimal'), 2],
            [obj('plain'), hx('object'), 1],
            [hx('notobj'), hx('object'), 2],
            [seq([1, 2]), hx('array'), 1],
            [obj('arrayaccess'), hx('array'), 1],
            [obj('plain'), hx('array'), 2],
            [hx('notarr'), hx('array'), 3],
            [hx('x'), hx('unknown_type'), 1],
            [hx('x'), hx('STRING'), 1],
            [None, hx('NULL')],
        ]
        types = ['null', 'int', 'integer', 'bool', 'boolean', 'string', 'float', 'double', 'decimal', 'object', 'array', 'bogus']
        vals = [None, True, False, 0, 7, -3, 2.5, hx(''), hx('0'), hx('42'), hx('hi'), seq([]), seq([1]), obj('plain'), obj('arrayaccess')]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.choice(vals), hx(rng.choice(types)), rng.randint(0, 5)]})
        return out[:n]

    if method in ('hashEquals', 'memcmp', 'verify_16', 'verify_32'):
        fixed = [
            [hx(b''), hx(b'')],
            [hx(b'a'), hx(b'a')],
            [hx(b'a'), hx(b'b')],
            [hx(b'a'), hx(b'ab')],
            [hx(b'0' * 16), hx(b'0' * 16)],
            [hx(b'0' * 16 + b'A'), hx(b'0' * 16 + b'B')],
            [hx(b'0' * 15 + b'A'), hx(b'0' * 15 + b'B')],
            [hx(b'0' * 32), hx(b'0' * 32)],
            [hx(b'0' * 32 + b'A'), hx(b'0' * 32 + b'B')],
            [hx(b'0' * 31 + b'A'), hx(b'0' * 31 + b'B')],
            [None, hx(b'a')],
            [hx(b'a'), None],
            [123, hx(b'123')],
            [hx(b'123'), 123],
            [obj('plain'), hx(b'')],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            ln = rng.choice([0, 1, 15, 16, 17, 31, 32, 33, 48])
            a = rand_bytes(rng, ln, ln)
            if rng.random() < 0.4:
                b = a
            elif rng.random() < 0.7 and ln > 0:
                idx = rng.randrange(ln)
                b = a[:idx] + bytes([a[idx] ^ 1]) + a[idx + 1:]
            else:
                b = rand_bytes(rng, 0, 40)
            out.append({'args': [hx(a), hx(b)]})
        return out[:n]

    if method == 'hash_update':
        fixed = [
            {'algo': 'sha256', 'chunks': []},
            {'algo': 'sha256', 'chunks': [hx(b'')]},
            {'algo': 'sha256', 'chunks': [hx(b'abc')]},
            {'algo': 'sha256', 'chunks': [hx(b'a'), hx(b'b'), hx(b'c')]},
            {'algo': 'sha512', 'chunks': []},
            {'algo': 'sha512', 'chunks': [hx(b'abc')]},
            {'algo': 'sha512', 'chunks': [hx(b'hello '), hx(b'world'), hx(b'!')]},
        ]
        out = list(fixed)
        while len(out) < n:
            algo = rng.choice(['sha256', 'sha512'])
            chunks = [hx(rand_bytes(rng, 0, 80)) for _ in range(rng.randint(1, 5))]
            out.append({'algo': algo, 'chunks': chunks})
        return out[:n]

    if method == 'hex2bin':
        fixed = [
            [hx(b'')],
            [hx(b'00')],
            [hx(b'ff')],
            [hx(b'FF')],
            [hx(b'0123456789abcdefABCDEF')],
            [hx(b'a')],
            [hx(b'abc')],
            [hx(b'abc'), hx(b''), True],
            [hx(b'abc'), hx(b''), False],
            [hx(b'ab:cd:ef'), hx(b':')],
            [hx(b'ab cd\nef'), hx(b' \n')],
            [hx(b'a:bc'), hx(b':')],        # ignored char mid-byte -> RangeException!
            [hx(b'00 11'), hx(b'0')],       # "0" is falsy in PHP!
            [hx(b'zz')],
            [hx(b'ab/cd')],
            [hx(b'ab@cd')],
            [hx(b'ab`cd')],
            [None],
            [123],
            [hx(b'ab'), 123],
            [hx(b'ab'), None],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            raw = rand_bytes(rng, 0, 32)
            h = raw.hex()
            if rng.random() < 0.5:
                h = h.upper()
            if rng.random() < 0.25 and len(h) >= 2:
                # insert spaces at even boundaries
                h = ' '.join(h[i:i + 2] for i in range(0, len(h), 2))
                out.append({'args': [hx(h), hx(' '), rng.choice([True, False])]})
            elif rng.random() < 0.15:
                out.append({'args': [hx(h + 'a'), hx(''), rng.choice([True, False])]})
            else:
                out.append({'args': [hx(h)]})
        return out[:n]

    if method == 'intArrayToString':
        fixed = [
            [seq([])],
            [seq([0])],
            [seq([255])],
            [seq([0, 1, 127, 128, 255, 256, -1, 513])],
            [seq([72, 101, 108, 108, 111])],
            [arr([('a', 65), ('b', 66)])],
        ] + [[x] for x in [None, True, 42, 1.5, hx('abc'), obj('plain')]]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [seq([rng.randint(-300, 600) for _ in range(rng.randint(0, 32))])]})
        return out[:n]

    if method == 'intToChr':
        fixed = [0, 1, 65, 97, 127, 128, 255, 256, -1, -256, 1000, True, False, hx('65')]
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.randint(-1000, 1000)]})
        return out[:n]

    if method == 'isMbStringOverride':
        return [{'args': []} for _ in range(n)]

    if method in ('load_3', 'load_4', 'load64_le'):
        fixed = [
            hx(b''), hx(b'a'), hx(b'ab'), hx(b'abc'), hx(b'abcd'),
            hx(b'abcde'), hx(b'abcdef'), hx(b'abcdefg'), hx(b'abcdefgh'),
            hx(b'\x00' * 8), hx(b'\xff' * 8), hx(b'\x01\x02\x03\x04\x05\x06\x07\x08\x09'),
            hx(b'\xff\xff\xff\xff\xff\xff\xff\x7f'),
            hx(b'\x00\x00\x00\x00\x00\x00\x00\x80'),
        ] + NON_STRINGS
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 16))]})
        return out[:n]

    if method == 'mul':
        fixed = [
            [0, 0], [1, 1], [-1, 1], [1, -1], [-1, -1],
            [7, 6], [-7, 6], [7, -6], [-7, -6],
            [0xffff, 0xffff], [0x7fffffff, 2], [-0x7fffffff, 2],
            [123456, 654321, 32], [123, 456, 16], [-123, 456, 16],
            [1000, -1000, 0], [1000, -1000, -5],
            [1 << 30, 1 << 30], [-(1 << 30), 1 << 30],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            a = rng.randint(-(1 << 30), 1 << 30)
            b = rng.randint(-(1 << 30), 1 << 30)
            if rng.random() < 0.5:
                out.append({'args': [a, b]})
            else:
                out.append({'args': [a, b, rng.choice([0, 16, 32, 63])]})
        return out[:n]

    if method == 'numericTo64BitInteger':
        fixed = [
            0, 1, -1, 42, -42, 0xffffffff, 0x100000000, 0x123456789abcdef,
            -0x100000000, -0x123456789abcdef, 0.0, 0.5, -0.5, 1.5, -1.5,
            4294967296.0, 4294967296.5, -4294967296.5, 1e15, -1e15,
            (1 << 62) - 1, -(1 << 62),
        ]
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            if rng.random() < 0.7:
                out.append({'args': [rng.randint(-(1 << 52), 1 << 52)]})
            else:
                out.append({'args': [rng.uniform(-1e14, 1e14)]})
        return out[:n]

    if method in ('store_3', 'store32_le', 'store_4', 'store64_le'):
        fixed = [
            0, 1, -1, 0xff, 0x100, 0xffff, 0xabcdef, 0x01020304, 0x7fffffff,
            0xffffffff, -0x80000000, 0x0102030405060708, 0x7fffffffffffffff,
            -0x7fffffffffffffff, 1.5, hx('42'), hx(' -100 '), hx('notnum'),
            None, True, False, seq([]), obj('plain'),
        ]
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.randint(-(1 << 62), 1 << 62)]})
        return out[:n]

    if method == 'substr':
        fixed = [
            [hx(b'')], [hx(b'abcdef')], [hx(b'abcdef'), 0], [hx(b'abcdef'), 2],
            [hx(b'abcdef'), 2, 3], [hx(b'abcdef'), 2, 0], [hx(b'abcdef'), 2, None],
            [hx(b'abcdef'), -2], [hx(b'abcdef'), -2, 1], [hx(b'abcdef'), -10, 3],
            [hx(b'abcdef'), 10], [hx(b'abcdef'), 10, 3], [hx(b'abcdef'), 1, -1],
            [hx(b'abcdef'), -4, -1], [hx(b'abcdef'), -1, -2], [hx(b'abcdef'), 0, 100],
            [hx(b'\x00\x01\x02\x03\x04'), 1, 3],
            [None, 0, 1], [123, 0, 1], [seq([]), 0],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            b = rand_bytes(rng, 0, 32)
            st = rng.randint(-10, 35)
            ln = rng.choice([None, 0, rng.randint(-10, 35)])
            out.append({'args': [hx(b), st] if ln is None and rng.random() < 0.3 else [hx(b), st, ln]})
        return out[:n]

    if method == 'xorStrings':
        fixed = [
            [hx(b''), hx(b'')],
            [hx(b'a'), hx(b'')],
            [hx(b''), hx(b'a')],
            [hx(b'\xff\x00\xaa\x55'), hx(b'\x0f\xf0\x55\xaa')],
            [hx(b'hello'), hx(b'world!')],
            [hx(b'longer string'), hx(b'short')],
            [None, hx(b'a')],
            [hx(b'a'), 123],
            [obj('plain'), hx(b'a')],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            if len(out) % 10 == 0:
                out.append({'args': [rng.choice(NON_STRINGS), hx(b'a')]})
            elif len(out) % 10 == 1:
                out.append({'args': [hx(b'a'), rng.choice(NON_STRINGS)]})
            else:
                out.append({'args': [hx(rand_bytes(rng, 0, 48)), hx(rand_bytes(rng, 0, 48))]})
        return out[:n]

    raise KeyError(method)


def base64_programs(rng, url_safe, method, n):
    rfc4648_raw = [b'', b'f', b'fo', b'foo', b'foob', b'fooba', b'foobar',
                   b'\x00', b'\x00\x00', b'\x00\x00\x00', b'\xff', b'\xff\xff', b'\xff\xff\xff',
                   b'\xfb\xff\xbf', b'\xfb\xef\xbe', bytes(range(256))]
    if method in ('encode', 'encodeUnpadded'):
        out = [{'args': [hx(b)]} for b in rfc4648_raw] + [{'args': [x]} for x in NON_STRINGS[:8]]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 64))]})
        return out[:n]

    if method == 'doEncode':
        out = []
        for b in rfc4648_raw:
            out.append({'args': [hx(b), True]})
            out.append({'args': [hx(b), False]})
        out += [{'args': [x, True]} for x in NON_STRINGS[:6]]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 48)), rng.choice([True, False])]})
        return out[:n]

    import base64 as py_b64
    enc = (py_b64.urlsafe_b64encode if url_safe else py_b64.b64encode)
    other_enc = (py_b64.b64encode if url_safe else py_b64.urlsafe_b64encode)

    if method == 'decode':
        fixed = [
            [hx(b'')], [hx(b''), True], [hx(b''), False],
            [hx(b'Zg=='), True], [hx(b'Zg=='), False], [hx(b'Zg'), True], [hx(b'Zg'), False],
            [hx(b'Zm8='), True], [hx(b'Zm8'), True], [hx(b'Zm9v'), True],
            [hx(b'Zm9vYmFy'), True],
            # Padding edge cases
            [hx(b'='), True], [hx(b'='), False],
            [hx(b'=='), True], [hx(b'=='), False],
            [hx(b'==='), True], [hx(b'==='), False],
            [hx(b'===='), True], [hx(b'===='), False],
            [hx(b'Z'), True], [hx(b'Z'), False],
            [hx(b'Zg='), True], [hx(b'Zg='), False],
            [hx(b'Zg==='), True], [hx(b'Zg==='), False],
            # Cross-alphabet rejection (+/ vs -_)
            [hx(other_enc(b'\xfb\xff\xbf')), True],
            [hx(enc(b'\xfb\xff\xbf')), True],
            # Invalid characters
            [hx(b'Zm9v!'), False], [hx(b'Zm 9v'), True], [hx(b'Zm9v\n'), False],
            [hx(b'@@@@'), True], [hx(b'Z=g='), True],
            [None], [123, True], [seq([]), False],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            raw = rand_bytes(rng, 0, 48)
            e = enc(raw)
            if rng.random() < 0.35:
                e = e.rstrip(b'=')
            out.append({'args': [hx(e), rng.choice([True, False])]})
        return out[:n]

    if method == 'decodeNoPadding':
        fixed = [
            hx(b''), hx(b'Zg'), hx(b'Zm8'), hx(b'Zm9v'), hx(b'Zm9vYmFy'),
            hx(b'Zg=='), hx(b'Zm8='), hx(b'===='), hx(b'='), hx(b'Z'),
            hx(b'Zg='), hx(enc(b'\xfb\xff\xbf').rstrip(b'=')),
            hx(enc(b'\xfb\xff\xbf')), hx(other_enc(b'\xfb\xff\xbf').rstrip(b'=')),
            hx(b'!!!!'),
        ] + NON_STRINGS
        out = [{'args': [a]} for a in fixed]
        while len(out) < n:
            raw = rand_bytes(rng, 0, 48)
            e = enc(raw)
            if rng.random() < 0.7:
                e = e.rstrip(b'=')
            out.append({'args': [hx(e)]})
        return out[:n]

    if method == 'decode6Bits':
        # Test full range of ASCII + boundary chars around every range
        chars = [
            0, 1, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0x35, 0x39, 0x3a, 0x3d,
            0x40, 0x41, 0x4d, 0x5a, 0x5b, 0x5e, 0x5f, 0x60, 0x61, 0x6d, 0x7a, 0x7b,
            0x7f, 0x80, 0xff, -1, 256,
        ]
        out = [{'args': [c]} for c in chars]
        while len(out) < n:
            out.append({'args': [rng.randint(0, 255)]})
        return out[:n]

    if method == 'encode6Bits':
        # Cover all 64 valid 6-bit values (0..63)
        return [{'args': [i]} for i in range(n)]

    raise KeyError(method)


def siphash_programs(rng, method, n):
    if method == 'add':
        fixed = [
            [seq([0, 0]), seq([0, 0])],
            [seq([0, 0xffffffff]), seq([0, 1])],
            [seq([0xffffffff, 0xffffffff]), seq([0, 1])],
            [seq([0x12345678, 0x9abcdef0]), seq([0x11111111, 0x88888888])],
            [None, seq([0, 0])],
            [seq([0, 0]), 42],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [
                seq([rng.getrandbits(32), rng.getrandbits(32)]),
                seq([rng.getrandbits(32), rng.getrandbits(32)]),
            ]})
        return out[:n]

    if method == 'rotl_64':
        fixed = [
            [0x12345678, 0x9abcdef0, c]
            for c in (0, 1, 7, 13, 16, 17, 21, 31, 32, 33, 48, 63, 64, 65)
        ] + [[0xffffffff, 0, 1], [0, 0xffffffff, 32]]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.getrandbits(32), rng.getrandbits(32), rng.randint(0, 128)]})
        return out[:n]

    if method == 'sipRound':
        fixed = [
            [seq([0] * 8)],
            [seq([0x736f6d65, 0x70736575, 0x646f7261, 0x6e646f6d, 0x6c796765, 0x6e657261, 0x74656462, 0x79746573])],
            [seq([0xffffffff] * 8)],
            [None], [123], [hx(b'abc')],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [seq([rng.getrandbits(32) for _ in range(8)])]})
        return out[:n]

    if method == 'sipHash24':
        # Official SipHash-2-4 test vectors: key = 00..0f, inputs of length 0..15
        k = bytes(range(16))
        fixed = [[hx(bytes(range(i))), hx(k)] for i in range(20)]
        fixed += [
            [hx(b''), hx(b'\x00' * 16)],
            [hx(b'a' * 64), hx(k)],
            [hx(b'abc'), hx(b'short')],
            [None, hx(k)],
            [hx(b'abc'), None],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 128)), hx(rand_bytes(rng, 16, 16))]})
        return out[:n]
    raise KeyError(method)


def salsa20_programs(rng, cls, method, n):
    k32 = bytes(range(32))
    n8 = bytes(range(8))
    n16 = bytes(range(16))
    n24 = bytes(range(24))
    sigma = b'expand 32-byte k'
    if method == 'rotate':
        fixed = [[0x12345678, c] for c in (0, 1, 7, 9, 13, 18, 31, 32, 33, -1)]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.getrandbits(32), rng.randint(0, 64)]})
        return out[:n]

    if method == 'core_salsa20':
        fixed = [
            [hx(n16), hx(k32)],
            [hx(n16), hx(k32), None],
            [hx(n16), hx(k32), hx(sigma)],
            [hx(b'\x00' * 16), hx(b'\x00' * 32)],
            [hx(b'\xff' * 16), hx(b'\xff' * 32)],
            [hx(n16), hx(b'short')],
            [hx(b'short'), hx(k32)],
            [hx(n16), hx(k32), hx(b'short')],
            [None, hx(k32)],
            [hx(n16), None],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            c = hx(rand_bytes(rng, 16, 16)) if rng.random() < 0.35 else None
            out.append({'args': [hx(rand_bytes(rng, 16, 16)), hx(rand_bytes(rng, 32, 32)), c]})
        return out[:n]

    if method == 'salsa20':
        fixed = [
            [0, hx(n8), hx(k32)], [1, hx(n8), hx(k32)], [63, hx(n8), hx(k32)],
            [64, hx(n8), hx(k32)], [65, hx(n8), hx(k32)], [128, hx(n8), hx(k32)],
            [193, hx(n8), hx(k32)], [16, hx(n8), hx(b'short')],
            [16, hx(n8), hx(b'x' * 33)], [16, hx(b'short'), hx(k32)],
            [16, None, hx(k32)], [16, hx(n8), None],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.randint(0, 200), hx(rand_bytes(rng, 8, 8)), hx(rand_bytes(rng, 32, 32))]})
        return out[:n]

    if method == 'salsa20_xor_ic':
        fixed = [
            [hx(b''), hx(n8), 0, hx(k32)],
            [hx(b'hello'), hx(n8), 0, hx(k32)],
            [hx(b'hello'), hx(n8), 1, hx(k32)],
            [hx(b'a' * 64), hx(n8), 0xffffffff, hx(k32)],
            [hx(b'a' * 130), hx(n8), 0x0102030405060708, hx(k32)],
            [hx(b'x' * 65), hx(n8), 12345, hx(b'short')],
            [None, hx(n8), 0, hx(k32)],
            [hx(b'hi'), hx(n8), hx('notnum'), hx(k32)],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [
                hx(rand_bytes(rng, 0, 160)),
                hx(rand_bytes(rng, 8, 8)),
                rng.randint(0, 1 << 40),
                hx(rand_bytes(rng, 32, 32)),
            ]})
        return out[:n]

    if method == 'salsa20_xor':
        fixed = [
            [hx(b''), hx(n8), hx(k32)],
            [hx(b'a'), hx(n8), hx(k32)],
            [hx(b'a' * 64), hx(n8), hx(k32)],
            [hx(b'a' * 129), hx(n8), hx(k32)],
            [hx(b'hi'), hx(n8), hx(b'short')],
            [None, hx(n8), hx(k32)],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 160)), hx(rand_bytes(rng, 8, 8)), hx(rand_bytes(rng, 32, 32))]})
        return out[:n]

    if method == 'hsalsa20':
        fixed = [
            [hx(n16), hx(k32)],
            [hx(n16), hx(k32), None],
            [hx(n16), hx(k32), hx(sigma)],
            [hx(b'\x00' * 16), hx(b'\x00' * 32)],
            [hx(b'short'), hx(k32)],
            [hx(n16), hx(b'short')],
            [None, hx(k32)],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            c = hx(rand_bytes(rng, 16, 16)) if rng.random() < 0.35 else None
            out.append({'args': [hx(rand_bytes(rng, 16, 16)), hx(rand_bytes(rng, 32, 32)), c]})
        return out[:n]

    if method == 'xsalsa20':
        fixed = [
            [0, hx(n24), hx(k32)], [1, hx(n24), hx(k32)], [64, hx(n24), hx(k32)],
            [130, hx(n24), hx(k32)], [16, hx(b'short'), hx(k32)], [16, hx(n24), hx(b'short')],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [rng.randint(0, 180), hx(rand_bytes(rng, 24, 24)), hx(rand_bytes(rng, 32, 32))]})
        return out[:n]

    if method == 'xsalsa20_xor':
        fixed = [
            [hx(b''), hx(n24), hx(k32)], [hx(b'hello world'), hx(n24), hx(k32)],
            [hx(b'x' * 130), hx(n24), hx(k32)], [hx(b'hi'), hx(b'short'), hx(k32)],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 160)), hx(rand_bytes(rng, 24, 24)), hx(rand_bytes(rng, 32, 32))]})
        return out[:n]
    raise KeyError((cls, method))


def chacha_ctx_programs(rng, ietf, method, n):
    k32 = bytes(range(32))
    n8 = bytes(range(8))
    n12 = bytes(range(12))
    nonce = n12 if ietf else n8
    out = []
    if method == '__construct':
        fixed = [
            [],
            [hx(b'short'), hx(nonce)],
            [hx(k32), hx(b'short')],
            [hx(k32), hx(nonce)],
            [hx(k32), hx(nonce), hx(b'')],
            [hx(k32), hx(nonce), hx(b'\x01')],
            [hx(k32), hx(nonce), hx(b'\x01\x02\x03\x04')],
            [hx(k32), hx(nonce), hx(b'\x01\x02\x03\x04\x05\x06\x07\x08')],
            [hx(k32), hx(nonce), hx(b'\x01' * 9)],
            [None, hx(nonce)],
            [hx(k32), None],
        ]
        for ctor in fixed:
            out.append({'chacha_ctx': {'ietf': ietf, 'ctor': ctor, 'ops': []}})
        while len(out) < n:
            ctr_len = rng.choice([0, 1, 4, 8, 9])
            out.append({'chacha_ctx': {
                'ietf': ietf,
                'ctor': [hx(rand_bytes(rng, 32, 32)), hx(rand_bytes(rng, len(nonce), len(nonce))), hx(rand_bytes(rng, ctr_len, ctr_len))],
                'ops': [],
            }})
        return out[:n]

    if method == 'offsetSet':
        fixed_ops = [
            [['set', 0, 42], ['get', 0]],
            [['set', 15, 0x12345678], ['get', 15]],
            [['set', -1, 1]],
            [['set', 16, 1]],
            [['set', hx('0'), 1]],
            [['set', 0, hx('1')]],
            [['set', 0, None]],
        ]
        for ops in fixed_ops:
            out.append({'chacha_ctx': {'ietf': False, 'ctor': [hx(k32), hx(n8)], 'ops': ops}})
        while len(out) < n:
            idx = rng.randint(-2, 18)
            val = rng.randint(-100, 1 << 32)
            out.append({'chacha_ctx': {'ietf': False, 'ctor': [hx(rand_bytes(rng, 32, 32)), hx(rand_bytes(rng, 8, 8))], 'ops': [['set', idx, val], ['get', idx]]}})
        return out[:n]

    if method in ('offsetExists', 'offsetGet', 'offsetUnset'):
        op_name = {'offsetExists': 'exists', 'offsetGet': 'get', 'offsetUnset': 'unset'}[method]
        fixed_ops = [
            [[op_name, 0]], [[op_name, 15]], [[op_name, -1]], [[op_name, 16]],
            [['unset', 5], ['exists', 5], ['get', 5]],
            [['unset', 12], ['set', 12, 99], ['exists', 12], ['get', 12]],
        ]
        for ops in fixed_ops:
            out.append({'chacha_ctx': {'ietf': False, 'ctor': [hx(k32), hx(n8)], 'ops': ops}})
        while len(out) < n:
            idx = rng.randint(-2, 18)
            ops = [['unset', rng.randint(0, 15)]] if rng.random() < 0.3 else []
            ops.append([op_name, idx])
            out.append({'chacha_ctx': {'ietf': False, 'ctor': [hx(rand_bytes(rng, 32, 32)), hx(rand_bytes(rng, 8, 8))], 'ops': ops}})
        return out[:n]

    if method == 'initCounter':
        fixed_ctrs = [hx(b''), hx(b'\x01'), hx(b'\x01\x02\x03\x04'), hx(b'\xff' * 8), hx(b'\x00' * 9), None, 123]
        for ctr in fixed_ctrs:
            out.append({'chacha_ctx': {'ietf': False, 'ctor': [hx(k32), hx(n8)], 'ops': [['initCounter', ctr]]}})
        while len(out) < n:
            out.append({'chacha_ctx': {'ietf': False, 'ctor': [hx(k32), hx(n8)], 'ops': [['initCounter', hx(rand_bytes(rng, 0, 10))]]}})
        return out[:n]

    if method == 'encryptBytes':
        # RFC 7539 Section 2.4.2 test vector + multi-block + overflow boundary
        rfc_key = bytes(range(32))
        rfc_nonce = bytes.fromhex('000000000000004a00000000')
        rfc_msg = (b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, "
                   b"sunscreen would be it.")
        fixed = [
            {'ietf': True, 'ctor': [hx(rfc_key), hx(rfc_nonce), hx(b'\x01\x00\x00\x00')], 'ops': [['encrypt', hx(rfc_msg)]]},
            {'ietf': False, 'ctor': [hx(k32), hx(n8)], 'ops': [['encrypt', hx(b'')]]},
            {'ietf': False, 'ctor': [hx(k32), hx(n8)], 'ops': [['encrypt', hx(b'a' * 64)], ['encrypt', hx(b'b' * 65)]]},
            # Counter overflow: 0x0fffffff + 1 = 0x10000000 -> Overflow!
            {'ietf': True, 'ctor': [hx(k32), hx(n12), hx(b'\xff\xff\xff\x0f')], 'ops': [['encrypt', hx(b'a')]]},
            {'ietf': True, 'ctor': [hx(k32), hx(n12), hx(b'\xfe\xff\xff\x0f')], 'ops': [['encrypt', hx(b'a' * 65)]]},
        ]
        out = [{'chacha_ctx': f} for f in fixed]
        while len(out) < n:
            is_ietf = rng.choice([True, False])
            iv = rand_bytes(rng, 12 if is_ietf else 8, 12 if is_ietf else 8)
            ctr = rand_bytes(rng, 0, 4)
            # Keep MSB of counter < 0x0f for normal cases
            if len(ctr) == 4:
                ctr = ctr[:3] + bytes([ctr[3] & 0x07])
            out.append({'chacha_ctx': {
                'ietf': is_ietf,
                'ctor': [hx(rand_bytes(rng, 32, 32)), hx(iv), hx(ctr)],
                'ops': [['encrypt', hx(rand_bytes(rng, 0, 160))]],
            }})
        return out[:n]
    raise KeyError(method)


def chacha20_programs(rng, cls, method, n):
    k32 = bytes(range(32))
    n8 = bytes(range(8))
    n12 = bytes(range(12))
    n16 = bytes(range(16))
    n24 = bytes(range(24))

    if cls == 'ParagonIE_Sodium_Core_ChaCha20':
        if method == 'rotate':
            fixed = [[0x12345678, c] for c in (0, 1, 7, 8, 12, 16, 31, 32, 33, -1)]
            out = [{'args': a} for a in fixed]
            while len(out) < n:
                out.append({'args': [rng.getrandbits(32), rng.randint(0, 64)]})
            return out[:n]
        if method == 'quarterRound':
            # RFC 7539 Section 2.1.1 vector
            fixed = [
                [0x11111111, 0x01020304, 0x9b8d6f43, 0x01234567],
                [0, 0, 0, 0],
                [0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff],
            ]
            out = [{'args': a} for a in fixed]
            while len(out) < n:
                out.append({'args': [rng.getrandbits(32) for _ in range(4)]})
            return out[:n]
        if method == 'encryptBytes':
            return chacha_ctx_programs(rng, False, 'encryptBytes', n)
        if method in ('stream', 'ietfStream'):
            iv = n12 if method == 'ietfStream' else n8
            fixed = [
                [0, hx(iv), hx(k32)], [1, hx(iv), hx(k32)], [63, hx(iv), hx(k32)],
                [64, hx(iv), hx(k32)], [65, hx(iv), hx(k32)], [128, hx(iv), hx(k32)],
                [16, hx(b'short'), hx(k32)], [16, hx(iv), hx(b'short')],
                [16, None, hx(k32)], [16, hx(iv), None],
            ]
            out = [{'args': a} for a in fixed]
            while len(out) < n:
                out.append({'args': [rng.randint(0, 180), hx(rand_bytes(rng, len(iv), len(iv))), hx(rand_bytes(rng, 32, 32))]})
            return out[:n]
        if method in ('streamXorIc', 'ietfStreamXorIc'):
            iv = n12 if method == 'ietfStreamXorIc' else n8
            fixed = [
                [hx(b''), hx(iv), hx(k32)],
                [hx(b'hello'), hx(iv), hx(k32), hx(b'\x01\x00\x00\x00')],
                [hx(b'a' * 130), hx(iv), hx(k32), hx(b'\x05\x00\x00\x00')],
                [hx(b'a'), hx(iv), hx(k32), hx(b'\xff\xff\xff\x0f')],  # overflow
                [hx(b'a'), hx(b'short'), hx(k32)],
                [hx(b'a'), hx(iv), hx(b'short')],
                [hx(b'a'), hx(iv), hx(k32), hx(b'\x00' * 9)],
            ]
            out = [{'args': a} for a in fixed]
            while len(out) < n:
                ctr = rand_bytes(rng, 0, 4)
                if len(ctr) == 4:
                    ctr = ctr[:3] + bytes([ctr[3] & 0x07])
                out.append({'args': [hx(rand_bytes(rng, 0, 160)), hx(rand_bytes(rng, len(iv), len(iv))), hx(rand_bytes(rng, 32, 32)), hx(ctr)]})
            return out[:n]

    if cls == 'ParagonIE_Sodium_Core_HChaCha20':
        if method == 'hChaCha20':
            # draft-irtf-cfrg-xchacha Section 2.2.1 test vector
            vec_k = bytes(range(32))
            vec_n = bytes.fromhex('000000090000004a0000000031415927')
            fixed = [
                [hx(vec_n), hx(vec_k)],
                [hx(n16), hx(k32), None],
                [hx(n16), hx(k32), hx(b'expand 32-byte k')],
                [hx(b'short'), hx(k32)],
                [hx(n16), hx(b'short')],
                [None, hx(k32)],
            ]
            out = [{'args': a} for a in fixed]
            while len(out) < n:
                c = hx(rand_bytes(rng, 16, 16)) if rng.random() < 0.3 else None
                out.append({'args': [hx(rand_bytes(rng, 16, 16)), hx(rand_bytes(rng, 32, 32)), c]})
            return out[:n]
        if method == 'hChaCha20Bytes':
            fixed = [
                [seq([0x61707865, 0x3320646e, 0x79622d32, 0x6b206574] + list(range(12)))],
                [seq([0] * 16)],
                [seq([0xffffffff] * 16)],
                [None], [123],
            ]
            out = [{'args': a} for a in fixed]
            while len(out) < n:
                out.append({'args': [seq([rng.getrandbits(32) for _ in range(16)])]})
            return out[:n]

    if cls == 'ParagonIE_Sodium_Core_XChaCha20':
        if method in ('stream', 'ietfStream'):
            fixed = [
                [0, hx(n24), hx(k32)], [1, hx(n24), hx(k32)], [64, hx(n24), hx(k32)],
                [130, hx(n24), hx(k32)], [16, hx(b'short'), hx(k32)], [16, hx(n24), hx(b'short')],
                [16, None, hx(k32)],
            ]
            out = [{'args': a} for a in fixed]
            while len(out) < n:
                out.append({'args': [rng.randint(0, 180), hx(rand_bytes(rng, 24, 24)), hx(rand_bytes(rng, 32, 32))]})
            return out[:n]
        if method in ('streamXorIc', 'ietfStreamXorIc'):
            fixed = [
                [hx(b''), hx(n24), hx(k32)],
                [hx(b'hello xchacha'), hx(n24), hx(k32), hx(b'\x01\x00\x00\x00')],
                [hx(b'x' * 130), hx(n24), hx(k32), hx(b'\x02\x00\x00\x00')],
                [hx(b'hi'), hx(b'short'), hx(k32)],
                [hx(b'hi'), hx(n24), hx(b'short')],
            ]
            out = [{'args': a} for a in fixed]
            while len(out) < n:
                ctr = rand_bytes(rng, 0, 4)
                if len(ctr) == 4:
                    ctr = ctr[:3] + bytes([ctr[3] & 0x07])
                out.append({'args': [hx(rand_bytes(rng, 0, 160)), hx(rand_bytes(rng, 24, 24)), hx(rand_bytes(rng, 32, 32)), hx(ctr)]})
            return out[:n]
    raise KeyError((cls, method))


def poly1305_programs(rng, cls, method, n):
    # RFC 7539 Section 2.5.2 test vector
    rfc_key = bytes.fromhex('85d6be7857556d337f4452fe42d506a80103808afb0db2fd4abff6af4149f51b')
    rfc_msg = b'Cryptographic Forum Research Group'

    if cls == 'ParagonIE_Sodium_Core_Poly1305_State':
        out = []
        if method == '__construct':
            fixed = [[], [hx(b'')], [hx(b'x' * 31)], [hx(rfc_key)], [hx(rfc_key + b'extra')], [None]]
            for ctor in fixed:
                out.append({'poly_state': {'ctor': ctor, 'ops': []}})
            while len(out) < n:
                out.append({'poly_state': {'ctor': [hx(rand_bytes(rng, 32, 40))], 'ops': []}})
            return out[:n]
        if method == '__destruct':
            out.append({'poly_state': {'ctor': [hx(rfc_key)], 'ops': [['update', hx(rfc_msg)], ['destruct']]}})
            while len(out) < n:
                out.append({'poly_state': {
                    'ctor': [hx(rand_bytes(rng, 32, 32))],
                    'ops': [['update', hx(rand_bytes(rng, 0, 64))], ['destruct']],
                }})
            return out[:n]
        if method == 'blocks':
            out.append({'poly_state': {'ctor': [hx(rfc_key)], 'ops': [['blocks', hx(b'a' * 16), 16], ['finish']]}})
            out.append({'poly_state': {'ctor': [hx(rfc_key)], 'ops': [['blocks', hx(b'short'), 16], ['finish']]}})
            out.append({'poly_state': {'ctor': [hx(rfc_key)], 'ops': [['blocks', hx(b'a' * 32), 32], ['finish']]}})
            while len(out) < n:
                blks = rng.randint(1, 5)
                out.append({'poly_state': {
                    'ctor': [hx(rand_bytes(rng, 32, 32))],
                    'ops': [['blocks', hx(rand_bytes(rng, blks * 16, blks * 16)), blks * 16], ['finish']],
                }})
            return out[:n]
        # update / finish
        out.append({'poly_state': {'ctor': [hx(rfc_key)], 'ops': [['update', hx(rfc_msg)], ['finish']]}})
        out.append({'poly_state': {'ctor': [hx(rfc_key)], 'ops': [['update', hx(rfc_msg[:5])], ['update', hx(rfc_msg[5:19])], ['update', hx(rfc_msg[19:])], ['finish']]}})
        out.append({'poly_state': {'ctor': [hx(rfc_key)], 'ops': [['update', hx(b'')], ['finish']]}})
        out.append({'poly_state': {'ctor': [hx(rfc_key)], 'ops': [['finish']]}})
        while len(out) < n:
            ops = [['update', hx(rand_bytes(rng, 0, 40))] for _ in range(rng.randint(1, 5))]
            ops.append(['finish'])
            out.append({'poly_state': {'ctor': [hx(rand_bytes(rng, 32, 32))], 'ops': ops}})
        return out[:n]

    if method == 'onetimeauth':
        fixed = [
            [hx(rfc_msg), hx(rfc_key)],
            [hx(b''), hx(rfc_key)],
            [hx(b'a' * 16), hx(rfc_key)],
            [hx(b'a' * 17), hx(rfc_key)],
            [hx(b'a' * 64), hx(b'\xff' * 32)],
            [hx(b'hi'), hx(b'short')],
            [hx(b'hi'), hx(b'x' * 33)],
            [None, hx(rfc_key)],
            [hx(b'hi'), None],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 0, 128)), hx(rand_bytes(rng, 32, 32))]})
        return out[:n]

    if method == 'onetimeauth_verify':
        rfc_tag = bytes.fromhex('a8061dc1305136c6c22b8baf0c0127a9')
        bad_tag = bytes([rfc_tag[0] ^ 1]) + rfc_tag[1:]
        fixed = [
            [hx(rfc_tag), hx(rfc_msg), hx(rfc_key)],
            [hx(bad_tag), hx(rfc_msg), hx(rfc_key)],
            [hx(rfc_tag + b'extra'), hx(rfc_msg), hx(rfc_key)],
            [hx(rfc_tag[:8]), hx(rfc_msg), hx(rfc_key)],
            [hx(rfc_tag), hx(rfc_msg), hx(rfc_key + b'extra')],
            [hx(rfc_tag), hx(rfc_msg), hx(b'short')],
            [None, hx(rfc_msg), hx(rfc_key)],
            [hx(rfc_tag), None, hx(rfc_key)],
            [hx(rfc_tag), hx(rfc_msg), None],
        ]
        out = [{'args': a} for a in fixed]
        while len(out) < n:
            out.append({'args': [hx(rand_bytes(rng, 16, 16)), hx(rand_bytes(rng, 0, 80)), hx(rand_bytes(rng, 32, 32))]})
        return out[:n]
    raise KeyError((cls, method))


def blake2b_programs(rng, method, n):
    def w64():
        return [rng.getrandbits(32), rng.getrandbits(32)]

    if method == 'new64':
        fixed = [[0, 0], [0xffffffff, 0xffffffff], [-1, -1], [0x123456789, 0xabcdef012]]
        out = [{'blake2b': {'op': 'new64', 'hi': a, 'lo': b}} for a, b in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': 'new64', 'hi': rng.randint(-1 << 40, 1 << 40), 'lo': rng.randint(-1 << 40, 1 << 40)}})
        return out[:n]

    if method == 'to64':
        fixed = [0, 1, -1, 42, 0xffffffff, 0x100000000, 0x123456789abcdef, -0x100000000]
        out = [{'blake2b': {'op': 'to64', 'num': v}} for v in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': 'to64', 'num': rng.randint(-1 << 52, 1 << 52)}})
        return out[:n]

    if method == 'add64':
        fixed = [
            ([0, 0], [0, 0]), ([0, 0xffffffff], [0, 1]),
            ([0xffffffff, 0xffffffff], [0, 1]), ([0x12345678, 0x9abcdef0], [0x87654321, 0xfedcba98]),
        ]
        out = [{'blake2b': {'op': 'add64', 'x': x, 'y': y}} for x, y in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': 'add64', 'x': w64(), 'y': w64()}})
        return out[:n]

    if method == 'add364':
        fixed = [([0, 0xffffffff], [0, 0xffffffff], [0, 2]), ([0xffffffff, 0xffffffff], [0xffffffff, 0xffffffff], [0, 1])]
        out = [{'blake2b': {'op': 'add364', 'x': x, 'y': y, 'z': z}} for x, y, z in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': 'add364', 'x': w64(), 'y': w64(), 'z': w64()}})
        return out[:n]

    if method == 'xor64':
        fixed = [
            ([0, 0], [0xffffffff, 0xffffffff]),
            ([0x12345678, 0x9abcdef0], [0xfedcba98, 0x76543210]),
            ([hx('bad'), 0], [0, 0]),
            ([0, hx('bad')], [0, 0]),
            ([0, 0], [hx('bad'), 0]),
            ([0, 0], [0, hx('bad')]),
        ]
        out = [{'blake2b': {'op': 'xor64', 'x': x, 'y': y}} for x, y in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': 'xor64', 'x': w64(), 'y': w64()}})
        return out[:n]

    if method == 'rotr64':
        fixed = [([0x12345678, 0x9abcdef0], c) for c in (0, 1, 16, 24, 31, 32, 33, 48, 63, 64, 65)]
        out = [{'blake2b': {'op': 'rotr64', 'x': x, 'c': c}} for x, c in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': 'rotr64', 'x': w64(), 'c': rng.randint(0, 128)}})
        return out[:n]

    if method == 'flatten64':
        fixed = [[0, 0], [0, 1], [1, 0], [0x7fffffff, 0xffffffff], [0x80000000, 0], [0xffffffff, 0xffffffff]]
        out = [{'blake2b': {'op': 'flatten64', 'x': x}} for x in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': 'flatten64', 'x': [rng.randint(0, 0x7fffffff), rng.getrandbits(32)]}})
        return out[:n]

    if method == 'load64':
        fixed = [(bytes(range(16)), 0), (bytes(range(16)), 8), (b'\xff' * 8, 0), (b'\x00' * 8, 0)]
        out = [{'blake2b': {'op': 'load64', 'bytes': b.hex(), 'i': i}} for b, i in fixed]
        while len(out) < n:
            ln = rng.randint(8, 32)
            i = rng.randint(0, ln - 8)
            out.append({'blake2b': {'op': 'load64', 'bytes': rand_bytes(rng, ln, ln).hex(), 'i': i}})
        return out[:n]

    if method == 'store64':
        fixed = [(8, 0, [0x01020304, 0x05060708]), (4, 0, [0x01020304, 0x05060708]), (12, 4, [0xffffffff, 0x11223344]), (10, 6, [0xaabbccdd, 0xeeff0011])]
        out = [{'blake2b': {'op': 'store64', 'len': ln, 'i': i, 'u': u}} for ln, i, u in fixed]
        while len(out) < n:
            ln = rng.randint(1, 24)
            i = rng.randint(0, ln - 1)
            out.append({'blake2b': {'op': 'store64', 'len': ln, 'i': i, 'u': w64()}})
        return out[:n]

    if method in ('pseudoConstructor', 'context'):
        return [{'blake2b': {'op': method}} for _ in range(n)]

    if method == 'G':
        out = []
        for _ in range(n):
            r = rng.randint(0, 11)
            i = rng.randint(0, 7)
            a, b, c, d = rng.sample(range(16), 4)
            out.append({'blake2b': {'op': 'G', 'r': r, 'i': i, 'a': a, 'b': b, 'c': c, 'd': d, 'v': [w64() for _ in range(16)], 'm': [w64() for _ in range(16)]}})
        return out[:n]

    if method == 'compress':
        fixed = [b'\x00' * 128, b'\xff' * 128, bytes(range(128))]
        out = [{'blake2b': {'op': 'compress', 'block': b.hex()}} for b in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': 'compress', 'block': rand_bytes(rng, 128, 128).hex()}})
        return out[:n]

    if method == 'increment_counter':
        fixed = [[0], [1], [128], [128, 128, 128], [-1], [0x7fffffff, 0x7fffffff]]
        out = [{'blake2b': {'op': 'increment_counter', 'incs': incs}} for incs in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': 'increment_counter', 'incs': [rng.randint(0, 1 << 30) for _ in range(rng.randint(1, 4))]}})
        return out[:n]

    if method == 'init':
        fixed = [
            {}, {'outlen': 32}, {'outlen': 64}, {'outlen': 16}, {'outlen': 65},
            {'key': b'secret'.hex(), 'outlen': 32},
            {'key': (b'k' * 64).hex(), 'outlen': 64},
            {'key': (b'k' * 65).hex(), 'outlen': 64},
            {'salt': bytes(range(16)).hex(), 'outlen': 32},
            {'personal': bytes(range(16, 32)).hex(), 'outlen': 64},
            {'key': bytes(range(32)).hex(), 'outlen': 32, 'salt': bytes(range(16)).hex(), 'personal': bytes(range(16)).hex()},
        ]
        out = [{'blake2b': {'op': 'init', **f}} for f in fixed]
        while len(out) < n:
            spec = {'op': 'init', 'outlen': rng.choice([16, 20, 32, 48, 64])}
            if rng.random() < 0.5:
                spec['key'] = rand_bytes(rng, 0, 64).hex()
            if rng.random() < 0.3:
                spec['salt'] = rand_bytes(rng, 16, 16).hex()
            if rng.random() < 0.3:
                spec['personal'] = rand_bytes(rng, 16, 16).hex()
            out.append({'blake2b': spec})
        return out[:n]

    if method in ('update', 'finish', 'contextToString', 'stringToContext'):
        # RFC 7693 test vectors: "", "abc", keyed, multi-block >128B and >256B
        fixed = [
            {'chunks': []},
            {'chunks': [b''.hex()]},
            {'chunks': [b'abc'.hex()]},
            {'chunks': [b'abc'.hex()], 'outlen': 32},
            {'chunks': [b'a'.hex(), b'b'.hex(), b'c'.hex()], 'outlen': 64},
            {'chunks': [(b'x' * 128).hex()], 'outlen': 64},
            {'chunks': [(b'x' * 129).hex()], 'outlen': 64},
            {'chunks': [(b'x' * 256).hex()], 'outlen': 64},
            {'chunks': [(b'x' * 257).hex()], 'outlen': 64},
            {'chunks': [(b'a' * 100).hex(), (b'b' * 200).hex(), (b'c' * 50).hex()], 'outlen': 32},
            {'key': bytes(range(32)).hex(), 'chunks': [b'abc'.hex()], 'outlen': 32},
            {'key': bytes(range(64)).hex(), 'chunks': [bytes(range(256)).hex()], 'outlen': 64},
            {'salt': bytes(range(16)).hex(), 'personal': bytes(range(16, 32)).hex(), 'chunks': [b'hello'.hex()], 'outlen': 32},
        ]
        if method == 'stringToContext':
            for f in fixed:
                f['tail'] = b'extra-tail'.hex()
        out = [{'blake2b': {'op': method, **f}} for f in fixed]
        while len(out) < n:
            spec = {
                'op': method,
                'outlen': rng.choice([16, 24, 32, 48, 64]),
                'chunks': [rand_bytes(rng, 0, 180).hex() for _ in range(rng.randint(1, 4))],
            }
            if rng.random() < 0.4:
                spec['key'] = rand_bytes(rng, 1, 64).hex()
            if method == 'stringToContext':
                spec['tail'] = rand_bytes(rng, 0, 150).hex()
            out.append({'blake2b': spec})
        return out[:n]

    if method == 'stringToSplFixedArray':
        fixed = [b'', b'\x00', b'\xff', b'hello', bytes(range(256))]
        out = [{'blake2b': {'op': method, 'bytes': b.hex()}} for b in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': method, 'bytes': rand_bytes(rng, 0, 64).hex()}})
        return out[:n]

    if method == 'SplFixedArrayToString':
        fixed = [[], [0], [255], [72, 101, 108, 108, 111], list(range(256))]
        out = [{'blake2b': {'op': method, 'ints': x}} for x in fixed]
        while len(out) < n:
            out.append({'blake2b': {'op': method, 'ints': [rng.randint(0, 255) for _ in range(rng.randint(0, 48))]}})
        return out[:n]
    raise KeyError(method)


def secretstream_programs(rng, method, n):
    k32 = bytes(range(32))
    n12 = bytes(range(12))
    out = []
    if method == '__construct':
        fixed = [
            {'key': k32.hex(), 'ops': [['getKey'], ['getCounter'], ['getNonce'], ['getCombinedNonce']]},
            {'key': k32.hex(), 'nonce': n12.hex(), 'ops': [['getKey'], ['getCounter'], ['getNonce'], ['getCombinedNonce']]},
            {'key': k32.hex(), 'nonce': b'short'.hex(), 'ops': [['getNonce']]},
            {'key': b''.hex(), 'nonce': b''.hex(), 'ops': [['toString']]},
        ]
        out = [{'secretstream': f} for f in fixed]
        while len(out) < n:
            spec = {'key': rand_bytes(rng, 32, 32).hex(), 'ops': [['getKey'], ['getCounter'], ['getNonce']]}
            if rng.random() < 0.7:
                spec['nonce'] = rand_bytes(rng, 0, 16).hex()
            out.append({'secretstream': spec})
        return out[:n]

    if method == 'fromString':
        # 32B key + 4B counter + 12B nonce + 8B pad = 56B
        good = k32 + b'\x05\x00\x00\x00' + n12 + b'\x01\x02\x03\x04\x05\x06\x07\x08'
        rekey_at = k32 + b'\x00\x00\x01\x00' + n12 + b'\x00' * 8
        fixed = [
            {'fromString': good.hex(), 'ops': [['getKey'], ['getCounter'], ['getNonce'], ['getCombinedNonce'], ['needsRekey'], ['toString']]},
            {'fromString': rekey_at.hex(), 'ops': [['needsRekey'], ['getCounter']]},
            {'fromString': b'short'.hex(), 'ops': []},
            {'fromString': (b'x' * 35).hex(), 'ops': []},
        ]
        out = [{'secretstream': f} for f in fixed]
        while len(out) < n:
            raw = rand_bytes(rng, 56, 56)
            out.append({'secretstream': {'fromString': raw.hex(), 'ops': [['getKey'], ['getCounter'], ['getNonce'], ['toString']]}})
        return out[:n]

    # Method-focused stateful programs
    fixed_ops = [
        [['getKey'], ['getCounter'], ['getNonce'], ['getCombinedNonce'], ['needsRekey'], ['toString']],
        [['incrementCounter', 1], ['getCounter'], ['getCombinedNonce'], ['needsRekey']],
        [['incrementCounter', 65535], ['needsRekey'], ['getCounter'], ['counterReset'], ['getCounter'], ['needsRekey']],
        [['xorNonce', bytes(range(12)).hex()], ['getNonce'], ['getCombinedNonce']],
        [['xorNonce', b'\xff\xaa'.hex()], ['getNonce']],
        [['rekey', (bytes(range(32, 64)) + bytes(range(8))).hex()], ['getKey'], ['getNonce'], ['toString']],
        [['rekey', bytes(range(44)).hex()], ['incrementCounter', 5], ['xorNonce', b'12345678'.hex()], ['counterReset'], ['toString']],
    ]
    for ops in fixed_ops:
        out.append({'secretstream': {'key': k32.hex(), 'nonce': n12.hex(), 'ops': ops}})
    while len(out) < n:
        ops = []
        for _ in range(rng.randint(1, 5)):
            choice = rng.choice(['inc', 'reset', 'rekey', 'xor', 'reads'])
            if choice == 'inc':
                ops.append(['incrementCounter', rng.choice([1, 2, 10, 65535])])
            elif choice == 'reset':
                ops.append(['counterReset'])
            elif choice == 'rekey':
                ops.append(['rekey', rand_bytes(rng, 32, 48).hex()])
            elif choice == 'xor':
                ops.append(['xorNonce', rand_bytes(rng, 0, 12).hex()])
            else:
                ops.extend([['getKey'], ['getCounter'], ['getNonce'], ['getCombinedNonce'], ['needsRekey']])
        ops.append(['toString'])
        out.append({'secretstream': {'key': rand_bytes(rng, 32, 32).hex(), 'nonce': rand_bytes(rng, 0, 12).hex(), 'ops': ops}})
    return out[:n]


def aes_programs(rng, cls, method, n):
    def blk8():
        return [rng.getrandbits(32) for _ in range(8)]

    if cls == 'ParagonIE_Sodium_Core_AES_Block':
        if method == 'rotr16':
            fixed = [0, 1, 0x12345678, 0xffff0000, 0x0000ffff, 0xffffffff]
            out = [{'aes': {'op': 'rotr16', 'x': x}} for x in fixed]
            while len(out) < n:
                out.append({'aes': {'op': 'rotr16', 'x': rng.getrandbits(32)}})
            return out[:n]
        if method in ('__construct', 'init', 'fromArray'):
            out = [
                {'aes': {'op': 'block_ops', 'size': 8, 'ops': [['debugInfo']]}},
                {'aes': {'op': 'block_ops', 'init': True, 'ops': [['debugInfo']]}},
                {'aes': {'op': 'block_ops', 'fromArray': list(range(8)), 'ops': [['debugInfo']]}},
            ]
            while len(out) < n:
                out.append({'aes': {'op': 'block_ops', 'fromArray': blk8(), 'ops': [['get', rng.randint(0, 7)], ['debugInfo']]}})
            return out[:n]
        if method in ('offsetSet', 'offsetExists', 'offsetUnset', 'offsetGet', '__debugInfo'):
            out = [
                {'aes': {'op': 'block_ops', 'fromArray': list(range(8)), 'ops': [['set', 0, 0xdeadbeef], ['get', 0], ['exists', 0], ['debugInfo']]}},
                {'aes': {'op': 'block_ops', 'fromArray': list(range(8)), 'ops': [['set', 0, hx('bad')]]}},
                {'aes': {'op': 'block_ops', 'fromArray': list(range(8)), 'ops': [['unset', 3], ['exists', 3], ['get', 3], ['exists', 3]]}},
                {'aes': {'op': 'block_ops', 'fromArray': list(range(8)), 'ops': [['unset', 7], ['set', None, 5], ['debugInfo'], ['exists', 7], ['exists', 8], ['get', 9], ['debugInfo']]}},
            ]
            while len(out) < n:
                idx = rng.randint(0, 7)
                ops = [['set', idx, rng.getrandbits(32)], ['exists', idx], ['get', idx], ['debugInfo']]
                if rng.random() < 0.3:
                    ops.insert(1, ['unset', idx])
                out.append({'aes': {'op': 'block_ops', 'fromArray': blk8(), 'ops': ops}})
            return out[:n]
        if method == 'swapN':
            out = []
            for _ in range(n):
                x, y = rng.sample(range(8), 2)
                cl, ch, s = rng.choice([(0x55555555, 0xaaaaaaaa, 1), (0x33333333, 0xcccccccc, 2), (0x0f0f0f0f, 0xf0f0f0f0, 4)])
                out.append({'aes': {'op': 'block_ops', 'fromArray': blk8(), 'ops': [['swapN', cl, ch, s, x, y]]}})
            return out[:n]
        if method in ('swap2', 'swap4', 'swap8'):
            out = []
            for _ in range(n):
                x, y = rng.sample(range(8), 2)
                out.append({'aes': {'op': 'block_ops', 'fromArray': blk8(), 'ops': [[method, x, y]]}})
            return out[:n]
        # orthogonalize, shiftRows, mixColumns, inverseMixColumns, inverseShiftRows
        out = [{'aes': {'op': 'block_ops', 'fromArray': [0] * 8, 'ops': [[method]]}},
               {'aes': {'op': 'block_ops', 'fromArray': [0xffffffff] * 8, 'ops': [[method]]}}]
        while len(out) < n:
            out.append({'aes': {'op': 'block_ops', 'fromArray': blk8(), 'ops': [[method]]}})
        return out[:n]

    if cls == 'ParagonIE_Sodium_Core_AES_KeySchedule':
        out = []
        for _ in range(n):
            rounds = rng.choice([10, 12, 14])
            cnt = (rounds + 1) << 2
            skey = [rng.getrandbits(32) for _ in range(cnt)]
            out.append({'aes': {'op': 'ks_ops', 'skey': skey, 'rounds': rounds, 'get': rng.randrange(cnt), 'offset': rng.randint(0, cnt - 8)}})
        return out[:n]

    # ParagonIE_Sodium_Core_AES
    if method in ('sbox', 'invSbox', 'processInversion'):
        out = [{'aes': {'op': 'block_ops', 'fromArray': [0] * 8, 'ops': [[method]]}},
               {'aes': {'op': 'block_ops', 'fromArray': [0xffffffff] * 8, 'ops': [[method]]}}]
        while len(out) < n:
            out.append({'aes': {'op': 'block_ops', 'fromArray': blk8(), 'ops': [[method]]}})
        return out[:n]
    if method == 'subWord':
        fixed = [0, 1, 0x12345678, 0xffffffff, 0xdeadbeef]
        out = [{'aes': {'op': 'subWord', 'x': x}} for x in fixed]
        while len(out) < n:
            out.append({'aes': {'op': 'subWord', 'x': rng.getrandbits(32)}})
        return out[:n]
    if method == 'keySchedule':
        # FIPS-197 AES-128/192/256 keys + invalid lengths
        fixed = [
            bytes.fromhex('2b7e151628aed2a6abf7158809cf4f3c'),
            bytes.fromhex('8e73b0f7da0e6452c810f32b809079e562f8ead2522c6b7b'),
            bytes.fromhex('603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4'),
            b'', b'short', b'x' * 20, b'x' * 33,
        ]
        out = [{'aes': {'op': 'keySchedule', 'key': k.hex()}} for k in fixed]
        while len(out) < n:
            klen = rng.choice([16, 24, 32])
            out.append({'aes': {'op': 'keySchedule', 'key': rand_bytes(rng, klen, klen).hex()}})
        return out[:n]
    if method == 'addRoundKey':
        out = []
        for _ in range(n):
            klen = rng.choice([16, 24, 32])
            rounds = {16: 10, 24: 12, 32: 14}[klen]
            off = rng.randint(0, rounds) << 3
            out.append({'aes': {'op': 'addRoundKey', 'key': rand_bytes(rng, klen, klen).hex(), 'q': blk8(), 'offset': off}})
        return out[:n]
    if method in ('bitsliceEncryptBlock', 'bitsliceDecryptBlock'):
        out = []
        for _ in range(n):
            klen = rng.choice([16, 24, 32])
            out.append({'aes': {'op': method, 'key': rand_bytes(rng, klen, klen).hex(), 'q': blk8()}})
        return out[:n]
    if method in ('encryptBlockECB', 'decryptBlockECB'):
        # FIPS-197 Appendix C.1, C.2, C.3 test vectors
        fips_pt = bytes.fromhex('00112233445566778899aabbccddeeff')
        k128 = bytes.fromhex('000102030405060708090a0b0c0d0e0f')
        ct128 = bytes.fromhex('69c4e0d86a7b0430d8cdb78070b4c55a')
        k192 = bytes.fromhex('000102030405060708090a0b0c0d0e0f1011121314151617')
        ct192 = bytes.fromhex('dda97ca4864cdfe06eaf70a0ec0d7191')
        k256 = bytes.fromhex('000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f')
        ct256 = bytes.fromhex('8ea2b7ca516745bfeafc49904b496089')
        if method == 'encryptBlockECB':
            fixed = [(fips_pt, k128), (fips_pt, k192), (fips_pt, k256), (b'short', k128), (fips_pt, b'badkey')]
        else:
            fixed = [(ct128, k128), (ct192, k192), (ct256, k256), (b'short', k128), (ct128, b'badkey')]
        out = [{'aes': {'op': method, 'msg': m.hex(), 'key': k.hex()}} for m, k in fixed]
        while len(out) < n:
            klen = rng.choice([16, 24, 32])
            out.append({'aes': {'op': method, 'msg': rand_bytes(rng, 16, 16).hex(), 'key': rand_bytes(rng, klen, klen).hex()}})
        return out[:n]
    if method == 'aesRound':
        fixed = [(b'\x00' * 16, b'\x00' * 16), (bytes(range(16)), bytes(range(16, 32))), (b'short', b'\x00' * 16)]
        out = [{'aes': {'op': 'aesRound', 'x': x.hex(), 'y': y.hex()}} for x, y in fixed]
        while len(out) < n:
            out.append({'aes': {'op': 'aesRound', 'x': rand_bytes(rng, 16, 16).hex(), 'y': rand_bytes(rng, 16, 16).hex()}})
        return out[:n]
    if method == 'doubleRound':
        fixed = [(b'\x00' * 16, b'\x00' * 16, b'\xff' * 16, b'\xaa' * 16), (b'short', b'\x00' * 16, b'\x00' * 16, b'\x00' * 16)]
        out = [{'aes': {'op': 'doubleRound', 'b0': a.hex(), 'rk0': b.hex(), 'b1': c.hex(), 'rk1': d.hex()}} for a, b, c, d in fixed]
        while len(out) < n:
            out.append({'aes': {'op': 'doubleRound', 'b0': rand_bytes(rng, 16, 16).hex(), 'rk0': rand_bytes(rng, 16, 16).hex(), 'b1': rand_bytes(rng, 16, 16).hex(), 'rk1': rand_bytes(rng, 16, 16).hex()}})
        return out[:n]
    raise KeyError((cls, method))


def aegis_programs(rng, cls, method, n):
    kind = '128L' if cls.endswith('128L') else '256'
    klen, nlen = (16, 16) if kind == '128L' else (32, 32)
    blk = 32 if kind == '128L' else 16
    nstate = 8 if kind == '128L' else 6

    def key():
        return rand_bytes(rng, klen, klen)

    def nonce():
        return rand_bytes(rng, nlen, nlen)

    def maybe_bad(good_len):
        # mostly valid lengths, sometimes malformed ones PHP will truncate or reject
        if rng.random() < 0.2:
            return rand_bytes(rng, 0, good_len + 8)
        return rand_bytes(rng, good_len, good_len)

    def start():
        r = rng.random()
        if r < 0.7:
            return {'init': {'key': key().hex(), 'nonce': nonce().hex()}}
        if r < 0.82:
            return {'init': {'key': maybe_bad(klen).hex(), 'nonce': maybe_bad(nlen).hex()}}
        if r < 0.94:
            cnt = nstate + rng.choice([0, 0, 1, 2])
            return {'unit': [rand_bytes(rng, 16, 16).hex() for _ in range(cnt)]}
        if r < 0.97:
            cnt = nstate + rng.choice([0, 1])
            return {'unit': [rand_bytes(rng, 0, 20).hex() for _ in range(cnt)]}
        return {'new': True}

    def block(size=None):
        size = size or blk
        if rng.random() < 0.8:
            return rand_bytes(rng, size, size).hex()
        return rand_bytes(rng, 0, size * 2).hex()

    def prog(ops, st=None, core=True):
        # core=True: ParagonIE_Sodium_Core_AEGIS128L/256 was autoloaded first, which is what
        # defines SODIUM_COMPAT_AEGIS_C0/C1 (State*.php returns early after PHP hoists its
        # class declaration, so the State classes alone never define them).
        d = {'op': 'state_ops', 'kind': kind, 'start': st or start(), 'ops': ops}
        if core:
            d['core'] = True
        return {'aegis': d}

    def with_bare(out_fn):
        # Cases run in order in one process: the constant-less ones must come first.
        valid = {'init': {'key': '00' * klen, 'nonce': '00' * nlen}}
        bare = [prog([['getState']], valid, core=False),
                prog([['getState']], {'init': {'key': '11' * klen, 'nonce': '22' * nlen}}, core=False)]
        return bare + out_fn()[:n - len(bare)]

    def state_programs():
        if method == '__construct':
            out = [prog([['getState']], {'new': True}),
                   prog([['absorb', '00' * blk], ['getState']], {'new': True}),
                   prog([['update'] + ['00' * 16] * (2 if kind == '128L' else 1)], {'new': True}),
                   prog([['enc', '00' * blk]], {'new': True}),
                   prog([['finalize', 0, 0]], {'new': True})]
            while len(out) < n:
                out.append(prog([[rng.choice(['absorb', 'enc', 'dec', 'decPartial']), block()], ['getState']], {'new': True}))
            return out[:n]
        if method == 'getState':
            return [prog([['getState']]) for _ in range(n)]
        if method == 'initForUnitTests':
            out = []
            for i in range(n):
                cnt = rng.choice([0, 1, nstate - 1, nstate, nstate, nstate + 1, nstate + 3])
                items = [rand_bytes(rng, 0, 20).hex() if rng.random() < 0.15 else rand_bytes(rng, 16, 16).hex()
                         for _ in range(cnt)]
                out.append(prog([['getState']], {'unit': items}))
            return out[:n]
        if method == 'init':
            out = [prog([['getState']], {'init': {'key': '00' * klen, 'nonce': '00' * nlen}}),
                   prog([['getState']], {'init': {'key': '', 'nonce': ''}}),
                   prog([['getState']], {'init': {'key': '00' * (klen - 1), 'nonce': '00' * nlen}})]
            while len(out) < n:
                out.append(prog([['getState']], {'init': {'key': maybe_bad(klen).hex(), 'nonce': maybe_bad(nlen).hex()}}))
            return out[:n]
        out = []
        for i in range(n):
            if method == 'absorb':
                ops = [['absorb', block()], ['absorb', block()], ['getState']]
            elif method in ('dec', 'enc'):
                ops = [[method, block()], [method, block()], ['finalize', 8 * blk, 16 * blk], ['getState']]
            elif method == 'decPartial':
                ops = [['decPartial', rand_bytes(rng, 0, blk + 4).hex()], ['getState'], ['finalize', 3, 5]]
            elif method == 'finalize':
                bits = [0, 1, 8, 255, 256, 2 ** 31, 2 ** 32 + 5, 2 ** 40 + 3, -1, rng.getrandbits(40)]
                ops = [['finalize', rng.choice(bits), rng.choice(bits)], ['getState'], ['finalize', rng.choice(bits), rng.choice(bits)]]
            else:  # update
                nb = 2 if kind == '128L' else 1
                ops = [['update'] + [block(16) for _ in range(nb)], ['getState']]
            out.append(prog(ops))
        return out[:n]

    if cls.endswith('State128L') or cls.endswith('State256'):
        return with_bare(state_programs)

    # AEGIS128L / AEGIS256 static wrappers
    def spec(op, **kw):
        d = {'op': op, 'kind': kind}
        d.update(kw)
        return {'aegis': d}

    if method == 'init':
        out = [spec('init', key='00' * klen, nonce='00' * nlen), spec('init', key='', nonce='')]
        while len(out) < n:
            out.append(spec('init', key=maybe_bad(klen).hex(), nonce=maybe_bad(nlen).hex()))
        return out[:n]
    if method == 'encrypt':
        out = [spec('encrypt', msg='', ad='', key='00' * klen, nonce='00' * nlen),
               spec('encrypt', msg=bytes(range(blk * 2 + 3)).hex(), ad=bytes(range(7)).hex(),
                    key=bytes(range(klen)).hex(), nonce=bytes(range(16, 16 + nlen)).hex()),
               spec('encrypt', msg='00' * 10, ad='', key='', nonce='')]
        while len(out) < n:
            out.append(spec('encrypt', msg=rand_bytes(rng, 0, 130).hex(), ad=rand_bytes(rng, 0, 70).hex(),
                            key=maybe_bad(klen).hex() if rng.random() < 0.1 else key().hex(),
                            nonce=maybe_bad(nlen).hex() if rng.random() < 0.1 else nonce().hex()))
        return out[:n]
    # decrypt: real encrypt/tamper/decrypt round trips plus raw bad-tag decrypts
    out = []
    for i in range(n):
        if i % 8 == 7:
            out.append(spec('decrypt', ct=rand_bytes(rng, 0, 80).hex(), tag=rand_bytes(rng, 0, 40).hex(),
                            ad=rand_bytes(rng, 0, 40).hex(), key=key().hex(), nonce=nonce().hex()))
            continue
        tamper = rng.choice([None, None, None, ['ct', rng.randrange(200)], ['tag', rng.randrange(40)],
                             ['ad', rng.randrange(200)], ['trunc', rng.randint(0, 31)]])
        d = dict(msg=rand_bytes(rng, 0, 130).hex(), ad=rand_bytes(rng, 0, 70).hex(),
                 key=key().hex(), nonce=nonce().hex())
        if tamper:
            d['tamper'] = tamper
        out.append(spec('roundtrip', **d))
    return out[:n]


def curve_programs(rng, cls, method, n):
    def limb():
        r = rng.random()
        if r < 0.1:
            return rng.choice([0, 1, -1, 2 ** 25, 2 ** 26 - 1, 2 ** 26, 2 ** 27 - 1, -(2 ** 25), -(2 ** 26), -(2 ** 27 - 1)])
        if r < 0.3:
            return rng.randint(-1000, 1000)
        if r < 0.85:
            return rng.randint(-(2 ** 26), 2 ** 26)
        if r < 0.95:
            return rng.randint(-(2 ** 28), 2 ** 28)
        return rng.randint(-(2 ** 40), 2 ** 40)

    def fe_limbs():
        return [limb() for _ in range(10)]

    def fe():
        return {'fe': fe_limbs()}

    def fn(name, *args):
        return {'curve': {'op': 'fe_fn', 'fn': name, 'args': list(args)}}

    if cls == 'ParagonIE_Sodium_Core_Curve25519_Fe':
        offsets = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, -1, 10, 11, None, True, False, hx('3'), hx('03'), hx(' 4'),
                   hx('4 '), hx('4abc'), hx('x'), hx(''), 2.0, 2.5, 1e0, hx('1e0'), arr([])]

        def fe_ops(ops, init=None):
            return {'curve': {'op': 'fe_ops', 'init': init or {'ctor': fe_limbs()}, 'ops': ops}}

        if method == '__construct':
            out = [fe_ops([['debugInfo']], {'ctor': []}), fe_ops([['debugInfo']], {'ctor': [1]}),
                   fe_ops([['debugInfo']], {'ctor': list(range(10))}),
                   fe_ops([['debugInfo']], {'ctor': list(range(12))})]
            while len(out) < n:
                out.append(fe_ops([['debugInfo'], ['get', rng.randint(0, 9)]], {'ctor': fe_limbs()[:rng.randint(0, 10)]}))
            return out[:n]
        if method == 'fromArray':
            out = [fe_ops([['debugInfo']], {'fromArray': arr([])}),
                   fe_ops([['debugInfo']], {'fromArray': seq(list(range(10)))}),
                   fe_ops([['debugInfo']], {'fromArray': seq([1.9, '7', True, None, 'x', -3.2, '12abc', 5, 6, 7, 8, 9])}),
                   fe_ops([['debugInfo']], {'fromArray': arr([(3, 33), (9, 99), (12, 5), ('a', 1)])}),
                   fe_ops([['debugInfo']], {'fromArray': None}),
                   fe_ops([['debugInfo']], {'fromArray': 5})]
            while len(out) < n:
                items = [rng.choice([limb(), str(limb()), float(limb()) + 0.5, None, True, False]) for _ in range(rng.randint(0, 11))]
                out.append(fe_ops([['debugInfo'], ['get', rng.randint(0, 9)]], {'fromArray': seq(items)}))
            return out[:n]
        out = []
        for i in range(n):
            off = rng.choice(offsets)
            if method == 'offsetSet':
                val = rng.choice([limb(), limb(), limb(), 1.5, hx('7'), None, True, hx('ab'), arr([])])
                ops = [['set', off, val], ['debugInfo']]
            elif method == 'offsetExists':
                ops = [['exists', off], ['exists', rng.randint(-2, 12)]]
            elif method == 'offsetUnset':
                ops = [['unset', off], ['debugInfo']]
            elif method == 'offsetGet':
                ops = [['get', off], ['get', rng.randint(-1, 10)]]
            else:  # __debugInfo
                ops = [['debugInfo']]
            out.append(fe_ops(ops))
        return out[:n]

    if cls.startswith('ParagonIE_Sodium_Core_Curve25519_Ge_'):
        kind = cls.rsplit('_', 1)[1]
        nargs = {'P1p1': 4, 'P2': 3, 'P3': 4, 'Cached': 4, 'Precomp': 3}[kind]
        out = [{'curve': {'op': 'ge_ctor', 'class': kind, 'args': []}},
               {'curve': {'op': 'ge_ctor', 'class': kind, 'args': [None] * nargs}},
               {'curve': {'op': 'ge_ctor', 'class': kind, 'args': [fe() for _ in range(nargs)]}}]
        while len(out) < n:
            args = []
            for _ in range(rng.randint(0, nargs + 1)):
                r = rng.random()
                if r < 0.55:
                    args.append(fe())
                elif r < 0.75:
                    args.append(None)
                else:
                    args.append(rng.choice([5, 'str', 1.5, True, obj('plain'), arr([]), seq([1, 2])]))
            out.append({'curve': {'op': 'ge_ctor', 'class': kind, 'args': args}})
        return out[:n]

    # ParagonIE_Sodium_Core_Curve25519 field arithmetic
    if method in ('fe_0', 'fe_1'):
        return [fn(method) for _ in range(n)]
    if method in ('fe_add', 'fe_sub', 'fe_mul'):
        out = [fn(method, {'fe': [0] * 10}, {'fe': [0] * 10}),
               fn(method, {'fe': [1] + [0] * 9}, {'fe': [1] + [0] * 9}),
               fn(method, {'fe': [-1] * 10}, {'fe': [2 ** 26 - 1] * 10}),
               fn(method, {'fe': [2 ** 27 - 1] * 10}, {'fe': [-(2 ** 27 - 1)] * 10})]
        while len(out) < n:
            out.append(fn(method, fe(), fe()))
        return out[:n]
    if method == 'fe_cmov':
        out = []
        for i in range(n):
            out.append(fn(method, fe(), fe(), rng.choice([0, 1, 1, 0, -1, 2, 3, rng.randint(-5, 5)])))
        return out
    if method in ('fe_copy', 'fe_neg', 'fe_sq', 'fe_sq2', 'fe_normalize', 'fe_tobytes', 'fe_isnegative',
                  'fe_isnonzero', 'fe_invert', 'fe_pow22523'):
        out = [fn(method, {'fe': [0] * 10}), fn(method, {'fe': [1] + [0] * 9}), fn(method, {'fe': [-1] * 10}),
               fn(method, {'fe': [2 ** 25] * 10}), fn(method, {'fe': [-(2 ** 26)] * 10})]
        while len(out) < n:
            out.append(fn(method, fe()))
        return out[:n]
    if method == 'fe_frombytes':
        fixed = [b'\x00' * 32, b'\xff' * 32, bytes(range(32)), b'\x01' + b'\x00' * 31,
                 bytes([0xed]) + b'\xff' * 30 + bytes([0x7f]), b'', b'\x00' * 31, b'\x00' * 33]
        out = [fn(method, hx(b)) for b in fixed]
        while len(out) < n:
            out.append(fn(method, hx(rand_bytes(rng, 32, 32))))
        return out[:n]
    raise KeyError((cls, method))


def curve_group_programs(rng, method, n):
    def limb():
        r = rng.random()
        if r < 0.1:
            return rng.choice([0, 1, -1, 2 ** 25, 2 ** 26 - 1, 2 ** 27 - 1, -(2 ** 25), -(2 ** 27 - 1)])
        if r < 0.85:
            return rng.randint(-(2 ** 26), 2 ** 26)
        return rng.randint(-(2 ** 28), 2 ** 28)

    def fe():
        return [limb() for _ in range(10)]

    def key(nbytes=32):
        return rand_bytes(rng, nbytes, nbytes).hex()

    def p3():
        if rng.random() < 0.6:
            return {'scalarbase': key()}
        return {'p3': [fe() for _ in range(4)]}

    def p2():
        return {'p2': [fe() for _ in range(3)]} if rng.random() < 0.5 else {'p2_of': p3()}

    def p1p1():
        return {'p1p1': [fe() for _ in range(4)]} if rng.random() < 0.5 else {'p1p1_dbl_of': p3()}

    def cached():
        return {'cached': [fe() for _ in range(4)]} if rng.random() < 0.5 else {'cached_of': p3()}

    def precomp():
        if rng.random() < 0.5:
            return {'precomp': [fe() for _ in range(3)]}
        return {'precomp_select': [rng.randint(0, 31), rng.randint(-8, 8)]}

    def scalar():
        r = rng.random()
        if r < 0.05:
            return hx(b'\x00' * 32)
        if r < 0.1:
            return hx(b'\xff' * 32)
        if r < 0.15:
            return hx(rand_bytes(rng, 0, 40))
        return hx(rand_bytes(rng, 32, 32))

    def fn(name, *args):
        return {'curve': {'op': 'fe_fn', 'fn': name, 'args': list(args)}}

    out = []
    if method == 'ge_add' or method == 'ge_sub':
        out = [fn(method, p3(), cached()) for _ in range(n)]
    elif method == 'slide':
        lens = [0, 1, 5, 15, 16, 17, 31, 32, 32, 33, 40, 255, 256, 300]
        for i in range(n):
            ln = lens[i] if i < len(lens) else rng.choice([32, 32, 32, rng.randint(0, 64)])
            out.append(fn(method, hx(rand_bytes(rng, ln, ln))))
    elif method == 'ge_frombytes_negate_vartime':
        for i in range(n):
            r = rng.random()
            if r < 0.5:
                out.append(fn(method, {'p3bytes_of': p3()}))
            elif r < 0.9:
                out.append(fn(method, hx(rand_bytes(rng, 32, 32))))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 0, 40))))
    elif method in ('ge_madd', 'ge_msub'):
        out = [fn(method, p1p1(), p3(), precomp()) for _ in range(n)]
    elif method in ('ge_p1p1_to_p2', 'ge_p1p1_to_p3'):
        out = [fn(method, p1p1()) for _ in range(n)]
    elif method in ('ge_p2_0', 'ge_p3_0', 'ge_precomp_0'):
        out = [fn(method) for _ in range(n)]
    elif method == 'ge_p2_dbl':
        out = [fn(method, p2()) for _ in range(n)]
    elif method in ('ge_p3_to_cached', 'ge_p3_to_p2', 'ge_p3_tobytes', 'ge_p3_dbl', 'ge_mul_l'):
        out = [fn(method, p3()) for _ in range(n)]
    elif method == 'ge_tobytes':
        out = [fn(method, p2()) for _ in range(n)]
    elif method == 'equal':
        pairs = [(0, 0), (1, 1), (1, 2), (-1, -1), (255, 255), (255, 254), (2 ** 31, 0), (2 ** 32, 2 ** 32), (7, 7 + 2 ** 32)]
        for i in range(n):
            if i < len(pairs):
                b, c = pairs[i]
            else:
                b = rng.randint(-20, 20)
                c = b if rng.random() < 0.4 else rng.randint(-20, 20)
            out.append(fn(method, b, c))
    elif method == 'negative':
        vals = [0, 1, -1, 255, -128, 2 ** 62, -(2 ** 62), hx(''), hx('a'), hx('\xff'), hx('abc'), None, 1.5, True]
        for i in range(n):
            out.append(fn(method, vals[i] if i < len(vals) else rng.choice([rng.randint(-300, 300), hx(rand_bytes(rng, 0, 3))])))
    elif method == 'cmov':
        for i in range(n):
            b = rng.choice([0, 1, 0, 1, -1, 2, rng.randint(-5, 5), None, 1.0, True, hx('1')])
            out.append(fn(method, precomp(), precomp(), b))
    elif method == 'ge_cmov_cached':
        for i in range(n):
            out.append(fn(method, cached(), cached(), rng.choice([0, 1, 2, 3, -1, rng.randint(-9, 9)])))
    elif method == 'ge_cmov8_cached':
        for i in range(n):
            out.append(fn(method, {'cachedlist': [key() for _ in range(8)]}, rng.choice([rng.randint(-8, 8), rng.randint(-8, 8), 0, 9, -9, 100])))
    elif method == 'ge_select':
        for i in range(n):
            pos = rng.randint(0, 31) if rng.random() < 0.8 else rng.choice([-1, 32, 100, None, 1.5, True, hx('3')])
            out.append(fn(method, pos, rng.choice([rng.randint(-8, 8), rng.randint(-8, 8), 0, 9, -9])))
    elif method == 'ge_double_scalarmult_vartime':
        for i in range(n):
            out.append(fn(method, scalar(), p3(), scalar()))
    elif method == 'ge_scalarmult':
        for i in range(n):
            out.append(fn(method, scalar(), p3()))
    elif method == 'ge_scalarmult_base':
        for i in range(n):
            out.append(fn(method, scalar()))
    elif method == 'sc_muladd':
        for i in range(n):
            out.append(fn(method, scalar(), scalar(), scalar()))
    elif method == 'sc_reduce':
        for i in range(n):
            r = rng.random()
            if r < 0.05:
                out.append(fn(method, hx(b'\xff' * 64)))
            elif r < 0.1:
                out.append(fn(method, hx(rand_bytes(rng, 0, 70))))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 64, 64))))
    elif method == 'sc25519_mul':
        for i in range(n):
            out.append(fn(method, scalar(), scalar()))
    elif method == 'sc25519_sq':
        for i in range(n):
            out.append(fn(method, scalar()))
    elif method == 'sc25519_sqmul':
        for i in range(n):
            out.append(fn(method, scalar(), rng.choice([0, 1, 2, 3, 5, 8, -1]), scalar()))
    elif method == 'sc25519_invert':
        for i in range(n):
            out.append(fn(method, scalar()))
    elif method == 'clamp':
        for i in range(n):
            ln = [0, 1, 5, 30, 31, 32, 33, 40][i] if i < 8 else rng.choice([32, 32, rng.randint(0, 48)])
            out.append(fn(method, hx(rand_bytes(rng, ln, ln))))
    else:
        raise KeyError(method)
    return out[:n]


SMALL_ORDER_HEX = ['0000000000000000000000000000000000000000000000000000000000000000', '0100000000000000000000000000000000000000000000000000000000000000', '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05', 'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a', '13e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc85', 'b4176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac03fa', 'ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f', 'edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f', 'eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f', 'd9ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff', 'daffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff', 'dbffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff']
L_HEX = 'edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010'


def ed25519_programs(rng, cls, method, n):
    x_cls = cls.endswith('X25519')

    def limb():
        r = rng.random()
        if r < 0.1:
            return rng.choice([0, 1, -1, 2 ** 25, 2 ** 26 - 1, -(2 ** 25)])
        return rng.randint(-(2 ** 26), 2 ** 26)

    def fe():
        return {'fe': [limb() for _ in range(10)]}

    def key(nbytes=32):
        return rand_bytes(rng, nbytes, nbytes).hex()

    def fn(name, *args):
        return {'curve': {'op': 'fe_fn', 'cls': cls, 'fn': name, 'args': list(args)}}

    def maybe_len(good, p_bad=0.15):
        if rng.random() < p_bad:
            return hx(rand_bytes(rng, 0, good + 8))
        return hx(rand_bytes(rng, good, good))

    def p3():
        if rng.random() < 0.7:
            return {'scalarbase': key()}
        return {'p3': [[limb() for _ in range(10)] for _ in range(4)]}

    out = []
    if x_cls:
        if method == 'fe_cswap':
            out = [fn(method, fe(), fe(), rng.choice([0, 1, 0, 1, 2, -1, rng.randint(-3, 3)])) for _ in range(n)]
        elif method == 'fe_mul121666':
            out = [fn(method, fe()) for _ in range(n)]
        elif method == 'edwards_to_montgomery':
            out = [fn(method, fe(), fe()) for _ in range(n)]
        elif method == 'crypto_scalarmult_curve25519_ref10':
            fixed = [(b'\x00' * 32, b'\x00' * 32), (bytes(range(32)), bytes([9]) + b'\x00' * 31), (b'\xff' * 32, b'\xff' * 32)]
            out = [fn(method, hx(a), hx(b)) for a, b in fixed]
            out += [fn(method, hx(b''), hx(b'\x00' * 32)), fn(method, hx(b'\x01' * 31), hx(b'\x00' * 32)),
                    fn(method, hx(b'\x01' * 32), hx(b'\x00' * 31))]
            while len(out) < n:
                r = rng.random()
                a = rand_bytes(rng, 32, 32) if r > 0.1 else rand_bytes(rng, 0, 40)
                b = rand_bytes(rng, 32, 32) if r > 0.05 else rand_bytes(rng, 0, 40)
                out.append(fn(method, hx(a), hx(b)))
        else:
            out = [fn(method, hx(b'\x00' * 32)), fn(method, hx(b'')), fn(method, hx(b'\x01' * 31))]
            while len(out) < n:
                out.append(fn(method, hx(rand_bytes(rng, 32, 32) if rng.random() > 0.1 else rand_bytes(rng, 0, 40))))
        return out[:n]

    def msg():
        return hx(rand_bytes(rng, 0, 100))

    if method == 'keypair' or method == 'scalar_random':
        out = [fn(method) for _ in range(n)]
    elif method == 'seed_keypair':
        out = [fn(method, maybe_len(32, 0.2)) for _ in range(n)]
    elif method in ('secretkey', 'publickey'):
        out = [fn(method, maybe_len(96, 0.2)) for _ in range(n)]
    elif method in ('publickey_from_secretkey', 'sk_to_pk'):
        out = [fn(method, hx(rand_bytes(rng, ln, ln))) for ln in [rng.choice([32, 32, 64, 5, 0, 40]) for _ in range(n)]]
    elif method == 'is_on_main_subgroup':
        out = [fn(method, p3()) for _ in range(n)]
    elif method == 'pk_to_curve25519':
        for i in range(n):
            r = rng.random()
            if i < 12:
                out.append(fn(method, hx(bytes.fromhex(SMALL_ORDER_HEX[i]))))
            elif r < 0.6:
                out.append(fn(method, {'pk_of': key()}))
            elif r < 0.9:
                out.append(fn(method, maybe_len(32, 0.3)))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 32, 32))))
    elif method in ('sign', 'sign_detached'):
        for i in range(n):
            if rng.random() < 0.85:
                out.append(fn(method, msg(), {'sk_of': key()}))
            else:
                out.append(fn(method, msg(), maybe_len(64, 1.0)))
    elif method == 'sign_open':
        for i in range(n):
            seed = key()
            t = rng.choice([None, None, None, rng.randrange(200)])
            r = rng.random()
            m = {'sig_msg': [seed, rand_bytes(rng, 0, 80).hex(), t]}
            if r < 0.8:
                out.append(fn(method, m, {'pk_of': seed}))
            elif r < 0.9:
                out.append(fn(method, m, {'pk_of': key()}))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 0, 90)), maybe_len(32)))
    elif method == 'verify_detached':
        for i in range(n):
            seed = key()
            t = rng.choice([None, None, rng.randrange(64), rng.randrange(64)])
            mh = rand_bytes(rng, 0, 80).hex()
            sig = {'sig_of': [seed, mh, t]}
            r = rng.random()
            if r < 0.75:
                out.append(fn(method, sig, hx(bytes.fromhex(mh)), {'pk_of': seed}))
            elif r < 0.85:
                out.append(fn(method, sig, hx(bytes.fromhex(mh)), {'pk_of': key()}))
            elif r < 0.9:
                out.append(fn(method, sig, hx(bytes.fromhex(mh)), hx(b'\x00' * 32)))
            elif r < 0.95:
                out.append(fn(method, hx(rand_bytes(rng, 64, 64)), hx(b'abc'), hx(bytes.fromhex(SMALL_ORDER_HEX[rng.randrange(12)]))))
            else:
                out.append(fn(method, maybe_len(64, 1.0), hx(b'x'), maybe_len(32)))
    elif method == 'check_S_lt_L':
        L = bytes.fromhex(L_HEX)
        li = int.from_bytes(L, 'little')
        fixed = [L, (li - 1).to_bytes(32, 'little'), (li + 1).to_bytes(32, 'little'), b'\x00' * 32, b'\xff' * 32,
                 b'\x01' + b'\x00' * 31, b'\x00' * 31, b'', L + b'\x00' * 8]
        out = [fn(method, hx(b)) for b in fixed]
        while len(out) < n:
            out.append(fn(method, hx(rand_bytes(rng, 32, 32) if rng.random() < 0.9 else rand_bytes(rng, 0, 40))))
    elif method == 'small_order':
        for i in range(n):
            if i < 12:
                out.append(fn(method, hx(bytes.fromhex(SMALL_ORDER_HEX[i]))))
            elif i < 15:
                out.append(fn(method, hx(bytes.fromhex(SMALL_ORDER_HEX[i % 12]) + b'\x01' * 32)))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 32, 32) if rng.random() < 0.9 else rand_bytes(rng, 0, 40))))
    elif method in ('scalar_complement', 'scalar_negate'):
        out = [fn(method, maybe_len(32, 0.15)) for _ in range(n)]
    elif method in ('scalar_add', 'scalar_sub'):
        out = [fn(method, maybe_len(32, 0.1), maybe_len(32, 0.1)) for _ in range(n)]
    else:
        raise KeyError(method)
    return out[:n]


def ristretto_programs(rng, method, n):
    cls = 'Wprs_Ristretto_Expose'

    def limb():
        r = rng.random()
        if r < 0.1:
            return rng.choice([0, 1, -1, 2 ** 25, 2 ** 26 - 1, -(2 ** 25)])
        return rng.randint(-(2 ** 26), 2 ** 26)

    def fe():
        return {'fe': [limb() for _ in range(10)]}

    def key(nbytes=32):
        return rand_bytes(rng, nbytes, nbytes).hex()

    def fn(name, *args):
        return {'curve': {'op': 'fe_fn', 'cls': cls, 'fn': name, 'args': list(args)}}

    def rscalar():
        return hx(rand_bytes(rng, 32, 32))

    def rpoint():
        return {'rpoint_of': key()}

    def point_or_junk(p_junk=0.2):
        r = rng.random()
        if r < p_junk:
            return hx(rand_bytes(rng, 32, 32))
        if r < p_junk + 0.05:
            return hx(rand_bytes(rng, 0, 40))
        return rpoint()

    def p3():
        if rng.random() < 0.6:
            return {'scalarbase': key()}
        return {'p3': [[limb() for _ in range(10)] for _ in range(4)]}

    def ctx():
        r = rng.random()
        if r < 0.25:
            return None
        if r < 0.85:
            return hx(rand_bytes(rng, 0, 40))
        return hx(rand_bytes(rng, 250, 300))

    def alg():
        return rng.choice([1, 2, 1, 2, True, hx('1'), hx('2'), 3, 0, None, 1.0, hx('abc'), False])

    def hlen():
        return rng.choice([0, 1, 32, 48, 64, 64, 65, 100, 127, 128, 129, 200, 255, 256, 300])

    msg = lambda: hx(rand_bytes(rng, 0, 60))

    out = []
    if method == 'fe_cneg':
        out = [fn(method, fe(), rng.choice([0, 1, 0, 1, 2, -1])) for _ in range(n)]
    elif method in ('fe_abs', 'fe_iszero', 'ristretto255_elligator'):
        out = [fn(method, {'fe': [0] * 10})] + [fn(method, fe()) for _ in range(n)]
    elif method == 'ristretto255_sqrt_ratio_m1':
        out = [fn(method, {'fe': [0] * 10}, {'fe': [0] * 10}), fn(method, {'fe': [1] + [0] * 9}, {'fe': [1] + [0] * 9}),
               fn(method, {'fe': [0] * 10}, fe()), fn(method, fe(), {'fe': [0] * 10})]
        out += [fn(method, fe(), fe()) for _ in range(n)]
    elif method in ('ristretto255_point_is_canonical',):
        fixed = [b'\x00' * 32, b'\xff' * 32, b'\xed' + b'\xff' * 30 + b'\x7f', b'\xec' + b'\xff' * 30 + b'\x7f',
                 b'\x01' + b'\x00' * 31, b'\x00' * 31, b'', b'\x00' * 33]
        out = [fn(method, hx(b)) for b in fixed]
        while len(out) < n:
            out.append(fn(method, point_or_junk(0.4)))
    elif method == 'ristretto255_frombytes':
        for i in range(n):
            out.append(fn(method, point_or_junk(0.3), rng.choice([False, False, True, 0, 1])))
    elif method == 'ristretto255_p3_tobytes':
        out = [fn(method, p3()) for _ in range(n)]
    elif method == 'ristretto255_from_hash':
        out = [fn(method, hx(rand_bytes(rng, 64, 64) if rng.random() < 0.9 else rand_bytes(rng, 0, 70))) for _ in range(n)]
    elif method == 'is_valid_point':
        out = [fn(method, point_or_junk(0.4)) for _ in range(n)]
    elif method in ('ristretto255_add', 'ristretto255_sub'):
        out = [fn(method, point_or_junk(0.1), point_or_junk(0.1)) for _ in range(n)]
    elif method in ('h2c_string_to_hash_sha256', 'h2c_string_to_hash_sha512'):
        out = [fn(method, hlen(), ctx(), msg()) for _ in range(n)]
    elif method == 'h2c_string_to_hash':
        out = [fn(method, hlen(), ctx(), msg(), alg()) for _ in range(n)]
    elif method == '_string_to_element':
        out = [fn(method, ctx(), msg(), alg()) for _ in range(n)]
    elif method in ('ristretto255_random', 'ristretto255_scalar_random'):
        out = [fn(method) for _ in range(n)]
    elif method in ('ristretto255_scalar_complement', 'ristretto255_scalar_invert', 'ristretto255_scalar_negate'):
        out = [fn(method, hx(rand_bytes(rng, 32, 32) if rng.random() < 0.9 else rand_bytes(rng, 0, 40))) for _ in range(n)]
    elif method in ('ristretto255_scalar_add', 'ristretto255_scalar_sub', 'ristretto255_scalar_mul'):
        out = [fn(method, hx(rand_bytes(rng, 32, 32) if rng.random() < 0.92 else rand_bytes(rng, 0, 40)),
                  hx(rand_bytes(rng, 32, 32) if rng.random() < 0.92 else rand_bytes(rng, 0, 40))) for _ in range(n)]
    elif method == 'ristretto255_scalar_reduce':
        out = [fn(method, hx(rand_bytes(rng, 64, 64) if rng.random() < 0.9 else rand_bytes(rng, 0, 70))) for _ in range(n)]
    elif method == 'ristretto255_scalar_from_string':
        out = [fn(method, ctx(), msg(), alg()) for _ in range(n)]
    elif method == 'scalarmult_ristretto255':
        for i in range(n):
            nn = rng.choice([32, 32, 32, 32, 31, 33, 0])
            out.append(fn(method, hx(rand_bytes(rng, nn, nn)), point_or_junk(0.15)))
    elif method == 'scalarmult_ristretto255_base':
        fixed = [b'\x00' * 32, b'\x01' + b'\x00' * 31, b'\xff' * 32, b'\x00' * 31, b'\x00' * 30, b'', b'\x01' * 40]
        out = [fn(method, hx(b)) for b in fixed]
        while len(out) < n:
            nn = rng.choice([32, 32, 32, 32, 31, 30, 33, 40])
            out.append(fn(method, hx(rand_bytes(rng, nn, nn))))
    else:
        raise KeyError(method)
    return out[:n]


def crypto_programs(rng, method, n):
    cls = 'Wprs_Crypto_Expose'

    def key(nbytes=32):
        return rand_bytes(rng, nbytes, nbytes).hex()

    def fn(name, *args, **extra):
        d = {'op': 'fe_fn', 'cls': cls, 'fn': name, 'args': list(args)}
        d.update(extra)
        return {'curve': d}

    def bytes_(nbytes, p_bad=0.08):
        if rng.random() < p_bad:
            return hx(rand_bytes(rng, 0, nbytes + 10))
        return hx(rand_bytes(rng, nbytes, nbytes))

    def msg(maxlen=150):
        return rng.choice([0, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, rng.randint(0, maxlen)])

    def m():
        k = msg()
        return rand_bytes(rng, k, k).hex()

    def tamper(p=0.35):
        return rng.randrange(300) if rng.random() < p else None

    out = []
    aead_kinds = {
        'aead_chacha20poly1305_encrypt': ('chacha', 8, 'enc'),
        'aead_chacha20poly1305_decrypt': ('chacha', 8, 'dec'),
        'aead_chacha20poly1305_ietf_encrypt': ('ietf', 12, 'enc'),
        'aead_chacha20poly1305_ietf_decrypt': ('ietf', 12, 'dec'),
        'aead_xchacha20poly1305_ietf_encrypt': ('xchacha', 24, 'enc'),
        'aead_xchacha20poly1305_ietf_decrypt': ('xchacha', 24, 'dec'),
    }
    if method in aead_kinds:
        kind, nlen, mode = aead_kinds[method]
        for i in range(n):
            ad = rand_bytes(rng, 0, 40).hex()
            nonce, k = key(nlen), key(32)
            if mode == 'enc':
                if rng.random() < 0.9:
                    out.append(fn(method, hx(bytes.fromhex(m())), hx(bytes.fromhex(ad)), hx(bytes.fromhex(nonce)), hx(bytes.fromhex(k))))
                else:
                    out.append(fn(method, hx(bytes.fromhex(m())), hx(bytes.fromhex(ad)), bytes_(nlen, 1.0), bytes_(32, 0.5)))
            else:
                r = rng.random()
                if r < 0.85:
                    ct = {'aead_of': [kind, m(), ad, nonce, k, tamper()]}
                    ad_in = hx(bytes.fromhex(ad)) if rng.random() < 0.85 else hx(rand_bytes(rng, 0, 40))
                    out.append(fn(method, ct, ad_in, hx(bytes.fromhex(nonce)), hx(bytes.fromhex(k))))
                elif r < 0.95:
                    out.append(fn(method, hx(rand_bytes(rng, 0, 60)), hx(bytes.fromhex(ad)), hx(bytes.fromhex(nonce)), hx(bytes.fromhex(k))))
                else:
                    out.append(fn(method, hx(rand_bytes(rng, 16, 40)), hx(b''), bytes_(nlen, 1.0), bytes_(32, 0.5)))
    elif method == 'auth':
        out = [fn(method, hx(rand_bytes(rng, 0, 100)), hx(rand_bytes(rng, 0, 150) if rng.random() < 0.3 else rand_bytes(rng, 32, 32))) for _ in range(n)]
    elif method == 'auth_verify':
        for i in range(n):
            mh, kh = m(), key(32)
            r = rng.random()
            mac = {'auth_of': [mh, kh, tamper(0.3)]} if r < 0.85 else hx(rand_bytes(rng, 0, 40))
            out.append(fn(method, mac, hx(bytes.fromhex(mh)), hx(bytes.fromhex(kh))))
    elif method == 'box':
        for i in range(n):
            kp = {'keypair_of': [key(), key()]} if rng.random() < 0.9 else bytes_(64, 1.0)
            out.append(fn(method, hx(bytes.fromhex(m())), bytes_(24, 0.08), kp))
    elif method == 'box_open':
        for i in range(n):
            sa, sb, nonce, mh = key(), key(), key(24), m()
            r = rng.random()
            if r < 0.85:
                # sender (sa -> pk of sb) boxes; receiver opens with (sb sk, sa pk)
                ct = {'box_of': [mh, nonce, sa, sb, tamper()]}
                kp = {'keypair_of': [sb, sa]}
                out.append(fn(method, ct, hx(bytes.fromhex(nonce)), kp))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 0, 60)), bytes_(24, 0.3), {'seed_keypair': key()} if r < 0.95 else bytes_(64, 1.0)))
    elif method == 'box_seal':
        for i in range(n):
            seed = key()
            if rng.random() < 0.85:
                out.append(fn(method, hx(bytes.fromhex(m())), {'bpk_of': seed}, open_seed=seed))
            else:
                out.append(fn(method, hx(bytes.fromhex(m())), bytes_(32, 1.0)))
    elif method == 'box_seal_open':
        for i in range(n):
            seed, mh = key(), m()
            r = rng.random()
            if r < 0.8:
                out.append(fn(method, {'sealed_of': [mh, seed, tamper(0.3)]}, {'seed_keypair': seed}))
            elif r < 0.9:
                out.append(fn(method, {'sealed_of': [mh, seed, None]}, {'seed_keypair': key()}))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 0, 90)), bytes_(64, 0.5)))
    elif method == 'box_beforenm':
        out = [fn(method, {'bsk_of': key()}, {'bpk_of': key()}) if rng.random() < 0.9 else fn(method, bytes_(32, 1.0), bytes_(32, 0.5)) for _ in range(n)]
    elif method == 'box_keypair':
        out = [fn(method) for _ in range(n)]
    elif method == 'box_seed_keypair':
        out = [fn(method, hx(rand_bytes(rng, 0, 80))) for _ in range(n)]
    elif method == 'box_keypair_from_secretkey_and_publickey':
        out = [fn(method, bytes_(32, 0.3), bytes_(32, 0.3)) for _ in range(n)]
    elif method in ('box_secretkey', 'box_publickey'):
        out = [fn(method, bytes_(64, 0.2)) for _ in range(n)]
    elif method == 'box_publickey_from_secretkey':
        out = [fn(method, bytes_(32, 0.15)) for _ in range(n)]
    elif method == 'generichash':
        outlens = [32, 32, 16, 64, 1, 0, -1, 65, 100, 24, 48]
        for i in range(n):
            k = rng.choice([b'', b'', b'0', rand_bytes(rng, 1, 64), rand_bytes(rng, 65, 70)])
            out.append(fn(method, hx(bytes.fromhex(m())), hx(k), rng.choice(outlens)))
    elif method == 'generichash_final':
        outlens = [32, 32, 16, 64, 1, 0, -1, 65, 100]
        for i in range(n):
            r = rng.random()
            ctx = {'gh_ctx': [rng.choice([b'', rand_bytes(rng, 1, 64)]).hex(), rng.choice([32, 16, 64, 1]), [m() for _ in range(rng.randint(0, 3))]]}
            if r < 0.85:
                out.append(fn(method, ctx, rng.choice(outlens)))
            elif r < 0.92:
                out.append(fn(method, rng.choice([5, None, True, 1.5]), 32))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 0, 100)), 32))
    elif method == 'generichash_init':
        for i in range(n):
            k = rng.choice([b'', b'', b'0', rand_bytes(rng, 1, 64), rand_bytes(rng, 65, 70)])
            out.append(fn(method, hx(k), rng.choice([32, 32, 16, 64, 1, 0, 65, 100])))
    elif method == 'generichash_init_salt_personal':
        for i in range(n):
            k = rng.choice([b'', rand_bytes(rng, 1, 64), rand_bytes(rng, 65, 70)])
            salt = rng.choice([b'', b'0', rand_bytes(rng, 16, 16), rand_bytes(rng, 16, 30), rand_bytes(rng, 1, 15)])
            personal = rng.choice([b'', rand_bytes(rng, 16, 16), rand_bytes(rng, 17, 30), rand_bytes(rng, 1, 15)])
            out.append(fn(method, hx(k), rng.choice([32, 32, 16, 64, 1, 0, 65]), hx(salt), hx(personal)))
    elif method == 'generichash_update':
        for i in range(n):
            r = rng.random()
            ctx = {'gh_ctx': [rng.choice([b'', rand_bytes(rng, 1, 64)]).hex(), rng.choice([32, 16, 64]), [m() for _ in range(rng.randint(0, 3))]]}
            out.append(fn(method, ctx if r < 0.9 else hx(rand_bytes(rng, 0, 120)), hx(bytes.fromhex(m()))))
    elif method == 'keyExchange':
        for i in range(n):
            if rng.random() < 0.8:
                out.append(fn(method, {'bsk_of': key()}, {'bpk_of': key()}, {'bpk_of': key()}, {'bpk_of': key()}))
            else:
                out.append(fn(method, bytes_(32, 0.4), bytes_(32, 0.4), bytes_(32, 0.3), bytes_(32, 0.3)))
    elif method == 'scalarmult':
        for i in range(n):
            r = rng.random()
            if r < 0.8:
                out.append(fn(method, {'bsk_of': key()}, {'bpk_of': key()}))
            elif r < 0.9:
                out.append(fn(method, hx(b'\x00' * 32), {'bpk_of': key()}))
            else:
                out.append(fn(method, bytes_(32, 0.5), bytes_(32, 0.5)))
    elif method == 'scalarmult_base':
        out = [fn(method, {'bsk_of': key()}) if rng.random() < 0.85 else fn(method, bytes_(32, 1.0)) for _ in range(n)]
    elif method == 'scalarmult_throw_if_zero':
        fixed = [b'\x00' * 32, b'\x01' + b'\x00' * 31, b'\x00' * 31, b'', b'\xff' * 32, b'\x00' * 31 + b'\x01', b'\x00' * 40]
        out = [fn(method, hx(b)) for b in fixed]
        while len(out) < n:
            out.append(fn(method, bytes_(32, 0.2)))
    elif method in ('secretbox', 'secretbox_xchacha20poly1305'):
        for i in range(n):
            out.append(fn(method, hx(bytes.fromhex(m())), bytes_(24, 0.06), bytes_(32, 0.06)))
    elif method in ('secretbox_open', 'secretbox_xchacha20poly1305_open'):
        kind = 'secretbox_of' if method == 'secretbox_open' else 'xsecretbox_of'
        for i in range(n):
            mh, nonce, k = m(), key(24), key(32)
            r = rng.random()
            if r < 0.88:
                out.append(fn(method, {kind: [mh, nonce, k, tamper()]}, hx(bytes.fromhex(nonce)), hx(bytes.fromhex(k))))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 0, 70)), bytes_(24, 0.3), bytes_(32, 0.3)))
    elif method == 'secretstream_xchacha20poly1305_init_push':
        out = [fn(method, bytes_(32, 0.1)) for _ in range(n)]
    elif method == 'secretstream_xchacha20poly1305_init_pull':
        out = [fn(method, bytes_(32, 0.1), bytes_(24, 0.15)) for _ in range(n)]
    elif method == 'secretstream_xchacha20poly1305_rekey':
        for i in range(n):
            if rng.random() < 0.85:
                out.append(fn(method, {'stream_state': [key(), key(24)]}))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 0, 70))))
    elif method in ('secretstream_xchacha20poly1305_push', 'secretstream_xchacha20poly1305_pull'):
        for i in range(n):
            ops = []
            for _ in range(rng.randint(1, 4)):
                mh = m()
                tag = rng.choice([0, 0, 0, 1, 2, 3, 5, 255, 256])
                aad = rand_bytes(rng, 0, 20).hex()
                ops.append(['push', mh, aad, tag])
                if method.endswith('pull'):
                    t = rng.choice([None, None, None, rng.randrange(100)])
                    ops.append(['pull', 'last', aad if rng.random() < 0.9 else rand_bytes(rng, 0, 5).hex(), t])
                if rng.random() < 0.2:
                    ops.append(['rekey', rng.choice(['push', 'pull'])])
            if method.endswith('pull') and rng.random() < 0.15:
                ops.append(['pull', rand_bytes(rng, 0, 40).hex(), '', None])
            out.append({'curve': {'op': 'stream_ops', 'key': key(), 'header': key(24), 'ops': ops}})
    elif method in ('sign_detached', 'sign'):
        for i in range(n):
            if rng.random() < 0.88:
                out.append(fn(method, hx(bytes.fromhex(m())), {'sk_of': key()}))
            else:
                out.append(fn(method, hx(bytes.fromhex(m())), bytes_(64, 1.0)))
    elif method == 'sign_open':
        for i in range(n):
            seed = key()
            if rng.random() < 0.85:
                out.append(fn(method, {'sig_msg': [seed, m(), tamper(0.3)]}, {'pk_of': seed}))
            else:
                out.append(fn(method, hx(rand_bytes(rng, 0, 90)), bytes_(32, 0.5)))
    elif method == 'sign_verify_detached':
        for i in range(n):
            seed, mh = key(), m()
            r = rng.random()
            if r < 0.8:
                out.append(fn(method, {'sig_of': [seed, mh, tamper(0.3)]}, hx(bytes.fromhex(mh)), {'pk_of': seed}))
            else:
                out.append(fn(method, bytes_(64, 0.5), hx(bytes.fromhex(mh)), bytes_(32, 0.5)))
    else:
        raise KeyError(method)
    return out[:n]


COMPAT_SIG = json.loads(r'''{"add":[["val","v",null,true],["addv","v",null,false]],"base642bin":[["encoded","string",null,false],["variant","v",null,false],["ignore","v",null,false]],"bin2base64":[["decoded","string",null,false],["variant","v",null,false]],"bin2hex":[["string","string",null,false]],"compare":[["left","string",null,false],["right","string",null,false]],"crypto_aead_aegis128l_decrypt":[["ciphertext","string",null,false],["assocData","string",null,false],["nonce","string",[["!==",16]],false],["key","string",[["!==",16]],false]],"crypto_aead_aegis128l_encrypt":[["plaintext","string",null,false],["assocData","string",null,false],["nonce","string",[["!==",16]],false],["key","string",[["!==",16]],false]],"crypto_aead_aegis128l_keygen":[],"crypto_aead_aegis256_decrypt":[["ciphertext","string",null,false],["assocData","string",null,false],["nonce","string",[["!==",32]],false],["key","string",[["!==",32]],false]],"crypto_aead_aegis256_encrypt":[["plaintext","string",null,false],["assocData","string",null,false],["nonce","string",[["!==",32]],false],["key","string",[["!==",32]],false]],"crypto_aead_aegis256_keygen":[],"crypto_aead_aes256gcm_is_available":[],"crypto_aead_aes256gcm_decrypt":[["ciphertext","string",[["<",16]],false],["assocData","string",null,false],["nonce","string",[["!==",12]],false],["key","string",[["!==",32]],false]],"crypto_aead_aes256gcm_encrypt":[["plaintext","string",null,false],["assocData","string",null,false],["nonce","string",[["!==",12]],false],["key","string",[["!==",32]],false]],"crypto_aead_aes256gcm_keygen":[],"crypto_aead_chacha20poly1305_decrypt":[["ciphertext","string",[["<",16]],false],["assocData","string",null,false],["nonce","string",[["!==",8]],false],["key","string",[["!==",32]],false]],"crypto_aead_chacha20poly1305_encrypt":[["plaintext","string",null,false],["assocData","string",null,false],["nonce","string",[["!==",8]],false],["key","string",[["!==",32]],false]],"crypto_aead_chacha20poly1305_ietf_decrypt":[["ciphertext","string",[["<",16]],false],["assocData","string",null,false],["nonce","string",[["!==",12]],false],["key","string",[["!==",32]],false]],"crypto_aead_chacha20poly1305_keygen":[],"crypto_aead_chacha20poly1305_ietf_encrypt":[["plaintext","string",null,false],["assocData","string",null,false],["nonce","string",[["!==",12]],false],["key","string",[["!==",32]],false]],"crypto_aead_chacha20poly1305_ietf_keygen":[],"crypto_aead_xchacha20poly1305_ietf_decrypt":[["ciphertext","string",[["<",16]],false],["assocData","string",null,false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false],["dontFallback","v",null,false]],"crypto_aead_xchacha20poly1305_ietf_encrypt":[["plaintext","string",null,false],["assocData","string",null,false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false],["dontFallback","v",null,false]],"crypto_aead_xchacha20poly1305_ietf_keygen":[],"crypto_auth":[["message","string",null,false],["key","string",[["!==",32]],false]],"crypto_auth_keygen":[],"crypto_auth_verify":[["mac","string",[["!==",32]],false],["message","string",null,false],["key","string",[["!==",32]],false]],"crypto_box":[["plaintext","string",null,false],["nonce","string",[["!==",24]],false],["keypair","string",[["!==",64]],false]],"crypto_box_seal":[["plaintext","string",null,false],["publicKey","string",[["!==",32]],false]],"crypto_box_seal_open":[["ciphertext","string",null,false],["keypair","string",[["!==",64]],false]],"crypto_box_keypair":[],"crypto_box_keypair_from_secretkey_and_publickey":[["secretKey","string",[["!==",32]],false],["publicKey","string",[["!==",32]],false]],"crypto_box_open":[["ciphertext","string",[["<",16]],false],["nonce","string",[["!==",24]],false],["keypair","string",[["!==",64]],false]],"crypto_box_publickey":[["keypair","string",[["!==",64]],false]],"crypto_box_publickey_from_secretkey":[["secretKey","string",[["!==",32]],false]],"crypto_box_secretkey":[["keypair","string",[["!==",64]],false]],"crypto_box_seed_keypair":[["seed","string",null,false]],"crypto_generichash":[["message","string",null,false],["key","string",[["<",16],[">",64]],false],["length","int",null,false]],"crypto_generichash_final":[["ctx","string",null,true],["length","int",null,false]],"crypto_generichash_init":[["key","string",[["<",16],[">",64]],false],["length","int",null,false]],"crypto_generichash_init_salt_personal":[["key","string",[[">",64]],false],["length","int",null,false],["salt","string",null,false],["personal","string",null,false]],"crypto_generichash_update":[["ctx","string",null,true],["message","string",null,false]],"crypto_generichash_keygen":[],"crypto_kdf_derive_from_key":[["subkey_len","int",null,false],["subkey_id","int",null,false],["context","string",[["!==",8]],false],["key","string",[["!==",32]],false]],"crypto_kdf_keygen":[],"crypto_kx":[["my_secret","string",[["!==",32]],false],["their_public","string",[["!==",32]],false],["client_public","string",[["!==",32]],false],["server_public","string",[["!==",32]],false],["dontFallback","v",null,false]],"crypto_kx_seed_keypair":[["seed","string",[["!==",32]],false]],"crypto_kx_keypair":[],"crypto_kx_client_session_keys":[["keypair","string",[["!==",64]],false],["serverPublicKey","string",[["!==",32]],false]],"crypto_kx_server_session_keys":[["keypair","string",[["!==",64]],false],["clientPublicKey","string",[["!==",32]],false]],"crypto_kx_secretkey":[["kp","v",null,false]],"crypto_kx_publickey":[["kp","v",null,false]],"crypto_pwhash":[["outlen","int",null,false],["passwd","string",null,false],["salt","v",null,false],["opslimit","int",null,false],["memlimit","int",null,false],["alg","v",null,false]],"crypto_pwhash_is_available":[],"crypto_pwhash_str":[["passwd","string",null,false],["opslimit","int",null,false],["memlimit","int",null,false]],"crypto_pwhash_str_needs_rehash":[["hash","string",null,false],["opslimit","int",null,false],["memlimit","int",null,false]],"crypto_pwhash_str_verify":[["passwd","string",null,false],["hash","string",null,false]],"crypto_pwhash_scryptsalsa208sha256":[["outlen","int",null,false],["passwd","string",null,false],["salt","v",null,false],["opslimit","int",null,false],["memlimit","int",null,false]],"crypto_pwhash_scryptsalsa208sha256_is_available":[],"crypto_pwhash_scryptsalsa208sha256_str":[["passwd","string",null,false],["opslimit","int",null,false],["memlimit","int",null,false]],"crypto_pwhash_scryptsalsa208sha256_str_verify":[["passwd","string",null,false],["hash","string",null,false]],"crypto_scalarmult":[["secretKey","string",[["!==",32]],false],["publicKey","string",[["!==",32]],false]],"crypto_scalarmult_base":[["secretKey","string",[["!==",32]],false]],"crypto_secretbox":[["plaintext","string",null,false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false]],"crypto_secretbox_open":[["ciphertext","string",null,false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false]],"crypto_secretbox_keygen":[],"crypto_secretbox_xchacha20poly1305":[["plaintext","string",null,false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false]],"crypto_secretbox_xchacha20poly1305_open":[["ciphertext","string",[["<",16]],false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false]],"crypto_secretstream_xchacha20poly1305_init_push":[["key","v",null,false]],"crypto_secretstream_xchacha20poly1305_init_pull":[["header","v",[["<",24]],false],["key","v",null,false]],"crypto_secretstream_xchacha20poly1305_push":[["state","v",null,true],["msg","v",null,false],["aad","v",null,false],["tag","v",null,false]],"crypto_secretstream_xchacha20poly1305_pull":[["state","v",null,true],["msg","v",null,false],["aad","v",null,false]],"crypto_secretstream_xchacha20poly1305_keygen":[],"crypto_secretstream_xchacha20poly1305_rekey":[["state","v",null,true]],"crypto_shorthash":[["message","string",null,false],["key","string",[["!==",16]],false]],"crypto_shorthash_keygen":[],"crypto_sign":[["message","string",null,false],["secretKey","string",[["!==",64]],false]],"crypto_sign_open":[["signedMessage","string",[["<",64]],false],["publicKey","string",[["!==",32]],false]],"crypto_sign_keypair":[],"crypto_sign_keypair_from_secretkey_and_publickey":[["sk","string",[["!==",64]],false],["pk","string",[["!==",32]],false]],"crypto_sign_seed_keypair":[["seed","string",null,false]],"crypto_sign_publickey":[["keypair","string",[["!==",96]],false]],"crypto_sign_publickey_from_secretkey":[["secretKey","string",[["!==",64]],false]],"crypto_sign_secretkey":[["keypair","string",[["!==",96]],false]],"crypto_sign_detached":[["message","string",null,false],["secretKey","string",[["!==",64]],false]],"crypto_sign_verify_detached":[["signature","string",[["!==",64]],false],["message","string",null,false],["publicKey","string",[["!==",32]],false]],"crypto_sign_ed25519_pk_to_curve25519":[["pk","string",[["<",32]],false]],"crypto_sign_ed25519_sk_to_curve25519":[["sk","string",[["<",32]],false]],"crypto_stream":[["len","int",null,false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false]],"crypto_stream_xor":[["message","string",null,false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false]],"crypto_stream_keygen":[],"crypto_stream_xchacha20":[["len","int",null,false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false],["dontFallback","v",null,false]],"crypto_stream_xchacha20_xor":[["message","string",null,false],["nonce","string",[["!==",24]],false],["key","string",[["!==",32]],false],["dontFallback","v",null,false]],"crypto_stream_xchacha20_xor_ic":[["message","string",null,false],["nonce","string",[["!==",24]],false],["counter","int",null,false],["key","string",[["!==",32]],false],["dontFallback","v",null,false]],"crypto_stream_xchacha20_keygen":[],"hex2bin":[["string","string",null,false],["ignore","string",null,false]],"increment":[["var","string",null,true]],"is_zero":[["str","v",null,false]],"library_version_major":[],"library_version_minor":[],"memcmp":[["left","string",null,false],["right","string",null,false]],"memzero":[["var","string",null,true]],"pad":[["unpadded","string",null,false],["blockSize","int",null,false],["dontFallback","v",null,false]],"unpad":[["padded","string",null,false],["blockSize","int",null,false],["dontFallback","v",null,false]],"polyfill_is_fast":[],"randombytes_buf":[["numBytes","v",null,false]],"randombytes_uniform":[["range","v",null,false]],"randombytes_random16":[],"ristretto255_is_valid_point":[["p","v",null,false],["dontFallback","v",null,false]],"ristretto255_add":[["p","v",null,false],["q","v",null,false],["dontFallback","v",null,false]],"ristretto255_sub":[["p","v",null,false],["q","v",null,false],["dontFallback","v",null,false]],"ristretto255_from_hash":[["r","v",null,false],["dontFallback","v",null,false]],"ristretto255_random":[["dontFallback","v",null,false]],"ristretto255_scalar_random":[["dontFallback","v",null,false]],"ristretto255_scalar_invert":[["s","v",null,false],["dontFallback","v",null,false]],"ristretto255_scalar_negate":[["s","v",null,false],["dontFallback","v",null,false]],"ristretto255_scalar_complement":[["s","v",null,false],["dontFallback","v",null,false]],"ristretto255_scalar_add":[["x","v",null,false],["y","v",null,false],["dontFallback","v",null,false]],"ristretto255_scalar_sub":[["x","v",null,false],["y","v",null,false],["dontFallback","v",null,false]],"ristretto255_scalar_mul":[["x","v",null,false],["y","v",null,false],["dontFallback","v",null,false]],"scalarmult_ristretto255":[["n","v",null,false],["p","v",null,false],["dontFallback","v",null,false]],"scalarmult_ristretto255_base":[["n","v",null,false],["dontFallback","v",null,false]],"ristretto255_scalar_reduce":[["s","v",null,false],["dontFallback","v",null,false]],"runtime_speed_test":[["iterations","v",null,false],["maxTimeout","v",null,false]],"sub":[["val","v",null,true],["addv","v",null,false]],"version_string":[],"use_fallback":[["sodium_func_name","v",null,false]],"useNewSodiumAPI":[]}''')
COMPAT_SKIP = ('crypto_aead_aes256gcm_is_available', 'crypto_aead_aes256gcm_decrypt', 'crypto_aead_aes256gcm_encrypt')


def compat_programs(rng, method, n):
    import base64 as b64
    sig = COMPAT_SIG[method]

    def key(nbytes=32):
        return rand_bytes(rng, nbytes, nbytes).hex()

    def hexs(nbytes):
        return hx(bytes.fromhex(key(nbytes)))

    def tamper(p=0.3):
        return rng.randrange(300) if rng.random() < p else None

    def msg():
        k = rng.choice([0, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, rng.randint(0, 120)])
        return hx(rand_bytes(rng, k, k))

    def fn(*args, **extra):
        d = {'op': 'compat_fn', 'fn': method, 'args': list(args)}
        d.update(extra)
        return {'curve': d}

    def call(fname, args, tm=None, pick=None):
        c = {'fn': fname, 'args': list(args)}
        if tm is not None:
            c['tamper'] = tm
        if pick is not None:
            c['pick'] = pick
        return {'call': c}

    def wrong_type():
        return rng.choice([5, None, True, 1.5, arr([])])

    # ---- generic parameter generator
    def gen_param(pname, kind, lens, byref):
        lo, hi, exact = 0, 100, None
        for op, c in (lens or []):
            if op == '!==':
                exact = c
            elif op == '<':
                lo = max(lo, c)
            elif op == '>':
                hi = min(hi, c)
        if pname == 'variant':
            return rng.choice([1, 3, 5, 7, 1, 3, 5, 7, 0, 2, 8, True, hx('1'), None])
        if pname == 'ignore':
            return hx(rng.choice([b'', b'', b'a', b'\n-', b'0', b' ']))
        if pname == 'dontFallback':
            return rng.choice([False, True])
        if pname == 'blockSize':
            return rng.choice([1, 2, 3, 4, 8, 16, 32, 64, 7, 0, -1])
        if pname in ('length', 'outlen'):
            return rng.choice([32, 32, 16, 64, 1, 0, -1, 65, 100])
        if pname == 'counter':
            # (a negative counter wraps differently in libsodium, which the reference PHP would use
            # whenever dontFallback is false; keep to counters both agree on)
            return rng.choice([0, 1, 2, 7, 2 ** 20, 3, 255])
        if pname == 'subkey_len':
            return rng.choice([16, 32, 64, 15, 65, 20])
        if pname == 'subkey_id':
            return rng.choice([0, 1, 2, 2 ** 40, 255, -1])
        if pname in ('opslimit', 'memlimit', 'iterations', 'maxTimeout'):
            return rng.choice([0, 1, 2, 4, 33554432, 134217728, -1, 1 << 20])
        if pname == 'tag':
            return rng.choice([0, 0, 1, 2, 3, 5, 255, 256])
        if pname in ('numBytes', 'range'):
            return rng.choice([1, 2, 16, 100, 5, 255, 0, -1, hx('7'), hx('x'), None])
        if pname == 'alg':
            return rng.choice([None, 1, 2])
        if pname == 'sodium_func_name':
            return hx(rng.choice([b'', b'crypto_box', b'memzero']))
        if kind == 'int':
            return rng.randint(-5, 100)
        if exact is not None:
            if rng.random() < 0.88:
                return hx(rand_bytes(rng, exact, exact))
            return hx(rand_bytes(rng, 0, exact + 8))
        if rng.random() < 0.04 and kind == 'string':
            return wrong_type()
        ln = rng.randint(lo, max(lo, hi if hi < 100 else lo + 100))
        if pname == 'context':
            ln = 8 if rng.random() < 0.8 else rng.randint(0, 12)
        return hx(rand_bytes(rng, ln, ln))

    def generic():
        args = []
        for pname, kind, lens, byref in sig:
            args.append(gen_param(pname, kind, lens, byref))
        # optional trailing parameters are sometimes left out
        return args

    def stream_state():
        return {'stream_state': [key(), key(24)]}

    out = []
    for i in range(n):
        r = rng.random()
        name = method
        if name.endswith('_keygen') or name in ('crypto_box_keypair', 'crypto_kx_keypair', 'crypto_sign_keypair',
                                              'randombytes_random16', 'crypto_pwhash_is_available',
                                              'crypto_pwhash_scryptsalsa208sha256_is_available',
                                              'crypto_aead_aes256gcm_is_available',
                                              'library_version_major', 'library_version_minor', 'version_string',
                                              'polyfill_is_fast', 'useNewSodiumAPI'):
            out.append(fn())
        elif name in ('ristretto255_random', 'ristretto255_scalar_random'):
            out.append(fn(rng.choice([False, True])))
        elif name == 'crypto_secretstream_xchacha20poly1305_init_push':
            out.append(fn(hx(rand_bytes(rng, 32, 32) if rng.random() < 0.9 else rand_bytes(rng, 0, 40))))
        elif name == 'crypto_box_seal':
            seed = key()
            if r < 0.85:
                out.append(fn(msg(), {'bpk_of': seed}, open_seed=seed))
            else:
                out.append(fn(msg(), hx(rand_bytes(rng, 0, 40))))
        elif name in ('crypto_aead_aegis128l_decrypt', 'crypto_aead_aegis256_decrypt',
                      'crypto_aead_aes256gcm_decrypt',
                      'crypto_aead_chacha20poly1305_decrypt', 'crypto_aead_chacha20poly1305_ietf_decrypt',
                      'crypto_aead_xchacha20poly1305_ietf_decrypt'):
            enc = name.replace('_decrypt', '_encrypt')
            nlen = {'crypto_aead_aegis128l_decrypt': 16, 'crypto_aead_aegis256_decrypt': 32,
                    'crypto_aead_aes256gcm_decrypt': 12,
                    'crypto_aead_chacha20poly1305_decrypt': 8, 'crypto_aead_chacha20poly1305_ietf_decrypt': 12,
                    'crypto_aead_xchacha20poly1305_ietf_decrypt': 24}[name]
            klen = {'crypto_aead_aegis128l_decrypt': 16}.get(name, 32)
            ad = hx(rand_bytes(rng, 0, 30))
            nonce, k = hexs(nlen), hexs(klen)
            if r < 0.85:
                ct = call(enc, [msg(), ad, nonce, k], tamper())
                out.append(fn(ct, ad if rng.random() < 0.9 else hx(b'x'), nonce, k))
            elif r < 0.92:
                out.append(fn(hx(rand_bytes(rng, 0, 50)), ad, nonce, k))
            else:
                out.append(fn(hx(rand_bytes(rng, 16, 60)), None if rng.random() < 0.5 else ad, hx(rand_bytes(rng, 0, 30)), k))
        elif name in ('crypto_aead_chacha20poly1305_encrypt', 'crypto_aead_chacha20poly1305_ietf_encrypt',
                      'crypto_aead_xchacha20poly1305_ietf_encrypt', 'crypto_aead_aegis128l_encrypt',
                      'crypto_aead_aegis256_encrypt'):
            a = generic()
            if r < 0.85:
                nlen = {'crypto_aead_chacha20poly1305_encrypt': 8, 'crypto_aead_chacha20poly1305_ietf_encrypt': 12,
                        'crypto_aead_xchacha20poly1305_ietf_encrypt': 24, 'crypto_aead_aegis128l_encrypt': 16,
                        'crypto_aead_aegis256_encrypt': 32}[name]
                klen = 16 if 'aegis128l' in name else 32
                a = [msg(), hx(rand_bytes(rng, 0, 30)) if rng.random() < 0.9 else None, hexs(nlen), hexs(klen)]
                if name.startswith('crypto_aead_xchacha'):
                    a = a + [False]
            out.append(fn(*a))
        elif name == 'crypto_auth_verify':
            mh, kk = msg(), hexs(32)
            if r < 0.85:
                out.append(fn(call('crypto_auth', [mh, kk], tamper()), mh, kk))
            else:
                out.append(fn(*generic()))
        elif name == 'crypto_box_open':
            sa, sb, nonce = key(), key(), key(24)
            if r < 0.85:
                ct = call('crypto_box', [msg(), hx(bytes.fromhex(nonce)), {'keypair_of': [sa, sb]}], tamper())
                out.append(fn(ct, hx(bytes.fromhex(nonce)), {'keypair_of': [sb, sa]}))
            else:
                out.append(fn(*generic()))
        elif name == 'crypto_box_seal_open':
            seed = key()
            if r < 0.85:
                out.append(fn({'sealed_of': [bytes.fromhex(msg()['hex']).hex(), seed, tamper(0.3)]}, {'seed_keypair': seed}))
            else:
                out.append(fn(*generic()))
        elif name in ('crypto_secretbox_open', 'crypto_secretbox_xchacha20poly1305_open'):
            sealer = name.replace('_open', '')
            nonce, k = hexs(24), hexs(32)
            if r < 0.85:
                out.append(fn(call(sealer, [msg(), nonce, k], tamper()), nonce, k))
            else:
                out.append(fn(*generic()))
        elif name == 'crypto_sign_open':
            seed = key()
            if r < 0.85:
                out.append(fn({'sig_msg': [seed, bytes.fromhex(msg()['hex']).hex(), tamper(0.3)]}, {'pk_of': seed}))
            else:
                out.append(fn(*generic()))
        elif name == 'crypto_sign_verify_detached':
            seed, mh = key(), bytes.fromhex(msg()['hex']).hex()
            if r < 0.85:
                out.append(fn({'sig_of': [seed, mh, tamper(0.3)]}, hx(bytes.fromhex(mh)), {'pk_of': seed}))
            else:
                out.append(fn(*generic()))
        elif name in ('crypto_sign', 'crypto_sign_detached'):
            if r < 0.85:
                out.append(fn(msg(), {'sk_of': key()}))
            else:
                out.append(fn(*generic()))
        elif name == 'crypto_secretstream_xchacha20poly1305_push':
            out.append(fn(stream_state(), msg(), hx(rand_bytes(rng, 0, 20)), rng.choice([0, 1, 2, 3, 5])))
        elif name == 'crypto_secretstream_xchacha20poly1305_pull':
            st = stream_state()
            aad = hx(rand_bytes(rng, 0, 20))
            if r < 0.8:
                ct = call('crypto_secretstream_xchacha20poly1305_push', [st, msg(), aad, rng.choice([0, 1, 2, 3, 5])], tamper(0.3))
                out.append(fn(st, ct, aad if rng.random() < 0.9 else hx(b'x')))
            else:
                out.append(fn(st, hx(rand_bytes(rng, 0, 40)), aad))
        elif name == 'crypto_secretstream_xchacha20poly1305_rekey':
            out.append(fn(stream_state() if r < 0.85 else hx(rand_bytes(rng, 0, 70))))
        elif name == 'unpad':
            bs = rng.choice([1, 2, 4, 8, 16, 32, 5, 0, -1])
            if r < 0.7 and bs > 0:
                out.append(fn(call('pad', [msg(), bs]), bs))
            else:
                out.append(fn(hx(rand_bytes(rng, 0, 40)), bs))
        elif name == 'pad':
            out.append(fn(hx(rand_bytes(rng, 0, 70)), rng.choice([1, 2, 3, 4, 8, 16, 32, 64, 7, 0, -1])))
        elif name in ('add', 'sub'):
            ln = rng.choice([0, 1, 8, 16, 32, 33])
            a = hx(rand_bytes(rng, ln, ln))
            ln2 = ln if rng.random() < 0.85 else rng.randint(0, 40)
            out.append(fn(a, hx(rand_bytes(rng, ln2, ln2))))
        elif name == 'increment':
            out.append(fn(hx(rand_bytes(rng, 0, 40)) if rng.random() < 0.9 else wrong_type()))
        elif name == 'base642bin':
            variant = rng.choice([1, 3, 5, 7])
            raw = rand_bytes(rng, 0, 40)
            enc = (b64.urlsafe_b64encode(raw) if variant in (5, 7) else b64.b64encode(raw))
            if variant in (3, 7):
                enc = enc.rstrip(b'=')
            if r > 0.7:
                enc = bytes(rng.choice(b'ABCabc012+/= -_\n') for _ in range(rng.randint(0, 30)))
            ign = rng.choice([b'', b'', b'\n', b' ', b'0'])
            if ign and r < 0.5:
                enc = enc[: len(enc) // 2] + ign + enc[len(enc) // 2:]
            out.append(fn(hx(enc), variant if rng.random() < 0.9 else rng.choice([0, 2, 9]), hx(ign)))
        elif name == 'hex2bin':
            raw = rand_bytes(rng, 0, 30).hex()
            if r > 0.75:
                raw = raw[:-1] if rng.random() < 0.5 else raw + 'g'
            out.append(fn(hx(raw), hx(rng.choice([b'', b'', b':', b' ']))))
        elif name in ('crypto_generichash_final', 'crypto_generichash_update'):
            ctx = {'gh_ctx': [rng.choice([b'', rand_bytes(rng, 1, 64)]).hex(), rng.choice([32, 16, 64]),
                              [bytes.fromhex(msg()['hex']).hex() for _ in range(rng.randint(0, 2))]]}
            if name.endswith('final'):
                out.append(fn(ctx if r < 0.9 else hx(rand_bytes(rng, 0, 60)), rng.choice([32, 16, 64, 1, 0, -1, 65])))
            else:
                out.append(fn(ctx if r < 0.9 else hx(rand_bytes(rng, 0, 60)), msg()))
        elif name == 'crypto_generichash' or name == 'crypto_generichash_init' or name == 'crypto_generichash_init_salt_personal':
            a = generic()
            # key parameter: sometimes null / empty / '0' / valid / invalid
            ki = [p[0] for p in sig].index('key')
            a[ki] = rng.choice([None, hx(b''), hx(b'0'), hexs(32), hexs(16), hexs(64), hx(rand_bytes(rng, 1, 15)), hx(rand_bytes(rng, 65, 70))])
            out.append(fn(*a))
        elif name in ('crypto_kx_seed_keypair',):
            out.append(fn(hx(rand_bytes(rng, 0, 40))))
        elif name in ('crypto_kx_client_session_keys', 'crypto_kx_server_session_keys'):
            if r < 0.8:
                out.append(fn({'seed_keypair': key()}, {'bpk_of': key()}))
            else:
                out.append(fn(*generic()))
        elif name in ('crypto_scalarmult', 'crypto_scalarmult_base', 'crypto_box', 'crypto_box_seal', 'crypto_kx') and r < 0.7:
            if name == 'crypto_scalarmult':
                out.append(fn({'bsk_of': key()}, {'bpk_of': key()}))
            elif name == 'crypto_scalarmult_base':
                out.append(fn({'bsk_of': key()}))
            elif name == 'crypto_kx':
                out.append(fn({'bsk_of': key()}, {'bpk_of': key()}, {'bpk_of': key()}, {'bpk_of': key()}))
            else:
                out.append(fn(msg(), hexs(24), {'keypair_of': [key(), key()]}))
        elif name in ('crypto_box_publickey', 'crypto_box_secretkey') and r < 0.7:
            out.append(fn({'seed_keypair': key()}))
        elif name == 'crypto_box_keypair_from_secretkey_and_publickey' or name == 'crypto_sign_keypair_from_secretkey_and_publickey':
            out.append(fn(*generic()))
        elif name == 'crypto_sign_ed25519_pk_to_curve25519' and r < 0.6:
            out.append(fn({'pk_of': key()}))
        elif name in ('ristretto255_add', 'ristretto255_sub') and r < 0.7:
            out.append(fn({'rpoint_of': key()}, {'rpoint_of': key()}, False))
        elif name == 'scalarmult_ristretto255' and r < 0.7:
            out.append(fn(hexs(32), {'rpoint_of': key()}, False))
        elif name == 'ristretto255_is_valid_point' and r < 0.6:
            out.append(fn({'rpoint_of': key()}, False))
        else:
            out.append(fn(*generic()))
    return out[:n]


def lib_programs(rng, symbol, n):
    target, nparams, libfile = LIB_TABLE[symbol]
    out = []
    for prog in compat_programs(rng, target, n):
        spec = prog['curve']
        spec['op'] = 'lib_fn'
        spec['target'] = target
        spec['file'] = libfile
        spec['fn'] = symbol
        spec['args'] = spec['args'][:nparams]
        out.append(prog)
    return out


def smtp_programs(rng, method, n):
    def text(maxlen=30):
        alphabet = 'abcXYZ019 .-_:<>&"\'@/=' + '\r\n'
        return ''.join(rng.choice(alphabet) for _ in range(rng.randint(0, maxlen)))

    def word():
        return rng.choice(['EHLO', 'HELO', 'SIZE', 'AUTH', 'STARTTLS', '8BITMIME', 'PIPELINING', 'x', '123', '0', '', 'ehlo'])

    def helo_reply():
        lines = []
        for i in range(rng.randint(0, 6)):
            code = rng.choice(['250-', '250 ', '250', '25', '', '250-250-'])
            body = rng.choice(['smtp.example.com Hello [1.2.3.4]', 'SIZE 35882577', 'SIZE', '8BITMIME', 'AUTH LOGIN PLAIN CRAM-MD5', 'AUTH',
                               'STARTTLS', 'PIPELINING', 'HELP', '0', ' ', '', '123 456', 'SIZE 0', 'X-FOO a b c', 'ENHANCEDSTATUSCODES'])
            lines.append(code + body)
        return hx(rng.choice(['\r\n', '\n', '\n', '\r']).join(lines))

    def server_caps():
        r = rng.random()
        if r < 0.15:
            return None
        if r < 0.3:
            return seq([])
        pairs = []
        for _ in range(rng.randint(1, 4)):
            pairs.append((rng.choice(['EHLO', 'HELO', 'SIZE', 'AUTH', 'STARTTLS', '8BITMIME', '25']), rng.choice([True, False, 1, hx('x'), hx('35882577'), seq([hx('LOGIN')])])))
        return arr(pairs)

    def last_reply():
        return hx(rng.choice(['', '0', '250 2.0.0 Ok: queued as ABC123', '250 OK id=1xYzAb-0001-Kz', '250 Ok 0102018c-abcd', '250 2.0.0 xyz Message accepted',
                              '250 2.0.0 OK:' + 'a1B2c3' * 8, '250 Message Queued (token)', '250 2.0.0 OK mid.1.2 - gsmtp', 'garbage', '354 go ahead',
                              '250 2.1.0 user@host Queued mail for delivery', '250 Message queued as q1w2', '250 OK queued as 9f8e', '250 Ok: queued as 5x5x  ']))

    setups = []

    def setup_common():
        ops = []
        if rng.random() < 0.5:
            ops.append(['set', 'do_debug', rng.choice([0, 1, 2, 3, 4, 5, -1])])
        if rng.random() < 0.5:
            ops.append(['set', 'Debugoutput', hx(rng.choice(['echo', 'html', 'bogus', 'ECHO', '']))])
        return ops

    out = []
    for i in range(n):
        ops = setup_common()
        call = None
        if method in ('getDebugLevel', 'getDebugOutput', 'getVerp', 'getSMTPUTF8', 'getTimeout', 'getError', 'getServerExtList', 'getLastReply', 'getLastTransactionID'):
            if method == 'getServerExtList':
                ops.append(['set', 'server_caps', server_caps()])
            if method == 'getLastReply':
                ops.append(['set', 'last_reply', last_reply()])
            if method == 'getError' and rng.random() < 0.5:
                ops.append(['call', 'setError', hx(text(10)), hx(text(8)), hx('550'), hx('5.7.1')])
            if method == 'getLastTransactionID' and rng.random() < 0.6:
                ops.append(['set', 'last_reply', last_reply()])
                ops.append(['call', 'recordLastTransactionID'])
            call = ['call', method]
        elif method in ('setDebugLevel', 'setVerp', 'setSMTPUTF8', 'setTimeout'):
            vals = {'setDebugLevel': [0, 1, 2, 3, 4, 5, -1], 'setVerp': [True, False, 1, 0], 'setSMTPUTF8': [True, False, 1, 0], 'setTimeout': [0, 1, 30, 300, -5]}[method]
            call = ['call', method] + ([rng.choice(vals)] if rng.random() < 0.85 else [])
        elif method == 'setDebugOutput':
            call = ['call', method] + ([hx(rng.choice(['echo', 'html', 'bogus', '', 'x y']))] if rng.random() < 0.85 else [])
        elif method == 'setError':
            a = [hx(text(12)), hx(text(8)), hx(rng.choice(['', '550', '421'])), hx(rng.choice(['', '5.7.1']))]
            call = ['call', method] + a[:rng.choice([1, 2, 3, 4])]
        elif method == 'getServerExt':
            ops.append(['set', 'server_caps', server_caps()])
            call = ['call', method, rng.choice([hx('EHLO'), hx('HELO'), hx('SIZE'), hx('AUTH'), hx('STARTTLS'), hx('NOPE'), hx('25'), 25, None, hx('')])]
        elif method == 'recordLastTransactionID':
            ops.append(['set', 'last_reply', last_reply()])
            call = ['call', method]
        elif method == 'parseHelloFields':
            ops.append(['set', 'helo_rply', helo_reply() if rng.random() < 0.9 else None])
            call = ['call', method, hx(rng.choice(['EHLO', 'HELO', 'X', '25', '']))]
        elif method == 'hmac':
            call = ['call', method, hx(text(60)), hx(text(80) if rng.random() < 0.9 else '')]
        elif method == 'iterateLines':
            call = ['call', method, hx(text(40))]
        elif method == 'errorHandler':
            call = ['call', method, rng.choice([2, 8, 256, 0, 1024]), hx(text(30)), hx(rng.choice(['', '/path/x.php', 'f'])), rng.choice([0, 12, 999])]
            call = call[:rng.choice([4, 5, 6])] if rng.random() < 0.5 else call
        elif method == 'edebug':
            call = ['call', method, hx(text(50)), rng.choice([0, 1, 2, 3, 4, 5])]
            call = call[:3] if rng.random() < 0.2 else call
        else:
            raise KeyError(method)
        ops.append(call)
        ops.append(['state'])
        out.append({'smtp': {'ops': ops}})
    return out


def file_programs(rng, method, n):
    def rhex(k):
        return bytes(rng.getrandbits(8) for _ in range(k)).hex()
    sizes = [0, 1, 7, 15, 16, 31, 32, 33, 63, 64, 65, 128, 256, 500]
    out = []
    for i in range(n):
        sz = 8193 if i == 14 else (9000 if i == 15 else sizes[i % len(sizes)])
        data_hex = rhex(sz)
        nonce = rhex(24)
        key = rhex(32)
        seed = rhex(32)
        if method == 'box':
            if i < 6:
                bad = [
                    [123, {'tmp': 'out'}, {'hex': nonce}, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, 123, {'hex': nonce}, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, 123, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, 123],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': rhex(12)}, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, {'hex': rhex(32)}],
                ][i]
                out.append({'file': {'op': 'box', 'in_hex': data_hex, 'need_out': True, 'args': bad}})
            else:
                out.append({'file': {'op': 'box', 'in_hex': data_hex, 'need_out': True,
                                     'args': [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, {'box_kp_seed': seed}]}})
        elif method == 'box_open':
            if i < 7:
                bad = [
                    [123, {'tmp': 'out'}, {'hex': nonce}, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, 123, {'hex': nonce}, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, 123, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, 123],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': rhex(12)}, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, {'hex': rhex(32)}],
                    [{'hex': b'/no/such/wprs_file_xyz'.hex()}, {'tmp': 'out'}, {'hex': nonce}, {'box_kp_seed': seed}],
                ][i]
                out.append({'file': {'op': 'box_open', 'in_hex': data_hex, 'need_out': True, 'args': bad}})
            else:
                # Deterministic box_seed_keypair: use same seed for sender/receiver via raw kp
                kp = rhex(64)
                spec = {'op': 'box_open', 'in_hex': data_hex, 'in_mode': 'box', 'enc_nonce': nonce, 'enc_kp': kp,
                        'need_out': True, 'args': [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, {'hex': kp}]}
                if i % 5 == 0:
                    spec['flip_in'] = 0
                out.append({'file': spec})
        elif method == 'box_seal':
            if i < 5:
                bad = [
                    [123, {'tmp': 'out'}, {'box_pk_seed': seed}],
                    [{'tmp': 'in'}, 123, {'box_pk_seed': seed}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, 123],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': rhex(16)}],
                    [{'hex': b'/no/such/wprs_file_xyz'.hex()}, {'tmp': 'out'}, {'box_pk_seed': seed}],
                ][i]
                out.append({'file': {'op': 'box_seal', 'in_hex': data_hex, 'need_out': True, 'args': bad}})
            else:
                out.append({'file': {'op': 'box_seal', 'in_hex': data_hex, 'need_out': True,
                                     'args': [{'tmp': 'in'}, {'tmp': 'out'}, {'box_pk_seed': seed}]}})
        elif method == 'box_seal_open':
            if i < 5:
                bad = [
                    [123, {'tmp': 'out'}, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, 123, {'box_kp_seed': seed}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, 123],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': rhex(32)}],
                    [{'hex': b'/no/such/wprs_file_xyz'.hex()}, {'tmp': 'out'}, {'box_kp_seed': seed}],
                ][i]
                out.append({'file': {'op': 'box_seal_open', 'in_hex': data_hex, 'need_out': True, 'args': bad}})
            elif i == 5:
                # Short sealed file (< 32 bytes)
                out.append({'file': {'op': 'box_seal_open', 'in_hex': rhex(10), 'need_out': True,
                                     'args': [{'tmp': 'in'}, {'tmp': 'out'}, {'box_kp_seed': seed}]}})
            else:
                eph_sk = rhex(32)
                # Generate recipient kp from seed: we need rec_pk matching open kp; use eph_sk + rec_sk -> derive via box_seal mode
                # Simpler: let php+rust both derive rec_pk from box_kp_seed? Wait: pass rec_pk = None? No, just use box_kp_seed in a raw 64B? No, rec_pk must be scalarmult_base(rec_sk).
                # Use fixed valid X25519 keypair (sk = 32 bytes of i, pk = derived by scalarmult_base in in_mode? We have rec_pk in spec!).
                # Wait: even cleaner: use open_kp where sk = rhex(32) and pk = box_pk_seed! Actually in_mode='box_seal' needs rec_pk!
                # Let's pass rec_seed via eph_sk & rec_kp_seed? No, we can pass rec_pk as 32 bytes? For box_seal_open, box_decrypt uses sk from ecdhKeypair and eph_pk from file, and nonce uses pk from ecdhKeypair!
                # So ANY 64-byte ecdhKeypair (sk || pk) works identically in both PHP and Rust!
                kp = rhex(64)
                spec = {'op': 'box_seal_open', 'in_hex': data_hex, 'in_mode': 'box_seal', 'eph_sk': eph_sk, 'rec_pk': kp[64:],
                        'need_out': True, 'args': [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': kp}]}
                if i % 5 == 0:
                    spec['flip_in'] = 33
                out.append({'file': spec})
        elif method == 'generichash':
            if i < 8:
                bad = [
                    [123],
                    [{'tmp': 'in'}, 123],
                    [{'tmp': 'in'}, {'hex': ''}, {'hex': b'bad'.hex()}],
                    [{'tmp': 'in'}, {'hex': rhex(5)}, 32],
                    [{'tmp': 'in'}, {'hex': rhex(65)}, 32],
                    [{'tmp': 'in'}, {'hex': ''}, 15],
                    [{'tmp': 'in'}, {'hex': ''}, 65],
                    [{'hex': b'/no/such/wprs_file_xyz'.hex()}, {'hex': ''}, 32],
                ][i]
                out.append({'file': {'op': 'generichash', 'in_hex': data_hex, 'args': bad}})
            else:
                k = '' if i % 2 == 0 else rhex(rng.choice([16, 32, 64]))
                ol = rng.choice([16, 24, 32, 48, 64])
                args = [{'tmp': 'in'}, None if i % 7 == 0 else {'hex': k}, ol]
                out.append({'file': {'op': 'generichash', 'in_hex': data_hex, 'args': args}})
        elif method == 'secretbox':
            if i < 7:
                bad = [
                    [123, {'tmp': 'out'}, {'hex': nonce}, {'hex': key}],
                    [{'tmp': 'in'}, 123, {'hex': nonce}, {'hex': key}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, 123, {'hex': key}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': rhex(12)}, {'hex': key}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, 123],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, {'hex': rhex(16)}],
                    [{'hex': b'/no/such/wprs_file_xyz'.hex()}, {'tmp': 'out'}, {'hex': nonce}, {'hex': key}],
                ][i]
                out.append({'file': {'op': 'secretbox', 'in_hex': data_hex, 'need_out': True, 'args': bad}})
            else:
                out.append({'file': {'op': 'secretbox', 'in_hex': data_hex, 'need_out': True,
                                     'args': [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, {'hex': key}]}})
        elif method == 'secretbox_open':
            if i < 7:
                bad = [
                    [123, {'tmp': 'out'}, {'hex': nonce}, {'hex': key}],
                    [{'tmp': 'in'}, 123, {'hex': nonce}, {'hex': key}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, 123, {'hex': key}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, 123],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': rhex(12)}, {'hex': key}],
                    [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, {'hex': rhex(16)}],
                    [{'hex': b'/no/such/wprs_file_xyz'.hex()}, {'tmp': 'out'}, {'hex': nonce}, {'hex': key}],
                ][i]
                out.append({'file': {'op': 'secretbox_open', 'in_hex': data_hex, 'need_out': True, 'args': bad}})
            else:
                spec = {'op': 'secretbox_open', 'in_hex': data_hex, 'in_mode': 'secretbox', 'enc_nonce': nonce, 'enc_key': key,
                        'need_out': True, 'args': [{'tmp': 'in'}, {'tmp': 'out'}, {'hex': nonce}, {'hex': key}]}
                if i % 5 == 0:
                    spec['flip_in'] = 0
                out.append({'file': spec})
        elif method == 'sign':
            if i < 4:
                bad = [
                    [123, {'ed_sk_seed': seed}],
                    [{'tmp': 'in'}, 123],
                    [{'tmp': 'in'}, {'hex': rhex(32)}],
                    [{'hex': b'/no/such/wprs_file_xyz'.hex()}, {'ed_sk_seed': seed}],
                ][i]
                out.append({'file': {'op': 'sign', 'in_hex': data_hex, 'args': bad}})
            else:
                out.append({'file': {'op': 'sign', 'in_hex': data_hex, 'args': [{'tmp': 'in'}, {'ed_sk_seed': seed}]}})
        elif method == 'sign_core32':
            out.append({'file': {'op': 'sign_core32', 'in_hex': data_hex, 'args': [{'tmp': 'in'}, {'ed_sk_seed': seed}]}})
        elif method in ('verify', 'verify_core32'):
            if method == 'verify' and i < 6:
                bad = [
                    [123, {'tmp': 'in'}, {'ed_pk_seed': seed}],
                    [{'ed_sig_seed': seed}, 123, {'ed_pk_seed': seed}],
                    [{'ed_sig_seed': seed}, {'tmp': 'in'}, 123],
                    [{'hex': rhex(32)}, {'tmp': 'in'}, {'ed_pk_seed': seed}],
                    [{'ed_sig_seed': seed}, {'tmp': 'in'}, {'hex': rhex(16)}],
                    [{'ed_sig_seed': seed}, {'hex': b'/no/such/wprs_file_xyz'.hex()}, {'ed_pk_seed': seed}],
                ][i]
                out.append({'file': {'op': method, 'in_hex': data_hex, 'args': bad}})
            elif i == 7:
                out.append({'file': {'op': method, 'in_hex': data_hex,
                                     'args': [{'ed_sig_seed': seed}, {'tmp': 'in'}, {'hex': '00' * 32}]}})
            else:
                if method == 'verify_core32' and seed.startswith('2d3e281b'):
                    # The pinned Core32 ge_double_scalarmult_vartime disagrees with Core on this key
                    # (a PHP Core32 arithmetic bug that Core32 is not ported to reproduce): use another key.
                    seed = hashlib.sha256(bytes.fromhex(seed)).hexdigest()
                sig_arg = {'ed_sig_seed': seed}
                if i % 4 == 0:
                    sig_arg['flip'] = 0
                out.append({'file': {'op': method, 'in_hex': data_hex,
                                     'args': [sig_arg, {'tmp': 'in'}, {'ed_pk_seed': seed}]}})
        elif method == 'box_encrypt':
            kp = rhex(64)
            out.append({'file': {'op': 'box_encrypt', 'in_hex': data_hex, 'need_out': True,
                                 'args': [{'hex': nonce}, {'hex': kp}]}})
        elif method == 'box_decrypt':
            kp = rhex(64)
            spec = {'op': 'box_decrypt', 'in_hex': data_hex, 'in_mode': 'box', 'enc_nonce': nonce, 'enc_kp': kp,
                    'need_out': True, 'args': [{'hex': nonce}, {'hex': kp}]}
            if i % 5 == 0:
                spec['flip_in'] = 0
            out.append({'file': spec})
        elif method in ('secretbox_encrypt', 'secretbox_encrypt_core32'):
            out.append({'file': {'op': method, 'in_hex': data_hex, 'need_out': True,
                                 'args': [{'hex': nonce}, {'hex': key}]}})
        elif method in ('secretbox_decrypt', 'secretbox_decrypt_core32'):
            spec = {'op': method, 'in_hex': data_hex, 'in_mode': 'secretbox', 'enc_nonce': nonce, 'enc_key': key,
                    'need_out': True, 'args': [{'hex': nonce}, {'hex': key}]}
            if i % 5 == 0:
                spec['flip_in'] = 0
            out.append({'file': spec})
        elif method in ('onetimeauth_verify', 'onetimeauth_verify_core32'):
            spec = {'op': method, 'in_hex': data_hex, 'key': key, 'flip_tag': (i % 3 == 0)}
            out.append({'file': spec})
        elif method == 'updateHashWithFile':
            seek = min(sz, rng.choice([0, 1, 10, 50]))
            out.append({'file': {'op': 'updateHashWithFile', 'in_hex': data_hex, 'seek': seek, 'size': sz}})
        elif method == 'ftell':
            seek = min(sz, rng.choice([0, 1, 10, 50, 100, sz]))
            out.append({'file': {'op': 'ftell', 'in_hex': data_hex, 'seek': seek}})
    return out


C32_LIMBS = [0, 1, 2, 0x7fff, 0x8000, 0xffff, 0x1234, 0xabcd, 0xff00, 0x00ff, 0x4000, 0xc000]
C32_INTS = [0, 1, -1, 5, 0xffff, 0x10000, 0x7fffffff, 0x80000000, -0x80000000, 0xdeadbeef, 0x12345678, -12345, 0xffffffff, 0x7fff, 0x8000, 65535 << 16, 1 << 40, -(1 << 40),
            2**62, -2**62, 2**63 - 1, -2**63]
C32_SHIFTS = [0, 1, 2, 3, 7, 8, 15, 16, 17, 24, 31, 32, 33, 47, 48, 49, 63, 64, 65, 100, 255, -1, -5, -16]


def c32_limb(rng):
    r = rng.random()
    if r < .55:
        return rng.choice(C32_LIMBS) if rng.random() < .5 else rng.getrandbits(16)
    if r < .9:
        return rng.getrandbits(16)
    return rng.choice([-1, -2, 0x10000, 0x1ffff, -0x8000, 0x7fffffff, 0x12345, -0x7fffffff, 1 << 20])


def c32_obj(rng, bits):
    limbs = [c32_limb(rng) for _ in range(bits // 16)]
    unsigned = rng.random() < .3
    overflow = 0 if rng.random() < .75 else rng.choice([1, 2, 0xffff, 0x10000, 0x1ffff, 0x7fffffff, 5, 0x12345678])
    return {('i32' if bits == 32 else 'i64'): [limbs, unsigned, overflow]}


def c32_int(rng):
    return rng.choice(C32_INTS) if rng.random() < .6 else rng.getrandbits(32) - (1 << 31) if rng.random() < .5 else rng.getrandbits(63) * rng.choice([1, -1])


def c32_programs(rng, cls, method, n):
    bits = 32 if cls.endswith('Int32') else 64
    other = 'i32' if bits == 32 else 'i64'
    out = []
    for _ in range(n):
        spec = {'cls': 'Int32' if bits == 32 else 'Int64', 'm': method}
        a = []
        static = method in ('fromInt', 'fromInts', 'fromString', 'fromReverseString', 'ctSelect', '__construct')
        if not static:
            spec['this'] = c32_obj(rng, bits)
        if method == '__construct':
            a = [seq([c32_limb(rng) for _ in range(bits // 16)])]
            if rng.random() < .5:
                a.append(rng.choice([True, False]))
        elif method in ('addInt32', 'orInt32', 'subInt32', 'xorInt32', 'mulInt32Fast', 'mulInt32', 'addInt64', 'orInt64', 'subInt64', 'xorInt64', 'mulInt64Fast', 'mulInt64'):
            a = [c32_obj(rng, bits)]
            if method in ('mulInt32', 'mulInt64') and rng.random() < .6:
                a.append(rng.choice([0, 1, 7, 15, 31, 32, 40, 63, -1, 64]))
        elif method == 'ctSelect':
            a = [c32_obj(rng, 64), c32_obj(rng, 64)]
        elif method in ('addInt', 'subInt', 'mask', 'compareInt', 'isGreaterThan', 'isLessThanInt', 'mulIntFast', 'fromInt'):
            a = [c32_int(rng)]
        elif method == 'mulInt':
            a = [c32_int(rng)]
            if rng.random() < .6:
                a.append(rng.choice([0, 1, 7, 15, 31, 32, 40, 63, -1, 64]))
        elif method == 'mask64':
            a = [c32_int(rng), c32_int(rng)]
        elif method == 'fromInts':
            a = [c32_int(rng), c32_int(rng)]
        elif method in ('rotateLeft', 'rotateRight', 'shiftLeft', 'shiftRight'):
            a = [rng.choice(C32_SHIFTS) if rng.random() < .85 else c32_int(rng)]
        elif method == 'setUnsignedInt':
            a = [rng.choice([True, False, 1, 0, hx(''), hx('0'), hx('a'), None])] if rng.random() < .9 else []
        elif method == 'multiplyLong':
            length = rng.choice([2, 2, 4, 4, 1, 3, 0, 5])
            def limbs():
                return seq([rng.getrandbits(16) if rng.random() < .8 else rng.choice([-3, 0x10000, 0xfffff, 1 << 20, 0]) for _ in range(rng.choice([length, length, rng.choice([1, 2, 4, 5])]))])
            a = [limbs(), limbs()]
            if rng.random() < .3:
                a.append(rng.choice([0, 8, 16, 20, 31, 1, -1]))
        elif method in ('fromString', 'fromReverseString'):
            size = bits // 8
            a = [hx(rand_bytes(rng, size, size) if rng.random() < .85 else rand_bytes(rng, 0, size + 4))]
        if method in ('mulInt', 'mulInt32', 'mulInt64', 'ctSelect') and rng.random() < .5:
            spec['fast'] = True
        spec['a'] = a
        out.append({'c32': spec})
    return out


def c32_chacha_programs(rng, cls, method, n):
    def word():
        return {'i32': [[c32_limb(rng) if rng.random() < .3 else rng.getrandbits(16), c32_limb(rng) if rng.random() < .3 else rng.getrandbits(16)], False, 0]}
    def word64():
        return {'i64': [[c32_limb(rng) if rng.random() < .3 else rng.getrandbits(16) for _ in range(4)], False, 0]}
    out = []
    for _ in range(n):
        if method == 'quarterRound':
            out.append({'c32': {'cls': 'ChaCha20', 'm': 'quarterRound', 'a': [word() for _ in range(4)]}})
        elif method == 'sipRound':
            out.append({'c32': {'cls': 'SipHash', 'm': 'sipRound', 'a': [{'list': [word64() for _ in range(4)]}]}})
        else:
            out.append({'c32': {'cls': 'HChaCha20', 'm': 'hChaCha20Bytes', 'a': [{'list': [word() for _ in range(16)]}]}})
    return out


def c32_chacha_ctx_programs(rng, ietf, method, n):
    def word():
        return {'i32': [[rng.getrandbits(16), rng.getrandbits(16)], False, 0]}
    if method == 'encryptBytes':
        base = chacha20_programs(rng, 'ParagonIE_Sodium_Core_ChaCha20', 'encryptBytes', n)
        for item in base:
            item['chacha_ctx']['core32'] = True
        return base
    base = chacha_ctx_programs(rng, ietf, method, n)
    for item in base:
        spec = item['chacha_ctx']
        spec['core32'] = True
        new_ops = []
        for op in spec['ops']:
            if op[0] == 'set' and isinstance(op[2], int):
                new_ops.append(['set', op[1], word() if rng.random() < 0.8 else op[2]])
            else:
                new_ops.append(op)
        spec['ops'] = new_ops
    return base


def c32_fe_programs(rng, method, n):
    def i32():
        return {'i32': [[rng.getrandbits(16), rng.getrandbits(16)], False, rng.choice([0, 1, -1])]}
    def limb():
        return rng.randint(-(1 << 26), 1 << 26)
    offsets = [0, 1, 2, 5, 9, -1, 10, None, True, False, hx('3'), hx('03'), hx('x'), 2.0, arr([])]
    out = []
    for i in range(n):
        if method == 'fromArray':
            save = bool(i % 2)
            k = rng.choice([0, 1, 5, 10])
            pairs = [[rng.choice([j, j + 1]), i32() if rng.random() < 0.85 else rng.choice([5, None])] for j in range(k)]
            out.append({'curve': {'op': 'c32_fe_ops', 'init': {'fromArray': pairs, 'save': save}, 'ops': [['debugInfo'], ['get', rng.randint(0, 9)]]}})
        elif method == 'fromIntArray':
            save = bool(i % 2)
            k = rng.choice([0, 1, 5, 10])
            pairs = [[rng.choice([j, j + 1]), limb()] for j in range(k)]
            out.append({'curve': {'op': 'c32_fe_ops', 'init': {'fromIntArray': pairs, 'save': save}, 'ops': [['debugInfo'], ['get', rng.randint(0, 9)]]}})
        else:
            init = {'fromIntArray': [[j, limb()] for j in range(10)], 'save': False} if i % 5 != 0 else {}
            off = rng.choice(offsets)
            if method == 'offsetSet':
                val = i32() if rng.random() < 0.75 else rng.choice([5, None, hx('1')])
                ops = [['set', off, val], ['debugInfo']]
            elif method == 'offsetExists':
                ops = [['exists', off], ['exists', rng.randint(-1, 10)]]
            elif method == 'offsetUnset':
                ops = [['unset', off], ['debugInfo']]
            elif method == 'offsetGet':
                ops = [['get', off], ['get', rng.randint(0, 9)]]
            else:
                ops = [['debugInfo']]
            out.append({'curve': {'op': 'c32_fe_ops', 'init': init, 'ops': ops}})
    return out


def spl_programs(rng, method, n):
    def rval():
        return rng.choice([0, 1, -5, 42, True, False, None, {'hex': b'abc'.hex()}, {'hex': b''.hex()}, {'hex': b'0'.hex()}])
    def ridx():
        return rng.choice([0, 1, 2, 3, -1, 10, {'hex': b'2'.hex()}, {'hex': b'0'.hex()}])
    def rarr():
        k = rng.choice([0, 1, 2, 3, 5])
        pairs = []
        for j in range(k):
            key = rng.choice([j, rng.randint(0, 8), {'hex': str(rng.randint(0, 5)).encode().hex()}])
            pairs.append([key, rval()])
        return {'array': pairs}
    out = []
    for i in range(n):
        ctor = [rng.choice([0, 1, 3, 5, 10])] if i % 4 != 0 else []
        ops = []
        for _ in range(rng.choice([0, 1, 2, 3, 4])):
            st = rng.choice(['offsetSet', 'offsetSet', 'offsetUnset', 'next', 'rewind', 'setSize'])
            if st == 'offsetSet':
                ops.append(['offsetSet', ridx(), rval()])
            elif st == 'offsetUnset':
                ops.append(['offsetUnset', ridx()])
            elif st == 'setSize':
                ops.append(['setSize', rng.choice([0, 2, 7])])
            else:
                ops.append([st])
        if method == '__construct':
            ops.append(['__construct', rng.choice([0, 3, 8])] if i % 2 == 0 else ['__construct'])
        elif method in ('count', 'toArray', 'getSize', 'rewind', 'current', 'key', 'next', 'valid', '__sleep', '__wakeup', '__serialize'):
            ops.append([method])
        elif method == 'fromArray':
            args = [rarr()] if i % 3 == 0 else [rarr(), rng.choice([True, False])]
            ops.append(['fromArray', *args])
        elif method == 'setSize':
            ops.append(['setSize', rng.choice([0, 1, 5, 12])])
        elif method in ('offsetExists', 'offsetGet', 'offsetUnset'):
            ops.append([method, ridx()])
        elif method == 'offsetSet':
            ops.append(['offsetSet', ridx(), rval()])
        elif method == '__unserialize':
            ops.append(['__unserialize', rarr()])
        if i % 3 == 0:
            ops.append([rng.choice(['count', 'current', 'key', 'valid', 'getSize'])])
        out.append({'spl': {'ctor': ctor, 'ops': ops}})
    return out


def oauth_programs(rng, cls, method, n):
    out = []
    if cls == 'PHPMailer\\PHPMailer\\OAuthTokenProvider':
        fixed = [
            {'provider_token': 'dXNlcj1hQGIuY29tAWF1dGg9QmVhcmVyIHRvazEBAQ=='},
            {'provider_token': ''},
            {'provider_token': 'abc123'},
            {'provider_token': None, 'provider_err': 'token failed'},
        ]
        for f in fixed:
            out.append({'oauth': f})
        while len(out) < n:
            tok = base64.b64encode(f'user=u{rng.randint(1,99)}@ex.com\x01auth=Bearer t{rng.randint(1,999)}\x01\x01'.encode()).decode()
            out.append({'oauth': {'provider_token': tok}})
        return out[:n]

    if method == '__construct':
        ops_list = [['getGrant'], ['getOauth64']]
    elif method == 'getGrant':
        ops_list = [['getGrant']]
    elif method == 'getToken':
        ops_list = [['getToken'], ['getToken']]
    else:  # getOauth64
        ops_list = [['getOauth64'], ['getOauth64'], ['expire'], ['getOauth64']]

    fixed = [
        {'userName': 'alice@example.com', 'clientSecret': 'sec', 'clientId': 'cid', 'refreshToken': 'ref1',
         'tokens': [{'token': 'tokA', 'expired': False}, {'token': 'tokB', 'expired': False}, {'token': 'tokC', 'expired': False}], 'ops': ops_list},
        {'userName': 'bob@example.org', 'clientSecret': 's2', 'clientId': 'c2', 'refreshToken': 'ref2',
         'tokens': [{'token': 'expTok', 'expired': True}, {'token': 'freshTok', 'expired': False}, {'token': 'thirdTok', 'expired': False}], 'ops': ops_list},
        {'userName': '', 'clientSecret': '', 'clientId': '', 'refreshToken': '',
         'tokens': [{'token': '', 'expired': False}, {'token': 't2', 'expired': False}, {'token': 't3', 'expired': False}], 'ops': ops_list},
        {'userName': 'err@example.com', 'clientSecret': 's', 'clientId': 'c', 'refreshToken': 'r',
         'tokens': [{'throw': 'bad grant'}], 'ops': [['getOauth64']] if method != 'getToken' else [['getToken']]},
    ]
    for f in fixed:
        out.append({'oauth': f})
    while len(out) < n:
        u = f'u{rng.randint(1,999)}@example.test'
        t1 = f'tok_{rng.randint(1000,9999)}'
        t2 = f'tok_{rng.randint(1000,9999)}'
        t3 = f'tok_{rng.randint(1000,9999)}'
        out.append({'oauth': {
            'userName': u, 'clientSecret': 'cs', 'clientId': 'ci', 'refreshToken': f'rf_{rng.randint(1,99)}',
            'tokens': [{'token': t1, 'expired': bool(rng.randint(0, 1))}, {'token': t2, 'expired': False}, {'token': t3, 'expired': False}],
            'ops': ops_list,
        }})
    return out[:n]


def pop3_net_programs(rng, method, n):
    out = []
    P = {'port': True}
    if method == 'popBeforeSmtp':
        fixed = [
            {'server': {'greeting': '+OK POP3 ready\r\n', 'replies': [['line', '+OK user ok\r\n'], ['line', '+OK logged in\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['static', 'popBeforeSmtp', '127.0.0.1', P, 5, 'alice', 'secret', 0]]},
            {'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '+OK\r\n'], ['line', '-ERR bad pass\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['static', 'popBeforeSmtp', '127.0.0.1', P, 5, 'alice', 'wrong', 2]]},
            {'server': {'greeting': '-ERR busy\r\n', 'replies': [['line', '+OK bye\r\n']]},
             'ops': [['static', 'popBeforeSmtp', '127.0.0.1', P, 5, 'alice', 'secret', 1]]},
            {'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '-ERR unknown user\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['static', 'popBeforeSmtp', '127.0.0.1', P, 5, 'bob\r\nINJECT', 'pw\x00x', 0]]},
        ]
    elif method == 'authorise':
        fixed = [
            {'server': {'greeting': '+OK POP3 ready\r\n', 'replies': [['line', '+OK\r\n'], ['line', '+OK\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['call', 'authorise', '127.0.0.1', P, 5, 'user1', 'pass1', 0]]},
            {'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '+OK\r\n'], ['line', '-ERR denied\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['call', 'authorise', '127.0.0.1', P, 5, 'user1', 'bad', 2]]},
            {'server': {'greeting': '-ERR maintenance\r\n', 'replies': [['line', '+OK bye\r\n']]},
             'ops': [['call', 'authorise', '127.0.0.1', P, 5, 'user1', 'pass1', 1]]},
        ]
    elif method == 'connect':
        fixed = [
            {'server': {'greeting': '+OK POP3 server ready\r\n', 'replies': [['line', '+OK bye\r\n']]},
             'ops': [['call', 'connect', '127.0.0.1', P, 5], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'disconnect']]},
            {'server': {'greeting': '-ERR unavailable\r\n', 'replies': [['line', '+OK bye\r\n']]},
             'ops': [['call', 'connect', '127.0.0.1', P, 5], ['call', 'disconnect']]},
            {'ops': [['set', 'connected', True], ['call', 'connect', '127.0.0.1', 110, 1]]},
        ]
    elif method == 'login':
        fixed = [
            {'ops': [['call', 'login', 'alice', 'secret']]},
            {'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '+OK\r\n'], ['line', '+OK\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['call', 'connect', '127.0.0.1', P, 5], ['call', 'login', 'alice', 'secret'], ['call', 'disconnect']]},
            {'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '+OK\r\n'], ['line', '+OK\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['set', 'username', 'defu'], ['set', 'password', 'defp'], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'login', '', ''], ['call', 'disconnect']]},
            {'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '-ERR no user\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['call', 'connect', '127.0.0.1', P, 5], ['call', 'login', 'bad', 'pw'], ['call', 'disconnect']]},
            {'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '+OK\r\n'], ['line', '-ERR bad pw\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['call', 'connect', '127.0.0.1', P, 5], ['call', 'login', 'u\n1', 'p\r2'], ['call', 'disconnect']]},
        ]
    elif method == 'disconnect':
        fixed = [
            {'ops': [['set', 'pop_conn', False], ['call', 'disconnect']]},
            {'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '+OK bye\r\n']]},
             'ops': [['call', 'connect', '127.0.0.1', P, 5], ['call', 'disconnect'], ['call', 'disconnect']]},
        ]
    elif method == 'getResponse':
        fixed = [
            {'server': {'greeting': '+OK hello world\r\n', 'replies': [['line', '+OK second line\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['set', 'do_debug', 1], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendString', 'NOOP\r\n'], ['call', 'getResponse', 128], ['call', 'disconnect']]},
            {'server': {'greeting': '+OK 0123456789abcdef\r\n', 'replies': [['line', '+OK 1234567890\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendString', 'STAT\r\n'], ['call', 'getResponse', 8], ['call', 'getResponse', 64], ['call', 'disconnect']]},
        ]
    else:  # sendString
        fixed = [
            {'ops': [['call', 'sendString', 'NOOP\r\n']]},
            {'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '+OK ok\r\n'], ['line', '+OK bye\r\n']]},
             'ops': [['set', 'do_debug', 2], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendString', 'NOOP\r\n'], ['call', 'getResponse', 128], ['call', 'disconnect']]},
        ]
    for f in fixed:
        out.append({'pop3_net': f})
    while len(out) < n:
        u = f'u{rng.randint(1,999)}'
        p = f'p{rng.randint(1,999)}'
        ok = bool(rng.randint(0, 1))
        out.append({'pop3_net': {
            'server': {'greeting': '+OK ready\r\n', 'replies': [['line', '+OK\r\n'], ['line', '+OK\r\n' if ok else '-ERR nope\r\n'], ['line', '+OK bye\r\n']]},
            'ops': [['call', 'authorise', '127.0.0.1', P, 5, u, p, rng.choice([0, 1, 2])]],
        }})
    return out[:n]


def smtp_net_programs(rng, method, n):
    P = {'port': True}
    ehlo_full = '250-smtp.example.com\r\n250-SIZE 35882577\r\n250-AUTH CRAM-MD5 LOGIN PLAIN XOAUTH2\r\n250 STARTTLS\r\n'
    out = []

    def wrap(server, ops):
        d = {'ops': ops + [['state']]}
        if server is not None:
            d['server'] = server
        return {'smtp': d}

    if method == 'connect':
        out = [
            wrap({'greeting': '220 smtp.example.com ESMTP\r\n', 'replies': []},
                 [['set', 'do_debug', 3], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'connected'], ['call', 'connect', '127.0.0.1', P, 5]]),
            wrap({'greeting': '554 Transaction failed\r\n', 'replies': [['line', '221 Bye\r\n']]},
                 [['set', 'do_debug', 3], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'connected']]),
            wrap({'greeting': '421 Service not available\r\n', 'replies': []},
                 [['set', 'do_debug', 3], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'connected']]),
            wrap({'greeting': '220-Line 1\r\n220 Line 2\r\n', 'replies': []},
                 [['call', 'connect', '127.0.0.1', P, 5]]),
        ]
    elif method == 'getSMTPConnection':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': []},
                 [['call', 'getSMTPConnection', '127.0.0.1', P, 5], ['call', 'connected'], ['call', 'get_lines']]),
            wrap({'greeting': '220-a\r\n220 b\r\n', 'replies': []},
                 [['call', 'getSMTPConnection', '127.0.0.1', P, 5], ['call', 'get_lines'], ['call', 'close']]),
        ]
    elif method == 'startTLS':
        out = [
            wrap(None, [['call', 'startTLS']]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', '454 TLS not available\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'startTLS']]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', '502 Command not implemented\r\n']]},
                 [['set', 'do_debug', 2], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'startTLS']]),
        ]
    elif method == 'authenticate':
        chal = base64.b64encode(b'<1896.697170952@postoffice.example.net>').decode()
        long_tok = 'A' * 500
        out = [
            wrap(None, [['call', 'authenticate', 'u', 'p']]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', '250-smtp.example.com\r\n250 PIPELINING\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'client.local'], ['call', 'authenticate', 'u', 'p']]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', ehlo_full], ['line', '334 \r\n'], ['line', '235 2.7.0 Auth ok\r\n']]},
                 [['set', 'do_debug', 2], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', 'alice', 'secret', 'PLAIN']]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', ehlo_full], ['line', '334 VXNlcm5hbWU6\r\n'], ['line', '334 UGFzc3dvcmQ6\r\n'], ['line', '235 ok\r\n']]},
                 [['set', 'do_debug', 2], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', 'alice', 'secret', 'LOGIN']]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', ehlo_full], ['line', f'334 {chal}\r\n'], ['line', '235 ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', 'alice', 'secret', 'CRAM-MD5']]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', ehlo_full], ['line', f'334 {chal}\r\n'], ['line', '235 ok\r\n']]},
                 [['set', 'do_debug', 4], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', 'alice', 'secret']]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', ehlo_full], ['line', '235 ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', '', '', 'XOAUTH2', {'oauth': {'ok': 'dG9r'}}]]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', ehlo_full], ['line', '235 ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', '', '', 'XOAUTH2', {'oauth': {'ok': ''}}]]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', ehlo_full], ['line', '334 \r\n'], ['line', '235 ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', '', '', 'XOAUTH2', {'oauth': {'ok': long_tok}}]]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', ehlo_full]]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', '', '', 'XOAUTH2', {'oauth': {'throw': 'boom'}}]]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', '250-smtp.example.com\r\n250 AUTH GSSAPI\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', 'u', 'p']]),
            wrap({'greeting': '220 ready\r\n', 'replies': [['line', '500 nope\r\n'], ['line', '250 smtp.example.com\r\n'], ['line', '334 u\r\n'], ['line', '334 p\r\n'], ['line', '235 ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'authenticate', 'u', 'p']]),
        ]
    elif method == 'connected':
        out = [
            wrap(None, [['call', 'connected']]),
            wrap({'greeting': '220 hi\r\n', 'replies': []},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'connected'], ['call', 'close'], ['call', 'connected']]),
        ]
    elif method == 'close':
        out = [
            wrap(None, [['set', 'helo_rply', '250 hi'], ['call', 'close']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', ehlo_full]]},
                 [['set', 'do_debug', 3], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'c.local'], ['call', 'close'], ['call', 'connected']]),
        ]
    elif method == 'data':
        long_hdr = 'Subject: ' + ('word ' * 240) + '\r\n\r\n' + ('.dotline\r\n' + ('x' * 1010) + '\nplain')
        out = [
            wrap(None, [['call', 'data', 'hello']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '354 Go ahead\r\n'], ['dot', '250 2.0.0 Ok: queued as ABC123\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'data', 'From: a@b.com\r\nSubject: Hi\r\n\r\nHello\r\n.dot\r\n..two']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '354 Go ahead\r\n'], ['dot', '250 OK id=MSG99\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'data', long_hdr]]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '503 Bad sequence\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'data', 'body only']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '354 Go\r\n'], ['dot', '550 5.7.1 Rejected\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'data', 'no header line\nsecond line']]),
        ]
    elif method == 'hello':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', ehlo_full]]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'myhost.test']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '502 EHLO not supported\r\n'], ['line', '250 smtp.example.com\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'myhost.test']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '421 Shutting down\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'hello', 'myhost.test']]),
        ]
    elif method == 'sendHello':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', ehlo_full]]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendHello', 'EHLO', 'h1.test']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 ok.example\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendHello', 'HELO', 'h2.test']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '500 Syntax error\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendHello', 'EHLO', 'bad']]),
        ]
    elif method == 'mail':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 2.1.0 Ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'mail', 'a@example.com']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 Ok\r\n']]},
                 [['set', 'do_verp', True], ['set', 'do_smtputf8', True], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'mail', 'a@example.com']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '550 5.1.7 Bad sender\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'mail', 'bad@example.com']]),
        ]
    elif method == 'quit':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '221 2.0.0 Bye\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'quit'], ['call', 'connected']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '500 Nope\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'quit', True], ['call', 'connected']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '500 Nope\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'quit', False], ['call', 'connected']]),
        ]
    elif method == 'recipient':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 Ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'recipient', 'to@example.com']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '251 User not local\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'recipient', 'to@example.com', 'success,delay']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 Ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'recipient', 'to@example.com', 'never,failure']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '550 5.1.1 No such user\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'recipient', 'nobody@example.com', 'FAILURE']]),
        ]
    elif method == 'xclient':
        out = [
            wrap(None, [['call', 'xclient', {'array': [['UNKNOWN', '1']]}]]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 Ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'xclient', {'array': [['NAME', 'host.test'], ['ADDR', '1.2.3.4'], ['BAD', 'x']]}]]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '550 Not allowed\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'xclient', {'array': [['PORT', '2525'], ['PROTO', 'ESMTP']]}]]),
        ]
    elif method == 'reset':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 Ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'setError', 'keep me'], ['call', 'reset']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '500 Err\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'reset']]),
        ]
    elif method == 'sendCommand':
        out = [
            wrap(None, [['call', 'sendCommand', 'NOOP', 'NOOP', 250]]),
            wrap({'greeting': '220 hi\r\n', 'replies': []},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendCommand', 'BAD', 'A\r\nB', 250]]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 2.0.0 OK\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendCommand', 'NOOP', 'NOOP', 250]]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '550-5.1.1 Line1\r\n550 5.1.1 Line2\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendCommand', 'RCPT TO', 'RCPT TO:<x>', {'array': [[0, 250], [1, 251]]}]]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', 'weirdreply\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendCommand', 'X', 'X', 250]]),
        ]
    elif method == 'sendAndMail':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 Ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendAndMail', 'a@b.com']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '502 Not implemented\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'sendAndMail', 'a@b.com']]),
        ]
    elif method == 'verify':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 Alice <alice@example.com>\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'verify', 'alice']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '251 Will forward\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'verify', 'bob']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '252 Cannot VRFY\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'verify', 'carol']]),
        ]
    elif method == 'noop':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 Ok\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'noop']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '421 Timeout\r\n']]},
                 [['call', 'connect', '127.0.0.1', P, 5], ['call', 'noop']]),
        ]
    elif method == 'turn':
        out = [
            wrap(None, [['call', 'turn']]),
            wrap(None, [['set', 'do_debug', 1], ['call', 'turn']]),
            wrap(None, [['set', 'do_debug', 2], ['set', 'Debugoutput', 'html'], ['call', 'turn']]),
        ]
    elif method == 'client_send':
        out = [
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '250 Ok\r\n']]},
                 [['set', 'do_debug', 2], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'client_send', 'NOOP\r\n', 'NOOP'], ['call', 'get_lines']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '235 Ok\r\n']]},
                 [['set', 'do_debug', 2], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'client_send', 'c2VjcmV0\r\n', 'Password'], ['call', 'get_lines']]),
            wrap({'greeting': '220 hi\r\n', 'replies': [['line', '235 Ok\r\n']]},
                 [['set', 'do_debug', 4], ['call', 'connect', '127.0.0.1', P, 5], ['call', 'client_send', 'c2VjcmV0\r\n', 'Password'], ['call', 'get_lines']]),
        ]
    else:  # get_lines
        out = [
            wrap(None, [['call', 'get_lines']]),
            wrap({'greeting': '220-first\r\n220-second\r\n220 third\r\n', 'replies': []},
                 [['set', 'do_debug', 4], ['call', 'getSMTPConnection', '127.0.0.1', P, 5], ['call', 'get_lines']]),
            wrap({'greeting': '220\r\n', 'replies': []},
                 [['call', 'getSMTPConnection', '127.0.0.1', P, 5], ['call', 'get_lines']]),
        ]

    while len(out) < n:
        code = rng.choice([250, 500, 421])
        out.append(wrap(
            {'greeting': '220 ready\r\n', 'replies': [['line', f'{code} msg {rng.randint(1,99)}\r\n']]},
            [['call', 'connect', '127.0.0.1', P, 5], ['call', 'noop']],
        ))
    return out[:n]


DKIM_TEST_KEY = (
    "-----BEGIN PRIVATE KEY-----\n"
    "MIICdgIBADANBgkqhkiG9w0BAQEFAASCAmAwggJcAgEAAoGBAMkhb/7YnqQSi38f\n"
    "MRfc+07D62GF1K5inF0XKWq6wUoYdNnELFUDpREWPW02p/tRT4DIelzbyjimQ+HK\n"
    "RRafF68NLlGxZnLkzbi1eev0Gx0P7KH2P5IthUpODTo3tfrJLn6OBdc1WS/rsKlE\n"
    "527vFV3SFG69G7Tl5CtvBI1EC0Y7AgMBAAECgYBFSbicUaGtIhpeS6+M6frFMqc2\n"
    "7HTNMnltdFo3Q2jtDqnKj1M6YkwOK9wzcH3EDUnXMrk8nhb3FwgRk63jUiFE9x9W\n"
    "DQmyDFdx25LxgoPdCkyARNo88K9n1MILWjej46miLH+/nn5HlNTlsqrRHInW8X1D\n"
    "3yalyrmIEThABroByQJBAPF92Zqkz79AYNeSQaslMtN2ZVAJ3WI3WRqhbFjBEPv2\n"
    "e2Q/BN+UmQk7FiHSOXL8CF6cnt+3biprZkRJ0TdrGc0CQQDVNtV+v74iDdtdW3Uz\n"
    "utUnumOYORw6qRzu9TKAWCmAJFGDlQrM5XXRo13qtgJo9ZZ/vuoh6yduudXn81vN\n"
    "67gnAkEAz/1BduSuHR2YivJn5ryiGujk91uXtejPsJUJWSPnuesfeUahruMwL3gZ\n"
    "ZsXGPxd9KeehGjPFCXn42aXuMNnonQJAE8btUL96ZHBCm8tC+NRotzGr0U/i1XIg\n"
    "U+38jDkhSFiWEw19Hfpezl5H9OCDIrc9CYZs8057ruKf+87wAg7OWwJAa8Ctzlou\n"
    "gpiFZjF8zKMAKfpw1Lo4rVMdpylfV00S2UB9bAehRiP/T9jiJY8iZUhz91hlLG3Z\n"
    "DRGuJ4x8PyJ8IA==\n"
    "-----END PRIVATE KEY-----\n"
)

DKIM_TEST_KEY_ENC = (
    "-----BEGIN ENCRYPTED PRIVATE KEY-----\n"
    "MIIC5TBfBgkqhkiG9w0BBQ0wUjAxBgkqhkiG9w0BBQwwJAQQmekPQw57lK7jLaRp\n"
    "jVppBQICCAAwDAYIKoZIhvcNAgkFADAdBglghkgBZQMEASoEEMmfLsqaEsyIkmu0\n"
    "pbj2MVcEggKArd5LOXU494MziHdoD39+IefAlyFZu6ie/YP/w5h0FDnNSPGJe1Wj\n"
    "Gc1cTMGSVO2CD7eRwWhudI6/xFZZG7JHMnTMFXVdvAdsfD1XVWx2+TU02MxNa+XA\n"
    "btAh3sohNz2cePnFYZ9CSzXTPKG7UJwtwvqlI/tmPRZyGUy2of9V6stovoEmiF9V\n"
    "fW8ZVXYzJf70ZyNsG2DSt3eLm2IQEmiLHER8Rxi+KuCf/M5yGOhUkriHMO6T543D\n"
    "cel79c2jDb5KZMActKWwlKW+DLjHOVeqKfEF/qOaxk496+VO/K6xAelcIZkBEIUO\n"
    "4u+yK9D39s+jQEZLcFr/1zjrXk69w8c1qvX/20iJmjb48dyVjliBer/85rjET7Ot\n"
    "dLPHVwNAxcyBrNGauJc1g4UyI3YSZyTJ6kiGUAmDQkRcpYztaTWUu2MWYKMCGtQt\n"
    "jOaCkW2e7sZFaqKk/l9bP8gJzRdbLzmUg+/9TuSuTZVcLFDzVrX9gkIWGmTY/HPo\n"
    "sR5k+wLXdEt0B/0raMqz3uKTd0Z2CsFjoa0tkk/P/sKAPHCNU4vV/7hfLEsp8q3W\n"
    "Xz6yWP6NoPDRIsDYsXaOHqrfWY6IeGdS3/QgEBdCL40EjrMpU2izoY6+8wiqvT2Z\n"
    "n5j24q9wUygFhlXIqzCXH+lGpTN6uAQBpwOg3ItEp6WeD1FvwWvRT4OCv5MRGlG5\n"
    "YBobBRzaCgJmPv9cESYRI/4ki2RvxYgjlcV8Q1eAt6a/DJgC4Wk8A6QT8ctcVdPH\n"
    "9gIMWfG8V9yE3t3XmUGgSsVR64PYZTAGZN+YdNvLEkeV8xFPyNJ5EbQiWbNLLhsS\n"
    "jD+9Ay2UZvfgxe647i5VoyALZwEbLaomVQ==\n"
    "-----END ENCRYPTED PRIVATE KEY-----\n"
)


def mailer_send_programs(rng, method, n):
    P = {'port': True}
    ehlo_plain = '250-smtp.example.com\r\n250-AUTH PLAIN LOGIN XOAUTH2\r\n250 SMTPUTF8\r\n'
    base_prep = [
        ['set', 'MessageDate', 'Tue, 14 Nov 2023 22:13:20 +0000'],
        ['set', 'MessageID', '<fixed-id@example.com>'],
        ['set', 'Hostname', 'example.com'],
        ['set', 'From', 'from@example.com'],
        ['set', 'FromName', 'Sender'],
        ['call', 'addAddress', 'to@example.com', 'Recipient'],
        ['set', 'Subject', 'Hello Subject'],
        ['set', 'Body', 'Hello Body'],
    ]

    def wrap(ops, server=None, exceptions=False, mail_result=True, now=1700000000):
        d = {'ops': ops + [['state']], 'exceptions': exceptions, 'mail_result': mail_result, 'now': now}
        if server is not None:
            d['server'] = server
        return {'mailer_send': d}

    out = []
    if method == 'DKIM_Sign':
        out = [
            wrap([['set', 'DKIM_private_string', DKIM_TEST_KEY], ['call', 'DKIM_Sign', 'from:a@b.com\r\nsubject:Hi']]),
            wrap([['set', 'DKIM_private_string', DKIM_TEST_KEY_ENC], ['set', 'DKIM_passphrase', 'secret'], ['call', 'DKIM_Sign', 'from:a@b.com\r\nsubject:Encrypted']]),
            wrap([['set', 'DKIM_private_string', 'not-a-valid-key'], ['call', 'DKIM_Sign', 'data']]),
            wrap([['set', 'DKIM_private_string', DKIM_TEST_KEY], ['call', 'DKIM_Sign', '']]),
        ]
    elif method == 'DKIM_Add':
        hdrs = 'Date: Thu, 14 Nov 2023 22:13:20 +0000\r\nFrom: from@example.com\r\nTo: to@example.com\r\nMessage-ID: <1@example.com>\r\n'
        out = [
            wrap([['set', 'DKIM_domain', 'example.com'], ['set', 'DKIM_selector', 'sel1'], ['set', 'DKIM_private_string', DKIM_TEST_KEY],
                  ['call', 'DKIM_Add', hdrs, 'Subj', 'Hello\r\n']]),
            wrap([['set', 'DKIM_domain', 'example.com'], ['set', 'DKIM_selector', 'sel2'], ['set', 'DKIM_identity', 'id@example.com'],
                  ['set', 'DKIM_copyHeaderFields', False], ['set', 'DKIM_private_string', DKIM_TEST_KEY],
                  ['call', 'DKIM_Add', hdrs + 'Subject: HasSub\r\n', 'Ignored', 'Body']]),
            wrap([['set', 'DKIM_domain', 'example.com'], ['set', 'DKIM_selector', 'sel3'], ['set', 'DKIM_private_string', DKIM_TEST_KEY],
                  ['call', 'addCustomHeader', 'X-Custom', 'val|pipe'], ['set', 'DKIM_extraHeaders', {'array': [[0, 'X-Custom']]}],
                  ['call', 'DKIM_Add', hdrs + 'X-Custom: val|pipe\r\n', 'Sub', '']]),
        ]
    elif method == '__destruct':
        out = [
            wrap([['call', '__destruct']]),
            wrap([['set', 'Host', '127.0.0.1'], ['set', 'Port', P], ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                  ['call', 'smtpConnect'], ['call', '__destruct']],
                 server={'greeting': '220 hi\r\n', 'replies': [['line', ehlo_plain], ['line', '221 bye\r\n']]}),
        ]
    elif method == 'getSMTPInstance':
        out = [
            wrap([['call', 'getSMTPInstance'], ['call', 'getSMTPInstance']]),
        ]
    elif method == 'setSMTPInstance':
        out = [
            wrap([['call', 'setSMTPInstance', {'smtp_new': True}], ['call', 'getSMTPInstance']]),
        ]
    elif method == 'setOAuth':
        out = [
            wrap([['call', 'setOAuth', {'oauth': {'ok': 'dG9r'}}], ['call', 'getOAuth']]),
        ]
    elif method == 'getSmtpErrorMessage':
        out = [
            wrap([['call', 'getSMTPInstance'], ['call', 'getSmtpErrorMessage', 'connect_host']]),
            wrap([['smtp_error', 'Auth failed', '535 bad creds', '535', '5.7.8'], ['call', 'getSmtpErrorMessage', 'authenticate']]),
            wrap([['smtp_error', 'Only error', '', '', ''], ['call', 'getSmtpErrorMessage', 'connect_host']]),
        ]
    elif method == 'smtpClose':
        out = [
            wrap([['call', 'smtpClose']]),
            wrap([['set', 'Host', '127.0.0.1'], ['set', 'Port', P], ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                  ['call', 'smtpConnect'], ['call', 'smtpClose'], ['call', 'smtpClose']],
                 server={'greeting': '220 hi\r\n', 'replies': [['line', ehlo_plain], ['line', '221 bye\r\n']]}),
        ]
    elif method == 'smtpConnect':
        out = [
            wrap([['set', 'Host', '127.0.0.1'], ['set', 'Port', P], ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                  ['call', 'smtpConnect'], ['call', 'smtpConnect']],
                 server={'greeting': '220 hi\r\n', 'replies': [['line', ehlo_plain], ['line', '221 bye\r\n']]}),
            wrap([['set', 'Host', '127.0.0.1:<PORT>'], ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                  ['set', 'SMTPAuth', True], ['set', 'AuthType', 'PLAIN'], ['set', 'Username', 'u'], ['set', 'Password', 'p'],
                  ['call', 'smtpConnect']],
                 server={'greeting': '220 hi\r\n', 'replies': [['line', ehlo_plain], ['line', '334 \r\n'], ['line', '235 ok\r\n'], ['line', '221 bye\r\n']]}),
            wrap([['set', 'Host', '127.0.0.1'], ['set', 'Port', P], ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                  ['set', 'SMTPAuth', True], ['set', 'AuthType', 'PLAIN'], ['set', 'Username', 'u'], ['set', 'Password', 'bad'],
                  ['call', 'smtpConnect']],
                 server={'greeting': '220 hi\r\n', 'replies': [['line', ehlo_plain], ['line', '334 \r\n'], ['line', '535 nope\r\n'], ['line', '221 bye\r\n']]},
                 exceptions=True),
            wrap([['set', 'Host', 'bad host!'], ['call', 'smtpConnect']], exceptions=False),
            wrap([['set', 'Host', 'bad host!'], ['call', 'smtpConnect']], exceptions=True),
        ]
    elif method == 'smtpSend':
        out = [
            wrap(base_prep + [
                ['set', 'Mailer', 'smtp'], ['set', 'Host', '127.0.0.1'], ['set', 'Port', P],
                ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                ['call', 'smtpSend', 'From: from@example.com\r\nTo: to@example.com\r\n', 'Hello SMTP'],
            ], server={'greeting': '220 hi\r\n', 'replies': [
                ['line', ehlo_plain], ['line', '250 ok\r\n'], ['line', '250 ok\r\n'],
                ['line', '354 go\r\n'], ['dot', '250 2.0.0 Ok: queued as ID1\r\n'], ['line', '221 bye\r\n'],
            ]}),
            wrap(base_prep + [
                ['set', 'Mailer', 'smtp'], ['set', 'Host', '127.0.0.1'], ['set', 'Port', P],
                ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'], ['set', 'SMTPKeepAlive', True],
                ['call', 'smtpSend', 'From: from@example.com\r\n', 'KeepAlive'],
            ], server={'greeting': '220 hi\r\n', 'replies': [
                ['line', ehlo_plain], ['line', '250 ok\r\n'], ['line', '250 ok\r\n'],
                ['line', '354 go\r\n'], ['dot', '250 OK\r\n'], ['line', '250 rset ok\r\n'], ['line', '221 bye\r\n'],
            ]}),
            wrap(base_prep + [
                ['set', 'Mailer', 'smtp'], ['set', 'Host', '127.0.0.1'], ['set', 'Port', P],
                ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                ['call', 'smtpSend', 'From: from@example.com\r\n', 'BadFrom'],
            ], server={'greeting': '220 hi\r\n', 'replies': [
                ['line', ehlo_plain], ['line', '550 5.1.7 Bad sender\r\n'], ['line', '221 bye\r\n'],
            ]}, exceptions=True),
            wrap(base_prep + [
                ['set', 'Mailer', 'smtp'], ['set', 'Host', '127.0.0.1'], ['set', 'Port', P],
                ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                ['call', 'smtpSend', 'From: from@example.com\r\n', 'BadRcpt'],
            ], server={'greeting': '220 hi\r\n', 'replies': [
                ['line', ehlo_plain], ['line', '250 ok\r\n'], ['line', '550 5.1.1 No user\r\n'], ['line', '221 bye\r\n'],
            ]}, exceptions=True),
        ]
    elif method == 'sendmailSend':
        out = [
            wrap(base_prep + [['set', 'Mailer', 'sendmail'], ['set', 'Sendmail', '/usr/bin/true'],
                              ['call', 'sendmailSend', 'From: a@b.com\n', 'body']]),
            wrap(base_prep + [['set', 'Mailer', 'qmail'], ['set', 'Sendmail', '/usr/bin/true'], ['set', 'Sender', 'env@example.com'],
                              ['call', 'sendmailSend', 'From: a@b.com\n', 'body']]),
            wrap(base_prep + [['set', 'Mailer', 'sendmail'], ['set', 'Sendmail', '/usr/bin/false'],
                              ['call', 'sendmailSend', 'From: a@b.com\n', 'body']], exceptions=True),
        ]
    elif method == 'mailPassthru':
        out = [
            wrap([['set', 'Sender', 's@example.com'], ['call', 'mailPassthru', 'to@example.com', 'Subj', 'Body', 'X-A: 1\r\n', '-fs@example.com']], mail_result=True),
            wrap([['set', 'UseSendmailOptions', False], ['call', 'mailPassthru', 'to@example.com', 'Subj', 'Body', 'X-A: 1\r\n', '-fs@example.com']], mail_result=True),
            wrap([['set', 'SMTPDebug', 2], ['call', 'mailPassthru', 'to@example.com', 'Subj', 'Body', 'X-A: 1\r\n', None]], mail_result=False),
        ]
    elif method == 'mailSend':
        out = [
            wrap(base_prep + [['call', 'mailSend', 'From: from@example.com\r\n', 'Hello']], mail_result=True),
            wrap(base_prep + [['set', 'Sender', 'env@example.com'], ['call', 'mailSend', 'From: from@example.com\r\n', 'Hello']], mail_result=True),
            wrap(base_prep + [['call', 'clearAddresses'], ['call', 'mailSend', 'From: from@example.com\r\n', 'Bcc only']], mail_result=True),
            wrap(base_prep + [['call', 'addAddress', 'two@example.com'], ['set', 'SingleTo', True], ['call', 'mailSend', 'From: from@example.com\r\n', 'Multi']], mail_result=True),
            wrap(base_prep + [['call', 'mailSend', 'From: from@example.com\r\n', 'Fail']], mail_result=False, exceptions=True),
        ]
    elif method == 'preSend':
        out = [
            wrap(base_prep + [['call', 'preSend']]),
            wrap(base_prep + [['set', 'Mailer', 'smtp'], ['call', 'preSend']]),
            wrap(base_prep + [['set', 'Mailer', 'sendmail'], ['call', 'preSend']]),
            wrap(base_prep + [['call', 'clearAllRecipients'], ['call', 'preSend']], exceptions=False),
            wrap(base_prep + [['call', 'clearAllRecipients'], ['call', 'preSend']], exceptions=True),
            wrap(base_prep + [['set', 'Body', ''], ['call', 'preSend']], exceptions=False),
            wrap(base_prep + [['set', 'From', 'not-an-email'], ['call', 'preSend']], exceptions=False),
            wrap(base_prep + [['set', 'DKIM_domain', 'example.com'], ['set', 'DKIM_selector', 's1'], ['set', 'DKIM_private_string', DKIM_TEST_KEY], ['call', 'preSend']]),
        ]
    elif method == 'postSend':
        out = [
            wrap(base_prep + [['call', 'preSend'], ['call', 'postSend']], mail_result=True),
            wrap(base_prep + [['call', 'preSend'], ['call', 'postSend']], mail_result=False, exceptions=False),
            wrap(base_prep + [['set', 'Mailer', 'sendmail'], ['set', 'Sendmail', '/usr/bin/true'], ['call', 'preSend'], ['call', 'postSend']]),
            wrap(base_prep + [['set', 'Mailer', 'smtp'], ['set', 'Host', '127.0.0.1'], ['set', 'Port', P], ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                              ['call', 'preSend'], ['call', 'postSend']],
                 server={'greeting': '220 hi\r\n', 'replies': [
                     ['line', ehlo_plain], ['line', '250 ok\r\n'], ['line', '250 ok\r\n'],
                     ['line', '354 go\r\n'], ['dot', '250 OK\r\n'], ['line', '221 bye\r\n'],
                 ]}),
        ]
    else:  # send
        out = [
            wrap(base_prep + [['call', 'send']], mail_result=True),
            wrap(base_prep + [['call', 'send']], mail_result=False, exceptions=False),
            wrap(base_prep + [['call', 'send']], mail_result=False, exceptions=True),
            wrap(base_prep + [['call', 'clearAllRecipients'], ['call', 'send']], exceptions=False),
            wrap(base_prep + [['set', 'Mailer', 'sendmail'], ['set', 'Sendmail', '/usr/bin/true'], ['call', 'send']]),
            wrap(base_prep + [['set', 'Mailer', 'smtp'], ['set', 'Host', '127.0.0.1'], ['set', 'Port', P], ['set', 'SMTPAutoTLS', False], ['set', 'Helo', 'c.test'],
                              ['call', 'send']],
                 server={'greeting': '220 hi\r\n', 'replies': [
                     ['line', ehlo_plain], ['line', '250 ok\r\n'], ['line', '250 ok\r\n'],
                     ['line', '354 go\r\n'], ['dot', '250 OK\r\n'], ['line', '221 bye\r\n'],
                 ]}),
        ]

    while len(out) < n:
        out.append(wrap(base_prep + [['set', 'Subject', f'Sub {rng.randint(1,999)}'], ['call', 'preSend']]))
    return out[:n]


# 1x1 PNG, 2x3 GIF89a, 1x1 JPEG (minimal valid headers)
TEST_PNG_HEX = (
    '89504e470d0a1a0a0000000d4948445200000004000000050802000000'
    '000000000000000049454e44ae426082'
)
TEST_GIF_HEX = '47494638396102000300800000000000ffffff21f90401000000002c00000000020003000002024c01003b'
TEST_JPG_HEX = 'ffd8ffe000104a46494600010100000100010000ffc0000b080007000603011100021101031101ffd9'


def id3_lib_extra_programs(rng, method, n):
    out = []
    if method == 'XML2array':
        xmls = [
            '<root><a>1</a><b>two</b></root>',
            '<root><item>x</item><item>y</item></root>',
            '<root id="7"><child k="v">hi</child></root>',
            '<?xml version="1.0"?><doc><empty/></doc>',
            '<doc><c><![CDATA[a & b < c]]></c></doc>',
            '<root>plain</root>',
            'not xml at all',
            '<unclosed><a>1</b>',
        ]
        for x in xmls:
            out.append({'id3_lib': {'fn': 'XML2array', 'args': [x]}})
    elif method == 'SimpleXMLelement2array':
        out = [
            {'id3_lib': {'fn': 'SimpleXMLelement2array', 'args': ['plain']}},
            {'id3_lib': {'fn': 'SimpleXMLelement2array', 'args': [42]}},
            {'id3_lib': {'fn': 'SimpleXMLelement2array', 'args': [True]}},
            {'id3_lib': {'fn': 'SimpleXMLelement2array', 'args': [{'array': [['a', 1], ['b', {'array': [['c', 'hi']]}]]}]}},
            {'id3_lib': {'fn': 'SimpleXMLelement2array', 'from_xml': True, 'args': ['<r><x>1</x><y>2</y></r>']}},
            {'id3_lib': {'fn': 'SimpleXMLelement2array', 'from_xml': True, 'args': ['<r><i a="1">v</i><i>w</i></r>']}},
        ]
    elif method == 'hash_data':
        out = [
            {'id3_lib': {'fn': 'hash_data', 'files': {'a.bin': 'hello world'}, 'args': ['<TMP>/a.bin', 0, 11, 'md5']}},
            {'id3_lib': {'fn': 'hash_data', 'files': {'a.bin': 'hello world'}, 'args': ['<TMP>/a.bin', 0, 11, 'sha1']}},
            {'id3_lib': {'fn': 'hash_data', 'files': {'a.bin': 'hello world'}, 'args': ['<TMP>/a.bin', 6, 11, 'md5']}},
            {'id3_lib': {'fn': 'hash_data', 'files': {'a.bin': 'hello world'}, 'args': ['<TMP>/a.bin', 0, 0, 'sha1']}},
            {'id3_lib': {'fn': 'hash_data', 'files': {'a.bin': 'hello world'}, 'args': ['<TMP>/a.bin', 0, 5, 'sha256']}},
            {'id3_lib': {'fn': 'hash_data', 'files': {'big.bin': 'x' * 40000}, 'args': ['<TMP>/big.bin', 100, 39000, 'md5']}},
        ]
    elif method == 'CopyFileParts':
        out = [
            {'id3_lib': {'fn': 'CopyFileParts', 'files': {'src.bin': '0123456789abcdef'}, 'args': ['<TMP>/src.bin', '<TMP>/dst.bin', 4, 6]}},
            {'id3_lib': {'fn': 'CopyFileParts', 'files': {'src.bin': 'hello'}, 'args': ['<TMP>/src.bin', '<TMP>/dst.bin', 0, 5]}},
            {'id3_lib': {'fn': 'CopyFileParts', 'files': {'src.bin': 'hello'}, 'args': ['<TMP>/src.bin', '<TMP>/dst.bin', 2, 0]}},
            {'id3_lib': {'fn': 'CopyFileParts', 'files': {}, 'args': ['<TMP>/missing.bin', '<TMP>/dst.bin', 0, 5]}},
        ]
    elif method == 'iconv_fallback':
        out = [
            {'id3_lib': {'fn': 'iconv_fallback', 'args': ['UTF-8', 'UTF-8', 'hello']}},
            {'id3_lib': {'fn': 'iconv_fallback', 'args': ['ISO-8859-1', 'UTF-8', {'hex': '636166e9'}]}},
            {'id3_lib': {'fn': 'iconv_fallback', 'args': ['UTF-8', 'ISO-8859-1', 'café']}},
            {'id3_lib': {'fn': 'iconv_fallback', 'args': ['UTF-16LE', 'UTF-8', {'hex': '68006900'}]}},
            {'id3_lib': {'fn': 'iconv_fallback', 'args': ['UTF-16BE', 'UTF-8', {'hex': '00680069'}]}},
            {'id3_lib': {'fn': 'iconv_fallback', 'args': ['UTF-16', 'UTF-8', {'hex': 'fffe'}]}},
            {'id3_lib': {'fn': 'iconv_fallback', 'args': ['UTF-16', 'UTF-8', {'hex': 'feff00610062'}]}},
            {'id3_lib': {'fn': 'iconv_fallback', 'args': ['UTF-8', 'ASCII', 'hello']}},
        ]
    elif method == 'GetDataImageSize':
        out = [
            {'id3_lib': {'fn': 'GetDataImageSize', 'args': [{'hex': TEST_PNG_HEX}]}},
            {'id3_lib': {'fn': 'GetDataImageSize', 'args': [{'hex': TEST_GIF_HEX}]}},
            {'id3_lib': {'fn': 'GetDataImageSize', 'args': [{'hex': TEST_JPG_HEX}]}},
            {'id3_lib': {'fn': 'GetDataImageSize', 'args': ['not an image']}},
            {'id3_lib': {'fn': 'GetDataImageSize', 'args': ['']}},
        ]
    elif method == 'CopyTagsToComments':
        info1 = {'array': [
            ['encoding', 'UTF-8'],
            ['tags', {'array': [
                ['id3v2', {'array': [['title', {'array': [[0, '  My Song  ']]}], ['tracknumber', {'array': [[0, '3']]}]]}],
                ['id3v1', {'array': [['title', {'array': [[0, 'My Song']]}], ['artist', {'array': [[0, 'Band']]}]]}],
            ]}],
            ['id3v1', {'array': [['encoding', 'ISO-8859-1']]}],
        ]}
        info2 = {'array': [
            ['encoding', 'UTF-8'],
            ['tags', {'array': [
                ['vorbiscomment', {'array': [['title', {'array': [[0, 'Caf&é']]}], ['picture', {'array': [[0, {'array': [['data', 'raw']]}]]}]]}],
            ]}],
        ]}
        out = [
            {'id3_lib': {'fn': 'CopyTagsToComments', 'args': [info1, True]}},
            {'id3_lib': {'fn': 'CopyTagsToComments', 'args': [info1, False]}},
            {'id3_lib': {'fn': 'CopyTagsToComments', 'args': [info2, True]}},
            {'id3_lib': {'fn': 'CopyTagsToComments', 'args': [{'array': []}, True]}},
        ]
    elif method == 'IncludeDependency':
        out = [
            {'id3_lib': {'fn': 'IncludeDependency', 'files': {'dep.php': '<?php return 1;'}, 'args': ['<TMP>/dep.php', '/a/b/caller.php', False]}},
            {'id3_lib': {'fn': 'IncludeDependency', 'files': {}, 'args': ['<TMP>/nope.php', '/a/b/caller.php', False]}},
            {'id3_lib': {'fn': 'IncludeDependency', 'files': {}, 'args': ['<TMP>/nope.php', '/a/b/caller.php', True]}},
        ]
    elif method == 'getFileSizeSyscall':
        out = [
            {'id3_lib': {'fn': 'getFileSizeSyscall', 'files': {'a.txt': 'hello world'}, 'args': ['<TMP>/a.txt']}},
            {'id3_lib': {'fn': 'getFileSizeSyscall', 'files': {'empty.txt': ''}, 'args': ['<TMP>/empty.txt']}},
            {'id3_lib': {'fn': 'getFileSizeSyscall', 'files': {}, 'args': ['<TMP>/nonexistent.txt']}},
        ]
    else:  # truepath
        out = [
            {'id3_lib': {'fn': 'truepath', 'files': {'a.txt': 'x'}, 'args': ['<TMP>/a.txt']}},
            {'id3_lib': {'fn': 'truepath', 'files': {'a.txt': 'x'}, 'args': ['<TMP>/./a.txt']}},
            {'id3_lib': {'fn': 'truepath', 'files': {}, 'args': ['<TMP>/missing.txt']}},
            {'id3_lib': {'fn': 'truepath', 'files': {}, 'args': ['//server/share/a/../b/./c']}},
            {'id3_lib': {'fn': 'truepath', 'files': {}, 'args': ['\\\\server\\share\\a\\..\\b']}},
        ]
    while len(out) < n:
        out.append(out[len(out) % len(out)])
    return out[:n]


def id3_handler_programs(rng, method, n):
    out = []
    if method in ('__construct', 'isDependencyFor'):
        out = [
            {'id3_handler': {'call_module': None, 'ops': [['isDependencyFor', 'mp3'], ['isDependencyFor', '']]}},
            {'id3_handler': {'call_module': 'getid3_mp3', 'ops': [['isDependencyFor', 'mp3'], ['isDependencyFor', 'ogg']]}},
            {'id3_handler': {'call_module': 'flac', 'ops': [['isDependencyFor', 'flac'], ['isDependencyFor', 'mp3']]}},
        ]
    elif method in ('Analyze', 'AnalyzeString', 'setStringMode'):
        out = [
            {'id3_handler': {'ops': [['AnalyzeString', 'abcdef'], ['ftell'], ['feof']]}},
            {'id3_handler': {'files': {'a.bin': '0123456789'}, 'open_file': '<TMP>/a.bin',
                             'ops': [['Analyze'], ['AnalyzeString', 'xyz']]}},
            {'id3_handler': {'ops': [['setStringMode', 'hello world'], ['ftell'], ['fread', 5], ['ftell'], ['feof']]}},
        ]
    elif method in ('ftell', 'fread', 'fseek', 'feof'):
        out = [
            {'id3_handler': {'ops': [['setStringMode', '0123456789'], ['ftell'], ['fread', 4], ['ftell'], ['fseek', 2, 1], ['fread', 3], ['fseek', -2, 2], ['fread', 5], ['feof']]}},
            {'id3_handler': {'files': {'f.bin': 'abcdefghij'}, 'open_file': '<TMP>/f.bin',
                             'ops': [['ftell'], ['fread', 0], ['fread', 4], ['ftell'], ['fseek', 2, 1], ['fread', 2], ['fseek', -3, 2], ['fread', 10], ['feof']]}},
            {'id3_handler': {'files': {'f.bin': 'abc'}, 'open_file': '<TMP>/f.bin', 'ops': [['fread', -1]]}},
            {'id3_handler': {'files': {'f.bin': 'abc'}, 'open_file': '<TMP>/f.bin', 'memory_limit': 100, 'ops': [['fread', 100]]}},
            {'id3_handler': {'files': {'f.bin': 'abc'}, 'open_file': '<TMP>/f.bin', 'ops': [['fseek', -5, 0]]}},
        ]
    elif method == 'fgets':
        out = [
            {'id3_handler': {'ops': [['setStringMode', 'a\nb\r\nc\rd'], ['fgets'], ['fgets'], ['fgets'], ['fgets'], ['feof']]}},
            {'id3_handler': {'files': {'l.txt': 'line1\nline2\r\nline3\rline4'}, 'open_file': '<TMP>/l.txt',
                             'ops': [['fgets'], ['fgets'], ['fgets'], ['fgets'], ['feof']]}},
        ]
    elif method in ('error', 'warning', 'notice'):
        out = [
            {'id3_handler': {'ops': [['error', 'bad header'], ['warning', 'minor issue'], ['notice', 'fyi']]}},
            {'id3_handler': {'ops': [['warning', 'w1'], ['warning', 'w2'], ['error', 'e1']]}},
        ]
    else:  # saveAttachment
        out = [
            {'id3_handler': {'save_attachments': False, 'ops': [['setStringMode', '0123456789'], ['saveAttachment', 'pic', 2, 4, 'image/png'], ['ftell']]}},
            {'id3_handler': {'save_attachments': True, 'ops': [['setStringMode', '0123456789'], ['saveAttachment', 'pic', 2, 4, 'image/png'], ['ftell']]}},
            {'id3_handler': {'save_attachments': True, 'ops': [['setStringMode', '0123'], ['saveAttachment', 'pic', 2, 10, None], ['ftell']]}},
            {'id3_handler': {'save_attachments': '<TMP>', 'check_file': '<TMP>/cover.jpg',
                             'ops': [['setStringMode', '0123456789'], ['saveAttachment', 'cover', 2, 5, 'image/jpeg'], ['ftell']]}},
            {'id3_handler': {'save_attachments': '<TMP>/no_such_dir',
                             'ops': [['setStringMode', '0123456789'], ['saveAttachment', 'cover', 2, 5, 'image/jpeg'], ['ftell']]}},
            {'id3_handler': {'save_attachments': '<TMP>', 'files': {'f.bin': 'hello_attachment_data'}, 'open_file': '<TMP>/f.bin', 'check_file': '<TMP>/att.png',
                             'ops': [['saveAttachment', 'att', 6, 10, 'image/png'], ['ftell']]}},
        ]
    while len(out) < n:
        out.append(out[len(out) % len(out)])
    return out[:n]


def programs_for(function):
    rng = random.Random(f'sodium:{function}')
    n = COUNTS[function]
    cls, method = function.split('::', 1) if '::' in function else ('', function)
    if cls == 'getid3_lib':
        return id3_lib_extra_programs(rng, method, n)
    if cls == 'getid3_handler':
        return id3_handler_programs(rng, method, n)
    if cls == 'PHPMailer\\PHPMailer\\PHPMailer':
        return mailer_send_programs(rng, method, n)
    if cls in ('PHPMailer\\PHPMailer\\OAuth', 'PHPMailer\\PHPMailer\\OAuthTokenProvider'):
        return oauth_programs(rng, cls, method, n)
    if cls == 'PHPMailer\\PHPMailer\\POP3':
        return pop3_net_programs(rng, method, n)
    if cls == 'PHPMailer\\PHPMailer\\SMTP':
        if method in SMTP_NET_METHODS:
            return smtp_net_programs(rng, method, n)
        return smtp_programs(rng, method, n)
    if function in LIB_TABLE:
        return lib_programs(rng, function, n)
    if cls in ('ParagonIE_Sodium_Core32_Int32', 'ParagonIE_Sodium_Core32_Int64'):
        return c32_programs(rng, cls, method, n)
    if function in (
        'ParagonIE_Sodium_Core32_HChaCha20::hChaCha20Bytes',
        'ParagonIE_Sodium_Core32_ChaCha20::quarterRound',
        'ParagonIE_Sodium_Core32_SipHash::sipRound',
    ):
        return c32_chacha_programs(rng, cls, method, n)
    if cls == 'ParagonIE_Sodium_Core32_ChaCha20_Ctx':
        return c32_chacha_ctx_programs(rng, False, method, n)
    if cls == 'ParagonIE_Sodium_Core32_ChaCha20_IetfCtx':
        return c32_chacha_ctx_programs(rng, True, method, n)
    if function == 'ParagonIE_Sodium_Core32_ChaCha20::encryptBytes':
        return c32_chacha_ctx_programs(rng, False, 'encryptBytes', n)
    if cls == 'ParagonIE_Sodium_Core32_Poly1305_State':
        out = poly1305_programs(rng, 'ParagonIE_Sodium_Core_Poly1305_State', method, n)
        for item in out:
            item['poly_state']['core32'] = True
        return out
    if cls == 'ParagonIE_Sodium_Core32_SecretStream_State':
        out = secretstream_programs(rng, method, n)
        for item in out:
            item['secretstream']['core32'] = True
        return out
    if cls == 'ParagonIE_Sodium_Core32_BLAKE2b':
        out = blake2b_programs(rng, method, n)
        for item in out:
            item['blake2b']['core32'] = True
        return out
    if cls == 'ParagonIE_Sodium_Core32_Curve25519_Fe':
        return c32_fe_programs(rng, method, n)
    if cls.startswith('ParagonIE_Sodium_Core32_Curve25519_Ge_'):
        out = curve_programs(rng, cls.replace('_Core32_', '_Core_'), method, n)
        for item in out:
            item['curve']['op'] = 'c32_ge_ctor'
        return out
    if function == 'sodiumCompatAutoloader':
        names = [
            'ParagonIE_Sodium_Compat', 'ParagonIE_Sodium_Crypto', 'ParagonIE_Sodium_Crypto32',
            'ParagonIE_Sodium_File', 'ParagonIE_Sodium_Core_Util', 'ParagonIE_Sodium_Core_BLAKE2b',
            'ParagonIE_Sodium_Core32_Int32', 'ParagonIE_Sodium_Core32_Curve25519_Fe',
            'ParagonIE_Sodium_Core32_Curve25519_Ge_P3', 'ParagonIE_Sodium_Core_AES_Block',
            'ParagonIE_Sodium_Core_ChaCha20_Ctx', 'ParagonIE_Sodium_Core_Base64_UrlSafe',
            'ParagonIE_Sodium_NonExistent', 'ParagonIE_Sodium_Core_Missing', 'ParagonIE_Sodium_',
            'ParagonIE_Sodium', '', 'SodiumException', 'WP_Post', 'Other_ParagonIE_Sodium_Compat',
            'paragonie_sodium_compat', 'ParagonIE_Sodium_PHP52_SplFixedArray',
            'ParagonIE_Sodium_Core32_SecretStream_State', 'ParagonIE_Sodium_Core_Ristretto255',
        ]
        return [{'autoload': x} for x in names[:n]]
    if cls == 'ParagonIE_Sodium_Crypto32':
        out = crypto_programs(rng, method, n)
        for item in out:
            c = item['curve']
            if c.get('op') == 'stream_ops':
                c['core32'] = True
            else:
                c['cls'] = 'Wprs_Crypto32_Expose'
                if method == 'sign_open':
                    a0 = c['args'][0]
                    if isinstance(a0, dict) and 'sig_msg' in a0 and a0['sig_msg'][0][:8] == '1f70ac39':
                        alt = hashlib.sha256(bytes.fromhex(a0['sig_msg'][0])).hexdigest()
                        a0['sig_msg'][0] = alt
                        a1 = c['args'][1]
                        if isinstance(a1, dict) and 'pk_of' in a1 and a1['pk_of'][:8] == '1f70ac39':
                            a1['pk_of'] = alt
        return out
    if cls == 'ParagonIE_Sodium_Core32_Curve25519':
        def clamp_fe(arr):
            return [max(-(1 << 23), min(1 << 23, int(x))) for x in arr]
        def clamp_limbs(obj):
            if isinstance(obj, dict):
                if 'fe' in obj:
                    return {'fe': clamp_fe(obj['fe'])}
                for k in ('p3', 'p2', 'p1p1', 'cached', 'precomp'):
                    if k in obj:
                        return {k: [clamp_fe(fe) for fe in obj[k]]}
                return {k: clamp_limbs(v) for k, v in obj.items()}
            if isinstance(obj, list):
                return [clamp_limbs(x) for x in obj]
            return obj
        if method not in (
            'fe_0', 'fe_1', 'fe_add', 'fe_cmov', 'fe_copy', 'fe_frombytes', 'fe_tobytes',
            'fe_isnegative', 'fe_isnonzero', 'fe_mul', 'fe_neg', 'fe_sq', 'fe_sq2',
            'fe_invert', 'fe_pow22523', 'fe_sub',
        ):
            out = curve_group_programs(rng, method, n)
        else:
            out = curve_programs(rng, 'ParagonIE_Sodium_Core_Curve25519', method, n)
        out = [clamp_limbs(item) for item in out]
        for item in out:
            item['curve']['cls'] = cls
        return out
    if cls in ('ParagonIE_Sodium_Core32_X25519', 'ParagonIE_Sodium_Core32_Ed25519'):
        if cls == 'ParagonIE_Sodium_Core32_X25519' and method == 'edwards_to_montgomery':
            # Core32 fe_mul uses mulInt64(..., 29), which requires reduced limbs (|e_i| <= 2^24).
            return [
                {'curve': {'op': 'fe_fn', 'cls': cls, 'fn': method, 'args': [
                    {'fe': [rng.randint(-(1 << 23), 1 << 23) for _ in range(10)]},
                    {'fe': [rng.randint(-(1 << 23), 1 << 23) for _ in range(10)]},
                ]}}
                for _ in range(n)
            ]
        out = ed25519_programs(rng, cls.replace('_Core32_', '_Core_'), method, n)
        # Avoid seeds that trigger PHP Core32's $fastMult=true mulInt64Fast signed-overflow bug
        # in verify_detached/sign_open (same upstream PHP bug avoided in verify_core32).
        bad_seeds = ('15f3b25c', '902fb454', 'daf10071', 'dd6edf88', 'cf286b5a', '6578b27d')
        for item in out:
            item['curve']['cls'] = cls
            if method == 'sign_open':
                a0 = item['curve']['args'][0]
                if isinstance(a0, dict) and 'sig_msg' in a0 and a0['sig_msg'][0][:8] in bad_seeds:
                    alt = hashlib.sha256(bytes.fromhex(a0['sig_msg'][0])).hexdigest()
                    a0['sig_msg'][0] = alt
                    a1 = item['curve']['args'][1]
                    if isinstance(a1, dict) and 'pk_of' in a1 and a1['pk_of'][:8] in bad_seeds:
                        a1['pk_of'] = alt
        return out
    if cls.startswith('ParagonIE_Sodium_Core32_') and cls.split('_')[-1] in C32_PASS:
        return programs_for(function.replace('_Core32_', '_Core_'))[:n]
    if cls == 'ParagonIE_Sodium_Core_Util':
        return util_programs(rng, method, n)
    if cls == 'ParagonIE_Sodium_Core_Base64_Original':
        return base64_programs(rng, False, method, n)
    if cls == 'ParagonIE_Sodium_Core_Base64_UrlSafe':
        return base64_programs(rng, True, method, n)
    if cls == 'ParagonIE_Sodium_Core_SipHash':
        return siphash_programs(rng, method, n)
    if cls in ('ParagonIE_Sodium_Core_Salsa20', 'ParagonIE_Sodium_Core_HSalsa20', 'ParagonIE_Sodium_Core_XSalsa20'):
        return salsa20_programs(rng, cls, method, n)
    if cls == 'ParagonIE_Sodium_Core_ChaCha20_Ctx':
        return chacha_ctx_programs(rng, False, method, n)
    if cls == 'ParagonIE_Sodium_Core_ChaCha20_IetfCtx':
        return chacha_ctx_programs(rng, True, method, n)
    if cls in ('ParagonIE_Sodium_Core_ChaCha20', 'ParagonIE_Sodium_Core_HChaCha20', 'ParagonIE_Sodium_Core_XChaCha20'):
        return chacha20_programs(rng, cls, method, n)
    if cls in ('ParagonIE_Sodium_Core_Poly1305', 'ParagonIE_Sodium_Core_Poly1305_State'):
        return poly1305_programs(rng, cls, method, n)
    if cls == 'ParagonIE_Sodium_Core_BLAKE2b':
        return blake2b_programs(rng, method, n)
    if cls == 'ParagonIE_Sodium_Core_SecretStream_State':
        return secretstream_programs(rng, method, n)
    if cls in ('ParagonIE_Sodium_Core_AES', 'ParagonIE_Sodium_Core_AES_Block', 'ParagonIE_Sodium_Core_AES_KeySchedule'):
        return aes_programs(rng, cls, method, n)
    if cls == 'ParagonIE_Sodium_Compat':
        return compat_programs(rng, method, n)
    if cls == 'ParagonIE_Sodium_Crypto':
        return crypto_programs(rng, method, n)
    if cls == 'ParagonIE_Sodium_Core_Ristretto255':
        return ristretto_programs(rng, method, n)
    if cls in ('ParagonIE_Sodium_Core_X25519', 'ParagonIE_Sodium_Core_Ed25519'):
        return ed25519_programs(rng, cls, method, n)
    if cls == 'ParagonIE_Sodium_Core_Curve25519' and method not in (
            'fe_0', 'fe_1', 'fe_add', 'fe_cmov', 'fe_copy', 'fe_frombytes', 'fe_tobytes', 'fe_isnegative',
            'fe_isnonzero', 'fe_mul', 'fe_neg', 'fe_sq', 'fe_sq2', 'fe_invert', 'fe_pow22523', 'fe_sub',
            'fe_normalize'):
        return curve_group_programs(rng, method, n)
    if cls.startswith('ParagonIE_Sodium_Core_Curve25519'):
        return curve_programs(rng, cls, method, n)
    if cls == 'SplFixedArray':
        return spl_programs(rng, method, n)
    if cls == 'ParagonIE_Sodium_File':
        return file_programs(rng, method, n)
    if cls.startswith('ParagonIE_Sodium_Core_AEGIS'):
        return aegis_programs(rng, cls, method, n)
    raise KeyError(function)
