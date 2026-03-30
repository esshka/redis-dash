use redis::{
    streams::StreamRangeReply, Client, Connection, RedisError, Value as RedisValue,
};
use serde::Serialize;
use serde_json::{json, Map, Value};

const PREVIEW_LIMIT: usize = 120;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSnapshot {
    pub server_version: String,
    pub redis_mode: String,
    pub connected_clients: u64,
    pub used_memory_human: String,
    pub db_summary: Vec<String>,
    pub sample_keys: Vec<SampleKey>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SampleKey {
    pub name: String,
    pub key_type: String,
    pub ttl_seconds: Option<i64>,
    pub preview: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KeyDetails {
    pub name: String,
    pub key_type: String,
    pub ttl_seconds: Option<i64>,
    pub value: String,
}

#[derive(Debug, PartialEq, Eq)]
struct FormattedValue {
    preview: String,
    full: String,
}

pub fn validate_connection_input(host: &str, port: &str) -> Result<u16, String> {
    let trimmed_host = host.trim();
    if trimmed_host.is_empty() {
        return Err("Host is required.".into());
    }

    let parsed_port = port
        .trim()
        .parse::<u16>()
        .map_err(|_| "Port must be a number between 1 and 65535.".to_string())?;

    if parsed_port == 0 {
        return Err("Port must be a number between 1 and 65535.".into());
    }

    Ok(parsed_port)
}

pub fn parse_info_value(info: &str, key: &str) -> Option<String> {
    info.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name == key).then(|| value.trim().to_string())
    })
}

pub fn parse_db_summary(info: &str) -> Vec<String> {
    info.lines()
        .filter_map(|line| {
            let (db_name, metrics) = line.split_once(':')?;
            if !db_name.starts_with("db") {
                return None;
            }

            Some(format!("{}: {}", db_name, metrics.replace(',', ", ")))
        })
        .collect()
}

pub fn normalize_ttl(ttl: i64) -> Option<i64> {
    if ttl >= 0 {
        Some(ttl)
    } else {
        None
    }
}

fn build_connection_url(host: &str, port: u16, password: &str) -> String {
    let trimmed_host = host.trim();
    let trimmed_password = password.trim();

    if trimmed_password.is_empty() {
        format!("redis://{}:{}/", trimmed_host, port)
    } else {
        format!(
            "redis://default:{}@{}:{}/",
            trimmed_password, trimmed_host, port
        )
    }
}

pub fn fetch_snapshot(host: &str, port: &str, password: &str) -> Result<DashboardSnapshot, String> {
    let mut connection = open_connection(host, port, password)?;

    let server_info = fetch_info_section(&mut connection, "server")?;
    let clients_info = fetch_info_section(&mut connection, "clients")?;
    let memory_info = fetch_info_section(&mut connection, "memory")?;
    let keyspace_info = fetch_info_section(&mut connection, "keyspace")?;

    let db_summary = parse_db_summary(&keyspace_info);

    Ok(DashboardSnapshot {
        server_version: parse_info_value(&server_info, "redis_version")
            .unwrap_or_else(|| "unknown".into()),
        redis_mode: parse_info_value(&server_info, "redis_mode")
            .unwrap_or_else(|| "unknown".into()),
        connected_clients: parse_info_value(&clients_info, "connected_clients")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0),
        used_memory_human: parse_info_value(&memory_info, "used_memory_human")
            .unwrap_or_else(|| "unknown".into()),
        db_summary: if db_summary.is_empty() {
            vec!["No databases reported".into()]
        } else {
            db_summary
        },
        sample_keys: fetch_sample_keys(&mut connection, 20)?,
    })
}

pub fn fetch_key_details(
    host: &str,
    port: &str,
    password: &str,
    name: &str,
) -> Result<KeyDetails, String> {
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err("Key name is required.".into());
    }

    let mut connection = open_connection(host, port, password)?;
    fetch_key_details_from_connection(&mut connection, trimmed_name)
}

fn open_connection(host: &str, port: &str, password: &str) -> Result<Connection, String> {
    let port = validate_connection_input(host, port)?;
    let client = Client::open(build_connection_url(host, port, password))
        .map_err(|error| format!("Unable to create Redis client: {error}"))?;

    client.get_connection().map_err(map_redis_error)
}

