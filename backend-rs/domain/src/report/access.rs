use super::*;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all(deserialize="camelCase"))]
pub struct Category {
    pub key: String, pub label: String, pub builtin_key: Option<String>, #[serde(default)] pub hidden: bool,
}
impl Category {
    pub fn new(key: &str,label: &str) -> Self {
        Self { key:key.into(),label:label.into(),builtin_key:None,hidden:false }
    }
    pub fn available(&self) -> bool { !self.hidden && self.key!="PLAZA" && self.builtin_key.as_deref()!=Some("PLAZA") }
}
pub fn catalog(saved: Option<Vec<Category>>) -> Vec<Category> {
    let mut list=saved.unwrap_or_else(||BUILTINS.iter().map(|(k,v)|Category::new(k,v)).collect());
    if !list.iter().any(|c|c.key=="YUANASSIST") { list.push(Category::new("YUANASSIST","YuanAssist")); }
    if !list.iter().any(|c|c.key=="CALENDAR" || c.builtin_key.as_deref()==Some("CALENDAR")) {
        if let Some(c)=list.iter_mut().find(|c|c.label.trim()=="活动日历") { c.builtin_key=Some("CALENDAR".into()); }
        else { list.push(Category::new("CALENDAR","活动日历")); }
    }
    list
}
pub fn label(input: &str,list: &[Category],except: Option<&str>) -> Result<String> {
    let s=input.trim();
    if !(1..=24).contains(&s.encode_utf16().count()) { return Err(bad("反馈板块名称需为 1–24 个字符")); }
    if list.iter().any(|c|Some(c.key.as_str())!=except && c.label.to_lowercase()==s.to_lowercase()) {
        return Err(conflict("反馈板块名称已存在"));
    }
    Ok(s.into())
}
pub fn reorder(list: &[Category],keys: &[String],expected: &[String]) -> Result<Vec<Category>> {
    if !list.iter().map(|c|&c.key).eq(expected) { return Err(conflict("反馈板块顺序已更新，请刷新后重试")); }
    if keys.len()!=list.len() || !expected.iter().all(|k|keys.contains(k)) {
        return Err(bad("排序必须包含全部反馈板块且不能重复"));
    }
    keys.iter().map(|key|list.iter().find(|c|c.key==*key).cloned().ok_or(Error::Storage)).collect()
}

#[derive(Default,Deserialize)]
pub struct GrantUpdate {
    pub receive_categories: Option<Names>, pub manage_categories: Option<Names>,
    pub receive_areas: Option<Names>, pub manage_areas: Option<Names>, pub feedback_roles: Option<Names>,
    pub operator_areas: Option<Names>, pub owner_areas: Option<Names>, pub scope_areas: Option<Names>,
    pub notification_areas: Option<Names>, pub expected_revision: Option<String>,
}

