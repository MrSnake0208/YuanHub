use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
pub const PERMISSIONS: &[(i32, &str, &str)] = &[
    (10001, "inventory:read", "库存数据读取"),
    (10002, "inventory:write", "库存数据写入"),
    (10003, "inventory:export", "库存数据导出"),
    (20001, "operator:read", "密探数据读取"),
    (20002, "operator:write", "密探数据写入"),
    (20003, "operator:export", "密探数据导出"),
    (20004, "operator:scan:write", "密探自动采集写入"),
    (20005, "operator:daily-tasks:write", "今日历练完成记录"),
    (
        20006,
        "operator:training-run:write",
        "按储备方案自动刷历练（管理员预览）",
    ),
    (20007, "operator:panel:read", "密探面板计算"),
    (60001, "achievement:sync:write", "同步成就状态和进度"),
    (
        30003,
        "star:sync:write",
        "星石背包自动同步（完整及自定义范围）",
    ),
    (30004, "star:inventory:read", "星石背包读取"),
    (30005, "star:inventory:write", "星石背包逐颗修改"),
    (40001, "calendar:read", "活动日历读取"),
    (50001, "recruitment:read", "招募档案读取"),
    (50002, "recruitment:write", "招募档案写入"),
    (50003, "recruitment:sync:read", "招募同步对照与读取"),
    (50004, "recruitment:sync:write", "招募同步写入"),
];
pub const PRESET: &str = "YUANASSIST";
pub const PRESET_REVISION: i32 = 1;
pub const BASE: &[i32] = &[10001, 10002, 20004];
pub const EXTRA: &[i32] = &[
    20001, 20007, 50001, 50002, 30003, 30004, 30005, 50003, 50004,
];
pub const SYNC: &[i32] = &[50003, 50004];
pub fn digest(value: &str) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(value.as_bytes())))
}
pub fn keys(codes: &[i32]) -> Vec<&'static str> {
    codes
        .iter()
        .filter_map(|c| PERMISSIONS.iter().find(|x| x.0 == *c).map(|x| x.1))
        .collect()
}
pub fn code(name: &str) -> Option<i32> {
    PERMISSIONS.iter().find(|x| x.1 == name).map(|x| x.0)
}
pub fn contains_all(codes: &[i32], required: &[i32]) -> bool {
    required.iter().all(|c| codes.contains(c))
}
pub fn union(a: &[i32], b: &[i32]) -> Vec<i32> {
    let mut seen = HashSet::new();
    a.iter()
        .chain(b)
        .copied()
        .filter(|c| seen.insert(*c))
        .collect()
}
pub fn confirmed(names: Option<&[String]>, codes: &[i32], strict: bool) -> bool {
    names.is_some_and(|n| {
        (!strict || n.len() == codes.len())
            && n.iter().map(String::as_str).collect::<HashSet<_>>()
                == keys(codes).into_iter().collect()
    })
}
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Authorization {
    pub scope: Vec<i32>,
    pub granted_scopes: Option<Vec<i32>>,
    pub preset_kind: Option<String>,
    pub preset_revision: Option<i32>,
    pub authorization_version: Option<i64>,
    pub grant_evidence: Option<String>,
    pub remark: Option<String>,
}
#[derive(Clone, Copy)]
pub struct Policy {
    pub pause: bool,
    pub write: bool,
}
pub struct Access {
    pub ceiling: Vec<i32>,
    pub effective: Vec<i32>,
    pub paused: bool,
}
impl Authorization {
    fn old(&self) -> bool {
        self.authorization_version.is_none()
            && self.granted_scopes.is_none()
            && self.grant_evidence.is_none()
    }
    pub fn legacy(&self) -> bool {
        self.preset_kind.as_deref() == Some(PRESET)
            && (self.old() || self.grant_evidence.as_deref() == Some("legacy-sync-v1"))
    }
    pub fn identify(&self) -> Option<&str> {
        self.preset_kind.as_deref().or_else(|| {
            (self.authorization_version.is_none()
                && self.remark.as_deref() == Some("YuanAssist")
                && contains_all(&self.scope, BASE))
            .then_some(PRESET)
        })
    }
    pub fn access(&self, p: Policy, proof: &[i32]) -> Access {
        let mut ceiling = if self.old() {
            self.scope
                .iter()
                .copied()
                .filter(|c| !SYNC.contains(c))
                .collect()
        } else if self.authorization_version.unwrap_or_default() > 0
            && matches!(
                self.grant_evidence.as_deref(),
                Some("confirmed-v1" | "legacy-sync-v1")
            )
        {
            self.granted_scopes.clone().unwrap_or_default()
        } else {
            vec![]
        };
        let active = self.preset_kind.as_deref() == Some(PRESET) && contains_all(&self.scope, BASE);
        // Only unversioned YuanAssist presets with per-stone write access inherit full sync.
        if active
            && self.preset_revision.is_none()
            && ceiling.contains(&30005)
            && !ceiling.contains(&30003)
        {
            ceiling.push(30003);
        }
        if self.legacy() {
            if self.authorization_version.is_none() {
                ceiling.extend(proof.iter().filter(|c| SYNC.contains(c)))
            } else {
                ceiling.retain(|c| !SYNC.contains(c) || proof.contains(c))
            }
        }
        let paused = self.identify() == Some(PRESET) && p.pause;
        let mut effective = if active {
            union(&self.scope, EXTRA)
        } else {
            self.scope.clone()
        };
        effective.retain(|c| {
            ceiling.contains(c)
                && !(paused && matches!(*c, 50001 | 50002))
                && (active || !SYNC.contains(c))
                && (p.write || *c != 50004)
        });
        Access {
            ceiling,
            effective,
            paused,
        }
    }
    pub fn version(&self, binding: [&str; 6], revision: &str, p: Policy) -> String {
        let mut fields = binding.map(String::from).to_vec();
        fields.extend([
            format!("{:?}", self.scope),
            self.granted_scopes
                .as_ref()
                .map(|s| format!("{s:?}"))
                .unwrap_or_else(|| "null".into()),
            self.preset_kind.as_deref().unwrap_or("null").into(),
            self.authorization_version
                .map(|v| v.to_string())
                .unwrap_or_else(|| "null".into()),
            self.grant_evidence.as_deref().unwrap_or("null").into(),
            self.preset_revision
                .map(|v| v.to_string())
                .unwrap_or_else(|| "null".into()),
            revision.into(),
            p.pause.to_string(),
            p.write.to_string(),
            format!("{EXTRA:?}"),
        ]);
        let joined = fields
            .iter()
            .map(|f| format!("{}:{f}", f.encode_utf16().count()))
            .collect::<Vec<_>>()
            .join(", ");
        format!("\"{}\"", digest(&joined))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_label_never_grants_sync() {
        let p = Policy {
            pause: true,
            write: true,
        };
        let mut a = Authorization {
            scope: union(BASE, &[50001, 50004]),
            remark: Some("YuanAssist".into()),
            ..Default::default()
        };
        assert_eq!(a.access(p, SYNC).effective, BASE);
        a.preset_kind = Some(PRESET.into());
        assert_eq!(a.access(p, &[50003]).effective, union(BASE, &[50003]));
        a.authorization_version = Some(1);
        assert!(a.access(p, SYNC).effective.is_empty());
        a.grant_evidence = Some("legacy-sync-v1".into());
        a.granted_scopes = Some(union(BASE, &[50004]));
        assert_eq!(a.access(p, &[50003]).effective, BASE);
        assert_eq!(a.access(p, SYNC).effective, union(BASE, &[50004]));
        a.granted_scopes = Some(union(BASE, &[30005]));
        assert!(a.access(p, &[]).ceiling.contains(&30003));
        let version = a.version([""; 6], "", p);
        a.preset_revision = Some(PRESET_REVISION);
        assert_ne!(a.version([""; 6], "", p), version);
        assert!(!a.access(p, &[]).ceiling.contains(&30003));
        a.preset_revision = None;
        a.scope.remove(0);
        assert!(!a.access(p, &[]).ceiling.contains(&30003));
    }
    #[test]
    fn confirmation_is_a_set_but_creation_also_checks_size() {
        assert!(confirmed(Some(&["inventory:read".into()]), &[10001], true));
        assert!(!confirmed(
            Some(&["inventory:read".into(), "inventory:read".into()]),
            &[10001],
            true
        ));
        assert_eq!(PERMISSIONS.len(), 19);
        assert_eq!(keys(&[60001]), ["achievement:sync:write"]);
        assert!(!BASE.contains(&60001) && !EXTRA.contains(&60001));
    }
}
