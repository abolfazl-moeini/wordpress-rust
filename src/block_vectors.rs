//! Native block-parser oracle replay. No PHP is read by this binary.
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_blocks::{Block, Parser, TokenKind, serialize};
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};
#[derive(Default)]
struct Context {
    hooks: Hooks<Self>,
    calls: Vec<Json>,
}
impl HookContext for Context {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}
fn list(values: impl IntoIterator<Item = Value>) -> Value {
    let mut array = PhpArray::new();
    for (i, value) in values.into_iter().enumerate() {
        array.insert(Key::Int(i as i64), value);
    }
    Value::Array(array)
}
fn block_value(block: &Block) -> Value {
    stacker::maybe_grow(64 * 1024, 2 * 1024 * 1024, || {
        let mut fields = PhpArray::new();
        for (name, value) in [
            (
                "blockName",
                block.name.clone().map_or(Value::Null, Value::String),
            ),
            ("attrs", block.attrs.clone()),
            (
                "innerBlocks",
                list(block.inner_blocks.iter().map(block_value)),
            ),
            ("innerHTML", Value::String(block.inner_html.clone())),
            (
                "innerContent",
                list(
                    block
                        .inner_content
                        .iter()
                        .map(|s| s.clone().map_or(Value::Null, Value::String)),
                ),
            ),
        ] {
            fields.insert(Key::String(name.as_bytes().to_vec()), value);
        }
        Value::Array(fields)
    })
}
fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}
pub fn replay(input: Json) -> Result<Json, String> {
    let text = crate::url_vectors::bytes(&input["hex"])?;
    let mut ctx = Context::default();
    ctx.hooks.add(
        "block_parser_class",
        "observer",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|ctx: &mut Context, args| {
                ctx.calls.push(crate::url_vectors::transport(&args[0]));
                args[0].clone()
            }),
        },
    );
    let blocks = wprs_blocks::parse_blocks(&mut ctx, &text)?;
    let direct = Parser::new(&text).parse();
    let mut scanner = Parser::new(&text);
    let mut tokens = Vec::new();
    loop {
        let token = match scanner.next_token() {
            None => list([
                Value::String(b"no-more-tokens".to_vec()),
                Value::Null,
                Value::Null,
                Value::Null,
                Value::Null,
            ]),
            Some(token) => list([
                Value::String(match token.kind {
                    TokenKind::Void => b"void-block".to_vec(),
                    TokenKind::Opener => b"block-opener".to_vec(),
                    TokenKind::Closer => b"block-closer".to_vec(),
                }),
                Value::String(token.name),
                token.attrs,
                Value::Int(token.start as i64),
                Value::Int(token.length as i64),
            ]),
        };
        tokens.push(crate::url_vectors::transport(&token));
        if !scanner.proceed() {
            break;
        }
    }
    Ok(json!({
        "blocks":crate::url_vectors::transport(&list(blocks.iter().map(block_value))),
        "direct":crate::url_vectors::transport(&list(direct.iter().map(block_value))),
        "serialized":hex(serialize::blocks(&blocks).map_err(|e|e.to_string())?),
        "singles":blocks.iter().map(|b|serialize::block(b).map(hex).map_err(|e|e.to_string())).collect::<Result<Vec<_>,_>>()?,
        "tokens":tokens,"offset":scanner.offset(),
        "attrs":hex(serialize::attributes(&Value::from_json(input["attrs"].clone())).map_err(|e|e.to_string())?),
        "name":crate::url_vectors::transport(&serialize::strip_core_namespace(Value::from_json(input["name"].clone()))),"calls":ctx.calls
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_block_parser_and_serialization() {
        // Native output envelopes are deeper than the actual 512-deep JSON.
        stacker::grow(32 * 1024 * 1024, || {
            let mut decoder = serde_json::Deserializer::from_str(include_str!(
                "../harness/golden/parse_blocks.json"
            ));
            decoder.disable_recursion_limit();
            let document: Json =
                serde::Deserialize::deserialize(serde_stacker::Deserializer::new(&mut decoder))
                    .unwrap();
            decoder.end().unwrap();
            assert_eq!(document["reference_version"], "7.1.4");
            let cases = document["cases"].as_array().unwrap();
            assert_eq!(cases.len(), 2048);
            let mut failures = Vec::new();
            for case in cases {
                let actual = replay(case["input"].clone()).unwrap();
                for field in [
                    "blocks",
                    "direct",
                    "serialized",
                    "singles",
                    "tokens",
                    "offset",
                    "attrs",
                    "name",
                    "calls",
                ] {
                    if actual[field] != case["expected"][field] {
                        failures.push(format!("{}: {}", case["id"], field));
                    }
                }
            }
            assert!(
                failures.is_empty(),
                "{} failures: {}",
                failures.len(),
                failures
                    .iter()
                    .take(25)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        });
    }
    #[test]
    fn unregistered_parser_override_is_explicit() {
        let mut ctx = Context::default();
        ctx.hooks.add(
            "block_parser_class",
            "replacement",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|_, _| Value::String(b"CustomParser".to_vec())),
            },
        );
        assert!(
            wprs_blocks::parse_blocks(&mut ctx, b"text")
                .unwrap_err()
                .contains("not registered")
        );
    }
    #[test]
    fn deeply_nested_blocks_can_be_parsed_and_dropped_on_a_worker() {
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(|| {
                let mut text = b"<!-- wp:a -->".repeat(8192);
                text.extend_from_slice(b"body");
                text.extend(b"<!-- /wp:a -->".repeat(8192));
                let blocks = Parser::new(&text).parse();
                assert_eq!(blocks.len(), 1);
                drop(blocks);
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
