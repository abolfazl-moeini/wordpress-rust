//! `theme-api:category-template` op: replays category-template.php calls for
//! comparison with the PHP functions. Test tooling only.
use crate::Ctx;
use crate::category_template as ct;
use serde_json::{Value as Json, json};
use wprs_php::{Key, PhpArray, Value};

fn value(json: &Json) -> Value {
    Value::from_json(json.clone())
}

/// `(object) $array` for each array element.
fn object(v: Value) -> Value {
    match v {
        Value::Array(properties) => Value::Object {
            class: "stdClass".into(),
            properties,
        },
        other => other,
    }
}

fn objects(v: Value) -> Value {
    match v {
        Value::Array(items) => {
            let mut out = PhpArray::new();
            for (k, item) in items.iter() {
                out.insert(k.clone(), object(item.clone()));
            }
            Value::Array(out)
        }
        other => other,
    }
}

fn plain(v: &Value) -> Json {
    match v {
        Value::Object { class, properties } if class == "WP_Error" => {
            json!([
                "error",
                properties
                    .get(&Key::from_bytes(b"code".to_vec()))
                    .map(crate::theme_api_check::json_of_value)
            ])
        }
        Value::Object { properties, .. } => {
            json!(["object", plain(&Value::Array(properties.clone()))])
        }
        Value::Float(f) => json!(["float", f]),
        Value::Array(array) => {
            let is_list = array
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, Key::Int(n) if *n == i as i64));
            if is_list {
                Json::Array(array.iter().map(|(_, v)| plain(v)).collect())
            } else {
                let mut map = serde_json::Map::new();
                for (k, v) in array.iter() {
                    let key = match k {
                        Key::Int(n) => n.to_string(),
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    };
                    map.insert(key, plain(v));
                }
                Json::Object(map)
            }
        }
        other => crate::theme_api_check::json_of_value(other),
    }
}

fn s(json: &Json) -> Vec<u8> {
    value(json).to_string_bytes()
}

pub(crate) fn run(ctx: &mut Ctx, op: &Json) -> Json {
    let mut rows = Vec::new();
    for step in op["steps"].as_array().map_or(&[][..], Vec::as_slice) {
        let a = |i: usize| step.get(i).cloned().unwrap_or(Json::Null);
        let v = |i: usize| value(&a(i));
        let r: Result<(Value, Vec<u8>), String> =
            (|| {
                let ret = |v: Result<Value, String>| v.map(|v| (v, Vec::new()));
                match a(0).as_str().unwrap_or("") {
                    "link" | "tag_link" => ret(ct::get_category_link(ctx, &v(1))),
                    "parents" => ret(ct::get_category_parents(ctx, &v(1), &v(2), &v(3), &v(4))),
                    "term_parents" => ret(ct::get_term_parents_list(ctx, &v(1), &s(&a(2)), &v(3))),
                    "get_category" => ret(ct::get_the_category(ctx, &v(1))),
                    "by_id" => ret(ct::get_the_category_by_id(ctx, &v(1))),
                    "cat_list" => ret(ct::get_the_category_list(ctx, &v(1), &v(2), &v(3))),
                    "the_category" => {
                        let out = ct::get_the_category_list(ctx, &v(1), &v(2), &v(3))?;
                        Ok((Value::Null, out.to_string_bytes()))
                    }
                    "in_category" => ret(ct::in_category(ctx, &v(1), &v(2)).map(Value::Bool)),
                    "cat_desc" | "tag_desc" | "term_desc" => ret(ct::term_description(ctx, &v(1))),
                    "terms" => ret(ct::get_the_terms(ctx, &v(1), &s(&a(2)))),
                    "term_list" => ret(ct::get_the_term_list(
                        ctx,
                        &v(1),
                        &s(&a(2)),
                        &v(3),
                        &v(4),
                        &v(5),
                    )),
                    "tags" => ret(ct::get_the_tags(ctx, &v(1))),
                    "tag_list" => ret(ct::get_the_tag_list(ctx, &v(1), &v(2), &v(3), &v(4))),
                    "the_terms" => ct::the_terms(ctx, &v(1), &s(&a(2)), &v(3), &v(4), &v(5)),
                    "has_category" => {
                        ret(ct::has_term(ctx, &v(1), b"category", &v(2)).map(Value::Bool))
                    }
                    "has_tag" => ret(ct::has_term(ctx, &v(1), b"post_tag", &v(2)).map(Value::Bool)),
                    "has_term" => ret(ct::has_term(ctx, &v(1), &s(&a(2)), &v(3)).map(Value::Bool)),
                    "scale" => ret(ct::default_topic_count_scale(&v(1)).map(Value::Int)),
                    "name_sort" => ret(Ok(Value::Int(ct::object_name_sort(
                        &object(v(1)),
                        &object(v(2)),
                    )))),
                    "count_sort" => ret(Ok(ct::object_count_sort(&object(v(1)), &object(v(2))))),
                    "cloud" => ret(ct::wp_generate_tag_cloud(ctx, &objects(v(1)), &v(2))),
                    "walk" => ret(ct::walk_category_tree(ctx, &[objects(v(1)), v(2), v(3)])
                        .map(Value::String)),
                    "walk_dropdown" => ret(ct::walk_category_dropdown_tree(
                        ctx,
                        &[objects(v(1)), v(2), v(3)],
                    )
                    .map(Value::String)),
                    "paged_walk" => {
                        let elements = match objects(v(1)) {
                            Value::Array(a) => a.iter().map(|(_, e)| e.clone()).collect::<Vec<_>>(),
                            _ => Vec::new(),
                        };
                        let mut max_pages = 1;
                        let (output, roots) = if a(5).as_str() == Some("list") {
                            let mut w = ct::WalkerCategory::default();
                            let out = crate::walker::paged_walk(
                                &mut w,
                                ctx,
                                &elements,
                                v(2).to_int(),
                                v(3).to_int(),
                                v(4).to_int(),
                                &[v(6)],
                                &mut max_pages,
                            )?;
                            (
                                out,
                                crate::walker::get_number_of_root_elements(&w, &elements),
                            )
                        } else {
                            let mut w = ct::WalkerCategoryDropdown::default();
                            let out = crate::walker::paged_walk(
                                &mut w,
                                ctx,
                                &elements,
                                v(2).to_int(),
                                v(3).to_int(),
                                v(4).to_int(),
                                &[v(6)],
                                &mut max_pages,
                            )?;
                            (
                                out,
                                crate::walker::get_number_of_root_elements(&w, &elements),
                            )
                        };
                        let mut list = PhpArray::new();
                        list.insert(Key::Int(0), Value::String(output));
                        list.insert(Key::Int(1), Value::Int(max_pages));
                        list.insert(Key::Int(2), Value::Int(roots));
                        ret(Ok(Value::Array(list)))
                    }
                    other => Err(format!("unknown category-template step {other}")),
                }
            })();
        match r {
            Ok((v, echo)) => rows.push(json!([plain(&v), String::from_utf8_lossy(&echo)])),
            Err(e) => return json!({"error": e}),
        }
    }
    Json::Array(rows)
}
