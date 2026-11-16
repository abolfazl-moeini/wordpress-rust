//! Development-only JSON transport for content text-filter vectors.
use serde_json::{Value as Json, json};
use wprs_formatting::smilies::{SmiliesContext, SmiliesState};
use wprs_formatting::texturize::{CORE_SHORTCODES, TexturizeContext, TexturizeState};
use wprs_php::Value;

#[derive(Default)]
struct Context {
    hooks: wprs_hooks::Hooks<Self>,
    state: TexturizeState,
    smilies: SmiliesState,
    protocols: wprs_formatting::protocols::ProtocolState,
    tables: wprs_formatting::entities::EntityTables,
    utf8: Option<bool>,
}
impl wprs_hooks::HookContext for Context {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
        &mut self.hooks
    }
}
impl TexturizeContext for Context {
    fn texturize_state(&mut self) -> &mut TexturizeState {
        &mut self.state
    }
    fn shortcode_tags(&self) -> Vec<Vec<u8>> {
        CORE_SHORTCODES
            .iter()
            .map(|s| s.as_bytes().to_vec())
            .collect()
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
/// The golden oracle pins these URLs with includes_url/site_url filters.
impl SmiliesContext for Context {
    fn smilies_state(&mut self) -> &mut SmiliesState {
        &mut self.smilies
    }
    fn use_smilies(&mut self) -> bool {
        true
    }
    fn site_url(&mut self) -> Vec<u8> {
        b"https://example.test".to_vec()
    }
    fn includes_url(&mut self, path: &[u8]) -> Vec<u8> {
        [b"https://example.test/wp-includes/".as_slice(), path].concat()
    }
}

pub fn replay(function: &str, input: Json) -> Result<Json, String> {
    let text = crate::url_vectors::bytes(&input["hex"])?;
    let mut ctx = Context::default();
    use wprs_formatting::{autop, chars, smilies, texturize};
    let out = match function {
        "wptexturize" => texturize::wptexturize(&mut ctx, &text),
        "wpautop" => autop::wpautop(&text, input["br"].as_bool().unwrap_or(true)),
        "shortcode_unautop" => autop::shortcode_unautop(&mut ctx, &text),
        "capital_P_dangit" => Ok(autop::capital_p_dangit(&mut ctx, &text)),
        "ent2ncr" => Ok(chars::ent2ncr(&mut ctx, &text)),
        "convert_chars" => chars::convert_chars(&text),
        "wp_trim_words" => {
            let more = input["more"].as_str().map(|s| s.as_bytes().to_vec());
            chars::wp_trim_words(
                &mut ctx,
                &text,
                input["num"].as_i64().unwrap_or(55),
                more.as_deref(),
            )
        }
        "convert_smilies" => smilies::convert_smilies(&mut ctx, &text),
        _ => return Err("Unknown text filter".into()),
    }
    .map_err(|e| e.to_string())?;
    Ok(json!(
        out.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
