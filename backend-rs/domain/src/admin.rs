use chrono::{DateTime, Utc};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub type Names = IndexSet<String>;
pub const SUPER: &str = "SUPER_ADMIN";
const NON_MANAGEMENT: [&str; 3] = ["ARCHIVE_USER", "OPERATOR_PANEL_USER", "MAAYUAN_DIAGNOSTICS_READER"];
const ROLES: [&str; 16] = [
    SUPER, "PLATFORM_ADMIN", "CHANGELOG_EDITOR", "CHANGELOG_REVIEWER", "HELP_CENTER_EDITOR",
    "ACTIVITY_CALENDAR_EDITOR", "ACTIVITY_REWARD_EDITOR", "MAAYUAN_DIAGNOSTICS_READER",
    "ARCHIVE_USER", "OPERATOR_PANEL_USER", "ACHIEVEMENT_CATALOG_EDITOR", "BOND_CATALOG_EDITOR",
    "LEDGER_CATALOG_EDITOR", "OPERATOR_CATALOG_EDITOR", "RECRUITMENT_CATALOG_EDITOR", "LEVEL_CATALOG_EDITOR",
];

#[derive(Debug, PartialEq)]
pub enum Error { Business(i32, String), Storage }
pub type Result<T> = std::result::Result<T, Error>;

