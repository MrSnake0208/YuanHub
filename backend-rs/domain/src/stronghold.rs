use serde_json::Value;

fn specialty(city: &str) -> Option<&'static str> {
    Some(match city {
        "广陵" | "东阳" | "偃师" | "寿春" | "琅琊" | "郿坞" => "歌楼",
        "雒阳" | "江都" | "丹阳" | "彭城" | "下邳" => "驿馆",
        "涿郡" => "织户",
        _ => return None,
    })
}

fn building(city: &str, name: &str) -> bool {
    specialty(city).is_some_and(|s| matches!(name, "商行" | "书馆") || name == s)
}

pub fn validate(mut body: Value) -> Result<(i64, Value), String> {
    let fields = body.as_object_mut().ok_or("unknown field")?;
    if fields.keys().any(|k| {
        !matches!(
            k.as_str(),
            "schema_version" | "expected_revision" | "levels" | "active"
        )
    }) {
        return Err("unknown field".into());
    }
    let expected = fields.shift_remove("expected_revision");
    if body["schema_version"].as_i64() != Some(1) {
        return Err("schema_version".into());
    }
    let rev = expected
        .and_then(|v| v.as_i64())
        .filter(|v| (0..=9_007_199_254_740_990).contains(v))
        .ok_or("expected_revision")?;
    for (city, values) in body["levels"].as_object().ok_or("levels")? {
        let values = values
            .as_object()
            .filter(|_| specialty(city).is_some())
            .ok_or_else(|| format!("levels.{city}"))?;
        for (name, level) in values {
            if !building(city, name) || !matches!(level.as_i64(), Some(1..=10)) {
                return Err(format!("levels.{city}.{name}"));
            }
        }
    }
    for (city, name) in body["active"].as_object().ok_or("active")? {
        if !name.as_str().is_some_and(|s| building(city, s)) {
            return Err(format!("active.{city}"));
        }
    }
    Ok((rev, body))
}
