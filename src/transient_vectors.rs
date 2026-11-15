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
            serde_json::from_str(include_str!("../harness/golden/transients.json")).unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(document["source"], "wp-includes/option.php::transient APIs");
        assert_eq!(document["clock"], "observed PHP time(), retry on boundary");
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 267);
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
