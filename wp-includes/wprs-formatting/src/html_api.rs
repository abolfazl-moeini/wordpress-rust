//! WP_HTML_Tag_Processor::set_attribute's esc_url branch: names returned by
//! wp_kses_uri_attributes() are escaped with esc_url(), everything else with
//! the processor's own entity escaping.
use crate::url::{UrlContext, esc_url};
use wprs_html::tag_processor::{AttributeValue, TagProcessor};
use wprs_php::Value;

pub fn set_attribute<C: UrlContext>(
    ctx: &mut C,
    processor: &mut TagProcessor,
    name: &[u8],
    value: AttributeValue,
) -> Result<bool, crate::protocols::ProtocolError> {
    let comparable = name.to_ascii_lowercase();
    let is_uri = match crate::kses::uri_attributes(ctx) {
        Value::Array(list) => list
            .iter()
            .any(|(_, v)| matches!(v, Value::String(s) if *s == comparable)),
        _ => false,
    };
    if !is_uri || !matches!(value, AttributeValue::Text(_)) {
        return Ok(processor.set_attribute(name, value));
    }
    let AttributeValue::Text(text) = &value else {
        unreachable!()
    };
    let escaped = esc_url(
        ctx,
        Value::String(text.clone()),
        Value::Null,
        Value::String(b"display".to_vec()),
    )?;
    let escaped = match escaped {
        Value::String(s) => s,
        _ => Vec::new(),
    };
    let mut escape = move |_: &[u8]| escaped.clone();
    Ok(processor.set_attribute_with(name, value, Some(&mut escape)))
}
