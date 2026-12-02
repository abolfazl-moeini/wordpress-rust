//! Development-only JSON transport for `interactivity_directives.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::interactivity_directives::DirectivesProcessor;
use serde_json::{Value as Json, json};
use wprs_html::tag_processor::Query;
use wprs_php::Value;

fn hex(bytes: &[u8]) -> Json {
    bo_out(&Value::String(bytes.to_vec()))
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    if function != "WP_Interactivity_API_Directives_Processor::next_balanced_tag_closer_tag" {
        return Err(format!("unknown directives vector {function}").into());
    }
    let mut ctx = CommentVecCtx::default();
    let mut p = DirectivesProcessor::new(&bo_in(&input["html"]).to_string_bytes());
    let mut notices = Vec::new();
    let mut results = Vec::new();
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let text = || bo_in(&op["text"]).to_string_bytes();
        results.push(match op["op"].as_str().unwrap_or_default() {
            "next_tag" => json!(p.p.next_tag(Some(&Query {
                tag_name: op["tag"].as_str().map(|t| t.as_bytes().to_vec()),
                visit_closers: op["closers"].as_bool().unwrap_or(false),
                ..Query::default()
            }))),
            "tag" => p.p.get_tag().map_or(Json::Null, |t| hex(&t)),
            "is_closer" => json!(p.p.is_tag_closer()),
            "content" => p
                .get_content_between_balanced_template_tags()
                .map_or(Json::Null, |c| hex(&c)),
            "set_content" => json!(p.set_content_between_balanced_tags(&mut ctx, &text())),
            "append" => json!(p.append_content_after_template_tag_closer(&text())),
            "skip" => json!(p.skip_to_tag_closer(&mut notices)),
            "balanced" => json!(p.next_balanced_tag_closer_tag()),
            "has_closer" => json!(p.has_and_visits_its_closer_tag()),
            "html" => hex(&p.p.get_updated_html()),
            _ => Json::Null,
        });
    }
    results.push(hex(&p.p.get_updated_html()));
    Ok(json!({
        "results": results,
        "notices": notices
            .iter()
            .map(|n: &wprs_blocks::registries::DoingItWrong| json!([
                hex(n.function.as_bytes()),
                hex(n.message.as_bytes()),
                hex(n.version.as_bytes())
            ]))
            .collect::<Vec<_>>(),
    }))
}
