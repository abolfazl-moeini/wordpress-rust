//! Persistent WP_User_Meta_Session_Tokens creation; raw tokens remain client-side.
use crate::{
    cookie::{self, AuthContext, AuthError, SessionStore},
    pluggable,
};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};

pub trait SessionWriter: SessionStore {
    fn save_sessions(&mut self, user_id: u64, sessions: Value) -> Result<(), AuthError>;
}
fn key(name: &[u8]) -> Key {
    Key::from_bytes(name.to_vec())
}

/// WP_Session_Tokens::create and WP_User_Meta_Session_Tokens::update_session.
pub fn create<C: AuthContext + SessionWriter>(
    ctx: &mut C,
    user_id: u64,
    expiration: i64,
    ip: Option<&[u8]>,
    user_agent: Option<&[u8]>,
) -> Result<Vec<u8>, AuthError> {
    if ctx
        .hooks()
        .has("session_token_manager", None, None)
        .to_bool()
    {
        return Err(AuthError::Unsupported("custom session token manager"));
    }
    let mut session = match apply_filters(
        ctx,
        "attach_session_information",
        Value::Array(PhpArray::new()),
        &[Value::Int(user_id as i64)],
    ) {
        Value::Array(fields) => fields,
        _ => return Err(AuthError::Unsupported("non-array session information")),
    };
    session.insert(key(b"expiration"), Value::Int(expiration));
    if let Some(ip) = ip.filter(|v| !v.is_empty() && *v != b"0") {
        session.insert(key(b"ip"), Value::String(ip.to_vec()));
    }
    if let Some(ua) = user_agent.filter(|v| !v.is_empty() && *v != b"0") {
        session.insert(key(b"ua"), Value::String(ua.to_vec()));
    }
    session.insert(key(b"login"), Value::Int(ctx.now()));
    let random = pluggable::generate_password(43)
        .map_err(|_| AuthError::Unsupported("secure random source unavailable"))?;
    let token = match apply_filters(
        ctx,
        "random_password",
        Value::String(random.into_bytes()),
        &[Value::Int(43), Value::Bool(false), Value::Bool(false)],
    ) {
        Value::String(token) if !token.is_empty() && token != b"0" => token,
        _ => return Err(AuthError::Unsupported("empty or non-string session token")),
    };
    let existing = match ctx.session_tokens(user_id)? {
        Value::Array(s) => s,
        _ => PhpArray::new(),
    };
    let mut sessions = PhpArray::new();
    for (verifier, old) in existing.iter() {
        let old = match old {
            Value::Int(expiration) => {
                let mut fields = PhpArray::new();
                fields.insert(key(b"expiration"), Value::Int(*expiration));
                Value::Array(fields)
            }
            Value::Array(_) => old.clone(),
            _ => return Err(AuthError::Unsupported("malformed stored session")),
        };
        let Value::Array(fields) = &old else {
            unreachable!()
        };
        if fields
            .get(&key(b"expiration"))
            .is_some_and(|v| v.to_int() >= ctx.now())
        {
            sessions.insert(verifier.clone(), old);
        }
    }
    sessions.insert(
        key(cookie::sha256_hex(&token).as_bytes()),
        Value::Array(session),
    );
    ctx.save_sessions(user_id, Value::Array(sessions))?;
    Ok(token)
}

/// WP_Session_Tokens::destroy( $token ) via
/// WP_User_Meta_Session_Tokens::update_session( $verifier, null ): the stored
/// sessions are normalized (integer expirations become arrays), expired ones
/// pruned and the verifier removed. Deleting the last session (which calls
/// delete_user_meta) is not ported.
pub fn destroy<C: AuthContext + SessionWriter>(
    ctx: &mut C,
    user_id: u64,
    token: &[u8],
) -> Result<(), AuthError> {
    if ctx
        .hooks()
        .has("session_token_manager", None, None)
        .to_bool()
    {
        return Err(AuthError::Unsupported("custom session token manager"));
    }
    let verifier = cookie::sha256_hex(token);
    let existing = match ctx.session_tokens(user_id)? {
        Value::Array(s) => s,
        _ => PhpArray::new(),
    };
    let mut sessions = PhpArray::new();
    for (key_, old) in existing.iter() {
        let old = match old {
            Value::Int(expiration) => {
                let mut fields = PhpArray::new();
                fields.insert(key(b"expiration"), Value::Int(*expiration));
                Value::Array(fields)
            }
            Value::Array(_) => old.clone(),
            _ => return Err(AuthError::Unsupported("malformed stored session")),
        };
        let Value::Array(fields) = &old else {
            unreachable!()
        };
        let valid = fields
            .get(&key(b"expiration"))
            .is_some_and(|v| v.to_int() >= ctx.now());
        if valid && *key_ != key(verifier.as_bytes()) {
            sessions.insert(key_.clone(), old);
        }
    }
    if sessions.is_empty() {
        return Err(AuthError::Unsupported(
            "deleting the last session (delete_user_meta)",
        ));
    }
    ctx.save_sessions(user_id, Value::Array(sessions))
}