fn fetch_key_details_from_connection(
    connection: &mut Connection,
    name: &str,
) -> Result<KeyDetails, String> {
    let key_type: String = redis::cmd("TYPE")
        .arg(name)
        .query(connection)
        .map_err(map_redis_error)?;

    if key_type == "none" {
        return Err("Key no longer exists.".into());
    }

    let ttl: i64 = redis::cmd("TTL")
        .arg(name)
        .query(connection)
        .map_err(map_redis_error)?;
    let formatted = fetch_formatted_value(connection, name, &key_type)?;

    Ok(KeyDetails {
        name: name.to_string(),
        key_type,
        ttl_seconds: normalize_ttl(ttl),
        value: formatted.full,
    })
}

fn fetch_info_section(connection: &mut Connection, section: &str) -> Result<String, String> {
    redis::cmd("INFO")
        .arg(section)
        .query(connection)
        .map_err(map_redis_error)
}

fn fetch_sample_keys(connection: &mut Connection, limit: usize) -> Result<Vec<SampleKey>, String> {
    let mut cursor = 0_u64;
    let mut sample_keys = Vec::new();

    loop {
        let remaining = limit.saturating_sub(sample_keys.len());
        if remaining == 0 {
            break;
        }

        let (next_cursor, names): (u64, Vec<String>) = redis::cmd("SCAN")
            .arg(cursor)
            .arg("COUNT")
            .arg(remaining)
            .query(connection)
            .map_err(map_redis_error)?;

        for name in names.into_iter().take(remaining) {
            let key_type: String = redis::cmd("TYPE")
                .arg(&name)
                .query(connection)
                .map_err(map_redis_error)?;
            let ttl: i64 = redis::cmd("TTL")
                .arg(&name)
                .query(connection)
                .map_err(map_redis_error)?;
            let formatted = fetch_formatted_value(connection, &name, &key_type)?;

            sample_keys.push(SampleKey {
                name,
                key_type,
                ttl_seconds: normalize_ttl(ttl),
                preview: formatted.preview,
            });
        }

        if next_cursor == 0 {
            break;
        }

        cursor = next_cursor;
    }

    Ok(sample_keys)
}

fn fetch_formatted_value(
    connection: &mut Connection,
    name: &str,
    key_type: &str,
) -> Result<FormattedValue, String> {
    match key_type {
        "string" => fetch_string_value(connection, name),
        "hash" => fetch_hash_value(connection, name),
        "list" => fetch_list_value(connection, name),
        "set" => fetch_set_value(connection, name),
        "zset" => fetch_zset_value(connection, name),
        "stream" => fetch_stream_value(connection, name),
        _ => Ok(FormattedValue {
            preview: "Preview unavailable".into(),
            full: format!("Unsupported key type: {key_type}"),
        }),
    }
}

fn fetch_string_value(connection: &mut Connection, name: &str) -> Result<FormattedValue, String> {
    let value: String = redis::cmd("GET")
        .arg(name)
        .query(connection)
        .map_err(map_redis_error)?;

    Ok(format_string_value(&value))
}

fn fetch_hash_value(connection: &mut Connection, name: &str) -> Result<FormattedValue, String> {
    let mut entries: Vec<(String, String)> = redis::cmd("HGETALL")
        .arg(name)
        .query(connection)
        .map_err(map_redis_error)?;

    entries.sort_by(|left, right| left.0.cmp(&right.0));

    Ok(format_hash_entries(entries))
}

fn fetch_list_value(connection: &mut Connection, name: &str) -> Result<FormattedValue, String> {
    let entries: Vec<String> = redis::cmd("LRANGE")
        .arg(name)
        .arg(0)
        .arg(-1)
        .query(connection)
        .map_err(map_redis_error)?;

    Ok(format_list_entries(entries))
}

fn fetch_set_value(connection: &mut Connection, name: &str) -> Result<FormattedValue, String> {
    let mut entries: Vec<String> = redis::cmd("SMEMBERS")
        .arg(name)
        .query(connection)
        .map_err(map_redis_error)?;

    entries.sort();

    Ok(format_list_entries(entries))
}

fn fetch_zset_value(connection: &mut Connection, name: &str) -> Result<FormattedValue, String> {
    let entries: Vec<(String, f64)> = redis::cmd("ZRANGE")
        .arg(name)
        .arg(0)
        .arg(-1)
        .arg("WITHSCORES")
        .query(connection)
        .map_err(map_redis_error)?;

    Ok(format_zset_entries(entries))
}

