//! Single-site site-option APIs, following option.php's network wrappers.
//! Network storage remains deferred; reject it before filters or side effects.
use super::{OptionError, OptionsContext, OptionsWriteContext, lookup, protect_special, string};
use wprs_hooks::{apply_filters, do_action};
use wprs_php::{Key, PhpArray, Value};

pub(super) fn single_site<C: OptionsContext>(ctx: &C) -> Result<(), OptionError> {
    if ctx.option_flags().multisite {
        Err(OptionError::Unsupported(
            "multisite site options are deferred",
        ))
    } else {
        Ok(())
    }
}

/// wp_prime_site_option_caches -> single-site network-cache primer. Installation
/// skips priming, unlike calling the ordinary option primer directly.
pub fn prime<C: OptionsContext>(ctx: &mut C, names: &[&str]) -> Result<(), OptionError> {
    prime_network(ctx, &Value::Null, names)
}

/// wp-includes/option.php::wp_prime_network_option_caches (single-site).
pub fn prime_network<C: OptionsContext>(
    ctx: &mut C,
    _network_id: &Value,
    names: &[&str],
) -> Result<(), OptionError> {
    if ctx.option_flags().installing {
        return Ok(());
    }
    single_site(ctx)?;
    super::prime(ctx, names)
}

/// wp-includes/option.php::wp_load_core_site_options (single-site is a no-op).
pub fn load_core_site_options<C: OptionsContext>(
    ctx: &mut C,
    _network_id: &Value,
) -> Result<(), OptionError> {
    if !ctx.option_flags().multisite || ctx.option_flags().installing {
        return Ok(());
    }
    single_site(ctx)
}

fn is_php_numeric_str(bytes: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(bytes) else {
        return false;
    };
    let s = s.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    if s.is_empty() {
        return false;
    }
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    if s.is_empty() {
        return false;
    }
    let (mantissa, exp) = match s.find(['e', 'E']) {
        Some(pos) => (&s[..pos], Some(&s[pos + 1..])),
        None => (s, None),
    };
    if let Some(exp) = exp {
        let exp = exp.strip_prefix(['+', '-']).unwrap_or(exp);
        if exp.is_empty() || !exp.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
    }
    let mut seen_digit = false;
    let mut seen_dot = false;
    for b in mantissa.bytes() {
        if b.is_ascii_digit() {
            seen_digit = true;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
        } else {
            return false;
        }
    }
    seen_digit
}

fn php_int_cast_str(bytes: &[u8]) -> i64 {
    let s = String::from_utf8_lossy(bytes);
    let trimmed = s.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let mut end = 0;
    for (i, ch) in trimmed.char_indices() {
        if (i == 0 && (ch == '+' || ch == '-')) || ch.is_ascii_digit() {
            end = i + ch.len_utf8();
        } else {
            break;
        }
    }
    trimmed[..end].parse::<i64>().unwrap_or(0)
}

/// Validates and resolves `$network_id` as in `get_network_option` / `add_network_option` /
/// `update_network_option` / `delete_network_option`. Returns `None` when PHP returns `false`.
pub fn resolve_network_id(network_id: &Value) -> Option<i64> {
    let n = match network_id {
        Value::Null | Value::Bool(false) => 0,
        Value::Bool(true) => return None,
        Value::Int(n) => *n,
        Value::Float(f) => *f as i64,
        Value::String(bytes) => {
            if bytes.is_empty() || bytes == b"0" {
                0
            } else if is_php_numeric_str(bytes) {
                php_int_cast_str(bytes)
            } else {
                return None;
            }
        }
        Value::Array(arr) => {
            if arr.is_empty() {
                0
            } else {
                return None;
            }
        }
        Value::Object { .. } => return None,
    };
    Some(if n == 0 { 1 } else { n })
}

fn negative<C: OptionsContext>(ctx: &mut C, network_id: i64) -> Value {
    let key = format!("{network_id}:notoptions");
    ctx.cache()
        .get(&string(key.as_bytes()), b"site-options", false)
        .expect("internal cache key")
        .value
}
fn cache_negative<C: OptionsContext>(ctx: &mut C, network_id: i64, value: Value) {
    let key = format!("{network_id}:notoptions");
    ctx.cache()
        .set(&string(key.as_bytes()), value, b"site-options", 0)
        .expect("internal cache key");
}

/// get_site_option -> get_network_option's single-site branch.
pub fn get<C: OptionsContext>(
    ctx: &mut C,
    name: &str,
    fallback: Value,
) -> Result<Value, OptionError> {
    get_network(ctx, &Value::Null, name, fallback)
}

