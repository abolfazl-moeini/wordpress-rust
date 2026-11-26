//! The Core32 stream-cipher entry points (wp-includes/sodium_compat/src/Core32/
//! ChaCha20.php, HChaCha20.php, XChaCha20.php, Poly1305.php, SipHash.php).
//!
//! They compute what the Core classes compute but validate through
//! `Int32::fromReverseString()` / `Int64::fromReverseString()`: a short piece
//! raises `RangeException: String must be N bytes; M given.`, a counter must be
//! absent or 8 bytes, a key or input longer than needed is accepted, and the
//! Poly1305 `finish()` mask differs on 64-bit PHP. Words are real 32-bit values,
//! so the arithmetic is the Core code's.
use super::{
    SodiumError, chacha20 as cc,
    chacha20::ChaCha20Ctx,
    core32::{Int32, Int64},
    poly1305::Poly1305State,
    siphash, util,
};

type R<T> = Result<T, SodiumError>;

fn piece_error(len: usize, want: usize) -> SodiumError {
    SodiumError::range(format!("String must be {want} bytes; {len} given."))
}

fn sub(bytes: &[u8], offset: usize, len: usize) -> &[u8] {
    if offset >= bytes.len() {
        return &[];
    }
    &bytes[offset..(offset + len).min(bytes.len())]
}

/// `empty( $counter )` for a string.
fn empty(counter: &[u8]) -> bool {
    counter.is_empty() || counter == b"0"
}

/// The counter pieces Core32's `ChaCha20_Ctx` loads when `$counter` is not empty.
fn check_counter(counter: &[u8]) -> R<()> {
    if empty(counter) {
        return Ok(());
    }
    for off in [0, 4] {
        let piece = sub(counter, off, 4);
        if piece.len() != 4 {
            return Err(piece_error(piece.len(), 4));
        }
    }
    Ok(())
}

/// `ParagonIE_Sodium_Core32_ChaCha20::quarterRound`.
pub fn quarter_round(a: &Int32, b: &Int32, c: &Int32, d: &Int32) -> R<[Int32; 4]> {
    let a = a.add_int32(b);
    let d = d.xor_int32(&a).rotate_left(16)?;
    let c = c.add_int32(&d);
    let b = b.xor_int32(&c).rotate_left(12)?;
    let a = a.add_int32(&b);
    let d = d.xor_int32(&a).rotate_left(8)?;
    let c = c.add_int32(&d);
    let b = b.xor_int32(&c).rotate_left(7)?;
    Ok([a, b, c, d])
}

/// `ParagonIE_Sodium_Core32_HChaCha20::hChaCha20Bytes( array $ctx )`.
pub fn hchacha20_bytes(ctx: &[Int32]) -> R<Vec<u8>> {
    let mut x: Vec<Int32> = ctx.to_vec();
    if x.len() < 16 {
        return Err(SodiumError::type_error("hChaCha20Bytes needs 16 words"));
    }
    for _ in 0..10 {
        for (a, b, c, d) in [
            (0, 4, 8, 12),
            (1, 5, 9, 13),
            (2, 6, 10, 14),
            (3, 7, 11, 15),
            (0, 5, 10, 15),
            (1, 6, 11, 12),
            (2, 7, 8, 13),
            (3, 4, 9, 14),
        ] {
            let [na, nb, nc, nd] = quarter_round(&x[a], &x[b], &x[c], &x[d])?;
            x[a] = na;
            x[b] = nb;
            x[c] = nc;
            x[d] = nd;
        }
    }
    let mut out = Vec::new();
    for i in [0, 1, 2, 3, 12, 13, 14, 15] {
        out.extend_from_slice(&x[i].to_reverse_string());
    }
    Ok(out)
}

/// `ParagonIE_Sodium_Core32_HChaCha20::hChaCha20( $in, $key, $c )`.
pub fn hchacha20(input: &[u8], key: &[u8], c: Option<&[u8]>) -> R<Vec<u8>> {
    let mut pieces: Vec<&[u8]> = Vec::new();
    if let Some(c) = c {
        for i in 0..4 {
            pieces.push(sub(c, i * 4, 4));
        }
    }
    for i in 0..8 {
        pieces.push(sub(key, i * 4, 4));
    }
    for i in 0..4 {
        pieces.push(sub(input, i * 4, 4));
    }
    if let Some(bad) = pieces.iter().find(|p| p.len() != 4) {
        return Err(piece_error(bad.len(), 4));
    }
    let word = |p: &[u8]| u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
    let mut ctx = [0u32; 16];
    let mut k = 0;
    if c.is_some() {
        for slot in ctx.iter_mut().take(4) {
            *slot = word(pieces[k]);
            k += 1;
        }
    } else {
        ctx[..4].copy_from_slice(&[0x6170_7865, 0x3320_646e, 0x7962_2d32, 0x6b20_6574]);
    }
    for slot in ctx.iter_mut().take(16).skip(4) {
        *slot = word(pieces[k]);
        k += 1;
    }
    Ok(cc::hchacha20_core(ctx).to_vec())
}

