pub mod panel;
use crate::{
    catalogs::journal::tree_bytes,
    inventory::{Error, Result, err, storage},
};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Draft,
    Panel,
    Preset,
}
pub struct Content {
    pub name: String,
    pub game: String,
    pub payload: String,
}
impl Kind {
    pub fn limit(self) -> i32 {
        match self {
            Self::Draft | Self::Panel => 100,
            Self::Preset => 50,
        }
    }
    fn invalid(self, label: &str) -> Error {
        match self {
            Self::Draft | Self::Panel => err(
                400,
                "battle_draft_invalid",
                format!("草稿格式无效：{label}"),
            ),
            Self::Preset => err(
                400,
                "battle_preset_invalid",
                format!("方案格式无效：{label}"),
            ),
        }
    }
    pub fn revision(self, body: &Value) -> Result<i64> {
        body["revision"]
            .as_i64()
            .filter(|r| *r > 0)
            .ok_or_else(|| self.invalid("版本号"))
    }
    pub fn validate(self, body: &Value, game: &str) -> Result<Content> {
        let node = match self {
            Self::Draft | Self::Panel => &body["draft"],
            Self::Preset => body,
        };
        if !node.is_object() {
            return Err(self.invalid("正文"));
        }
        let bytes = tree_bytes(node);
        if bytes.len() > 1024 * 1024 {
            return Err(self.invalid(match self {
                Self::Draft | Self::Panel => "草稿不能超过 1 MB",
                Self::Preset => "方案不能超过 1 MB",
            }));
        }
        match self {
            Self::Draft | Self::Panel => {
                if node["game"] != game {
                    return Err(self.invalid("游戏与当前账号不一致"));
                }
                let title = self.text(&node["title"], 120, "标题")?;
                if self == Self::Panel {
                    if !panel::valid(node) {
                        return Err(err(400, "battle_draft_invalid", "入战面板草稿格式无效"));
                    }
                } else {
                    self.text(&node["note"], 2000, "说明")?;
                    self.array(&node["operators"], 5, 10, "阵容人数")?;
                    self.array(&node["targets"], 5, 5, "敌方目标")?;
                    self.array(&node["rounds"], 1, 50, "回合数")?;
                }
                Ok(Content {
                    name: title.into(),
                    game: game.into(),
                    payload: String::from_utf8(bytes).map_err(|_| storage())?,
                })
            }
            Self::Preset => {
                if node["game"] != game {
                    return Err(self.invalid("游戏不匹配"));
                }
                let name = trim(self.text(&node["name"], 120, "方案名称")?);
                if name.is_empty() {
                    return Err(self.invalid("请填写方案名称"));
                }
                let members = self
                    .array(&node["members"], 1, 10, "每个方案须有 1–10 位密探")?
                    .iter()
                    .map(|m| self.member(m))
                    .collect::<Result<Vec<_>>>()?;
                Ok(Content {
                    name: name.into(),
                    game: game.into(),
                    payload: String::from_utf8(tree_bytes(&Value::Array(members)))
                        .map_err(|_| storage())?,
                })
            }
        }
    }
    fn text<'a>(self, v: &'a Value, max: usize, label: &str) -> Result<&'a str> {
        v.as_str()
            .filter(|s| s.encode_utf16().count() <= max)
            .ok_or_else(|| self.invalid(label))
    }
    fn array<'a>(self, v: &'a Value, min: usize, max: usize, label: &str) -> Result<&'a [Value]> {
        v.as_array()
            .filter(|a| (min..=max).contains(&a.len()))
            .map(Vec::as_slice)
            .ok_or_else(|| self.invalid(label))
    }
    fn member(self, m: &Value) -> Result<Value> {
        if !m.is_object() {
            return Err(self.invalid("密探配置"));
        }
        let name = self.text(&m["name"], 40, "密探名称")?;
        if trim(name).is_empty() {
            return Err(self.invalid("密探名称不能为空"));
        }
        let mut result = json!({"id":self.text(&m["id"],128,"密探 ID")?,"name":name});
        for key in ["hp", "attack", "level", "elite", "huaji"] {
            result[key] = json!(self.text(&m[key], 30, "练度")?);
        }
        for key in ["discs", "requiredDiscs", "forbiddenDiscs", "stars"] {
            result[key] = json!(self.text(&m[key], 300, "配装")?);
        }
        let mut seen = std::collections::HashSet::new();
        for d in m["discs"]
            .as_str()
            .unwrap_or_default()
            .split(['\r', '\n'])
            .map(trim)
            .filter(|s| !s.is_empty())
        {
            if !seen.insert(d) || seen.len() > 3 {
                return Err(self.invalid("携带命盘最多三项且不能重复"));
            }
        }
        if !matches!(m["discIndex"].as_i64(), Some(0 | 1)) {
            return Err(self.invalid("命盘组合序号"));
        }
        result["discIndex"] = m["discIndex"].clone();
        let mut combinations = Vec::new();
        for loadout in self.array(&m["discLoadouts"], 0, 2, "命盘组合")? {
            let name = self.text(&loadout["name"], 300, "命盘组合名称")?;
            let names = self.array(&loadout["discNames"], 0, 3, "命盘组合词条")?;
            for term in names {
                self.text(term, 90, "命盘词条")?;
            }
            combinations.push(json!({"name":name,"discNames":names}));
        }
        result["discLoadouts"] = Value::Array(combinations);
        Ok(result)
    }
}
// Kotlin Char.isWhitespace combines Character.isWhitespace and isSpaceChar.
fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| {
        (c.is_whitespace() && c != '\u{85}') || ('\u{1c}'..='\u{1f}').contains(&c)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draft_keeps_extensions_and_counts_utf16() {
        let mut body = json!({"draft":{"game":"g","title":"😀".repeat(60),"note":"","operators":[1,2,3,4,5],"targets":[1,2,3,4,5],"rounds":[{}],"extra":{"key":null}}});
        let data = Kind::Draft.validate(&body, "g").unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&data.payload).unwrap(),
            body["draft"]
        );
        body["draft"]["title"] = json!("😀".repeat(61));
        assert!(Kind::Draft.validate(&body, "g").is_err());
        for revision in [
            json!("1"),
            json!(0),
            json!(1.0),
            json!(9223372036854775808u64),
        ] {
            assert!(Kind::Draft.revision(&json!({"revision":revision})).is_err());
        }
    }
    #[test]
    fn preset_projects_members_and_checks_disc_lines() {
        let mut body = json!({"name":" test ","game":"g","members":[{"id":"","name":" name ","hp":"","attack":"","level":"","elite":"","huaji":"","discs":"a\rb","requiredDiscs":"","forbiddenDiscs":"","stars":"","discIndex":0,"discLoadouts":[{"name":"","discNames":["a"],"extra":1}],"extra":false}]});
        let data = Kind::Preset.validate(&body, "g").unwrap();
        assert_eq!(data.name, "test");
        let members: Value = serde_json::from_str(&data.payload).unwrap();
        assert_eq!(members[0]["name"], " name ");
        assert!(members[0].get("extra").is_none());
        assert_eq!(
            members[0]["discLoadouts"],
            json!([{"name":"","discNames":["a"]}])
        );
        body["members"][0]["discs"] = json!("a\r\n b\r a ");
        assert!(Kind::Preset.validate(&body, "g").is_err());
    }
}
