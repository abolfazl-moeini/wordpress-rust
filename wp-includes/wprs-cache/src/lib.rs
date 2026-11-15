#![forbid(unsafe_code)]
//! Request-local reference object cache. A process-wide persistent backend and
//! its invalidation policy are a separate layer, not implicit in this cache.

use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
};
use wprs_php::{Key, PhpArray, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidKey;
impl fmt::Display for InvalidKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .write_str("Cache key must be an integer or a nonempty, non-whitespace byte string")
    }
}
impl Error for InvalidKey {}

#[derive(Clone, Debug, PartialEq)]
pub struct Lookup {
    pub value: Value,
    pub found: bool,
}

#[derive(Default)]
pub struct ObjectCache {
    groups: HashMap<Key, HashMap<Key, Value>>,
    global_groups: HashSet<Key>,
    numeric_global_count: i64,
    multisite: bool,
    blog_id: i64,
    suspended_additions: bool,
    pub hits: u64,
    pub misses: u64,
}

fn raw_group(group: &[u8]) -> Key {
    Key::from_bytes(group.to_vec())
}
fn normalized_group(group: &[u8]) -> Key {
    raw_group(if group.is_empty() || group == b"0" {
        b"default"
    } else {
        group
    })
}
fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(key) => Value::Int(*key),
        Key::String(key) => Value::String(key.clone()),
    }
}

impl ObjectCache {
    /// wp-includes/class-wp-object-cache.php::__construct.
    pub fn new(multisite: bool, blog_id: i64) -> Self {
        Self {
            multisite,
            blog_id,
            ..Self::default()
        }
    }
    /// wp-includes/class-wp-object-cache.php::is_valid_key. Invalid inputs return
    /// an explicit error for the eventual wp_cache_* wrapper's diagnostic hook.
    fn key(&self, value: &Value, group: &Key) -> Result<Key, InvalidKey> {
        let key = match value {
            Value::Int(value) => Key::Int(*value),
            Value::String(bytes) if bytes.iter().any(|b| !b" \t\n\r\x0b\0".contains(b)) => {
                Key::from_bytes(bytes.clone())
            }
            _ => return Err(InvalidKey),
        };
        if self.multisite && !self.global_groups.contains(group) {
            let mut prefix = format!("{}:", self.blog_id).into_bytes();
            match key {
                Key::Int(key) => prefix.extend_from_slice(key.to_string().as_bytes()),
                Key::String(bytes) => prefix.extend_from_slice(&bytes),
            }
            Ok(Key::String(prefix))
        } else {
            Ok(key)
        }
    }

