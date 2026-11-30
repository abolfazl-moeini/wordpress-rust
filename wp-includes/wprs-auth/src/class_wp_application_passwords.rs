//! Port of `wp-includes/class-wp-application-passwords.php` remaining methods:
//! `chunk_password` and `create_new_application_password`.

use wprs_hooks::{HookContext, do_action};
use wprs_php::{Key, PhpArray, Value};

use crate::fast_hash::wp_fast_hash;

/// WordPress `WP_Application_Passwords` helper class.
pub struct WpApplicationPasswords;

/// Error returned by [`WpApplicationPasswords::create_new_application_password`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPasswordError {
    pub code: String,
    pub message: String,
}

impl WpApplicationPasswords {
    pub const PW_LENGTH: usize = 24;

    /// `WP_Application_Passwords::chunk_password( $raw_password )`.
    pub fn chunk_password(raw_password: &str) -> String {
        let cleaned: String = raw_password
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        let mut out = String::new();
        for (i, ch) in cleaned.chars().enumerate() {
            if i > 0 && i % 4 == 0 {
                out.push(' ');
            }
            out.push(ch);
        }
        out
    }

    /// `WP_Application_Passwords::create_new_application_password( $user_id, $args = array() )`.
    pub fn create_new_application_password<C: HookContext>(
        ctx: &mut C,
        user_id: i64,
        name: &str,
        app_id: &str,
        now: i64,
    ) -> Result<(String, PhpArray), AppPasswordError> {
        let sanitized_name = sanitize_name(name);
        if sanitized_name.is_empty() {
            return Err(AppPasswordError {
                code: "application_password_empty_name".into(),
                message: "An application name is required to create an application password."
                    .into(),
            });
        }
        let new_password = random_alnum(Self::PW_LENGTH);
        let hashed = wp_fast_hash(new_password.as_bytes());
        let uuid = random_uuid4();

        let mut item = PhpArray::new();
        item.insert(
            Key::String(b"uuid".to_vec()),
            Value::String(uuid.into_bytes()),
        );
        item.insert(
            Key::String(b"app_id".to_vec()),
            Value::String(app_id.as_bytes().to_vec()),
        );
        item.insert(
            Key::String(b"name".to_vec()),
            Value::String(sanitized_name.into_bytes()),
        );
        item.insert(Key::String(b"password".to_vec()), Value::String(hashed));
        item.insert(Key::String(b"created".to_vec()), Value::Int(now));
        item.insert(Key::String(b"last_used".to_vec()), Value::Null);
        item.insert(Key::String(b"last_ip".to_vec()), Value::Null);

        do_action(
            ctx,
            "wp_create_application_password",
            &[
                Value::Int(user_id),
                Value::Array(item.clone()),
                Value::String(new_password.as_bytes().to_vec()),
                Value::Array(PhpArray::new()),
            ],
        );

        Ok((new_password, item))
    }
}

fn sanitize_name(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn random_alnum(len: usize) -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut buf = vec![0u8; len];
    let _ = getrandom::fill(&mut buf);
    buf.into_iter()
        .map(|b| ALPHABET[(b as usize) % ALPHABET.len()] as char)
        .collect()
}

fn random_uuid4() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::fill(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0],
        b[1],
        b[2],
        b[3],
        b[4],
        b[5],
        b[6],
        b[7],
        b[8],
        b[9],
        b[10],
        b[11],
        b[12],
        b[13],
        b[14],
        b[15]
    )
}
