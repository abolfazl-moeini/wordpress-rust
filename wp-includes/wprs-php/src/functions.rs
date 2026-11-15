use crate::Value;

/// Port of wp-includes/load.php::absint, WordPress 7.1.4.
/// PHP abs(INT_MIN) returns a float; preserve that observable type.
pub fn absint(value: &Value) -> Value {
    match value.to_int().checked_abs() {
        Some(value) => Value::Int(value),
        None => Value::Float(-(i64::MIN as f64)),
    }
}

/// Port of wp-includes/functions.php::wp_validate_boolean, WordPress 7.1.4.
pub fn wp_validate_boolean(value: &Value) -> bool {
    if let Value::String(bytes) = value
        && bytes.eq_ignore_ascii_case(b"false")
    {
        return false;
    }
    value.to_bool()
}
