//! Development-only JSON transport for the WP_HTML_Processor corpus.
use serde_json::{Value as Json, json};
use wprs_html::doctype::DoctypeInfo;
use wprs_html::processor::{Processor, Query};
use wprs_html::tag_processor::{Attribute, AttributeValue};

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_opt(bytes: Option<Vec<u8>>) -> Json {
    bytes.map_or(Json::Null, |b| hex(b).into())
}

fn text(bytes: Option<Vec<u8>>) -> Json {
    bytes.map_or(Json::Null, |b| {
        String::from_utf8_lossy(&b).into_owned().into()
    })
}

fn state(p: &mut Processor) -> Json {
    let attrs = p.get_attribute_names_with_prefix(b"").map(|names| {
        names
            .iter()
            .map(|name| {
                let value = match p.get_attribute(name) {
                    Some(Attribute::True) => Json::Bool(true),
                    Some(Attribute::Value(v)) => hex(v).into(),
                    None => Json::Null,
                };
                json!([hex(name), value])
            })
            .collect::<Vec<_>>()
    });
    let classes = p
        .class_list()
        .map(|list| list.iter().map(hex).collect::<Vec<_>>());
    json!([
        text(p.get_token_type()),
        text(p.get_token_name()),
        text(p.get_tag()),
        p.get_namespace(),
        p.is_tag_closer(),
        p.has_self_closing_flag(),
        p.get_current_depth(),
        p.get_breadcrumbs()
            .iter()
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect::<Vec<_>>()
            .join(" "),
        hex(p.get_modifiable_text()),
        p.get_comment_type().map(|t| t.name()),
        hex_opt(p.get_full_comment_text()),
        attrs,
        classes,
        p.expects_closer(None),
        text(p.get_qualified_tag_name()),
    ])
}

fn error(p: &Processor) -> Json {
    json!({
        "error": p.get_last_error(),
        "exception": p.get_unsupported_exception().map(|e| json!({
            "message": e.message,
            "token_name": hex(&e.token_name),
            "token_at": e.token_at,
            "token": hex(&e.token),
            "open": e.stack_of_open_elements.iter().map(hex).collect::<Vec<_>>(),
            "active": e.active_formatting_elements.iter().map(hex).collect::<Vec<_>>(),
        })),
    })
}

fn merge(mut base: Json, extra: Json) -> Json {
    if let (Some(base), Some(extra)) = (base.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            base.insert(key.clone(), value.clone());
        }
    }
    base
}

fn walk(p: Option<Processor>, notices: &mut Vec<Json>) -> Json {
    let Some(mut p) = p else { return Json::Null };
    let mut tokens = Vec::new();
    while tokens.len() < 100 && p.next_token() {
        tokens.push(state(&mut p));
    }
    notices.extend(diagnostics(&p));
    merge(
        json!({"tokens": tokens, "paused": p.paused_at_incomplete_token()}),
        error(&p),
    )
}

fn parse_query(value: &Json) -> Result<Option<Query>, String> {
    let bytes = |v: &Json| v.as_str().map(|s| s.as_bytes().to_vec());
    match value {
        Json::String(s) => Ok(Some(Query {
            breadcrumbs: Some(vec![s.as_bytes().to_vec()]),
            ..Query::default()
        })),
        Json::Object(map) => Ok(Some(Query {
            tag_name: map.get("tag_name").and_then(bytes),
            class_name: map.get("class_name").and_then(bytes),
            breadcrumbs: map.get("breadcrumbs").and_then(Json::as_array).map(|list| {
                list.iter()
                    .filter_map(|v| v.as_str().map(|s| s.as_bytes().to_vec()))
                    .collect()
            }),
            match_offset: map.get("match_offset").and_then(Json::as_i64),
            visit_closers: map.get("tag_closers").and_then(Json::as_str) == Some("visit"),
        })),
        Json::Null => Ok(None),
        other => Err(format!("Unsupported query {other}")),
    }
}

fn diagnostics(p: &Processor) -> Vec<Json> {
    p.diagnostics()
        .iter()
        .map(|d| json!([d.function, d.message]))
        .collect()
}

