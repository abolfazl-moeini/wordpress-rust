//! Development-only replay of option programs; production reads use SQL stores.
use serde_json::{Value as Json, json};
use std::{collections::HashMap, sync::Arc};
use wprs_cache::ObjectCache;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_options::{Flags, OptionError, OptionsContext, Rows};
use wprs_php::{Key, PhpArray, Value, decode_stored, encode_stored};

type Row = (Vec<u8>, Vec<u8>, Vec<u8>);

struct Context {
    hooks: Hooks<Self>,
    utf8: Option<bool>,
    protocols: wprs_formatting::protocols::ProtocolState,
    kses: wprs_formatting::kses::KsesState<<Self as wprs_formatting::utf8::Utf8Context>::Error>,
    entities: wprs_formatting::entities::EntityTables,
    cache: ObjectCache,
    rows: Vec<Row>,
    ids: HashMap<Vec<u8>, u64>,
    next_id: u64,
    clock: Option<i64>,
    flags: Flags,
    calls: Vec<Json>,
    queries: Vec<Json>,
    error: Option<OptionError>,
}
impl wprs_formatting::utf8::Utf8Context for Context {
    type Error = OptionError;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        wprs_options::get(self, "blog_charset", None)
    }
}
impl wprs_formatting::protocols::ProtocolContext for Context {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}
impl wprs_formatting::url::UrlContext for Context {
    fn url_entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}
impl wprs_formatting::escaping::EscapeContext for Context {
    fn entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}
impl HookContext for Context {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}
impl OptionsContext for Context {
    fn cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> Flags {
        self.flags
    }
    fn option_rows(&mut self, autoload: Option<&[Vec<u8>]>) -> Result<Rows, OptionError> {
        self.queries.push(json!(if autoload.is_some() {
            "autoload"
        } else {
            "all"
        }));
        Ok(self
            .rows
            .iter()
            .filter(|(_, _, mode)| {
                autoload.is_none_or(|values| {
                    values.contains(mode) || (values.is_empty() && mode.is_empty())
                })
            })
            .map(|(name, value, _)| (name.clone(), value.clone()))
            .collect())
    }
    fn option_rows_named(&mut self, names: &[Vec<u8>]) -> Result<Rows, OptionError> {
        self.queries.push(json!("batch"));
        Ok(self
            .rows
            .iter()
            .filter(|(name, _, _)| names.contains(name))
            .map(|(name, value, _)| (name.clone(), value.clone()))
            .collect())
    }
    fn option_value(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        self.queries.push(json!("value"));
        Ok(self
            .rows
            .iter()
            .find(|(key, _, _)| key == name)
            .map(|(_, value, _)| value.clone()))
    }
}
impl wprs_options::OptionsWriteContext for Context {
    fn autoload_candidates(
        &mut self,
        on: &[Vec<u8>],
        off: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, OptionError> {
        self.queries.push(json!("autoload_candidates"));
        Ok(self
            .rows
            .iter()
            .filter(|(name, _, mode)| {
                (on.iter().any(|v| v.eq_ignore_ascii_case(name))
                    && !mode.eq_ignore_ascii_case(b"on"))
                    || (off.iter().any(|v| v.eq_ignore_ascii_case(name))
                        && !mode.eq_ignore_ascii_case(b"off"))
            })
            .map(|(name, _, _)| name.clone())
            .collect())
    }
    fn set_autoload_rows(&mut self, names: &[Vec<u8>], mode: &[u8]) -> Result<bool, OptionError> {
        self.queries.push(json!("update"));
        let mut changed = false;
        for (name, _, old) in &mut self.rows {
            if names.contains(name) {
                changed |= old != mode;
                *old = mode.to_vec();
            }
        }
        Ok(changed)
    }

    fn update_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        autoload: Option<&[u8]>,
    ) -> Result<bool, OptionError> {
        self.queries.push(json!("update"));
        let Some((_, old, mode)) = self.rows.iter_mut().find(|(key, _, _)| key == name) else {
            return Ok(false);
        };
        let changed = old != value || autoload.is_some_and(|v| v != mode);
        *old = value.to_vec();
        if let Some(value) = autoload {
            *mode = value.to_vec();
        }
        Ok(changed)
    }

