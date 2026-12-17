use super::*;

#[derive(Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Implementation {
    #[serde(skip_serializing_if="Option::is_none")] pub status: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")] pub commit: Option<String>,
    pub files: Vec<String>, pub validation: Vec<String>,
}
#[derive(Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Classification {
    #[serde(skip_serializing_if="Option::is_none")] pub suggested_type: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")] pub suggested_area: Option<String>,
    pub severity: String,
}
#[derive(Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Analysis {
    pub source: String, #[serde(skip_serializing_if="Option::is_none")] pub model: Option<String>,
    pub summary: String, pub classification: Classification,
    pub suspected_modules: Vec<String>, pub suspected_files: Vec<String>, pub suggested_action: String,
    #[serde(skip_serializing_if="Option::is_none")] pub confidence: Option<f64>,
    pub evidence: Vec<String>, #[serde(skip_serializing_if="Option::is_none")] pub implementation_result: Option<Implementation>,
}
impl Analysis {
    pub fn normalize(&mut self,keys: &Names) -> Result<()> {
        fn choice(v: &mut String,name: &str,allowed: &[&str]) -> Result<()> {
            let value=upper(v);
            if !allowed.contains(&value.as_str()) { return Err(bad(format!("无效 {name}: {v}"))); }
            *v=value;
            Ok(())
        }
        fn text(s: &mut String,key: &str,max: usize) -> Result<()> {
            *s=s.trim().into();
            if s.is_empty() { return Err(bad(format!("{key} 不能为空"))); }
            if s.encode_utf16().count()>max { return Err(bad(format!("{key} 过长"))); }
            Ok(())
        }
        fn list(v: &mut [String],key: &str) -> Result<()> {
            if v.len()>20 { return Err(bad(format!("{key} 最多 20 项"))); }
            for s in v { text(s,key,500)?; }
            Ok(())
        }
        choice(&mut self.source,"source",&["WEBCODEX","CODEX","OTHER"])?;
        choice(&mut self.classification.severity,"severity",&["LOW","MEDIUM","HIGH","CRITICAL","UNKNOWN"])?;
        choice(&mut self.suggested_action,"suggested_action",&["NEEDS_INFO","CODE_INVESTIGATION","LIKELY_USER_ERROR",
            "DUPLICATE_CANDIDATE","READY_FOR_TRIAGE","FIXED_LOCALLY","NO_ACTION"])?;
        text(&mut self.summary,"summary",4000)?;
        if let Some(v)=&mut self.classification.suggested_type { *v=upper(v); choice(v,"suggested_type",&TYPES)?; }
        if let Some(v)=&mut self.classification.suggested_area {
            *v=upper(v);
            if !keys.contains(v.as_str()) { return Err(bad(format!("无效 suggested_area: {v}"))); }
        }
        if self.confidence.is_some_and(|n|!(0.0..=1.0).contains(&n)) { return Err(bad("confidence 必须在 0 到 1 之间")); }
        self.model=clean(self.model.as_deref()).map(String::from);
        if let Some(v)=&mut self.model { text(v,"model",120)?; }
        list(&mut self.suspected_modules,"suspected_modules")?;
        list(&mut self.suspected_files,"suspected_files")?;
        list(&mut self.evidence,"evidence")?;
        if let Some(i)=&mut self.implementation_result {
            i.status=clean(i.status.as_deref()).map(String::from);
            i.commit=clean(i.commit.as_deref()).map(String::from);
            list(&mut i.files,"implementation_result.files")?;
            list(&mut i.validation,"implementation_result.validation")?;
        }
        Ok(())
    }
}
