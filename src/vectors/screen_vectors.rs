//! Development-only transport for stateful WP_Screen differential cases.
use crate::admin::screen::Screen;
use crate::block_objects_vectors::bo_out;
use serde_json::Value as Json;
use wprs_php::{Key, PhpArray, Value};

pub(crate) fn evaluate(_: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut screen = if input["front"].as_bool().unwrap_or_default() {
        Screen::default()
    } else {
        Screen::site_admin()
    };
    let operations = input["ops"].as_array().ok_or("missing screen operations")?;
    let mut output = Vec::with_capacity(operations.len());
    for operation in operations {
        let name = operation[0].as_str().ok_or("missing screen method")?;
        let arg = operation[1].as_str().unwrap_or_default();
        let field = operation[2].as_str();
        let value = || Value::from_json(operation[1].clone());
        let result = match name {
            "in_admin" => Value::Bool(screen.in_admin(operation[1].as_str())),
            "is_block_editor" => {
                if !operation[1].is_null() {
                    screen.set_block_editor(value().to_bool());
                }
                Value::Bool(screen.is_block_editor())
            }
            "set_parentage" => {
                screen.set_parentage(arg);
                Value::from_json(serde_json::json!([screen.parent_file, screen.parent_base]))
            }
            "add_option" => {
                let args = operation.get(2).map_or_else(
                    || Value::Array(PhpArray::new()),
                    |args| Value::from_json(args.clone()),
                );
                screen.add_option(arg, args);
                Value::Null
            }
            "remove_option" => {
                screen.remove_option(arg);
                Value::Null
            }
            "remove_options" => {
                screen.remove_options();
                Value::Null
            }
            "get_options" => Value::Array(screen.get_options().clone()),
            "get_option" => screen.get_option(arg, field).unwrap_or(Value::Null),
            "add_help_tab" => {
                screen.add_help_tab(value());
                Value::Null
            }
            "get_help_tab" => screen.get_help_tab(arg).cloned().unwrap_or(Value::Null),
            "get_help_tabs" => {
                let mut tabs = PhpArray::new();
                for tab in screen.get_help_tabs() {
                    let id = tab.get_bytes(b"id").unwrap().to_string_bytes();
                    tabs.insert(Key::from_bytes(id), Value::Array(tab.clone()));
                }
                Value::Array(tabs)
            }
            "remove_help_tab" => {
                screen.remove_help_tab(arg);
                Value::Null
            }
            "remove_help_tabs" => {
                screen.remove_help_tabs();
                Value::Null
            }
            "set_help_sidebar" => {
                screen.set_help_sidebar(arg.into());
                Value::Null
            }
            "get_help_sidebar" => Value::String(screen.get_help_sidebar().as_bytes().to_vec()),
            "set_screen_reader_content" => {
                screen.set_screen_reader_content(value());
                Value::Null
            }
            "get_screen_reader_content" => Value::Array(screen.get_screen_reader_content().clone()),
            "get_screen_reader_text" => screen
                .get_screen_reader_text(arg)
                .cloned()
                .unwrap_or(Value::Null),
            "remove_screen_reader_content" => {
                screen.remove_screen_reader_content();
                Value::Null
            }
            "render_screen_reader_content" => {
                Value::String(screen.render_screen_reader_content(arg, field.unwrap_or("h2")))
            }
            _ => return Err(format!("unknown WP_Screen method {name}").into()),
        };
        output.push(bo_out(&result));
    }
    Ok(Json::Array(output))
}