    fn insert_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        autoload: &[u8],
    ) -> Result<bool, OptionError> {
        self.queries.push(json!("insert"));
        let id = self.next_id;
        self.next_id += 1;
        if let Some((_, old, mode)) = self.rows.iter_mut().find(|(key, _, _)| key == name) {
            let changed = old != value || mode != autoload;
            *old = value.to_vec();
            *mode = autoload.to_vec();
            Ok(changed)
        } else {
            self.ids.insert(name.to_vec(), id);
            self.rows
                .push((name.to_vec(), value.to_vec(), autoload.to_vec()));
            Ok(true)
        }
    }

    fn option_autoload(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        self.queries.push(json!("autoload_value"));
        Ok(self
            .rows
            .iter()
            .find(|(key, _, _)| key == name)
            .map(|(_, _, mode)| mode.clone()))
    }
    fn delete_option_row(&mut self, name: &[u8]) -> Result<bool, OptionError> {
        self.queries.push(json!("delete"));
        let old = self.rows.len();
        self.rows.retain(|(key, _, _)| key != name);
        Ok(self.rows.len() < old)
    }
}

impl wprs_options::transients::TransientContext for Context {
    fn unix_time(&self) -> Result<i64, OptionError> {
        self.clock.ok_or(OptionError::Clock)
    }
}