pub fn parse_roles(values: &[String]) -> Result<Names> {
    values.iter().map(|value| {
        let name = value.trim().to_uppercase();
        if !ROLES.contains(&name.as_str()) {
            return Err(Error::Business(400, format!("未知管理员角色: {value}")));
        }
        Ok(name)
    }).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Permission {
    Ledger, Beta, Archive, Panel, Contribution, Relationship, Reserve, Training, Operator,
    Recruitment, Achievement, Bond, RecruitmentAccess, Level, Calendar, Reward, ChangelogWrite,
    ChangelogReview, Help, Roles, FeedbackAccess, Audit,
}

use Permission::*;
const PERMISSIONS: [(Permission, &str); 22] = [
    (Ledger, "ledger_catalog:write"), (Beta, "beta:manage"), (Archive, "archive:access"),
    (Panel, "operator_panel:use"), (Contribution, "panel_contribution:manage"),
    (Relationship, "operator_relationship:use"), (Reserve, "operator_reserve:use"),
    (Training, "operator_training_run:use"), (Operator, "operator_catalog:write"),
    (Recruitment, "recruitment_catalog:write"), (Achievement, "achievement_catalog:write"),
    (Bond, "bond_catalog:write"), (RecruitmentAccess, "recruitment_access:manage"),
    (Level, "level_catalog:write"), (Calendar, "activity_calendar:write"), (Reward, "activity_reward:write"),
    (ChangelogWrite, "changelog:write"), (ChangelogReview, "changelog:review"), (Help, "help_center:write"),
    (Roles, "admin:role:manage"), (FeedbackAccess, "admin:feedback_access:manage"), (Audit, "admin:audit:read"),
];

impl Permission {
    pub fn allowed(self, roles: &Names) -> bool {
        if roles.contains(SUPER) { return true; }
        let platform = roles.contains("PLATFORM_ADMIN");
        match self {
            Roles | FeedbackAccess | Audit => false,
            ChangelogWrite => roles.contains("CHANGELOG_EDITOR"),
            ChangelogReview => roles.contains("CHANGELOG_REVIEWER"),
            Beta | Panel | Contribution | Relationship | Reserve | Training | RecruitmentAccess => platform,
            Archive => platform || roles.contains("ACHIEVEMENT_CATALOG_EDITOR") || roles.contains("BOND_CATALOG_EDITOR"),
            Achievement => platform || roles.contains("ACHIEVEMENT_CATALOG_EDITOR"),
            Bond => platform || roles.contains("BOND_CATALOG_EDITOR"),
            Ledger => platform || roles.contains("LEDGER_CATALOG_EDITOR"),
            Operator => platform || roles.contains("OPERATOR_CATALOG_EDITOR"),
            Recruitment => platform || roles.contains("RECRUITMENT_CATALOG_EDITOR"),
            Level => platform || roles.contains("LEVEL_CATALOG_EDITOR"),
            Calendar => platform || roles.contains("ACTIVITY_CALENDAR_EDITOR"),
            Reward => platform || roles.contains("ACTIVITY_CALENDAR_EDITOR") || roles.contains("ACTIVITY_REWARD_EDITOR"),
            Help => platform || roles.contains("HELP_CENTER_EDITOR"),
        }
    }

    pub fn require(self, roles: &Names) -> Result<()> {
        if self.allowed(roles) { return Ok(()); }
        let key = PERMISSIONS.iter().find(|(p, _)| *p == self).ok_or(Error::Storage)?.1;
        Err(Error::Business(403, format!("权限不足: {key}")))
    }
}

pub fn management(roles: &Names) -> bool {
    roles.iter().any(|r| ROLES.contains(&r.as_str()) && !NON_MANAGEMENT.contains(&r.as_str()))
}

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Grant {
    pub receive_areas: Names,
    pub manage_areas: Names,
    pub feedback_roles: Names,
    pub operator_areas: Names,
    pub owner_areas: Names,
    pub revision: Option<String>,
    pub muted_operator_notice_areas: Names,
}

impl Grant {
    pub fn management(&self) -> bool {
        !self.manage_areas.is_empty() || !self.owner_areas.is_empty() || self.feedback_roles.contains("OPERATOR")
    }

    pub fn effective_areas(self) -> Names {
        let mut areas = self.owner_areas;
        if self.feedback_roles.contains("OPERATOR") { areas.extend(self.operator_areas); }
        areas
    }
}

#[derive(Default, Serialize)]
pub struct Access {
    pub roles: BTreeSet<String>,
    pub permissions: BTreeSet<String>,
    pub receive_areas: Names,
    pub manage_areas: Names,
    pub super_admin: bool,
    pub feedback_roles: Names,
    pub operator_areas: Names,
    pub owner_areas: Names,
}

impl Access {
    pub fn new(roles: Names, grant: Grant, manage_areas: Names, operator_areas: Names) -> Self {
        let mut permissions: BTreeSet<_> = PERMISSIONS.iter().filter(|(p, _)| p.allowed(&roles))
            .map(|(_, name)| name.to_string()).collect();
        for area in &manage_areas {
            permissions.insert(format!("feedback:{area}:read"));
            permissions.insert(format!("feedback:{area}:manage"));
        }
        let mut feedback_roles = Names::new();
        if !grant.owner_areas.is_empty() || grant.feedback_roles.contains("OPERATOR") {
            feedback_roles.insert("OPERATOR".into());
        }
        Self {
            super_admin: roles.contains(SUPER), roles: roles.into_iter().collect(), permissions,
            receive_areas: grant.receive_areas, manage_areas, feedback_roles, operator_areas, owner_areas: grant.owner_areas,
        }
    }
}

#[derive(Clone)]
pub struct Binding {
    pub id: String,
    pub roles: Names,
    pub granted_by: String,
    pub granted_at: DateTime<Utc>,
    pub updated_by: String,
    pub updated_at: DateTime<Utc>,
    pub version: Option<i64>,
}

pub fn role_action(before: &Names, after: &Names) -> &'static str {
    if after.len() > before.len() && after.is_superset(before) { "ROLE_GRANTED" }
    else if before.len() > after.len() && before.is_superset(after) { "ROLE_REVOKED" }
    else { "ROLE_REPLACED" }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct Snapshot {
    pub ledger: Option<IndexMap<String, String>>,
    pub beta: Option<IndexMap<String, String>>,
    pub roles: Option<BTreeSet<String>>,
    pub receive_areas: Option<Names>,
    pub manage_areas: Option<Names>,
    pub feedback_roles: Option<Names>,
    pub operator_areas: Option<Names>,
    pub owner_areas: Option<Names>,
    pub notification_areas: Option<Names>,
    pub developer_areas: Option<Names>,
    pub recruitment_access: Option<IndexMap<String, String>>,
    pub feedback_category_label: Option<String>,
    pub feedback_category_hidden: Option<bool>,
    pub feedback_category_order: Option<Vec<String>>,
    pub feedback_space_label: Option<String>,
    pub feedback_space_active: Option<bool>,
    pub help_article_id: Option<String>,
    pub help_version: Option<i64>,
    pub help_source_version: Option<i64>,
    pub help_category_id: Option<String>,
    pub help_category_name: Option<String>,
    pub help_category_order: Option<Vec<String>>,
    pub help_media_id: Option<String>,
}

#[derive(Serialize)]
pub struct AuditLog {
    pub id: String,
    pub actor_user_id: String,
    pub action: String,
    pub target_user_id: Option<String>,
    pub target_resource: Option<String>,
    pub before: Option<Snapshot>,
    pub after: Option<Snapshot>,
    pub occurred_at: DateTime<Utc>,
    pub request_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_and_feedback_authority_are_independent() {
        let roles = parse_roles(&[" platform_admin ".into()]).unwrap();
        assert!(Beta.allowed(&roles) && Reward.allowed(&roles));
        assert!(!Roles.allowed(&roles) && !Audit.allowed(&roles) && !ChangelogReview.allowed(&roles));
        assert!(parse_roles(&["unknown".into()]).is_err());
        let legacy = Names::from_iter(NON_MANAGEMENT.map(String::from));
        assert!(!management(&legacy) && !Panel.allowed(&legacy) && !Archive.allowed(&legacy));
        let mut grant = Grant::default();
        grant.receive_areas.insert("OTHER".into());
        assert!(!grant.management());
        grant.owner_areas.insert("UI".into());
        assert!(grant.management());
        let access = Access::new(legacy, grant.clone(), Names::new(), grant.effective_areas());
        assert!(access.operator_areas.contains("UI") && access.permissions.is_empty());
        let full = Access::new([SUPER.into()].into(), Grant::default(), ["OTHER".into()].into(), Names::new());
        assert_eq!(full.permissions.len(), 24);
    }
}
