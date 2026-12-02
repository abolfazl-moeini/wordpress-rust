#![forbid(unsafe_code)]
//! Source-backed block serialization parser. HTML and offsets are byte-oriented;
//! parsing does not render blocks or consult a PHP installation.
mod bindings;
#[path = "blocks/functions.rs"]
pub mod block_functions;
pub mod block_objects;
#[path = "wp_block_processor.rs"]
pub mod block_processor;
pub mod blocks_compat;
mod core_blocks;
pub mod editor_data;
#[path = "blocks/hooked.rs"]
pub mod hooked_blocks;
#[path = "wp_block_parser.rs"]
pub mod parser;
pub mod registries;
#[path = "wp_block_type_registry.rs"]
pub mod registry;
pub mod render;
#[path = "blocks/serialize.rs"]
pub mod serialize;
pub use core_blocks::CORE_BLOCK_JSON;
pub use parser::{Block, Frame, Parser, Token, TokenKind};

use wprs_hooks::{HookContext, apply_filters};
use wprs_php::Value;

/// blocks.php::parse_blocks. Replacement parser factories need a Rust registry;
/// do not silently run the core parser after a plugin selects another parser.
pub fn parse_blocks<C: HookContext>(
    ctx: &mut C,
    document: &[u8],
) -> Result<Vec<Block>, &'static str> {
    let selected = apply_filters(
        ctx,
        "block_parser_class",
        Value::String(b"WP_Block_Parser".to_vec()),
        &[],
    );
    if selected != Value::String(b"WP_Block_Parser".to_vec()) {
        return Err("replacement block parser factory is not registered");
    }
    Ok(Parser::new(document).parse())
}

/// blocks.php::has_block( $block_name, $content ) for a content string.
pub fn has_block_in_content(block_name: &[u8], content: &[u8]) -> bool {
    if !content.windows(8).any(|w| w == b"<!-- wp:") {
        return false;
    }
    let name = if block_name.contains(&b'/') {
        block_name.to_vec()
    } else {
        [b"core/".as_slice(), block_name].concat()
    };
    let contains = |name: &[u8]| {
        let needle = [b"<!-- wp:".as_slice(), name, b" "].concat();
        content
            .windows(needle.len())
            .any(|w| w == needle.as_slice())
    };
    if contains(&name) {
        return true;
    }
    match name.strip_prefix(b"core/") {
        Some(short) => contains(short),
        None => false,
    }
}
