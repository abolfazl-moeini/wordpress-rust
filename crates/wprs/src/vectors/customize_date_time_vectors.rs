//! wprs: auto-vector
//! Customizer date/time control fields and timezone information.

use crate::admin::customize_controls_api::render_date_time_fields;
use serde_json::{Value, json};
use wprs_model::customize::controls::DateTimeControl;
use wprs_php::storage::encode_stored;

pub const NAMES: &[&str] = &["WP_Customize_Date_Time_Control::content_template"];

pub fn replay(function: &str, input: Value) -> Result<Value, Box<dyn std::error::Error>> {
    if !NAMES.contains(&function) {
        return Err(format!("unknown Customizer date/time vector {function}").into());
    }
    let date_format = input["date_format"].as_str().ok_or("missing date format")?;
    let timezone = input["timezone_string"].as_str().ok_or("missing timezone")?;
    let offset = input["gmt_offset"].as_f64().ok_or("missing GMT offset")?;
    let fields = render_date_time_fields(date_format.as_bytes())?;
    // Named timezones in this corpus do not observe seasonal clock changes.
    let info = DateTimeControl::get_timezone_info(timezone, offset as i64, 1_700_000_000);
    let timezone: Value = serde_json::from_slice(&encode_stored(&wprs_php::Value::Array(info))?)?;
    Ok(json!({"fields": fields, "timezone": timezone}))
}
