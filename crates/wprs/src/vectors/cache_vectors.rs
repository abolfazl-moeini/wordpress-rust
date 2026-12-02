//! Independent development interpreter for pinned WordPress object-cache programs.
use serde_json::{Value as Json, json};
use wprs_cache::ObjectCache;
use wprs_php::{Key, PhpArray, Value, encode_stored};

fn transport(value: &Value) -> Json {
    let mut list = PhpArray::new();
    list.insert(Key::Int(0), value.clone());
    let encoded = encode_stored(&Value::Array(list)).expect("finite UTF-8 cache corpus");
    let result: Json = serde_json::from_slice(&encoded).unwrap();
    result[0].clone()
}

pub fn replay(program: Json) -> Result<Json, String> {
    let mut cache = ObjectCache::new(program["multisite"].as_bool().unwrap_or(false), 1);
    let mut results = Vec::new();
    for op in program["ops"]
        .as_array()
        .ok_or("Missing cache operations")?
    {
        let key = Value::from_json(op.get("key").cloned().unwrap_or(json!("unused")));
        let group = op["group"].as_str().unwrap_or("default").as_bytes();
        let data = Value::from_json(op["data"].clone());
        let expire = op["expire"].as_i64().unwrap_or(0);
        let operation = op["op"].as_str().ok_or("Missing cache operation")?;
        let result: Result<Json, wprs_cache::InvalidKey> = match operation {
            "set" => cache.set(&key, data, group, expire).map(|v| json!(v)),
            "add" => cache.add(&key, data, group, expire).map(|v| json!(v)),
            "replace" => cache.replace(&key, data, group, expire).map(|v| json!(v)),
            "get" => cache
                .get(&key, group, op["force"].as_bool().unwrap_or(false))
                .map(|v| json!({"value":transport(&v.value), "found":v.found})),
            "delete" => cache.delete(&key, group).map(|v| json!(v)),
            "incr" | "decr" => cache
                .adjust(
                    &key,
                    &Value::from_json(op.get("offset").cloned().unwrap_or(json!(1))),
                    group,
                    operation == "decr",
                )
                .map(|v| transport(&v)),
            "set_multiple" | "add_multiple" => {
                let Value::Array(data) = data else {
                    return Err("Expected cache data array".into());
                };
                cache
                    .write_multiple(&data, group, expire, operation == "add_multiple")
                    .map(|v| transport(&Value::Array(v)))
            }
            "get_multiple" | "delete_multiple" => {
                let keys: Vec<_> = op["keys"]
                    .as_array()
                    .ok_or("Expected cache keys")?
                    .iter()
                    .cloned()
                    .map(Value::from_json)
                    .collect();
                cache
                    .read_multiple(&keys, group, operation == "delete_multiple")
                    .map(|v| transport(&Value::Array(v)))
            }
            "flush" => Ok(json!(cache.flush())),
            "flush_group" => Ok(json!(cache.flush_group(group))),
            "switch" => {
                cache.switch_to_blog(Value::from_json(op["id"].clone()).to_int());
                Ok(Json::Null)
            }
            "global" => {
                let groups = op["groups"]
                    .as_array()
                    .ok_or("Expected cache groups")?
                    .iter()
                    .map(|v| {
                        v.as_str()
                            .map(|v| v.as_bytes().to_vec())
                            .ok_or("Expected group string")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                cache.add_global_groups(&groups);
                Ok(Json::Null)
            }
            "suspend" => Ok(json!(
                cache.suspend_additions(&Value::from_json(op["value"].clone()))
            )),
            "supports" => Ok(json!(ObjectCache::supports(
                op["feature"].as_str().ok_or("Expected feature")?
            ))),
            _ => return Err(format!("Unknown cache operation: {operation}")),
        };
        results.push(result.map_err(|error| error.to_string())?);
    }
    Ok(json!({"results":results,"hits":cache.hits,"misses":cache.misses}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_wordpress_cache_programs() {
        let document: Json =
            serde_json::from_str(include_str!("../../../../harness/golden/cache.json")).unwrap();
        assert_eq!(document["reference_version"], "7.1.4");
        assert_eq!(
            document["source"],
            "wp-includes/cache.php; wp-includes/class-wp-object-cache.php"
        );
        let cases = document["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 256);
        for (index, case) in cases.iter().enumerate() {
            assert_eq!(case["id"], format!("cache:{index:04}"));
            assert_eq!(
                replay(case["input"].clone()).unwrap(),
                case["expected"],
                "{}",
                case["id"]
            );
        }
    }
}