/// wp-includes/option.php::get_network_option (single-site).
pub fn get_network<C: OptionsContext>(
    ctx: &mut C,
    network_id: &Value,
    name: &str,
    fallback: Value,
) -> Result<Value, OptionError> {
    single_site(ctx)?;
    let Some(network_id) = resolve_network_id(network_id) else {
        return Ok(Value::Bool(false));
    };
    let option = string(name.as_bytes());
    let pre = apply_filters(
        ctx,
        &format!("pre_site_option_{name}"),
        Value::Bool(false),
        &[option.clone(), Value::Int(network_id), fallback.clone()],
    );
    let pre = apply_filters(
        ctx,
        "pre_site_option",
        pre,
        &[option.clone(), Value::Int(network_id), fallback.clone()],
    );
    if pre != Value::Bool(false) {
        return Ok(pre);
    }
    let not = negative(ctx, network_id);
    let fallback = apply_filters(
        ctx,
        &format!("default_site_option_{name}"),
        fallback,
        &[option.clone(), Value::Int(network_id)],
    );
    if lookup(&not, name.as_bytes()).is_some() {
        return Ok(fallback);
    }
    let value = super::get(ctx, name, Some(fallback))?;
    if !matches!(not, Value::Array(_)) {
        cache_negative(ctx, network_id, Value::Array(PhpArray::new()));
    }
    Ok(apply_filters(
        ctx,
        &format!("site_option_{name}"),
        value,
        &[option, Value::Int(network_id)],
    ))
}

/// add_site_option always requests non-autoloaded storage on single-site.
pub fn add<C: OptionsWriteContext>(
    ctx: &mut C,
    name: &str,
    value: Value,
) -> Result<bool, OptionError> {
    add_network(ctx, &Value::Null, name, value)
}

/// wp-includes/option.php::add_network_option (single-site).
pub fn add_network<C: OptionsWriteContext>(
    ctx: &mut C,
    network_id: &Value,
    name: &str,
    value: Value,
) -> Result<bool, OptionError> {
    single_site(ctx)?;
    let Some(network_id) = resolve_network_id(network_id) else {
        return Ok(false);
    };
    protect_special(name)?;
    let option = string(name.as_bytes());
    let value = apply_filters(
        ctx,
        &format!("pre_add_site_option_{name}"),
        value,
        &[option.clone(), Value::Int(network_id)],
    );
    let result = super::add(ctx, name, value.clone(), &Value::Bool(false))?;
    if result {
        let args = [option, value, Value::Int(network_id)];
        do_action(ctx, &format!("add_site_option_{name}"), &args);
        do_action(ctx, "add_site_option", &args);
    }
    Ok(result)
}

pub fn delete<C: OptionsWriteContext>(ctx: &mut C, name: &str) -> Result<bool, OptionError> {
    delete_network(ctx, &Value::Null, name)
}

/// wp-includes/option.php::delete_network_option (single-site).
pub fn delete_network<C: OptionsWriteContext>(
    ctx: &mut C,
    network_id: &Value,
    name: &str,
) -> Result<bool, OptionError> {
    single_site(ctx)?;
    let Some(network_id) = resolve_network_id(network_id) else {
        return Ok(false);
    };
    let args = [string(name.as_bytes()), Value::Int(network_id)];
    do_action(ctx, &format!("pre_delete_site_option_{name}"), &args);
    let result = super::delete(ctx, name)?;
    if result {
        do_action(ctx, &format!("delete_site_option_{name}"), &args);
        do_action(ctx, "delete_site_option", &args);
    }
    Ok(result)
}

pub fn update<C: OptionsWriteContext>(
    ctx: &mut C,
    name: &str,
    value: Value,
) -> Result<bool, OptionError> {
    update_network(ctx, &Value::Null, name, value)
}

/// wp-includes/option.php::update_network_option (single-site).
pub fn update_network<C: OptionsWriteContext>(
    ctx: &mut C,
    network_id: &Value,
    name: &str,
    value: Value,
) -> Result<bool, OptionError> {
    single_site(ctx)?;
    let Some(network_id) = resolve_network_id(network_id) else {
        return Ok(false);
    };
    protect_special(name)?;
    let option = string(name.as_bytes());
    let old = get_network(ctx, &Value::Int(network_id), name, Value::Bool(false))?;
    let value = apply_filters(
        ctx,
        &format!("pre_update_site_option_{name}"),
        value,
        &[old.clone(), option.clone(), Value::Int(network_id)],
    );
    if value == old {
        return Ok(false);
    }
    // Like update_option, compare serialized shapes while preserving scalar
    // types. SPEC 5.3 supplies the structured storage representation.
    let bytes = wprs_php::encode_stored(&value).map_err(|_| OptionError::Storage)?;
    let old_bytes = wprs_php::encode_stored(&old).map_err(|_| OptionError::Storage)?;
    if super::cache_value(&value, &bytes) == super::cache_value(&old, &old_bytes) {
        return Ok(false);
    }
    if old == Value::Bool(false) {
        return add_network(ctx, &Value::Int(network_id), name, value);
    }
    let mut not = negative(ctx, network_id);
    if lookup(&not, name.as_bytes()).is_some() {
        if let Value::Array(array) = &mut not {
            array.remove(&Key::from_bytes(name.as_bytes().to_vec()));
        }
        cache_negative(ctx, network_id, not);
    }
    let result = super::update(ctx, name, value.clone(), &Value::Bool(false))?;
    if result {
        let args = [option, value, old, Value::Int(network_id)];
        do_action(ctx, &format!("update_site_option_{name}"), &args);
        do_action(ctx, "update_site_option", &args);
    }
    Ok(result)
}
