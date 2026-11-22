//! WP_Widget::update() of the core widget classes with plain fields:
//! search, meta, calendar, archives, categories, recent-posts,
//! recent-comments, pages and custom_html. Other classes refuse.
use crate::{RestContext, RestError};
use wprs_php::{Key, PhpArray, Value};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

/// Whether `update()` is ported for this id_base.
pub(crate) fn ported(id_base: &[u8]) -> bool {
    matches!(
        id_base,
        b"block"
            | b"search"
            | b"meta"
            | b"calendar"
            | b"archives"
            | b"categories"
            | b"recent-posts"
            | b"recent-comments"
            | b"pages"
            | b"custom_html"
    )
}

/// `$new_instance[ $name ]`, null for an unset key.
fn field<'a>(new_instance: &'a PhpArray, name: &str) -> &'a Value {
    new_instance.get(&key(name)).unwrap_or(&Value::Null)
}

/// `sanitize_text_field( $new_instance[ $name ] )`.
fn text_field<C: RestContext>(
    ctx: &mut C,
    new_instance: &PhpArray,
    name: &str,
) -> Result<Value, RestError> {
    match wprs_formatting::text::sanitize_text_field(ctx, field(new_instance, name).clone()) {
        Ok(value @ Value::String(_)) => Ok(value),
        Ok(_) => Err(RestError::Unsupported(
            "a non-string sanitize_text_field result".into(),
        )),
        Err(e) => Err(RestError::Unsupported(format!(
            "widget {name} sanitization: {e:?}"
        ))),
    }
}

fn flag(value: &Value) -> Value {
    Value::Int(i64::from(value.to_bool()))
}

/// `$this->update( $new_instance, $old_instance )`.
pub(crate) fn update<C: RestContext>(
    ctx: &mut C,
    id_base: &[u8],
    new_instance: &PhpArray,
    old_instance: PhpArray,
) -> Result<PhpArray, RestError> {
    if id_base == b"block" {
        return block(ctx, new_instance, old_instance);
    }
    if id_base == b"custom_html" {
        return custom_html(ctx, new_instance, old_instance);
    }
    for (_, value) in new_instance.iter() {
        if matches!(
            value,
            Value::Array(_) | Value::Object { .. } | Value::Float(_)
        ) {
            return Err(RestError::Unsupported(
                "a non-scalar core widget instance value".into(),
            ));
        }
    }
    let mut instance = old_instance;
    let title = text_field(ctx, new_instance, "title")?;
    match id_base {
        b"search" | b"meta" | b"calendar" => {
            instance.insert(key("title"), title);
        }
        b"archives" => {
            instance.insert(key("title"), title);
            instance.insert(key("count"), flag(field(new_instance, "count")));
            instance.insert(key("dropdown"), flag(field(new_instance, "dropdown")));
        }
        b"categories" => {
            instance.insert(key("title"), title);
            for name in ["count", "hierarchical", "dropdown"] {
                instance.insert(key(name), flag(field(new_instance, name)));
            }
        }
        b"recent-posts" => {
            instance.insert(key("title"), title);
            instance.insert(
                key("number"),
                Value::Int(field(new_instance, "number").to_int()),
            );
            let show_date = match new_instance.get(&key("show_date")) {
                None | Some(Value::Null) => false,
                Some(value) => value.to_bool(),
            };
            instance.insert(key("show_date"), Value::Bool(show_date));
        }
        b"recent-comments" => {
            instance.insert(key("title"), title);
            instance.insert(
                key("number"),
                wprs_php::functions::absint(field(new_instance, "number")),
            );
        }
        b"pages" => {
            instance.insert(key("title"), title);
            let sortby = match field(new_instance, "sortby") {
                Value::String(s)
                    if matches!(s.as_slice(), b"post_title" | b"menu_order" | b"ID") =>
                {
                    Value::String(s.clone())
                }
                _ => Value::String(b"menu_order".to_vec()),
            };
            instance.insert(key("sortby"), sortby);
            let exclude = text_field(ctx, new_instance, "exclude")?;
            instance.insert(key("exclude"), exclude);
        }
        _ => {
            return Err(RestError::Unsupported(format!(
                "updating the {} widget",
                String::from_utf8_lossy(id_base)
            )));
        }
    }
    Ok(instance)
}

/// WP_Widget_Block::update().
fn block<C: RestContext>(
    ctx: &mut C,
    new_instance: &PhpArray,
    old_instance: PhpArray,
) -> Result<PhpArray, RestError> {
    let unsupported = |part: &str| Err(RestError::Unsupported(part.into()));
    let Some(Value::String(content)) = new_instance.get(&key("content")) else {
        return unsupported("a block widget instance without a string content");
    };
    if !crate::can(ctx, b"unfiltered_html", &[])? {
        return unsupported("wp_kses_post() on block widget content");
    }
    let content = content.clone();
    let mut instance = PhpArray::new();
    instance.insert(key("content"), Value::String(Vec::new()));
    for (name, value) in old_instance.iter() {
        if matches!(name, Key::Int(_)) {
            return unsupported("integer keys in a block widget instance");
        }
        instance.insert(name.clone(), value.clone());
    }
    instance.insert(key("content"), Value::String(content));
    Ok(instance)
}

/// WP_Widget_Custom_HTML::update().
fn custom_html<C: RestContext>(
    ctx: &mut C,
    new_instance: &PhpArray,
    old_instance: PhpArray,
) -> Result<PhpArray, RestError> {
    for name in ["title", "content"] {
        if !matches!(new_instance.get(&key(name)), Some(Value::String(_))) {
            return Err(RestError::Unsupported(
                "a custom HTML widget instance without scalar title and content".into(),
            ));
        }
    }
    if !crate::can(ctx, b"unfiltered_html", &[])? {
        return Err(RestError::Unsupported(
            "wp_kses_post() on custom HTML widget content".into(),
        ));
    }
    // array_merge( $this->default_instance, $old_instance ).
    let mut instance = PhpArray::new();
    instance.insert(key("title"), Value::String(Vec::new()));
    instance.insert(key("content"), Value::String(Vec::new()));
    for (name, value) in old_instance.iter() {
        if matches!(name, Key::Int(_)) {
            return Err(RestError::Unsupported(
                "integer keys in a custom HTML widget instance".into(),
            ));
        }
        instance.insert(name.clone(), value.clone());
    }
    let title = text_field(ctx, new_instance, "title")?;
    instance.insert(key("title"), title);
    instance.insert(key("content"), field(new_instance, "content").clone());
    Ok(instance)
}
