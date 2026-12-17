use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize, Serializer};
use utoipa::ToSchema;

/// NON_NULL is local to this envelope. DTO and map fields retain their own null policy.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub struct ApiResult<T> {
    pub status_code: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
}

impl<T> ApiResult<T> {
    pub fn success(data: T) -> Self {
        Self::ok(None, Some(data))
    }

    pub fn ok(message: Option<&str>, data: Option<T>) -> Self {
        Self { status_code: 200, message: message.map(str::to_owned), data }
    }
}

/// Tentative Kotlin Unit representation pending a Jackson sample. Null success omits data.
#[derive(Debug, Serialize, ToSchema)]
pub struct KotlinUnit {}

impl ApiResult<KotlinUnit> {
    pub fn unit() -> Self {
        Self::success(KotlinUnit {})
    }
}

impl ApiResult<()> {
    pub fn fail(status_code: i32, message: Option<String>) -> Self {
        Self { status_code, message, data: None }
    }
}

/// Use with #[serde(serialize_with = "legacy_date")] for java.util.Date only.
/// JavaTime Instant keeps ISO-8601 fractional seconds via chrono's UTC serializer.
pub fn legacy_date<S: Serializer>(date: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&date.to_rfc3339_opts(SecondsFormat::Secs, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_str, to_string};

    #[test]
    fn null_unit_and_empty_values_are_distinct() {
        assert_eq!(to_string(&ApiResult::<()>::ok(None, None)).unwrap(), r#"{"status_code":200}"#);
        assert_eq!(to_string(&ApiResult::<()>::ok(Some("Share Server is Running"), None)).unwrap(),
                   r#"{"status_code":200,"message":"Share Server is Running"}"#);
        assert_eq!(to_string(&ApiResult::<()>::ok(Some("Share Server is Ready"), None)).unwrap(),
                   r#"{"status_code":200,"message":"Share Server is Ready"}"#);
        assert_eq!(to_string(&ApiResult::unit()).unwrap(), r#"{"status_code":200,"data":{}}"#);
        assert_eq!(to_string(&ApiResult::success(Vec::<i32>::new())).unwrap(),
                   r#"{"status_code":200,"data":[]}"#);
        assert_eq!(to_string(&ApiResult::fail(400, Some("参数错误".into()))).unwrap(),
                   r#"{"status_code":400,"message":"参数错误"}"#);
        assert_eq!(to_string(&ApiResult::fail(401, None)).unwrap(), r#"{"status_code":401}"#);
    }

    #[test]
    fn unknown_input_is_ignored_and_nested_null_and_map_keys_survive() {
        #[derive(Deserialize, Serialize)]
        struct Sample {
            item_id: i64,
            note: Option<String>,
            flags: serde_json::Value,
        }
        let sample: Sample = from_str(r#"{"item_id":9007199254740993,"flags":{"oldKey":false},"extra":1}"#).unwrap();
        assert_eq!(to_string(&ApiResult::success(sample)).unwrap(),
                   r#"{"status_code":200,"data":{"item_id":9007199254740993,"note":null,"flags":{"oldKey":false}}}"#);
    }

    #[test]
    fn dates_use_utc_and_keep_java_time_precision() {
        #[derive(Serialize)]
        struct Times {
            #[serde(serialize_with = "legacy_date")]
            date: DateTime<Utc>,
            instant: DateTime<Utc>,
            day: chrono::NaiveDate,
        }
        let instant: DateTime<Utc> = "2024-03-01T00:01:02.120+08:00".parse().unwrap();
        let times = Times { date: instant, instant, day: instant.date_naive() };
        assert_eq!(to_string(&times).unwrap(),
                   r#"{"date":"2024-02-29T16:01:02Z","instant":"2024-02-29T16:01:02.120Z","day":"2024-02-29"}"#);
    }
}