    /// wp-includes/class-wp-object-cache.php::set. expire is intentionally unused
    /// by the reference's request-local cache; all data ends with its Ctx.
    pub fn set(
        &mut self,
        key: &Value,
        data: Value,
        group: &[u8],
        _expire: i64,
    ) -> Result<bool, InvalidKey> {
        let group = normalized_group(group);
        let key = self.key(key, &group)?;
        self.groups.entry(group).or_default().insert(key, data);
        Ok(true)
    }
    /// wp-includes/class-wp-object-cache.php::add.
    pub fn add(
        &mut self,
        key: &Value,
        data: Value,
        group: &[u8],
        expire: i64,
    ) -> Result<bool, InvalidKey> {
        if self.suspended_additions {
            return Ok(false);
        }
        let normalized = normalized_group(group);
        let id = self.key(key, &normalized)?;
        if self
            .groups
            .get(&normalized)
            .is_some_and(|values| values.contains_key(&id))
        {
            return Ok(false);
        }
        self.set(key, data, group, expire)
    }
    /// wp-includes/class-wp-object-cache.php::replace.
    pub fn replace(
        &mut self,
        key: &Value,
        data: Value,
        group: &[u8],
        expire: i64,
    ) -> Result<bool, InvalidKey> {
        let normalized = normalized_group(group);
        let id = self.key(key, &normalized)?;
        if !self
            .groups
            .get(&normalized)
            .is_some_and(|values| values.contains_key(&id))
        {
            return Ok(false);
        }
        self.set(key, data, group, expire)
    }
    /// wp-includes/class-wp-object-cache.php::get. force is ignored by the local
    /// reference implementation. Null and false are valid, found cache entries.
    pub fn get(&mut self, key: &Value, group: &[u8], _force: bool) -> Result<Lookup, InvalidKey> {
        let group = normalized_group(group);
        let key = self.key(key, &group)?;
        match self.groups.get(&group).and_then(|group| group.get(&key)) {
            Some(value) => {
                self.hits += 1;
                Ok(Lookup {
                    value: value.clone(),
                    found: true,
                })
            }
            None => {
                self.misses += 1;
                Ok(Lookup {
                    value: Value::Bool(false),
                    found: false,
                })
            }
        }
    }
    /// wp-includes/class-wp-object-cache.php::delete.
    pub fn delete(&mut self, key: &Value, group: &[u8]) -> Result<bool, InvalidKey> {
        let group = normalized_group(group);
        let key = self.key(key, &group)?;
        Ok(self
            .groups
            .get_mut(&group)
            .and_then(|group| group.remove(&key))
            .is_some())
    }
    /// wp-includes/class-wp-object-cache.php::incr and decr, including PHP
    /// numeric-string arithmetic, integer overflow promotion and zero clamping.
    pub fn adjust(
        &mut self,
        key: &Value,
        offset: &Value,
        group: &[u8],
        subtract: bool,
    ) -> Result<Value, InvalidKey> {
        let group = normalized_group(group);
        let key = self.key(key, &group)?;
        let Some(value) = self
            .groups
            .get_mut(&group)
            .and_then(|group| group.get_mut(&key))
        else {
            return Ok(Value::Bool(false));
        };
        let number = value.numeric_value().unwrap_or(Value::Int(0));
        let offset = offset.to_int();
        let result = match number {
            Value::Int(value) => {
                let integer = if subtract {
                    value.checked_sub(offset)
                } else {
                    value.checked_add(offset)
                };
                integer.map(Value::Int).unwrap_or_else(|| {
                    Value::Float(if subtract {
                        value as f64 - offset as f64
                    } else {
                        value as f64 + offset as f64
                    })
                })
            }
            Value::Float(value) => Value::Float(if subtract {
                value - offset as f64
            } else {
                value + offset as f64
            }),
            _ => unreachable!("numeric_value returns only numbers"),
        };
        *value = match result {
            Value::Int(number) if number < 0 => Value::Int(0),
            Value::Float(number) if number < 0.0 => Value::Int(0),
            result => result,
        };
        Ok(value.clone())
    }
    /// wp-includes/class-wp-object-cache.php::set_multiple / add_multiple.
    pub fn write_multiple(
        &mut self,
        data: &PhpArray,
        group: &[u8],
        expire: i64,
        add_only: bool,
    ) -> Result<PhpArray, InvalidKey> {
        let mut results = PhpArray::new();
        for (key, value) in data.iter() {
            let success = if add_only {
                self.add(&key_value(key), value.clone(), group, expire)?
            } else {
                self.set(&key_value(key), value.clone(), group, expire)?
            };
            results.insert(key.clone(), Value::Bool(success));
        }
        Ok(results)
    }
    /// wp-includes/class-wp-object-cache.php::get_multiple / delete_multiple.
    pub fn read_multiple(
        &mut self,
        keys: &[Value],
        group: &[u8],
        delete: bool,
    ) -> Result<PhpArray, InvalidKey> {
        let mut results = PhpArray::new();
        for key in keys {
            let result = if delete {
                Value::Bool(self.delete(key, group)?)
            } else {
                self.get(key, group, false)?.value
            };
            let key = match key {
                Value::Int(key) => Key::Int(*key),
                Value::String(bytes) => Key::from_bytes(bytes.clone()),
                _ => return Err(InvalidKey),
            };
            results.insert(key, result);
        }
        Ok(results)
    }
    /// wp-includes/class-wp-object-cache.php::flush; cache.php::wp_cache_flush_runtime.
    pub fn flush(&mut self) -> bool {
        self.groups.clear();
        true
    }
    /// wp-includes/class-wp-object-cache.php::flush_group. Unlike get/set, this
    /// operation deliberately does not normalize an empty group to 'default'.
    pub fn flush_group(&mut self, group: &[u8]) -> bool {
        self.groups.remove(&raw_group(group));
        true
    }
    /// wp-includes/class-wp-object-cache.php::add_global_groups, preserving PHP
    /// array_merge's numeric-key renumbering rather than treating all names alike.
    pub fn add_global_groups(&mut self, groups: &[Vec<u8>]) {
        let groups: HashSet<Key> = groups.iter().map(|group| raw_group(group)).collect();
        for group in groups {
            match group {
                Key::Int(_) => {
                    self.global_groups
                        .insert(Key::Int(self.numeric_global_count));
                    self.numeric_global_count += 1;
                }
                group => {
                    self.global_groups.insert(group);
                }
            }
        }
    }
    /// wp-includes/class-wp-object-cache.php::switch_to_blog.
    pub fn switch_to_blog(&mut self, blog_id: i64) {
        self.blog_id = blog_id;
    }
    /// wp-includes/functions.php::wp_suspend_cache_addition. Only bool values
    /// update the setting; all others query the current request-owned flag.
    pub fn suspend_additions(&mut self, value: &Value) -> bool {
        if let Value::Bool(value) = value {
            self.suspended_additions = *value;
        }
        self.suspended_additions
    }
    /// wp-includes/cache.php::wp_cache_supports for this local backend.
    pub fn supports(feature: &str) -> bool {
        matches!(
            feature,
            "add_multiple"
                | "set_multiple"
                | "get_multiple"
                | "delete_multiple"
                | "flush_runtime"
                | "flush_group"
        )
    }
}
