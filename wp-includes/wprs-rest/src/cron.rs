//! wp-includes/cron.php: the single-event scheduling used by post status
//! transitions (wp_schedule_single_event, wp_clear_scheduled_hook,
//! wp_next_scheduled), with the `cron` option's version-2 array layout.
use crate::{RestContext, RestError, unsupported};
use wprs_php::{Key, PhpArray, Value};

/// md5( serialize( $args ) ) for the argument lists core schedules: `[]` and
/// `[ $post_id ]`.
fn args_key(args: &[i64]) -> String {
    let mut serialized = format!("a:{}:{{", args.len());
    for (index, value) in args.iter().enumerate() {
        serialized.push_str(&format!("i:{index};i:{value};"));
    }
    serialized.push('}');
    wprs_php::functions::md5_hex(serialized.as_bytes())
}

fn args_value(args: &[i64]) -> Value {
    let mut array = PhpArray::new();
    for (index, value) in args.iter().enumerate() {
        array.insert(Key::Int(index as i64), Value::Int(*value));
    }
    Value::Array(array)
}

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

/// _get_cron_array(): the option without its `version` entry.
fn get_cron_array<C: RestContext>(ctx: &mut C) -> Result<Vec<(i64, PhpArray)>, RestError> {
    let Value::Array(cron) = wprs_options::get(ctx, "cron", None)? else {
        return Ok(Vec::new());
    };
    if !matches!(cron.get(&key("version")), Some(Value::Int(2))) {
        return unsupported("cron arrays before version 2");
    }
    let mut events = Vec::new();
    for (timestamp, hooks) in cron.iter() {
        match (timestamp, hooks) {
            (Key::String(name), _) if name == b"version" => {}
            (Key::Int(timestamp), Value::Array(hooks)) => events.push((*timestamp, hooks.clone())),
            _ => return unsupported("cron entries outside integer timestamps"),
        }
    }
    Ok(events)
}

/// _set_cron_array(): adds `version` and saves with autoload on.
fn set_cron_array<C: RestContext>(
    ctx: &mut C,
    events: Vec<(i64, PhpArray)>,
) -> Result<(), RestError> {
    let mut cron = PhpArray::new();
    for (timestamp, hooks) in events {
        cron.insert(Key::Int(timestamp), Value::Array(hooks));
    }
    cron.insert(key("version"), Value::Int(2));
    wprs_options::update(ctx, "cron", Value::Array(cron), &Value::Bool(true))?;
    Ok(())
}

fn require_unfiltered<C: RestContext>(ctx: &mut C, names: &[&str]) -> Result<(), RestError> {
    for name in names {
        crate::require_unhooked(ctx, name)?;
    }
    Ok(())
}

/// wp_next_scheduled( $hook, $args ): whether any event exists.
pub(crate) fn next_scheduled<C: RestContext>(
    ctx: &mut C,
    hook: &str,
    args: &[i64],
) -> Result<bool, RestError> {
    require_unfiltered(ctx, &["pre_get_scheduled_event", "get_scheduled_event"])?;
    let event_key = key(&args_key(args));
    Ok(get_cron_array(ctx)?.iter().any(|(_, hooks)| {
        matches!(hooks.get(&key(hook)), Some(Value::Array(events)) if events.get(&event_key).is_some())
    }))
}

/// wp_schedule_single_event( $timestamp, $hook, $args ).
pub(crate) fn schedule_single_event<C: RestContext>(
    ctx: &mut C,
    timestamp: i64,
    hook: &str,
    args: &[i64],
) -> Result<(), RestError> {
    if timestamp <= 0 {
        return unsupported("cron events with an invalid timestamp");
    }
    require_unfiltered(ctx, &["pre_schedule_event", "schedule_event"])?;
    let now = wprs_auth::cookie::AuthContext::now(ctx);
    let mut events = get_cron_array(ctx)?;
    let event_key = args_key(args);
    let minute = 60;
    let min = if timestamp < now + 10 * minute {
        0
    } else {
        timestamp - 10 * minute
    };
    let max = if timestamp < now {
        now + 10 * minute
    } else {
        timestamp + 10 * minute
    };
    for (event_timestamp, hooks) in &events {
        if *event_timestamp < min {
            continue;
        }
        if *event_timestamp > max {
            break;
        }
        if matches!(hooks.get(&key(hook)), Some(Value::Array(found)) if found.get(&key(&event_key)).is_some())
        {
            // A duplicate within ten minutes is not scheduled.
            return Ok(());
        }
    }
    let mut event = PhpArray::new();
    event.insert(key("schedule"), Value::Bool(false));
    event.insert(key("args"), args_value(args));
    match events.iter_mut().find(|(at, _)| *at == timestamp) {
        Some((_, hooks)) => {
            let mut found = match hooks.get(&key(hook)) {
                Some(Value::Array(found)) => found.clone(),
                _ => PhpArray::new(),
            };
            found.insert(key(&event_key), Value::Array(event));
            hooks.insert(key(hook), Value::Array(found));
        }
        None => {
            let mut found = PhpArray::new();
            found.insert(key(&event_key), Value::Array(event));
            let mut hooks = PhpArray::new();
            hooks.insert(key(hook), Value::Array(found));
            events.push((timestamp, hooks));
        }
    }
    // uksort( $crons, 'strnatcasecmp' ) over positive integer timestamps.
    events.sort_by_key(|(at, _)| *at);
    set_cron_array(ctx, events)
}

/// wp_clear_scheduled_hook( $hook, $args ): unschedules each matching event,
/// saving the option once per removed event as wp_unschedule_event does.
pub(crate) fn clear_scheduled_hook<C: RestContext>(
    ctx: &mut C,
    hook: &str,
    args: &[i64],
) -> Result<(), RestError> {
    require_unfiltered(ctx, &["pre_clear_scheduled_hook", "pre_unschedule_event"])?;
    let event_key = key(&args_key(args));
    let timestamps: Vec<i64> = get_cron_array(ctx)?
        .iter()
        .filter(|(_, hooks)| {
            matches!(hooks.get(&key(hook)), Some(Value::Array(events)) if events.get(&event_key).is_some())
        })
        .map(|(at, _)| *at)
        .collect();
    for timestamp in timestamps {
        let mut events = get_cron_array(ctx)?;
        if let Some(position) = events.iter().position(|(at, _)| *at == timestamp) {
            let hooks = &mut events[position].1;
            if let Some(Value::Array(found)) = hooks.get_mut(&key(hook)) {
                found.remove(&event_key);
                if found.is_empty() {
                    hooks.remove(&key(hook));
                }
            }
            if hooks.is_empty() {
                events.remove(position);
            }
        }
        set_cron_array(ctx, events)?;
    }
    Ok(())
}
