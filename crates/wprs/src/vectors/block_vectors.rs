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
    protocols: wprs_formatting::protocols::ProtocolState,
    tables: wprs_formatting::entities::EntityTables,
    kses: wprs_formatting::kses::KsesState<std::convert::Infallible>,
    utf8: Option<bool>,
}
impl HookContext for Context {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}
impl wprs_formatting::protocols::ProtocolContext for Context {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}
impl wprs_formatting::url::UrlContext for Context {
    fn url_entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.tables
    }
}
impl wprs_formatting::kses::KsesContext for Context {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
    }
}
impl wprs_formatting::utf8::Utf8Context for Context {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}
impl wprs_formatting::escaping::EscapeContext for Context {
    fn entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.tables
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
/// The footnotes helpers of blocks.php.
pub fn replay_footnotes(function: &str, input: Json) -> Result<Json, String> {
    use wprs_formatting::footnotes as f;
    let mut ctx = Context::default();
    if function == "_wp_filter_post_meta_footnotes" {
        let text = crate::url_vectors::bytes(&input["hex"])?;
        return Ok(json!(hex(f::filter_post_meta_footnotes(&mut ctx, &text)?)));
    }
    f::footnotes_remove_filters(&mut ctx);
    let mut results = Vec::new();
    for op in input["ops"].as_array().ok_or("ops")? {
        results.push(match op["op"].as_str() {
            Some("init") => {
                f::footnotes_kses_init(&mut ctx, op["can"].as_bool().unwrap_or(false));
                Json::Null
            }
            Some("remove") => {
                f::footnotes_remove_filters(&mut ctx);
                Json::Null
            }
            Some("force") => {
                let arg = Value::from_json(op["arg"].clone());
                crate::url_vectors::transport(&f::footnotes_force_filtered_html_on_import_filter(
                    &mut ctx, arg,
                ))
            }
            Some("has") => {
                let has = ctx.hooks().has(
                    "sanitize_post_meta_footnotes",
                    Some("_wp_filter_post_meta_footnotes"),
                    None,
                );
                match has {
                    Value::Int(n) => json!(n),
                    _ => json!(false),
                }
            }
            _ => {
                let text = crate::url_vectors::bytes(&op["hex"])?;
                match wprs_hooks::apply_filters(
                    &mut ctx,
                    "sanitize_post_meta_footnotes",
                    Value::String(text),
                    &[],
                ) {
                    Value::String(s) => json!(hex(s)),
                    other => crate::url_vectors::transport(&other),
                }
            }
        });
    }
    Ok(Json::Array(results))
}

pub fn replay_filter(input: Json) -> Result<Json, String> {
    let mut ctx = Context::default();
    wprs_hooks::do_action(&mut ctx, "wp_loaded", &[]);
    for hook in [
        "pre_kses",
        "wp_kses_allowed_html",
        "wp_kses_uri_attributes",
        "block_parser_class",
    ] {
        ctx.hooks.add(
            hook,
            "observer",
            10,
            Callback {
                accepted_args: 3,
                function: Arc::new(move |ctx: &mut Context, args| {
                    ctx.calls.push(json!([
                        hook,
                        args.iter()
                            .map(crate::url_vectors::transport)
                            .collect::<Vec<_>>()
                    ]));
                    args[0].clone()
                }),
            },
        );
    }
    let text = crate::url_vectors::bytes(&input["hex"])?;
    let context = Value::from_json(input["context"].clone());
    let Value::Array(allowed) = Value::from_json(input["allowed"].clone()) else {
        return Err("Expected allowed protocols".into());
    };
    use wprs_formatting::kses;
    let filtered = kses::filter_block_content(&mut ctx, &text, &context, &allowed)
        .map_err(|e| e.to_string())?;
    let mut blocks = wprs_blocks::parse_blocks(&mut ctx, &text)?;
    if blocks.is_empty() {
        return Err("Expected first block".into());
    }
    let direct =
        kses::block(&mut ctx, blocks.remove(0), &context, &allowed).map_err(|e| e.to_string())?;
    let name = input["block_name"].as_str().ok_or("Missing block name")?;
    let value = kses::block_value(
        &mut ctx,
        Value::from_json(input["value"].clone()),
        &context,
        &allowed,
        Some(name.as_bytes()),
    )
    .map_err(|e| e.to_string())?;
    Ok(
        json!({"filtered":hex(filtered),"direct":crate::url_vectors::transport(&block_value(&direct)),
        "value":crate::url_vectors::transport(&value),"calls":ctx.calls}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_block_attribute_filtering_and_callbacks() {
        let document: Json = serde_json::from_str(include_str!(
            "../../../../harness/golden/filter_block_content.json"
        ))
        .unwrap();
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 512);
        let mut failures = Vec::new();
        for case in cases {
            let actual = replay_filter(case["input"].clone()).unwrap();
            for field in ["filtered", "direct", "value", "calls"] {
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
    }
    #[test]
    fn invalid_template_part_tag_key_returns_an_explicit_error() {
        let mut ctx = Context::default();
        let error = wprs_formatting::kses::template_part_attribute(
            &mut ctx,
            Value::from_json(json!(["array"])),
            &Value::String(b"tagName".to_vec()),
            &Value::String(b"data".to_vec()),
        )
        .unwrap_err();
        assert!(error.to_string().contains("array-key diagnostic"));
    }
    #[test]
    fn pinned_block_parser_and_serialization() {
        // Native output envelopes are deeper than the actual 512-deep JSON.
        stacker::grow(32 * 1024 * 1024, || {
            let mut decoder = serde_json::Deserializer::from_str(include_str!(
                "../../../../harness/golden/parse_blocks.json"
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
