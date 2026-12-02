//! wprs: auto-vector
//! Differential replay of IXR client constructors and legacy reinitialization.

use serde_json::{Value as Json, json};
use std::error::Error;
use wprs_http_client::ixr_classes::{Message, new_error};
use wprs_http_client::ixr_client::{IxrClient, IxrClientMulticall, WpHttpIxrClient};
use wprs_php::functions_php::wp_json_encode;
use wprs_php::{Key, Value};

const CLIENT: &str = "IXR_Client::IXR_Client";
const MULTICALL: &str = "IXR_ClientMulticall::IXR_ClientMulticall";
const HTTP_CLIENT: &str = "WP_HTTP_IXR_Client::__construct";
pub const NAMES: &[&str] = &[CLIENT, MULTICALL, HTTP_CLIENT];

fn php_json(value: &Value) -> Result<Json, Box<dyn Error>> {
    let encoded = wp_json_encode(value, 0, 512).ok_or("could not encode PHP value")?;
    Ok(serde_json::from_slice(&encoded)?)
}

fn seed_client(client: &mut IxrClient) {
    client.useragent = "custom".to_owned();
    client.headers.insert(
        Key::from_bytes(b"X-Example".to_vec()),
        Value::String(b"keep".to_vec()),
    );
    client.debug = true;
    client.response = Value::from_json(json!(["stored"]));
    let mut message = Message::new(&Value::String(Vec::new()));
    message
        .params
        .insert(Key::Int(0), Value::String(b"previous".to_vec()));
    client.message = Some(message);
    client.error = new_error(&Value::Int(42), &Value::String(b"old & error".to_vec()))
        .expect("valid IXR error");
}

fn client_output(client: &IxrClient) -> Result<Json, Box<dyn Error>> {
    Ok(json!({
        "server": client.server,
        "path": client.path,
        "port": php_json(&client.port)?,
        "timeout": php_json(&client.timeout)?,
        "agent": client.useragent,
        "headers": php_json(&Value::Array(client.headers.clone()))?,
        "debug": client.debug,
        "response": php_json(&client.response)?,
        "value": php_json(&client.get_response())?,
        "is_error": client.is_error(),
        "error_code": php_json(&client.get_error_code())?,
        "error_message": php_json(&client.get_error_message())?,
    }))
}

pub fn replay(function: &str, input: Json) -> Result<Json, Box<dyn Error>> {
    let server = input["server"].as_str().ok_or("missing server")?;
    let path = Value::from_json(input["path"].clone());
    let port = Value::from_json(input["port"].clone());
    let timeout = Value::from_json(input["timeout"].clone());
    let initial = "http://initial.test/initial";
    match function {
        CLIENT => {
            let mut client = IxrClient::new(initial, Value::Bool(false), Value::Int(80), Value::Int(15));
            seed_client(&mut client);
            client.IXR_Client(server, path, port, timeout);
            client_output(&client)
        }
        MULTICALL => {
            let mut client = IxrClientMulticall::new(initial, Value::Bool(false), Value::Int(80));
            seed_client(&mut client.base);
            client.add_call(&[
                Value::String(b"sample.echo".to_vec()),
                Value::String(b"argument".to_vec()),
            ]);
            client.IXR_ClientMulticall(server, path, port);
            let calls = client.calls.iter().map(php_json).collect::<Result<Vec<_>, _>>()?;
            let mut result = client_output(&client.base)?;
            result["calls"] = json!(calls);
            Ok(result)
        }
        HTTP_CLIENT => {
            let client = WpHttpIxrClient::new(server, path, port, timeout);
            Ok(json!({
                "scheme": client.scheme,
                "server": client.server,
                "path": client.path,
                "port": php_json(&client.port)?,
                "timeout": php_json(&client.timeout)?,
                "agent": client.useragent,
            }))
        }
        _ => Err(format!("unknown IXR constructor: {function}").into()),
    }
}
