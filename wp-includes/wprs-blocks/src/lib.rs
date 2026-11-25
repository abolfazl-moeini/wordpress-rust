#![forbid(unsafe_code)]
//! Source-backed block serialization parser. HTML and offsets are byte-oriented;
//! parsing does not render blocks or consult a PHP installation.
mod bindings;
pub mod block_functions;
mod core_blocks;
pub mod editor_data;
pub mod parser;
pub mod registry;
pub mod render;
pub mod serialize;
pub use core_blocks::CORE_BLOCK_JSON;
pub use parser::{Block, Parser, Token, TokenKind};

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