pub fn visible(areas: &Names,scope: Option<&Names>) -> Names {
    areas.iter().filter(|a|scope.is_none_or(|s|s.contains(*a))).cloned().collect()
}
impl Grant {
    pub fn automatic(&self) -> Names {
        if !self.feedback_roles.contains("OPERATOR") { return Names::new(); }
        &self.operator_areas - &self.muted_operator_notice_areas
    }
    pub fn notices(&self) -> Names { &self.receive_areas | &self.automatic() }
    pub fn has_in(&self,scope: &Names) -> bool {
        !self.receive_areas.is_disjoint(scope) || !self.manage_areas.is_disjoint(scope)
            || !self.clone().effective_areas().is_disjoint(scope)
    }
    pub fn revision_for(&self,scope: Option<&Names>) -> &str {
        if scope.is_some_and(|s|!self.has_in(s)) { "absent" } else { self.revision.as_deref().unwrap_or("legacy") }
    }
    fn notices_in(&mut self,before: &Grant,scope: &Names,enabled: &Names) {
        let inherited=&(&before.automatic()-&before.receive_areas) & &self.operator_areas;
        self.receive_areas=&(&before.receive_areas-scope) | &(enabled-&inherited);
        self.muted_operator_notice_areas=&(&before.muted_operator_notice_areas-scope) | &(&(&self.operator_areas & scope)-enabled);
    }
}
impl GrantUpdate {
    pub fn authorize(&self,owned: Option<&Names>,protected: bool) -> Result<()> {
        if owned.is_none() && self.scope_areas.is_none() { return Ok(()); }
        if !self.scope_areas.as_ref().is_some_and(|s| !s.is_empty() && owned.is_some_and(|o|o.is_superset(s)))
            || self.owner_areas.is_some() || self.feedback_roles.is_some() || self.manage_areas.is_some() || self.manage_categories.is_some() {
            return Err(forbidden("只能修改负责分类的处理和通知授权"));
        }
        if protected { return Err(forbidden("不能通过成员授权修改自己或超级管理员")); }
        Ok(())
    }
    pub fn update(&self,previous: Option<&Grant>,keys: &Names) -> Result<Grant> {
        let scope=self.scope_areas.as_ref();
        let revision=previous.map_or("absent",|g|g.revision_for(scope));
        let old=previous.cloned().unwrap_or_default();
        if old.feedback_roles.contains("DEVELOPER") { return Err(conflict("请先迁移此账号的旧反馈岗位，再编辑授权")); }
        if (scope.is_some() || self.expected_revision.is_some()) && self.expected_revision.as_deref()!=Some(revision) {
            return Err(conflict("授权已变更，请刷新授权列表后重新编辑"));
        }
        let mut g=old.clone();
        let receive=self.receive_categories.as_ref().or(self.receive_areas.as_ref());
        if let Some(scope)=scope {
            let ops=self.operator_areas.as_ref().ok_or_else(||bad("缺少处理分类"))?;
            let notices=self.notification_areas.as_ref().or(receive).ok_or_else(||bad("缺少通知分类"))?;
            if [Some(ops),Some(notices),self.receive_categories.as_ref(),self.receive_areas.as_ref()]
                .into_iter().flatten().any(|s|!scope.is_superset(s)) { return Err(forbidden("分类超出授权范围")); }
            let outside=&old.operator_areas-scope;
            g.operator_areas=&outside | ops;
            if !ops.is_empty() {
                if !old.feedback_roles.contains("OPERATOR") && !outside.is_empty() { return Err(conflict("请超级管理员检查此账号已有的运营板块")); }
                g.feedback_roles.insert("OPERATOR".into());
            } else if g.operator_areas.is_empty() && !old.operator_areas.is_empty() { g.feedback_roles.shift_remove("OPERATOR"); }
            g.notices_in(&old,scope,notices);
        } else {
            let work=|s: &Names|s.iter().map(|v|valid_area(v,keys).map_err(|_|bad("无效的反馈板块"))).collect::<Result<Names>>();
            let areas=|s: &Names|s.iter().map(|v|valid_area(v,keys)).collect::<Result<Names>>();
            if let Some(roles)=&self.feedback_roles { g.feedback_roles=roles.clone(); }
            if g.feedback_roles.iter().any(|r|r!="OPERATOR") { return Err(bad("无效的反馈岗位")); }
            if let Some(ops)=&self.operator_areas { g.operator_areas=work(ops)?; }
            if !g.operator_areas.is_empty() && !g.feedback_roles.contains("OPERATOR") { return Err(bad("板块授权需要对应岗位")); }
            g.receive_areas=areas(receive.unwrap_or(&old.receive_areas))?;
            g.manage_areas=areas(self.manage_categories.as_ref().or(self.manage_areas.as_ref()).unwrap_or(&old.manage_areas))?;
            if let Some(owners)=&self.owner_areas { g.owner_areas=work(owners)?; }
            if let Some(enabled)=&self.notification_areas { g.notices_in(&old,keys,&work(enabled)?); }
        }
        Ok(g)
    }
}