/// `Core32_ChaCha20::stream( $len, $nonce, $key )`.
pub fn stream(len: i64, nonce: &[u8], key: &[u8]) -> R<Vec<u8>> {
    cc::stream_bytes(len, nonce, key)
}

/// `Core32_ChaCha20::ietfStream( $len, $nonce, $key )`.
pub fn ietf_stream(len: i64, nonce: &[u8], key: &[u8]) -> R<Vec<u8>> {
    cc::ietf_stream_bytes(len, nonce, key)
}

/// `Core32_ChaCha20::streamXorIc( $message, $nonce, $key, $ic )`.
pub fn stream_xor_ic(message: &[u8], nonce: &[u8], key: &[u8], ic: &[u8]) -> R<Vec<u8>> {
    ChaCha20Ctx::new(key, nonce, b"")?;
    check_counter(ic)?;
    let counter = if empty(ic) { &[][..] } else { sub(ic, 0, 8) };
    cc::stream_xor_ic_bytes(message, nonce, key, counter)
}

/// `Core32_ChaCha20::ietfStreamXorIc( $message, $nonce, $key, $ic )`.
pub fn ietf_stream_xor_ic(message: &[u8], nonce: &[u8], key: &[u8], ic: &[u8]) -> R<Vec<u8>> {
    ChaCha20Ctx::new_ietf(key, nonce, b"")?;
    check_counter(ic)?;
    let counter = if empty(ic) { &[][..] } else { sub(ic, 0, 4) };
    cc::ietf_stream_xor_ic_bytes(message, nonce, key, counter)
}

fn xchacha_nonce(nonce: &[u8]) -> R<()> {
    if nonce.len() != 24 {
        return Err(SodiumError::sodium("Nonce must be 24 bytes long"));
    }
    Ok(())
}

/// `Core32_XChaCha20::stream( $len, $nonce, $key )`.
pub fn xchacha20_stream(len: i64, nonce: &[u8], key: &[u8]) -> R<Vec<u8>> {
    xchacha_nonce(nonce)?;
    let subkey = hchacha20(sub(nonce, 0, 16), key, None)?;
    stream(len, sub(nonce, 16, 8), &subkey)
}

/// `Core32_XChaCha20::streamXorIc( $message, $nonce, $key, $ic )`.
pub fn xchacha20_stream_xor_ic(message: &[u8], nonce: &[u8], key: &[u8], ic: &[u8]) -> R<Vec<u8>> {
    xchacha_nonce(nonce)?;
    let subkey = hchacha20(sub(nonce, 0, 16), key, None)?;
    stream_xor_ic(message, sub(nonce, 16, 8), &subkey, ic)
}

/// `Core32_XChaCha20::ietfStreamXorIc( $message, $nonce, $key, $ic )`.
pub fn xchacha20_ietf_stream_xor_ic(
    message: &[u8],
    nonce: &[u8],
    key: &[u8],
    ic: &[u8],
) -> R<Vec<u8>> {
    let subkey = hchacha20(sub(nonce, 0, 16), key, None)?;
    let mut ietf_nonce = vec![0u8; 4];
    ietf_nonce.extend_from_slice(sub(nonce, 16, 8));
    ietf_stream_xor_ic(message, &ietf_nonce, &subkey, ic)
}

/// `Core32_Poly1305::onetimeauth( $m, $key )`.
pub fn onetimeauth(m: &[u8], key: &[u8]) -> R<[u8; 16]> {
    if key.len() < 32 {
        return Err(SodiumError::invalid_argument("Key must be 32 bytes long."));
    }
    let mut state = Poly1305State::new(&key[0..32])?;
    state.update(m)?;
    state.finish_core32()
}

/// `Core32_Poly1305::onetimeauth_verify( $mac, $m, $key )`.
pub fn onetimeauth_verify(mac: &[u8], m: &[u8], key: &[u8]) -> R<bool> {
    let calc = onetimeauth(m, key)?;
    let mac_sub = util::substr_bytes(mac, 0, Some(16));
    Ok(util::hash_equals_bytes(&calc, &mac_sub))
}

/// `Core32_SipHash::sipHash24( $in, $key )`: the key halves load through
/// `Int64::fromReverseString()`.
pub fn sip_hash24(input: &[u8], key: &[u8]) -> R<Vec<u8>> {
    for off in [0, 8] {
        let piece = sub(key, off, 8);
        if piece.len() != 8 {
            return Err(piece_error(piece.len(), 8));
        }
    }
    siphash::sip_hash24(
        &wprs_php::Value::String(input.to_vec()),
        &wprs_php::Value::String(key[..16].to_vec()),
    )
}

/// `Int64` is used by Core32 SipHash; re-exported so the vectors can build it.
pub type SipWord = Int64;
