//! Development-only JSON transport for wptexturize vectors.
use serde_json::{Value as Json, json};
use wprs_formatting::texturize::{CORE_SHORTCODES, TexturizeContext, TexturizeState};

#[derive(Default)]
struct Context {
    hooks: wprs_hooks::Hooks<Self>,
    state: TexturizeState,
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

pub fn replay(input: Json) -> Result<Json, String> {
    let text = crate::url_vectors::bytes(&input["hex"])?;
    let mut ctx = Context::default();
    let out =
        wprs_formatting::texturize::wptexturize(&mut ctx, &text).map_err(|e| e.to_string())?;
    Ok(json!(
        out.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