fn fetch_stream_value(connection: &mut Connection, name: &str) -> Result<FormattedValue, String> {
    let reply: StreamRangeReply = redis::cmd("XRANGE")
        .arg(name)
        .arg("-")
        .arg("+")
        .query(connection)
        .map_err(map_redis_error)?;

    let value = Value::Array(
        reply
            .ids
            .into_iter()
            .map(|entry| {
                let mut sorted_fields = entry.map.into_iter().collect::<Vec<_>>();
                sorted_fields.sort_by(|left, right| left.0.cmp(&right.0));

                let fields = sorted_fields.into_iter().fold(Map::new(), |mut map, (key, value)| {
                    map.insert(key, Value::String(redis_value_to_string(&value)));
                    map
                });

                json!({
                    "id": entry.id,
                    "fields": fields,
                })
            })
            .collect(),
    );

    Ok(json_formatted_value(&value))
}

fn format_string_value(value: &str) -> FormattedValue {
    if let Ok(parsed_json) = serde_json::from_str::<Value>(value) {
        json_formatted_value(&parsed_json)
    } else {
        FormattedValue {
            preview: truncate_preview(compact_plaintext(value)),
            full: value.to_string(),
        }
    }
}

fn format_hash_entries(entries: Vec<(String, String)>) -> FormattedValue {
    let value = Value::Object(entries.into_iter().fold(Map::new(), |mut map, (field, value)| {
        map.insert(field, Value::String(value));
        map
    }));

    json_formatted_value(&value)
}

fn format_list_entries(entries: Vec<String>) -> FormattedValue {
    let value = Value::Array(entries.into_iter().map(Value::String).collect());
    json_formatted_value(&value)
}

fn format_zset_entries(entries: Vec<(String, f64)>) -> FormattedValue {
    let value = Value::Array(
        entries
            .into_iter()
            .map(|(member, score)| json!({ "member": member, "score": score }))
            .collect(),
    );

    json_formatted_value(&value)
}

fn json_formatted_value(value: &Value) -> FormattedValue {
    FormattedValue {
        preview: truncate_preview(
            serde_json::to_string(value).unwrap_or_else(|_| "Preview unavailable".into()),
        ),
        full: serde_json::to_string_pretty(value)
            .unwrap_or_else(|_| "Unable to format value.".into()),
    }
}

