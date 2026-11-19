//! blocks/accordion.php and blocks/accordion-item.php. Their directives are
//! processed by the root's pass in interactivity.rs.
use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;
use wprs_html::tag_processor::{AttributeValue, Query, TagProcessor};
use wprs_php::{Key, PhpArray, Value};

const NAMESPACE: &str = "core/accordion";
/// The derived-state closure accordion-item registers as state.isOpen.
pub(crate) const IS_OPEN_CLOSURE: &[u8] = b"\0wprs-closure:core/accordion:isOpen";

fn boolean(block: &Block, name: &str) -> bool {
    match crate::blocks::attribute(block, &[name]) {
        Some(Value::Bool(b)) => *b,
        // prepare_attributes_for_render drops a non-boolean value and the
        // block.json default (false) applies.
        _ => false,
    }
}

fn class_query(class: &[u8]) -> Option<Query> {
    Some(Query {
        tag_name: None,
        class_name: Some(class.to_vec()),
        match_offset: 0,
        visit_closers: false,
    })
}

fn text(value: &str) -> AttributeValue {
    AttributeValue::Text(value.as_bytes().to_vec())
}

/// render_block_core_accordion.
pub fn accordion<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    content: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if content.is_empty() {
        return Ok(Vec::new());
    }
    let mut p = TagProcessor::new(content.to_vec());
    let autoclose = if boolean(block, "autoclose") {
        "true"
    } else {
        "false"
    };
    let mut out = content.to_vec();
    if p.next_tag(class_query(b"wp-block-accordion").as_ref()) {
        p.set_attribute(b"data-wp-interactive", text(NAMESPACE));
        p.set_attribute(
            b"data-wp-context",
            text(&format!(
                "{{ \"autoclose\": {autoclose}, \"accordionItems\": [] }}"
            )),
        );
        out = p.get_updated_html();
    }
    // WP_Block::render enqueues the view module for non-empty output.
    if !out.iter().all(|c| b" \t\n\r\0\x0b".contains(c)) {
        crate::script_modules::enqueue(ctx, "@wordpress/block-library/accordion/view");
    }
    Ok(out)
}

/// block_core_accordion_item_render.
pub fn item<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    content: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if content.is_empty() {
        return Ok(Vec::new());
    }
    let unique_id =
        String::from_utf8_lossy(&crate::wp_unique_id(ctx, b"accordion-item-")).into_owned();
    let mut state = PhpArray::new();
    state.insert(
        Key::from_bytes(b"isOpen".to_vec()),
        Value::String(IS_OPEN_CLOSURE.to_vec()),
    );
    crate::interactivity_state(ctx, NAMESPACE.as_bytes(), state);
    let open = boolean(block, "openByDefault");
    let mut content = content.to_vec();
    let mut p = TagProcessor::new(content.clone());
    if p.next_tag(class_query(b"wp-block-accordion-item").as_ref()) {
        let open_text = if open { "true" } else { "false" };
        p.set_attribute(
            b"data-wp-context",
            text(&format!(
                "{{ \"id\": \"{unique_id}\", \"openByDefault\": {open_text} }}"
            )),
        );
        p.set_attribute(b"data-wp-class--is-open", text("state.isOpen"));
        p.set_attribute(b"data-wp-init", text("callbacks.initAccordionItems"));
        p.set_attribute(
            b"data-wp-on-window--hashchange",
            text("callbacks.hashChange"),
        );
        if p.next_tag(class_query(b"wp-block-accordion-heading__toggle").as_ref()) {
            p.set_attribute(b"data-wp-on--click", text("actions.toggle"));
            p.set_attribute(b"id", text(&unique_id));
            p.set_attribute(b"aria-controls", text(&format!("{unique_id}-panel")));
            p.set_attribute(b"data-wp-bind--aria-expanded", text("state.isOpen"));
            if p.next_tag(class_query(b"wp-block-accordion-panel").as_ref()) {
                p.set_attribute(b"id", text(&format!("{unique_id}-panel")));
                p.set_attribute(b"aria-labelledby", text(&unique_id));
                p.set_attribute(b"data-wp-bind--hidden", text("state.isHidden"));
                p.set_attribute(
                    b"data-wp-on--beforematch",
                    text("actions.handleBeforeMatch"),
                );
                content = p.get_updated_html();
            }
        }
    }
    if !open {
        let mut p = TagProcessor::new(content.clone());
        let img = Query {
            tag_name: Some(b"IMG".to_vec()),
            class_name: None,
            match_offset: 0,
            visit_closers: false,
        };
        while p.next_tag(Some(&img)) {
            p.set_attribute(b"fetchpriority", text("low"));
        }
        content = p.get_updated_html();
    }
    Ok(content)
}