fn processor_case(input: &Json) -> Result<Json, String> {
    let html = crate::url_vectors::bytes(&input["hex"])?;
    let mut all_diagnostics: Vec<Json> = Vec::new();
    let mut out = serde_json::Map::new();
    let fragment = |html: &[u8]| Processor::create_fragment(html, b"<body>", "UTF-8");
    out.insert(
        "fragment".into(),
        walk(fragment(&html), &mut all_diagnostics),
    );
    if input["full"].as_bool() == Some(true) {
        out.insert(
            "full".into(),
            walk(
                Processor::create_full_parser(html.clone(), "UTF-8"),
                &mut all_diagnostics,
            ),
        );
        let mut full = Processor::create_full_parser(html.clone(), "UTF-8").ok_or("no parser")?;
        out.insert("full_serialize".into(), hex_opt(full.serialize()));
        all_diagnostics.extend(diagnostics(&full));
    }
    let mut normalize_diagnostics = Vec::new();
    out.insert(
        "normalize".into(),
        hex_opt(Processor::normalize_with(&html, &mut normalize_diagnostics)),
    );
    all_diagnostics.extend(
        normalize_diagnostics
            .iter()
            .map(|d| json!([d.function, d.message])),
    );

    let mut p = fragment(&html).ok_or("no fragment")?;
    p.next_token();
    out.insert("serialize_started".into(), hex_opt(p.serialize()));
    all_diagnostics.extend(diagnostics(&p));

    let mut p = fragment(&html).ok_or("no fragment")?;
    let query = parse_query(&input["query"])?;
    let mut matches = Vec::new();
    while matches.len() < 6 && p.next_tag(query.as_ref()) {
        matches.push(state(&mut p));
    }
    out.insert(
        "query".into(),
        merge(json!({"matches": matches}), error(&p)),
    );
    all_diagnostics.extend(diagnostics(&p));

    out.insert(
        "api".into(),
        json!([
            Processor::create_fragment(html.as_slice(), b"<div>", "UTF-8").is_none(),
            Processor::create_fragment(html.as_slice(), b"<body>", "ISO-8859-1").is_none(),
            Processor::create_full_parser(html.clone(), "ISO-8859-1").is_none(),
        ]),
    );

    let mut p = fragment(&html).ok_or("no fragment")?;
    let mut results = Vec::new();
    let mut index = 0;
    while index < 24 && p.next_token() {
        for op in input["ops"].as_array().ok_or("ops")? {
            if op[0].as_u64() != Some(index as u64) {
                continue;
            }
            let arg = |n: usize| op[n].as_str().unwrap_or_default().as_bytes().to_vec();
            results.push(match op[1].as_str().ok_or("op")? {
                "add_class" => json!(p.add_class(&arg(2))),
                "remove_class" => json!(p.remove_class(&arg(2))),
                "has_class" => json!(p.has_class(&arg(2))),
                "set_attribute" => json!(p.set_attribute(
                    &arg(2),
                    match &op[3] {
                        Json::Bool(b) => AttributeValue::Bool(*b),
                        other => AttributeValue::Text(
                            other.as_str().unwrap_or_default().as_bytes().to_vec()
                        ),
                    }
                )),
                "remove_attribute" => json!(p.remove_attribute(&arg(2))),
                other => return Err(format!("Unknown op {other}")),
            });
        }
        index += 1;
    }
    out.insert(
        "edit".into(),
        json!({"results": results, "html": hex(p.get_updated_html())}),
    );
    all_diagnostics.extend(diagnostics(&p));

    // Seek only to bookmarks that exist: seeking to a missing one is a PHP warning path.
    let seek_from = input["seek_from"].as_u64().ok_or("seek_from")? as usize;
    let seek_to = input["seek_to"].as_u64().ok_or("seek_to")? as usize;
    let mut count = 0;
    let mut p = fragment(&html).ok_or("no fragment")?;
    while count < 100 && p.next_token() {
        count += 1;
    }
    all_diagnostics.extend(diagnostics(&p));
    let mut seek = serde_json::Map::new();
    seek.insert("count".into(), count.into());
    if count > 0 {
        let from = seek_from % count;
        let to = from + seek_to % (count - from);
        let mut p = fragment(&html).ok_or("no fragment")?;
        let mut index = 0;
        let mut set = Json::Null;
        let mut before = Json::Null;
        while index <= to && p.next_token() {
            if index == from {
                set = p.set_bookmark(b"a").into();
            }
            before = state(&mut p);
            index += 1;
        }
        seek.insert("set".into(), set.clone());
        seek.insert("before".into(), before);
        if set == Json::Bool(true) {
            seek.insert("has".into(), p.has_bookmark(b"a").into());
            seek.insert("result".into(), p.seek(b"a").into());
            seek.insert("after".into(), state(&mut p));
            let mut more = Vec::new();
            while more.len() < 3 && p.next_token() {
                more.push(state(&mut p));
            }
            seek.insert("more".into(), more.into());
            seek.insert("released".into(), p.release_bookmark(b"a").into());
            seek.insert("has_after_release".into(), p.has_bookmark(b"a").into());
        }
        out.insert("seek".into(), merge(Json::Object(seek), error(&p)));
        all_diagnostics.extend(diagnostics(&p));
    } else {
        out.insert("seek".into(), Json::Object(seek));
    }
    out.insert("diagnostics".into(), all_diagnostics.into());
    out.insert("warnings".into(), Json::Array(Vec::new()));
    Ok(Json::Object(out))
}

