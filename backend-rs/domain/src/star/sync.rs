use super::*;
use serde::{Deserialize, Serialize};
#[derive(Deserialize, Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Orange,
    OrangeWithPurpleMain,
}
fn bad(m: &str) -> Error {
    err(422, "star_sync_invalid", m)
}
fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
pub fn manual(b: &Value, preview: bool) -> Result<()> {
    if !only(
        b,
        if preview {
            "document game source_format"
        } else {
            "document game source_format expected_generation expected_revision"
        },
    ) || b.get("document").is_none()
        || !b["game"].is_string()
        || !matches!(s(&b["source_format"]), "compact" | "local-ocr")
        || !preview
            && ["expected_generation", "expected_revision"]
                .iter()
                .any(|k| b[*k].as_i64().is_none_or(|n| n < 0))
    {
        return Err(bad("导入请求字段或预览版本无效，请重新选择文件"));
    }
    Ok(())
}
/// Match the DTO field order and keep nullable quantities, including explicit unknowns.
pub fn wire(v: &Value) -> Result<Value> {
    let schema = || bad("星石同步 JSON 字段、类型或数量无效");
    if !only(
        v,
        "format version scan_id complete counts inventory experience bag scope",
    ) || !v["format"].is_string()
        || int(&v["version"]).is_none()
        || !v["scan_id"].is_string()
        || !v["complete"].is_boolean()
        || !only(&v["counts"], "main support")
        || ["main", "support"]
            .iter()
            .any(|k| int(&v["counts"][*k]).is_none())
    {
        return Err(schema());
    }
    let rows = v["inventory"].as_array().ok_or_else(schema)?;
    if rows.len() > 1000
        || rows.iter().any(|e| {
            !only(e, "kind name quality level")
                || ["kind", "name", "quality"]
                    .iter()
                    .any(|k| !e[*k].is_string())
                || int(&e["level"]).is_none()
        })
    {
        return Err(schema());
    }
    let mut out = fields(v, "format version scan_id complete");
    out["counts"] = fields(&v["counts"], "main support");
    out["inventory"] = Value::Array(
        rows.iter()
            .map(|e| fields(e, "kind name quality level"))
            .collect(),
    );
    for (k, keys) in [
        ("experience", "orange purple white"),
        ("bag", "current_count capacity"),
    ] {
        if let Some(obj) = v.get(k) {
            if !only(obj, keys)
                || keys.split_whitespace().any(|key| {
                    obj.get(key).is_none_or(|n| {
                        int(n).is_none() && (!n.is_null() || key == "current_count")
                    })
                })
            {
                return Err(schema());
            }
            out[k] = fields(obj, keys)
        }
    }
    if let Some(scope) = v.get("scope") {
        out["scope"] = json!(serde_json::from_value::<Scope>(scope.clone()).map_err(|_| schema())?)
    }
    Ok(out)
}
pub fn validate(v: &Value, game: &str) -> Result<()> {
    if !crate::operator::game_ok(game) {
        return Err(bad("绑定账号游戏版本无效"));
    }
    let scoped = !v["scope"].is_null();
    if v["format"] != "maayuan-star-inventory"
        || v["version"] != if scoped { 2 } else { 1 }
        || v["complete"] != true
    {
        return Err(bad("扫描范围或协议版本无效，且所选范围必须识别完整"));
    }
    if !uuid(s(&v["scan_id"])) {
        return Err(bad("scan_id 必须为 UUID"));
    }
    let rows = array(&v["inventory"]);
    for k in ["main", "support"] {
        if v["counts"][k] != rows.iter().filter(|e| e["kind"] == k).count() {
            return Err(bad("主辅星数量与条目不一致"));
        }
    }
    if let Some(bag) = v.get("bag") {
        let n = number(bag, "current_count")?;
        if n < rows.len() as i64
            || !scoped && n != rows.len() as i64
            || bag["capacity"].as_i64().is_some_and(|c| c <= 0 || c < n)
        {
            return Err(bad("背包数量或容量与条目不一致"));
        }
    }
    for e in rows {
        let kind = s(&e["kind"]);
        if scoped
            && !(matches!(kind, "main" | "support") && e["quality"] == "orange"
                || kind == "main"
                    && e["quality"] == "purple"
                    && v["scope"] == "orange_with_purple_main")
        {
            return Err(bad("星石条目超出所选扫描范围"));
        }
        if !matches!(kind, "main" | "support") {
            return Err(bad("星石分类无效"));
        }
        if stone_name(kind, &e["name"]).is_null() {
            return Err(bad("星石名称与分类不符"));
        }
        if !valid_stone(e) {
            return Err(bad("星石品质或等级无效"));
        }
    }
    if ["orange", "purple", "white"]
        .iter()
        .any(|k| int(&v["experience"][*k]).is_some_and(|i| i < 0))
    {
        return Err(bad("已识别的经验星曜数量必须非负"));
    }
    Ok(())
}
pub fn resolution(b: &Value, confirm: bool) -> Result<Value> {
    if !only(
        b,
        "operation_id source_recovery_point_id expected_generation expected_revision plan_targets",
    ) {
        return Err(invalid("Request body does not match the inventory schema"));
    }
    let id = s(&b["source_recovery_point_id"]);
    if !uuid(s(&b["operation_id"]))
        || id.trim().is_empty()
        || len(id) > 128
        || ["expected_generation", "expected_revision"]
            .iter()
            .any(|k| b[*k].as_i64().is_none_or(|n| n < 0))
        || if confirm {
            b["plan_targets"]
                .as_object()
                .is_none_or(|m| m.values().any(|x| int(x).is_none()))
        } else {
            !b["plan_targets"].is_null()
        }
    {
        return Err(err(
            422,
            "star_plan_inheritance_invalid",
            "计划处理请求无效",
        ));
    }
    Ok(fields(
        b,
        "operation_id source_recovery_point_id expected_generation expected_revision plan_targets",
    ))
}
