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
    single_site(ctx)?;
    if ctx.option_flags().installing {
        return Ok(());
    }
    super::prime(ctx, names)
}

fn negative<C: OptionsContext>(ctx: &mut C) -> Value {
    ctx.cache()
        .get(&string(b"1:notoptions"), b"site-options", false)
        .expect("internal cache key")
        .value
}
fn cache_negative<C: OptionsContext>(ctx: &mut C, value: Value) {
    ctx.cache()
        .set(&string(b"1:notoptions"), value, b"site-options", 0)
        .expect("internal cache key");
}

/// get_site_option -> get_network_option's single-site branch. Even an omitted
/// fallback is passed explicitly to get_option, as it is by the PHP wrapper.
pub fn get<C: OptionsContext>(
    ctx: &mut C,
    name: &str,
    fallback: Value,
) -> Result<Value, OptionError> {
    single_site(ctx)?;
    let option = string(name.as_bytes());
    let pre = apply_filters(
        ctx,
        &format!("pre_site_option_{name}"),
        Value::Bool(false),
        &[option.clone(), Value::Int(1), fallback.clone()],
    );
    let pre = apply_filters(
        ctx,
        "pre_site_option",
        pre,
        &[option.clone(), Value::Int(1), fallback.clone()],
    );
    if pre != Value::Bool(false) {
        return Ok(pre);
    }
    let not = negative(ctx);
    let fallback = apply_filters(
        ctx,
        &format!("default_site_option_{name}"),
        fallback,
        &[option.clone(), Value::Int(1)],
    );
    if lookup(&not, name.as_bytes()).is_some() {
        return Ok(fallback);
    }
    let value = super::get(ctx, name, Some(fallback))?;
    if !matches!(not, Value::Array(_)) {
        cache_negative(ctx, Value::Array(PhpArray::new()));
    }
    Ok(apply_filters(
        ctx,
        &format!("site_option_{name}"),
        value,
        &[option, Value::Int(1)],
    ))
}

/// add_site_option always requests non-autoloaded storage on single-site.
pub fn add<C: OptionsWriteContext>(
    ctx: &mut C,
    name: &str,
    value: Value,
) -> Result<bool, OptionError> {
    single_site(ctx)?;
    protect_special(name)?;
    let option = string(name.as_bytes());
    let value = apply_filters(
        ctx,
        &format!("pre_add_site_option_{name}"),
        value,
        &[option.clone(), Value::Int(1)],
    );
    let result = super::add(ctx, name, value.clone(), &Value::Bool(false))?;
    if result {
        let args = [option, value, Value::Int(1)];
        do_action(ctx, &format!("add_site_option_{name}"), &args);
        do_action(ctx, "add_site_option", &args);
    }
    Ok(result)
}

pub fn delete<C: OptionsWriteContext>(ctx: &mut C, name: &str) -> Result<bool, OptionError> {
    single_site(ctx)?;
    let args = [string(name.as_bytes()), Value::Int(1)];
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
    single_site(ctx)?;
    protect_special(name)?;
    let option = string(name.as_bytes());
    let old = get(ctx, name, Value::Bool(false))?;
    let value = apply_filters(
        ctx,
        &format!("pre_update_site_option_{name}"),
        value,
        &[old.clone(), option.clone(), Value::Int(1)],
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
        return add(ctx, name, value);
    }
    let mut not = negative(ctx);
    if lookup(&not, name.as_bytes()).is_some() {
        if let Value::Array(array) = &mut not {
            array.remove(&Key::from_bytes(name.as_bytes().to_vec()));
        }
        cache_negative(ctx, not);
    }
    let result = super::update(ctx, name, value.clone(), &Value::Bool(false))?;
    if result {
        let args = [option, value, old, Value::Int(1)];
        do_action(ctx, &format!("update_site_option_{name}"), &args);
        do_action(ctx, "update_site_option", &args);
    }
    Ok(result)
}
