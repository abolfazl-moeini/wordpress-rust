//! wp-includes/pluggable.php password functions for the pinned default scheme.
//! Only the bcrypt scheme the pinned version writes is produced and checked;
//! legacy phpass/MD5 verification is not needed (SPEC §4, no PHP user tables).
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha384;

/// PHP 8.3 `password_hash(..., PASSWORD_BCRYPT)` default cost on the reference.
const BCRYPT_COST: u32 = 10;

#[derive(Debug)]
pub enum PasswordError {
    Random,
    Hash,
}
impl std::fmt::Display for PasswordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Random => "Secure random source unavailable",
            Self::Hash => "Password hashing failed",
        })
    }
}
impl std::error::Error for PasswordError {}

/// PHP trim() default character set.
pub fn php_trim(bytes: &[u8]) -> &[u8] {
    let strip = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = bytes.iter().position(|c| !strip(c)).unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|c| !strip(c))
        .map_or(start, |i| i + 1);
    &bytes[start..end]
}

fn prehash(password: &[u8]) -> String {
    let mut mac = Hmac::<Sha384>::new_from_slice(b"wp-sha384").expect("HMAC accepts any key");
    mac.update(password);
    base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes())
}

/// pluggable.php::wp_hash_password with the default `PASSWORD_BCRYPT`
/// algorithm and options. The `wp_hash_password_algorithm`/`_options` filters
/// and a `$wp_hasher` override are not ported; callers get the pinned default.
pub fn hash_password(password: &[u8]) -> Result<Vec<u8>, PasswordError> {
    if password.len() > 4096 {
        return Ok(b"*".to_vec());
    }
    let parts = bcrypt::hash_with_result(prehash(php_trim(password)), BCRYPT_COST)
        .map_err(|_| PasswordError::Hash)?;
    Ok(format!("$wp{}", parts.format_for_version(bcrypt::Version::TwoY)).into_bytes())
}

/// pluggable.php::wp_check_password for `$wp`-prefixed bcrypt and vanilla
/// bcrypt hashes. Other legacy formats are rejected.
pub fn check_password(password: &[u8], hash: &[u8]) -> bool {
    if password.len() > 4096 {
        return false;
    }
    let Ok(hash) = std::str::from_utf8(hash) else {
        return false;
    };
    if let Some(bcrypt) = hash.strip_prefix("$wp") {
        bcrypt.starts_with("$2y$") && bcrypt::verify(prehash(password), bcrypt).unwrap_or(false)
    } else if hash.starts_with("$2y$") {
        bcrypt::verify(password, hash).unwrap_or(false)
    } else {
        false
    }
}

/// pluggable.php::wp_generate_password($length, false, false): letters and
/// digits drawn uniformly with a CSPRNG (wp_rand uses random_int).
pub fn generate_password(length: usize) -> Result<String, PasswordError> {
    generate_from(
        length,
        b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
    )
}

/// pluggable.php::wp_generate_password($length) with its default special
/// characters (`!@#$%^&*()`) and no extra special characters.
pub fn generate_password_special(length: usize) -> Result<String, PasswordError> {
    generate_from(
        length,
        b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*()",
    )
}

fn generate_from(length: usize, chars: &[u8]) -> Result<String, PasswordError> {
    let mut out = String::with_capacity(length);
    while out.len() < length {
        let mut byte = [0u8; 1];
        getrandom::fill(&mut byte).map_err(|_| PasswordError::Random)?;
        // Reject the biased tail so every character is equally likely.
        if usize::from(byte[0]) < 256 - 256 % chars.len() {
            out.push(char::from(chars[usize::from(byte[0]) % chars.len()]));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_verify_and_match_reference_shape() {
        let hash = hash_password(b"  secret-pass\n").unwrap();
        let text = std::str::from_utf8(&hash).unwrap();
        assert!(text.starts_with("$wp$2y$10$") && text.len() == 63);
        assert!(check_password(b"secret-pass", &hash));
        assert!(!check_password(b"secret-pass ", &hash));
        assert!(!check_password(b"other", &hash));
    }

    #[test]
    fn verifies_a_php_written_hash() {
        // wp_hash_password('x') from the pinned reference (PHP 8.3).
        let php = b"$wp$2y$10$nf5mzq9attxZFviae17Ksu3n5P5f1BJKOXo8PSh9JRh02iPaHdMWO";
        assert!(check_password(b"x", php));
        assert!(!check_password(b"y", php));
    }

    #[test]
    fn long_passwords_and_generation() {
        assert_eq!(hash_password(&[b'a'; 4097]).unwrap(), b"*");
        let password = generate_password(12).unwrap();
        assert_eq!(password.len(), 12);
        assert!(password.bytes().all(|c| c.is_ascii_alphanumeric()));
    }
}