fn doctype_case(input: &Json) -> Result<Json, String> {
    let bytes = crate::url_vectors::bytes(&input["hex"])?;
    Ok(match DoctypeInfo::from_doctype_token(&bytes) {
        None => json!({"info": null}),
        Some(info) => json!({"info": {
            "name": hex_opt(info.name),
            "public": hex_opt(info.public_identifier),
            "system": hex_opt(info.system_identifier),
            "mode": info.indicated_compatibility_mode.name(),
        }}),
    })
}

fn helpers_case(input: &Json) -> Result<Json, String> {
    let name = input["name"].as_str().ok_or("name")?.as_bytes();
    let label = input["label"].as_str().ok_or("label")?.as_bytes();
    Ok(json!({
        "special": Processor::is_special(name),
        "void": Processor::is_void(name),
        "encoding": Processor::get_encoding(label),
    }))
}

fn text_case(input: &Json) -> Result<Json, String> {
    use wprs_html::tag_processor::TagProcessor;
    let html = crate::url_vectors::bytes(&input["hex"])?;
    let mut p = TagProcessor::new(html);
    if input["namespace"].as_str() != Some("html") {
        p.change_parsing_namespace(input["namespace"].as_str().unwrap_or("html"));
    }
    let target = input["index"].as_u64().ok_or("index")? as usize;
    let mut index = 0;
    let mut reached = false;
    while p.next_token() {
        if index == target {
            reached = true;
            break;
        }
        index += 1;
    }
    let mut out = serde_json::Map::new();
    out.insert("reached".into(), reached.into());
    out.insert("type".into(), text(p.get_token_type()));
    if reached {
        let content = input["text"].as_str().ok_or("text")?.as_bytes().to_vec();
        out.insert("result".into(), p.set_modifiable_text(&content).into());
        if let Some(again) = input["again"].as_str() {
            out.insert(
                "again".into(),
                p.set_modifiable_text(again.as_bytes()).into(),
            );
        }
        out.insert("text".into(), hex(p.get_modifiable_text()).into());
    }
    out.insert("html".into(), hex(p.get_updated_html()).into());
    out.insert(
        "diagnostics".into(),
        p.diagnostics
            .iter()
            .map(|d| json!([d.function, d.message]))
            .collect::<Vec<_>>()
            .into(),
    );
    out.insert("warnings".into(), Json::Array(Vec::new()));
    Ok(Json::Object(out))
}

pub fn replay(function: &str, input: Json) -> Result<Json, String> {
    match function {
        "WP_HTML_Tag_Processor::set_modifiable_text" => text_case(&input),
        "WP_HTML_Processor::next_token" => processor_case(&input),
        "WP_HTML_Doctype_Info::from_doctype_token" => doctype_case(&input),
        "WP_HTML_Processor::is_special" => helpers_case(&input),
        other => Err(format!("Unknown HTML processor vector {other}")),
    }
}
