//! Development-only JSON transport for do_blocks programs.
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_blocks::render::{RenderContext, RenderState};

struct Context {
    hooks: wprs_hooks::Hooks<Self>,
    render: RenderState,
}
impl wprs_hooks::HookContext for Context {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
        &mut self.hooks
    }
}
impl RenderContext for Context {
    fn render_state(&mut self) -> &mut RenderState {
        &mut self.render
    }
}

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn replay(input: Json) -> Result<Json, String> {
    static REGISTRY: std::sync::OnceLock<Arc<wprs_hooks::Registry<Context>>> =
        std::sync::OnceLock::new();
    let registry = REGISTRY.get_or_init(|| {
        let mut registry = wprs_hooks::Registry::default();
        wprs_blocks::render::register_defaults(&mut registry);
        Arc::new(registry)
    });
    let mut ctx = Context {
        hooks: wprs_hooks::Hooks::new(Arc::clone(registry)),
        render: RenderState::default(),
    };
    let content = crate::url_vectors::bytes(&input["hex"])?;
    let (html, _) = match wprs_blocks::render::do_blocks(&mut ctx, &content) {
        Ok(result) => result,
        Err(error) => return Ok(json!({"error": error.to_string()})),
    };
    Ok(json!({"html": hex(html), "styles": ctx.render.enqueued_styles}))
}
