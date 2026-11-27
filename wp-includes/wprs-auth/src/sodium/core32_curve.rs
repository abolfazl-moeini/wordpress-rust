//! `ParagonIE_Sodium_Core32_Curve25519_Fe` and `Ge_{Cached,P1p1,P2,P3,Precomp}`.
use std::collections::BTreeMap;

use wprs_php::Value;

use super::{SodiumError, core32::Int32, php_debug_type, util};

type R<T> = Result<T, SodiumError>;

/// `ParagonIE_Sodium_Core32_Curve25519_Fe`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Core32Fe {
    pub container: BTreeMap<i64, Int32>,
}

impl Core32Fe {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fe_0() -> Self {
        let mut container = BTreeMap::new();
        for i in 0..10 {
            container.insert(i, Int32::new([0, 0], false));
        }
        Self { container }
    }

    /// `ParagonIE_Sodium_Core32_Curve25519_Fe::fromArray( $array, $save_indexes = null )`.
    pub fn from_array(items: &[(Value, Result<Int32, Value>)], save_indexes: bool) -> R<Self> {
        let mut obj = Self::new();
        if save_indexes {
            for (key, val) in items {
                let mut v = match val {
                    Ok(w) => w.clone(),
                    Err(other) => {
                        return Err(SodiumError {
                            class: "Error",
                            message: format!(
                                "Attempt to assign property \"overflow\" on {}",
                                php_debug_type(other)
                            ),
                        });
                    }
                };
                v.overflow = 0;
                obj.offset_set(key, Some(v))?;
            }
        } else {
            for (i, (_, val)) in items.iter().enumerate() {
                let mut v = match val {
                    Ok(w) => w.clone(),
                    Err(_) => {
                        return Err(SodiumError::type_error(
                            "Expected ParagonIE_Sodium_Core32_Int32",
                        ));
                    }
                };
                v.overflow = 0;
                obj.offset_set(&Value::Int(i as i64), Some(v))?;
            }
        }
        Ok(obj)
    }

    /// `ParagonIE_Sodium_Core32_Curve25519_Fe::fromIntArray( $array, $save_indexes = null )`.
    pub fn from_int_array(items: &[(Value, i64)], save_indexes: bool) -> R<Self> {
        let mut obj = Self::new();
        if save_indexes {
            for (key, n) in items {
                let mut v = Int32::from_int(*n);
                v.overflow = 0;
                obj.offset_set(key, Some(v))?;
            }
        } else {
            for (i, (_, n)) in items.iter().enumerate() {
                let mut v = Int32::from_int(*n);
                v.overflow = 0;
                obj.offset_set(&Value::Int(i as i64), Some(v))?;
            }
        }
        Ok(obj)
    }

    /// `ParagonIE_Sodium_Core32_Curve25519_Fe::offsetSet( $offset, $value )`.
    pub fn offset_set(&mut self, offset: &Value, value: Option<Int32>) -> R<()> {
        let Some(val) = value else {
            return Err(SodiumError::invalid_argument(
                "Expected an instance of ParagonIE_Sodium_Core32_Int32",
            ));
        };
        if matches!(offset, Value::Null) {
            let next_key = self
                .container
                .keys()
                .next_back()
                .map_or(0, |&k| if k < 0 { 0 } else { k + 1 });
            self.container.insert(next_key, val);
        } else {
            let coerced = util::declare_scalar_type(&[
                offset.clone(),
                Value::String(b"int".to_vec()),
                Value::Int(1),
            ])?;
            self.container.insert(coerced.to_int(), val);
        }
        Ok(())
    }

    fn php_array_key(offset: &Value) -> Option<i64> {
        match offset {
            Value::Int(i) => Some(*i),
            Value::Bool(b) => Some(i64::from(*b)),
            Value::Float(f) => Some(*f as i64),
            Value::Null => None,
            Value::String(bytes) => {
                let s = std::str::from_utf8(bytes).ok()?;
                if s == "0" {
                    return Some(0);
                }
                if s.starts_with('0') || s.starts_with("-0") || s.starts_with('+') {
                    return None;
                }
                s.parse::<i64>().ok()
            }
            _ => None,
        }
    }

    /// `ParagonIE_Sodium_Core32_Curve25519_Fe::offsetExists( $offset )`.
    pub fn offset_exists(&self, offset: &Value) -> R<bool> {
        if matches!(offset, Value::Array(_) | Value::Object { .. }) {
            return Err(SodiumError::type_error(format!(
                "Cannot access offset of type {} in isset or empty",
                php_debug_type(offset)
            )));
        }
        Ok(Self::php_array_key(offset).is_some_and(|k| self.container.contains_key(&k)))
    }

