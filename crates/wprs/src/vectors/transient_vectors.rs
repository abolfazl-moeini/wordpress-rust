//! Native transient oracle replay with an observed, stable PHP clock per case.
use serde_json::Value as Json;
pub fn replay(program: Json) -> Result<Json, String> {
    program["oracle_time"]
        .as_i64()
        .ok_or("Missing observed PHP clock")?;
    crate::option_vectors::replay(program)
}
/// Development-only live check; every write targets a connection-local table.
pub fn live_probe(ctx: &mut crate::Ctx) -> Result<Json, Box<dyn std::error::Error>> {
    use wprs_options::{
        self as options,
        transients::{self as transient, TransientContext},
    };
    use wprs_php::Value;
    let mut out = serde_json::Map::new();
    let name = "subject";
    let data = Value::from_json(serde_json::json!({"nested":[1,"x"]}));
    out.insert(
        "anchor_added".into(),
        serde_json::json!(options::add(
            ctx,
            "anchor",
            Value::String(b"stable".to_vec()),
            &Value::Bool(true)
        )?),
    );
    out.insert(
        "missing".into(),
        crate::option_vectors::transport(&transient::get(ctx, name)?),
    );
    out.insert(
        "negative_set".into(),
        serde_json::json!(transient::set(
            ctx,
            name,
            Value::String(b"expired".to_vec()),
            &Value::Int(-1)
        )?),
    );
    out.insert(
        "expired".into(),
        crate::option_vectors::transport(&transient::get(ctx, name)?),
    );
    out.insert(
        "persistent_set".into(),
        serde_json::json!(transient::set(ctx, name, data.clone(), &Value::Int(0))?),
    );
    out.insert(
        "persistent".into(),
        crate::option_vectors::transport(&transient::get(ctx, name)?),
    );
    ctx.cache.flush();
    out.insert(
        "after_flush".into(),
        crate::option_vectors::transport(&transient::get(ctx, name)?),
    );
    let before = ctx.unix_time()?;
    out.insert(
        "expiring_set".into(),
        serde_json::json!(transient::set(ctx, name, data, &Value::Int(3600))?),
    );
    let after = ctx.unix_time()?;
    let timeout = ctx
        .database
        .option_value(&mut ctx.connection, b"_transient_timeout_subject")?
        .ok_or("Missing live timeout")?;
    let seconds = std::str::from_utf8(&timeout)?.parse::<i64>()?;
    out.insert(
        "ttl_in_range".into(),
        serde_json::json!((before + 3600..=after + 3600).contains(&seconds)),
    );
    out.insert(
        "update_no_expiry".into(),
        serde_json::json!(transient::set(
            ctx,
            name,
            Value::String(b"changed".to_vec()),
            &Value::Int(0)
        )?),
    );
    let preserved = ctx
        .database
        .option_value(&mut ctx.connection, b"_transient_timeout_subject")?;
    out.insert(
        "timeout_preserved".into(),
        serde_json::json!(preserved.as_ref() == Some(&timeout)),
    );
    out.insert(
        "changed".into(),
        crate::option_vectors::transport(&transient::get(ctx, name)?),
    );
    ctx.cache.flush();
    out.insert(
        "fresh_changed".into(),
        crate::option_vectors::transport(&transient::get(ctx, name)?),
    );
    out.insert(
        "delete".into(),
        serde_json::json!(transient::delete(ctx, name)?),
    );
    out.insert(
        "after_delete".into(),
        crate::option_vectors::transport(&transient::get(ctx, name)?),
    );
    let site_name = "site_subject'\\é";
    out.insert(
        "site_missing".into(),
        crate::option_vectors::transport(&options::site::get(ctx, site_name, Value::Bool(false))?),
    );
    out.insert(
        "site_added".into(),
        serde_json::json!(options::site::add(
            ctx,
            site_name,
            Value::from_json(serde_json::json!({"nested":[1,false]}))
        )?),
    );
    out.insert(
        "site_duplicate".into(),
        serde_json::json!(options::site::add(ctx, site_name, Value::Int(2))?),
    );
    ctx.cache.flush();
    out.insert(
        "site_fresh".into(),
        crate::option_vectors::transport(&options::site::get(ctx, site_name, Value::Bool(false))?),
    );
    out.insert(
        "site_updated".into(),
        serde_json::json!(options::site::update(
            ctx,
            site_name,
            Value::String(b"changed".to_vec())
        )?),
    );
    out.insert(
        "site_not_autoloaded".into(),
        serde_json::json!(
            ctx.database
                .option_autoload(&mut ctx.connection, site_name.as_bytes())?
                .as_deref()
                == Some(b"off")
        ),
    );
    out.insert(
        "site_shared_option".into(),
        crate::option_vectors::transport(&options::get(ctx, site_name, None)?),
    );
    out.insert(
        "site_deleted".into(),
        serde_json::json!(options::site::delete(ctx, site_name)?),
    );
    out.insert(
        "site_after_delete".into(),
        crate::option_vectors::transport(&options::site::get(ctx, site_name, Value::Bool(false))?),
    );
    out.insert(
        "site_transient_set_expired".into(),
        serde_json::json!(options::site_transients::set(
            ctx,
            "site_subject",
            Value::Int(1),
            &Value::Int(-1)
        )?),
    );
    out.insert(
        "site_transient_expired".into(),
        crate::option_vectors::transport(&options::site_transients::get(ctx, "site_subject")?),
    );
    out.insert(
        "site_transient_set".into(),
        serde_json::json!(options::site_transients::set(
            ctx,
            "site_subject",
            Value::from_json(serde_json::json!({"nested":[1,false]})),
            &Value::Int(3600)
        )?),
    );
    ctx.cache.flush();
    out.insert(
        "site_transient_fresh".into(),
        crate::option_vectors::transport(&options::site_transients::get(ctx, "site_subject")?),
    );
    let site_timeout = ctx
        .database
        .option_value(&mut ctx.connection, b"_site_transient_timeout_site_subject")?;
    out.insert(
        "site_transient_update".into(),
        serde_json::json!(options::site_transients::set(
            ctx,
            "site_subject",
            Value::String(b"changed".to_vec()),
            &Value::Int(0)
        )?),
    );
    out.insert(
        "site_transient_timeout_preserved".into(),
        serde_json::json!(
            site_timeout
                == ctx
                    .database
                    .option_value(&mut ctx.connection, b"_site_transient_timeout_site_subject")?
        ),
    );
    out.insert(
        "site_transient_deleted".into(),
        serde_json::json!(options::site_transients::delete(ctx, "site_subject")?),
    );
    out.insert(
        "admin_email_added".into(),
        serde_json::json!(options::add(
            ctx,
            "admin_email",
            Value::String(b" user +name@ -example-.com ".to_vec()),
            &Value::Bool(false)
        )?),
    );
    out.insert(
        "admin_email_sanitized".into(),
        crate::option_vectors::transport(&options::get(ctx, "admin_email", None)?),
    );
    ctx.cache.flush();
    out.insert(
        "admin_email_fresh".into(),
        crate::option_vectors::transport(&options::get(ctx, "admin_email", None)?),
    );
    out.insert(
        "admin_email_deleted".into(),
        serde_json::json!(options::delete(ctx, "admin_email")?),
    );
    out.insert(
        "utf8_charset_added".into(),
        serde_json::json!(options::add(
            ctx,
            "blog_charset",
            Value::String(b"UTF-8".to_vec()),
            &Value::Bool(false)
        )?),
    );
    out.insert(
        "utf8_invalid_empty".into(),
        crate::option_vectors::transport(&Value::String(
            wprs_formatting::utf8::wp_check_invalid_utf8(ctx, b"a\xe2\x8cb", false)?,
        )),
    );
    out.insert(
        "utf8_repaired".into(),
        crate::option_vectors::transport(&Value::String(
            wprs_formatting::utf8::wp_check_invalid_utf8(ctx, b"a\xe2\x8cb", true)?,
        )),
    );
    out.insert(
        "html_escaped".into(),
        crate::option_vectors::transport(&wprs_formatting::escaping::esc_html(
            ctx,
            b"<strong>O'Reilly &amp; &#x2E; &bogus;</strong>",
        )?),
    );
    out.insert(
        "attribute_escaped".into(),
        crate::option_vectors::transport(&wprs_formatting::escaping::esc_attr(
            ctx,
            b"\"<& ' &apos; ",
        )?),
    );
    let text = "<p>Rust & café 😀</p>\n<script>hidden</script>\t%41 %4%31b";
    out.insert(
        "text_field_sanitized".into(),
        crate::option_vectors::transport(&wprs_formatting::text::sanitize_text_field(
            ctx,
            Value::String(text.as_bytes().to_vec()),
        )?),
    );
    out.insert(
        "textarea_sanitized".into(),
        crate::option_vectors::transport(&wprs_formatting::text::sanitize_textarea_field(
            ctx,
            Value::String(text.as_bytes().to_vec()),
        )?),
    );
    out.insert(
        "all_tags_stripped".into(),
        crate::option_vectors::transport(&Value::String(wprs_formatting::text::strip_all_tags::<
            options::OptionError,
        >(
            &Value::String(text.as_bytes().to_vec()),
            true,
        )?)),
    );
    out.insert(
        "lone_less_than".into(),
        crate::option_vectors::transport(&Value::String(
            wprs_formatting::text::pre_kses_less_than(ctx, b"a < b & c <strong>d</strong> <")?,
        )),
    );
    for setting in [
        "blogname",
        "blogdescription",
        "date_format",
        "time_format",
        "mailserver_url",
        "mailserver_login",
        "mailserver_pass",
        "upload_path",
    ] {
        out.insert(
            format!("{setting}_added"),
            serde_json::json!(options::add(
                ctx,
                setting,
                Value::String("<b>Rust & café 😀</b> \"quoted\"".as_bytes().to_vec()),
                &Value::Bool(false)
            )?),
        );
        out.insert(
            format!("{setting}_cached"),
            crate::option_vectors::transport(&options::get(ctx, setting, None)?),
        );
        ctx.cache.flush();
        out.insert(
            format!("{setting}_fresh"),
            crate::option_vectors::transport(&options::get(ctx, setting, None)?),
        );
        out.insert(
            format!("{setting}_updated"),
            serde_json::json!(options::update(
                ctx,
                setting,
                if matches!(setting, "blogname" | "blogdescription") {
                    Value::Bool(true)
                } else {
                    Value::String(b"updated <b>text</b> & raw <".to_vec())
                },
                &Value::Null
            )?),
        );
        ctx.cache.flush();
        out.insert(
            format!("{setting}_updated_fresh"),
            crate::option_vectors::transport(&options::get(ctx, setting, None)?),
        );
        out.insert(
            format!("{setting}_deleted"),
            serde_json::json!(options::delete(ctx, setting)?),
        );
    }
    for (setting, initial, updated) in [
        (
            "home",
            "HTTPS://example.com/a b?x=1&y=2",
            "https://[::1]/a[b]",
        ),
        (
            "siteurl",
            "https://example.com/wp/",
            "http://example.com/updated",
        ),
        (
            "permalink_structure",
            "/%year%/%postname%/",
            "index.php/%post_id%",
        ),
        (
            "category_base",
            "topic name",
            "https://example.com/categories/",
        ),
        ("tag_base", "http://example.com/tags", "/café/😀"),
        (
            "moderation_keys",
            " one \n0\none\n two\r",
            "updated\nupdated\n0\n00",
        ),
        (
            "disallowed_keys",
            "Blocked\nblocked\nBlocked",
            " new \nnew\nother",
        ),
        (
            "ping_sites",
            "0\n https://a.example \n javascript:bad\nhttp://b.example",
            "https://updated.example\n0",
        ),
    ] {
        out.insert(
            format!("{setting}_added"),
            serde_json::json!(options::add(
                ctx,
                setting,
                Value::String(initial.as_bytes().to_vec()),
                &Value::Bool(false)
            )?),
        );
        out.insert(
            format!("{setting}_cached"),
            crate::option_vectors::transport(&options::get(ctx, setting, None)?),
        );
        ctx.cache.flush();
        out.insert(
            format!("{setting}_fresh"),
            crate::option_vectors::transport(&options::get(ctx, setting, None)?),
        );
        out.insert(
            format!("{setting}_updated"),
            serde_json::json!(options::update(
                ctx,
                setting,
                Value::String(updated.as_bytes().to_vec()),
                &Value::Null
            )?),
        );
        ctx.cache.flush();
        out.insert(
            format!("{setting}_updated_fresh"),
            crate::option_vectors::transport(&options::get(ctx, setting, None)?),
        );
        out.insert(
            format!("{setting}_deleted"),
            serde_json::json!(options::delete(ctx, setting)?),
        );
    }
    out.insert(
        "utf8_charset_changed".into(),
        serde_json::json!(options::update(
            ctx,
            "blog_charset",
            Value::String(b"latin1".to_vec()),
            &Value::Null
        )?),
    );
    out.insert(
        "utf8_explicit_current_charset".into(),
        serde_json::json!(wprs_formatting::utf8::is_utf8_charset(ctx, None)?),
    );
    out.insert(
        "utf8_cached_repair".into(),
        crate::option_vectors::transport(&Value::String(
            wprs_formatting::utf8::wp_check_invalid_utf8(ctx, b"a\xe2\x8cb", true)?,
        )),
    );
    out.insert(
        "utf8_charset_deleted".into(),
        serde_json::json!(options::delete(ctx, "blog_charset")?),
    );
    let remaining = ctx.database.option_rows(&mut ctx.connection, None)?;
    out.insert(
        "only_anchor_left".into(),
        serde_json::json!(
            remaining == vec![(b"anchor".to_vec(), b"stable".to_vec())]
                && ctx
                    .database
                    .option_autoload(&mut ctx.connection, b"anchor")?
                    .as_deref()
                    == Some(b"on")
        ),
    );
    Ok(Json::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_wordpress_transient_programs() {
        let document: Json =
            serde_json::from_str(include_str!("../../../../harness/golden/transients.json"))
                .unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(document["source"], "wp-includes/option.php::transient APIs");
        assert_eq!(document["clock"], "observed PHP time(), retry on boundary");
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 303);
        for (i, case) in cases.iter().enumerate() {
            assert_eq!(case["id"], format!("transients:{i:04}"));
            assert_eq!(case["clock_before"], case["input"]["oracle_time"]);
            assert_eq!(case["clock_after"], case["input"]["oracle_time"]);
            assert_eq!(
                replay(case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
}