pub fn transport(value: &Value) -> Json {
    let mut list = PhpArray::new();
    list.insert(Key::Int(0), value.clone());
    let bytes = encode_stored(&Value::Array(list)).expect("finite UTF-8 option corpus");
    let result: Json = serde_json::from_slice(&bytes).unwrap();
    result[0].clone()
}
fn decoded_array(value: Value) -> Value {
    let Value::Array(array) = value else {
        return value;
    };
    let mut decoded = PhpArray::new();
    for (key, value) in array.iter() {
        decoded.insert(
            key.clone(),
            if let Value::String(bytes) = value {
                decode_stored(bytes)
            } else {
                value.clone()
            },
        );
    }
    Value::Array(decoded)
}
fn row(row: &Json, clock: Option<i64>) -> Result<Row, String> {
    let value = if let Some(offset) = row["time_offset"].as_i64() {
        json!(
            clock
                .ok_or("Missing oracle clock")?
                .checked_add(offset)
                .ok_or("Clock overflow")?
        )
    } else {
        row["value"].clone()
    };
    Ok((
        row["name"]
            .as_str()
            .ok_or("Missing option name")?
            .as_bytes()
            .to_vec(),
        encode_stored(&Value::from_json(value)).map_err(|e| e.to_string())?,
        row["autoload"]
            .as_str()
            .ok_or("Missing autoload value")?
            .as_bytes()
            .to_vec(),
    ))
}
pub fn replay(program: Json) -> Result<Json, String> {
    let mut registry = wprs_hooks::Registry::default();
    wprs_options::register_autoload_filter(&mut registry);
    let initial_names = program["rows"]
        .as_array()
        .ok_or("Missing option rows")?
        .iter()
        .map(|r| {
            r["name"]
                .as_str()
                .map(|s| s.as_bytes().to_vec())
                .ok_or("Missing option name")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let ids = initial_names
        .iter()
        .enumerate()
        .map(|(i, name)| (name.clone(), i as u64 + 1))
        .collect();
    let next_id = initial_names.len() as u64 + 1;
    let mut ctx = Context {
        ids,
        next_id,
        utf8: None,
        protocols: Default::default(),
        kses: Default::default(),
        entities: wprs_formatting::entities::EntityTables::default(),
        clock: program["oracle_time"].as_i64(),
        hooks: Hooks::new(Arc::new(registry)),
        cache: ObjectCache::default(),
        rows: program["rows"]
            .as_array()
            .ok_or("Missing option rows")?
            .iter()
            .map(|value| row(value, program["oracle_time"].as_i64()))
            .collect::<Result<_, _>>()?,
        flags: Flags {
            installing: program["installing"].as_bool().unwrap_or(false),
            external_cache: program["external_cache"].as_bool().unwrap_or(false),
            ..Flags::default()
        },
        calls: Vec::new(),
        queries: Vec::new(),
        error: None,
    };
    ctx.hooks.add("all", "observer", 10, Callback { accepted_args: i64::MAX, function:Arc::new(|ctx: &mut Context, args| {
        let Some(Value::String(name)) = args.first() else { return Value::Null };
        let name = std::str::from_utf8(name).unwrap();
        if name.starts_with("pre_option") || name.starts_with("default_option_") || name.starts_with("option_")
                    || name.starts_with("delete_option") || name == "deleted_option" || name.starts_with("sanitize_option_") || name.starts_with("add_option") || name == "added_option" || name.starts_with("pre_update_option") || name.starts_with("update_option") || name == "updated_option" || name.contains("site_option") || name.contains("site_transient") || name.starts_with("pre_transient_") || name.starts_with("transient_") || name.starts_with("pre_set_transient_") || name.starts_with("expiration_of_transient_") || name.starts_with("set_transient") || name.starts_with("delete_transient_") || name == "deleted_transient" {
            ctx.calls.push(json!({"hook":name,"args":args[1..].iter().map(transport).collect::<Vec<_>>()}));
        } else if ["pre_wp_load_alloptions", "pre_cache_alloptions", "alloptions", "wp_autoload_values_to_autoload", "wp_default_autoload_value", "wp_max_autoloaded_option_size"].contains(&name) {
            ctx.calls.push(json!({"hook":name}));
        }
        Value::Null
    }) });
    if let Some(hooks) = program["hooks"].as_array() {
        for (i, definition) in hooks.iter().enumerate() {
            let definition = definition.clone();
            let name = definition["hook"]
                .as_str()
                .ok_or("Missing hook name")?
                .to_owned();
            ctx.hooks.add(
                &name,
                &format!("definition:{i}"),
                10 + i as i64,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(move |ctx: &mut Context, args| {
                        if let Some(name) = definition["remove_row"].as_str() {
                            ctx.queries.push(json!("delete"));
                            ctx.rows.retain(|(key, _, _)| key != name.as_bytes());
                            return args.first().cloned().unwrap_or(Value::Null);
                        }
                        if let Some(name) = definition["read_site"].as_str() {
                            return match wprs_options::site::get(ctx, name, Value::Bool(false)) {
                                Ok(value) => value,
                                Err(error) => {
                                    ctx.error = Some(error);
                                    Value::Null
                                }
                            };
                        }
                        if let Some(name) = definition["read_transient"].as_str() {
                            return match wprs_options::transients::get(ctx, name) {
                                Ok(value) => value,
                                Err(error) => {
                                    ctx.error = Some(error);
                                    Value::Null
                                }
                            };
                        }
                        if let Some(name) = definition["read"].as_str() {
                            match wprs_options::get(ctx, name, None) {
                                Ok(value) => value,
                                Err(error) => {
                                    ctx.error = Some(error);
                                    Value::Null
                                }
                            }
                        } else {
                            Value::from_json(definition["return"].clone())
                        }
                    }),
                },
            );
        }
    }
    let mut results = Vec::new();
    for op in program["ops"]
        .as_array()
        .ok_or("Missing option operations")?
    {
        let value = match op["op"].as_str().ok_or("Missing operation")? {
            "site_prime" => {
                let names = op["names"]
                    .as_array()
                    .ok_or("Missing option names")?
                    .iter()
                    .map(|v| v.as_str().ok_or("Invalid option name"))
                    .collect::<Result<Vec<_>, _>>()?;
                wprs_options::site::prime(&mut ctx, &names).map(|()| Value::Null)
            }
            "site_transient_get" => wprs_options::site_transients::get(
                &mut ctx,
                op["name"].as_str().ok_or("Missing transient name")?,
            ),
            "site_transient_set" => wprs_options::site_transients::set(
                &mut ctx,
                op["name"].as_str().ok_or("Missing transient name")?,
                Value::from_json(op["value"].clone()),
                &Value::from_json(op["expiration"].clone()),
            )
            .map(Value::Bool),
            "site_transient_delete" => wprs_options::site_transients::delete(
                &mut ctx,
                op["name"].as_str().ok_or("Missing transient name")?,
            )
            .map(Value::Bool),
            "site_get" => wprs_options::site::get(
                &mut ctx,
                op["name"].as_str().ok_or("Missing option name")?,
                op.get("default")
                    .cloned()
                    .map(Value::from_json)
                    .unwrap_or(Value::Bool(false)),
            ),
            "site_add" => wprs_options::site::add(
                &mut ctx,
                op["name"].as_str().ok_or("Missing option name")?,
                Value::from_json(op["value"].clone()),
            )
            .map(Value::Bool),
            "site_update" => wprs_options::site::update(
                &mut ctx,
                op["name"].as_str().ok_or("Missing option name")?,
                Value::from_json(op["value"].clone()),
            )
            .map(Value::Bool),
            "site_delete" => wprs_options::site::delete(
                &mut ctx,
                op["name"].as_str().ok_or("Missing option name")?,
            )
            .map(Value::Bool),
            "transient_get" => wprs_options::transients::get(
                &mut ctx,
                op["name"].as_str().ok_or("Missing transient name")?,
            ),
            "transient_set" => wprs_options::transients::set(
                &mut ctx,
                op["name"].as_str().ok_or("Missing transient name")?,
                Value::from_json(op["value"].clone()),
                &Value::from_json(op["expiration"].clone()),
            )
            .map(Value::Bool),
            "transient_delete" => wprs_options::transients::delete(
                &mut ctx,
                op["name"].as_str().ok_or("Missing transient name")?,
            )
            .map(Value::Bool),
            "autoload_set" => {
                let Value::Array(data) = Value::from_json(op["values"].clone()) else {
                    return Err("Expected autoload map".into());
                };
                wprs_options::set_autoload_values(&mut ctx, &data).map(Value::Array)
            }
            "autoload_one" => wprs_options::set_option_autoload(
                &mut ctx,
                op["name"].as_str().ok_or("Missing option name")?,
                &Value::from_json(op["value"].clone()),
            )
            .map(Value::Bool),
            "autoload_many" => {
                let names = op["names"]
                    .as_array()
                    .ok_or("Missing option names")?
                    .iter()
                    .map(|v| v.as_str().ok_or("Invalid option name"))
                    .collect::<Result<Vec<_>, _>>()?;
                wprs_options::set_options_autoload(
                    &mut ctx,
                    &names,
                    &Value::from_json(op["value"].clone()),
                )
                .map(Value::Array)
            }
            "update" => wprs_options::update(
                &mut ctx,
                op["name"].as_str().ok_or("Missing option name")?,
                Value::from_json(op["value"].clone()),
                &Value::from_json(op["autoload"].clone()),
            )
            .map(Value::Bool),
            "add" => wprs_options::add(
                &mut ctx,
                op["name"].as_str().ok_or("Missing option name")?,
                Value::from_json(op["value"].clone()),
                &Value::from_json(op["autoload"].clone()),
            )
            .map(Value::Bool),
            "delete" => {
                wprs_options::delete(&mut ctx, op["name"].as_str().ok_or("Missing option name")?)
                    .map(Value::Bool)
            }
            "prime" | "get_many" => {
                let names = op["names"]
                    .as_array()
                    .ok_or("Missing option names")?
                    .iter()
                    .map(|v| v.as_str().ok_or("Invalid option name"))
                    .collect::<Result<Vec<_>, _>>()?;
                if op["op"] == "prime" {
                    wprs_options::prime(&mut ctx, &names).map(|_| Value::Null)
                } else {
                    wprs_options::get_many(&mut ctx, &names).map(Value::Array)
                }
            }
            "get" => wprs_options::get(
                &mut ctx,
                op["name"].as_str().ok_or("Missing option name")?,
                op.get("default").cloned().map(Value::from_json),
            ),
            "load" => wprs_options::load_all(&mut ctx, op["force"].as_bool().unwrap_or(false))
                .map(decoded_array),
            "autoload_values" => wprs_options::autoload_values(&mut ctx).map(Value::Array),
            "flush" => Ok(Value::Bool(ctx.cache.flush())),
            "row" => {
                let new = row(op, ctx.clock)?;
                ctx.rows.retain(|(name, _, _)| *name != new.0);
                ctx.ids.insert(new.0.clone(), ctx.next_id);
                ctx.next_id += 1;
                ctx.rows.push(new);
                Ok(Value::Null)
            }
            _ => return Err("Unknown option operation".into()),
        }
        .map_err(|e| e.to_string())?;
        if let Some(error) = ctx.error.take() {
            return Err(error.to_string());
        }
        results.push(transport(&value));
    }
    let mut result = json!({"results":results,"calls":ctx.calls,"queries":ctx.queries});
    if program["snapshot"] == true {
        ctx.rows.sort_by(|a, b| a.0.cmp(&b.0));
        result["next_id"] = json!(ctx.next_id);
        result["state"] = json!(
            ctx.rows
                .iter()
                .map(|(name, value, mode)| json!({
            "id":ctx.ids[name], "name":std::str::from_utf8(name).unwrap(), "value":transport(&decode_stored(value)),
            "autoload":std::str::from_utf8(mode).unwrap()}))
                .collect::<Vec<_>>()
        );
    }
    Ok(result)
}

impl wprs_formatting::OptionSanitizeContext for Context {}

impl wprs_formatting::kses::KsesContext for Context {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_wordpress_option_read_programs() {
        let document: Json =
            serde_json::from_str(include_str!("../../../../harness/golden/options.json")).unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(document["source"], "wp-includes/option.php");
        assert_eq!(document["stored_format_contract"], "SPEC5.3");
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 992);
        for (i, case) in cases.iter().enumerate() {
            assert_eq!(case["id"], format!("options:{i:04}"));
            assert_eq!(
                replay(case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
}