fn compact_plaintext(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_preview(value: String) -> String {
    if value.chars().count() <= PREVIEW_LIMIT {
        return value;
    }

    format!(
        "{}…",
        value.chars().take(PREVIEW_LIMIT.saturating_sub(1)).collect::<String>()
    )
}

fn redis_value_to_string(value: &RedisValue) -> String {
    match value {
        RedisValue::Nil => "null".into(),
        RedisValue::Int(number) => number.to_string(),
        RedisValue::BulkString(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        RedisValue::SimpleString(text) => text.clone(),
        RedisValue::Okay => "OK".into(),
        RedisValue::Double(number) => number.to_string(),
        RedisValue::Boolean(boolean) => boolean.to_string(),
        RedisValue::VerbatimString { text, .. } => text.clone(),
        RedisValue::Array(values) | RedisValue::Set(values) => serde_json::to_string(
            &values.iter().map(redis_value_to_string).collect::<Vec<_>>(),
        )
        .unwrap_or_else(|_| "[]".into()),
        RedisValue::Map(entries) => {
            let object = entries.iter().fold(Map::new(), |mut map, (key, value)| {
                map.insert(redis_value_to_string(key), Value::String(redis_value_to_string(value)));
                map
            });

            serde_json::to_string(&object).unwrap_or_else(|_| "{}".into())
        }
        RedisValue::Attribute { data, .. } => redis_value_to_string(data.as_ref()),
        _ => format!("{value:?}"),
    }
}

fn map_redis_error(error: RedisError) -> String {
    let message = error.to_string();

    if message.contains("WRONGPASS")
        || message.contains("NOAUTH")
        || message.contains("AUTH failed")
        || message.contains("Password authentication failed")
        || message.contains("AuthenticationFailed")
        || message.contains("without any password configured")
        || message.contains("invalid username-password pair")
    {
        "Authentication failed. Check the password and try again.".into()
    } else if message.contains("Connection refused")
        || message.contains("timed out")
        || message.contains("failed to lookup address information")
    {
        "Unable to connect. Check the host and port and make sure Redis is reachable.".into()
    } else {
        format!("Redis request failed: {message}")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_connection_url, format_hash_entries, format_string_value, map_redis_error,
        normalize_ttl, parse_db_summary, parse_info_value, validate_connection_input,
        PREVIEW_LIMIT,
    };
    use redis::make_extension_error;
    use std::io;

    #[test]
    fn validates_host_and_port() {
        assert_eq!(validate_connection_input("", "6379"), Err("Host is required.".into()));
        assert_eq!(
            validate_connection_input("127.0.0.1", "abc"),
            Err("Port must be a number between 1 and 65535.".into()),
        );
        assert_eq!(validate_connection_input("127.0.0.1", "6379"), Ok(6379));
    }

    #[test]
    fn extracts_values_from_info_sections() {
        let info = "# Server\nredis_version:7.4.0\nredis_mode:standalone\n";

        assert_eq!(parse_info_value(info, "redis_version"), Some("7.4.0".into()));
        assert_eq!(parse_info_value(info, "redis_mode"), Some("standalone".into()));
        assert_eq!(parse_info_value(info, "missing"), None);
    }

    #[test]
    fn formats_keyspace_summary_lines() {
        let info = "# Keyspace\ndb0:keys=2,expires=1,avg_ttl=100\n";

        assert_eq!(
            parse_db_summary(info),
            vec!["db0: keys=2, expires=1, avg_ttl=100".to_string()],
        );
    }

    #[test]
    fn normalizes_ttl_values() {
        assert_eq!(normalize_ttl(-1), None);
        assert_eq!(normalize_ttl(-2), None);
        assert_eq!(normalize_ttl(45), Some(45));
    }

    #[test]
    fn omits_credentials_from_connection_url_when_password_is_blank() {
        assert_eq!(
            build_connection_url("127.0.0.1", 6379, ""),
            "redis://127.0.0.1:6379/"
        );
    }

    #[test]
    fn includes_password_in_connection_url_when_password_is_present() {
        assert_eq!(
            build_connection_url("127.0.0.1", 6379, "secret123"),
            "redis://default:secret123@127.0.0.1:6379/"
        );
    }

    #[test]
    fn formats_json_strings_as_compact_preview_and_pretty_full_value() {
        let formatted = format_string_value(r#"{"userId":42,"status":"active"}"#);

        assert_eq!(formatted.preview, r#"{"status":"active","userId":42}"#);
        assert_eq!(
            formatted.full,
            "{\n  \"status\": \"active\",\n  \"userId\": 42\n}"
        );
    }

    #[test]
    fn formats_hash_entries_as_sorted_json() {
        let formatted = format_hash_entries(vec![
            ("plan".into(), "pro".into()),
            ("name".into(), "Alice Carter".into()),
        ]);

        assert_eq!(
            formatted.preview,
            r#"{"name":"Alice Carter","plan":"pro"}"#
        );
        assert!(formatted.full.contains("\"plan\": \"pro\""));
        assert!(formatted.full.contains("\"name\": \"Alice Carter\""));
    }

    #[test]
    fn truncates_long_plaintext_previews() {
        let formatted = format_string_value(&"x".repeat(PREVIEW_LIMIT + 24));

        assert_eq!(formatted.full.len(), PREVIEW_LIMIT + 24);
        assert_eq!(formatted.preview.chars().count(), PREVIEW_LIMIT);
        assert!(formatted.preview.ends_with('…'));
    }

    #[test]
    fn maps_noauth_to_friendly_authentication_error() {
        let error = make_extension_error(
            "NOAUTH".to_string(),
            Some("Authentication required.".to_string()),
        );

        assert_eq!(
            map_redis_error(error),
            "Authentication failed. Check the password and try again."
        );
    }

    #[test]
    fn maps_auth_without_password_configured_to_friendly_authentication_error() {
        let error = make_extension_error(
            "ERR".to_string(),
            Some(
                "AUTH <password> called without any password configured for the default user."
                    .to_string(),
            ),
        );

        assert_eq!(
            map_redis_error(error),
            "Authentication failed. Check the password and try again."
        );
    }

    #[test]
    fn maps_authentication_failed_to_friendly_authentication_error() {
        let error = make_extension_error(
            "ERR".to_string(),
            Some("Password authentication failed - AuthenticationFailed".to_string()),
        );

        assert_eq!(
            map_redis_error(error),
            "Authentication failed. Check the password and try again."
        );
    }

    #[test]
    fn maps_connection_refused_to_friendly_connection_error() {
        let error = redis::RedisError::from(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            "Connection refused (os error 61)",
        ));

        assert_eq!(
            map_redis_error(error),
            "Unable to connect. Check the host and port and make sure Redis is reachable."
        );
    }
}
