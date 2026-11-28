//! Differential vector replay for `WP_Comment` (golden files from
//! `harness/php/comment-golden.php`, `wprs_wpcomment_program`).

use crate::comment_api_vectors::{CommentVecCtx, field, value_in};
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use wprs_model::comment_object::{CommentRef, WpComment, comment_value, get_children};
use wprs_php::{Key, PhpArray, Value};

/// `wprs_wc()`: a comment handle becomes `['__object' => 'WP_Comment', 'comment_ID' => id]`.
fn wc(value: &Value) -> Value {
    match value {
        Value::Object { class, properties } if class == "WP_Comment" => {
            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"__object".to_vec()),
                Value::String(b"WP_Comment".to_vec()),
            );
            out.insert(
                Key::from_bytes(b"comment_ID".to_vec()),
                properties
                    .get_bytes(b"comment_ID")
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            Value::Array(out)
        }
        Value::Array(array) => {
            let mut out = PhpArray::new();
            for (k, v) in array.iter() {
                out.insert(k.clone(), wc(v));
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

pub fn replay(input: &Json) -> Result<Json, String> {
    let mut ctx = CommentVecCtx::default();
    let mut objects: Vec<CommentRef> = Vec::new();
    for props in field(input, "comments")?.as_array().ok_or("comments")? {
        match value_in(props)? {
            Value::Array(props) => objects.push(WpComment::new(&props)),
            _ => return Err("comment props".into()),
        }
    }
    let mut results = Vec::new();
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let index = op[1].as_u64().ok_or("index")? as usize;
        let a: Vec<Value> = op[2..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let target = objects.get(index).cloned().ok_or("object index")?;
        let result = match name {
            "populated_children" => {
                target.borrow_mut().populated_children(&arg(0));
                Value::Null
            }
            "add_child" => {
                let child = match arg(0) {
                    Value::Int(i) => objects.get(i as usize).cloned().ok_or("child index")?,
                    _ => return Err("child index".into()),
                };
                target.borrow_mut().add_child(&child);
                Value::Null
            }
            "get_child" => match target.borrow().get_child(&arg(0)) {
                Some(child) => comment_value(&child),
                None => Value::Bool(false),
            },
            "get_children" => {
                let children =
                    get_children(&mut ctx, &target, &arg(0)).map_err(|e| format!("{e:?}"))?;
                let mut out = PhpArray::new();
                for (k, child) in children {
                    out.insert(k, comment_value(&child));
                }
                Value::Array(out)
            }
            "to_array" => Value::Array(target.borrow().to_array()),
            other => return Err(format!("unknown comment op {other}")),
        };
        results.push(result);
    }
    let mut list = PhpArray::new();
    for (i, v) in results.iter().enumerate() {
        list.insert(Key::Int(i as i64), wc(v));
    }
    let mut all = PhpArray::new();
    for (i, o) in objects.iter().enumerate() {
        all.insert(Key::Int(i as i64), wc(&Value::Array(o.borrow().to_array())));
    }
    let mut out = PhpArray::new();
    out.insert(Key::from_bytes(b"results".to_vec()), Value::Array(list));
    out.insert(Key::from_bytes(b"all".to_vec()), Value::Array(all));
    Ok(json!(transport(&Value::Array(out))))
}