    /// `ParagonIE_Sodium_Core32_Curve25519_Fe::offsetUnset( $offset )`.
    pub fn offset_unset(&mut self, offset: &Value) -> R<()> {
        if matches!(offset, Value::Array(_) | Value::Object { .. }) {
            return Err(SodiumError::type_error(format!(
                "Cannot unset offset of type {} on array",
                php_debug_type(offset)
            )));
        }
        if let Some(k) = Self::php_array_key(offset) {
            self.container.remove(&k);
        }
        Ok(())
    }

    /// `ParagonIE_Sodium_Core32_Curve25519_Fe::offsetGet( $offset )`.
    pub fn offset_get(&mut self, offset: &Value) -> R<Option<Int32>> {
        if matches!(offset, Value::Array(_) | Value::Object { .. }) {
            return Err(SodiumError::type_error(format!(
                "Cannot access offset of type {} in isset or empty",
                php_debug_type(offset)
            )));
        }
        if let Some(k) = Self::php_array_key(offset) {
            if let Some(v) = self.container.get(&k) {
                return Ok(Some(v.clone()));
            }
            let z = Int32::new([0, 0], false);
            self.container.insert(offset.to_int(), z.clone());
            Ok(Some(z))
        } else {
            let k = offset.to_int();
            let z = Int32::new([0, 0], false);
            self.container.insert(k, z);
            Ok(None)
        }
    }

    /// `ParagonIE_Sodium_Core32_Curve25519_Fe::__debugInfo()`.
    pub fn debug_info(&self) -> R<Vec<String>> {
        if self.container.is_empty() {
            return Ok(Vec::new());
        }
        let mut parts = Vec::with_capacity(10);
        for i in 0..10 {
            let Some(v) = self.container.get(&i) else {
                return Err(SodiumError {
                    class: "Error",
                    message: "Call to a member function toInt() on null".to_owned(),
                });
            };
            parts.push(v.to_int().to_string());
        }
        Ok(vec![parts.join(", ")])
    }

    pub fn to_limbs(&self) -> [i64; 10] {
        std::array::from_fn(|i| self.container.get(&(i as i64)).map_or(0, Int32::to_int))
    }
}

/// Argument to a `Core32_Curve25519_Ge_*::__construct` call.
#[derive(Clone, Debug)]
pub enum Core32GeArg {
    Null,
    Fe(Core32Fe),
    Other(Value),
}

fn check_ge_arg(
    class: &str,
    pos: usize,
    param: &str,
    arg: Option<&Core32GeArg>,
    default_fe0: bool,
) -> R<Core32Fe> {
    match arg {
        None | Some(Core32GeArg::Null) => Ok(if default_fe0 {
            Core32Fe::fe_0()
        } else {
            Core32Fe::new()
        }),
        Some(Core32GeArg::Fe(fe)) => Ok(fe.clone()),
        Some(Core32GeArg::Other(v)) => Err(SodiumError::type_error(format!(
            "ParagonIE_Sodium_Core32_Curve25519_Ge_{class}::__construct(): Argument #{pos} (${param}) must be of type ?ParagonIE_Sodium_Core32_Curve25519_Fe, {} given",
            php_debug_type(v)
        ))),
    }
}

/// Construct a `ParagonIE_Sodium_Core32_Curve25519_Ge_{Cached,P1p1,P2,P3,Precomp}` and return its field limbs.
pub fn ge_ctor(class: &str, args: &[Core32GeArg]) -> R<Vec<[i64; 10]>> {
    let (params, default_fe0): (&[&str], bool) = match class {
        "P1p1" => (&["x", "y", "z", "t"], true),
        "P2" => (&["x", "y", "z"], false),
        "P3" => (&["x", "y", "z", "t"], false),
        "Cached" => (&["YplusX", "YminusX", "Z", "T2d"], false),
        "Precomp" => (&["yplusx", "yminusx", "xy2d"], true),
        _ => return Err(SodiumError::runtime(format!("unknown ge class: {class}"))),
    };
    let mut out = Vec::with_capacity(params.len());
    for (i, &param) in params.iter().enumerate() {
        let fe = check_ge_arg(class, i + 1, param, args.get(i), default_fe0)?;
        out.push(fe.to_limbs());
    }
    Ok(out)
}
