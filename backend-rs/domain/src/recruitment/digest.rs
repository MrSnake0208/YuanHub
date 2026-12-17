//! Jackson uses a byte generator for sorted trees and a character writer for sync.
use super::*;
use serde::ser::{SerializeMap, SerializeSeq};
use serde_json::ser::{CharEscape, Formatter};
use sha2::{Digest, Sha256};
use std::io::{self, Write};

struct Sink(Sha256);
impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
struct Jackson {
    byte_generator: bool,
}
impl Formatter for Jackson {
    fn write_string_fragment<W: Write + ?Sized>(&mut self, w: &mut W, t: &str) -> io::Result<()> {
        if !self.byte_generator {
            return w.write_all(t.as_bytes());
        }
        let mut start = 0;
        for (i, c) in t.char_indices().filter(|(_, c)| c.len_utf16() == 2) {
            w.write_all(&t.as_bytes()[start..i])?;
            for unit in c.encode_utf16(&mut [0; 2]) {
                write!(w, "\\u{unit:04X}")?
            }
            start = i + c.len_utf8();
        }
        w.write_all(&t.as_bytes()[start..])
    }
    fn write_char_escape<W: Write + ?Sized>(&mut self, w: &mut W, c: CharEscape) -> io::Result<()> {
        if let CharEscape::AsciiControl(n) = c {
            write!(w, "\\u{n:04X}")
        } else {
            serde_json::ser::CompactFormatter.write_char_escape(w, c)
        }
    }
    fn write_f64<W: Write + ?Sized>(&mut self, w: &mut W, v: f64) -> io::Result<()> {
        if v != 0.0 && !(0.001..1e7).contains(&v.abs()) {
            let value = format!("{v:E}");
            let (m, e) = value.split_once('E').unwrap();
            write!(w, "{m}{}E{e}", if m.contains('.') { "" } else { ".0" })
        } else {
            write!(w, "{v:?}")
        }
    }
}
struct Sorted<'a>(&'a Value);
impl Serialize for Sorted<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        match self.0 {
            Value::Array(a) => {
                let mut seq = s.serialize_seq(Some(a.len()))?;
                for x in a {
                    seq.serialize_element(&Sorted(x))?
                }
                seq.end()
            }
            Value::Object(m) => {
                let mut keys: Vec<_> = m.keys().collect();
                keys.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
                let mut out = s.serialize_map(Some(m.len()))?;
                for k in keys {
                    out.serialize_entry(k, &Sorted(&m[k]))?
                }
                out.end()
            }
            x => x.serialize(s),
        }
    }
}
fn hash<T: Serialize + ?Sized>(v: &T, byte_generator: bool) -> Result<String> {
    let mut sink = Sink(Sha256::new());
    v.serialize(&mut serde_json::Serializer::with_formatter(
        &mut sink,
        Jackson { byte_generator },
    ))
    .map_err(|_| storage())?;
    Ok(hex::encode(sink.0.finalize()))
}
pub fn command(v: &Value) -> Result<String> {
    hash(&Sorted(v), true)
}
pub fn raw(t: &str) -> String {
    hex::encode(Sha256::digest(t.as_bytes()))
}
pub fn sync<T: Serialize + ?Sized>(v: &T) -> Result<String> {
    hash(v, false)
}
pub fn plan<T: Serialize, U: Serialize>(
    binding: &str,
    plan: &T,
    candidate: Option<&str>,
    result: Option<&U>,
) -> Result<String> {
    sync(&(binding, plan, candidate, result.map(sync).transpose()?))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyArchive {
    pub version: i32,
    pub exported_at: chrono::DateTime<chrono::Utc>,
    pub baseline: i64,
    #[serde(deserialize_with = "nullable")]
    pub current_pool_id: Option<String>,
    pub pools: Vec<LegacyPool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyPool {
    pub pool_id: String,
    pub name: String,
    pub catalog_pool_id: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub progress: Option<i64>,
    pub summary_only_count: i32,
    pub downloaded_indices: Vec<i32>,
    pub rows: Vec<LegacyRow>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyRow {
    pub event_id: Option<String>,
    pub agent_id: String,
    pub name: String,
    pub rarity: i32,
    #[serde(deserialize_with = "nullable")]
    pub pull_span: Option<i64>,
    pub uncertain_span: bool,
    pub up_status: String,
    pub acquired_date: Option<chrono::NaiveDate>,
    pub note: Option<String>,
}

pub fn byte_size<T: Serialize>(v: &T) -> Result<usize> {
    struct Size(usize);
    impl Write for Size {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0 += b.len();
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut size = Size(0);
    v.serialize(&mut serde_json::Serializer::with_formatter(
        &mut size,
        Jackson {
            byte_generator: true,
        },
    ))
    .map_err(|_| storage())?;
    Ok(size.0)
}

/// Java's nameUUIDFromBytes with the same NUL-delimited components.
pub fn sync_id(parts: &[&str]) -> String {
    let mut h = md5::Md5::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            h.update([0])
        }
        h.update(p.as_bytes())
    }
    let mut b: [u8; 16] = h.finalize().into();
    b[6] = (b[6] & 15) | 0x30;
    b[8] = (b[8] & 63) | 0x80;
    uuid::Uuid::from_bytes(b).to_string()
}
#[derive(Clone, Debug, Serialize)]
pub struct LegacyHint {
    pub event_id: String,
    pub downloaded: bool,
    pub historical_id: Option<String>,
}
pub fn legacy(
    input: &str,
    expected: &str,
    archive: &str,
    game: &str,
) -> Result<(exchange::Backup, Vec<LegacyHint>)> {
    use exchange::{Backup, MAX_BYTES, SCHEMA};
    let too_large = || err(413, "sync_too_large", "同步内容超限，不能截断处理");
    if input.len() > MAX_BYTES {
        return Err(too_large());
    }
    if raw(input) != expected {
        return Err(err(409, "sync_digest_mismatch", "原文摘要不一致"));
    }
    let tree = serde_json::from_str::<crate::strict::Unique>(input)
        .map_err(|_| invalid("同步报文必须为完整 JSON，字段不得重复"))?
        .0;
    tokens(&tree)?;
    let doc: LegacyArchive = serde_json::from_value(tree).map_err(|_| malformed())?;
    if doc.version != 1
        || doc.pools.len() > 500
        || doc.pools.iter().map(|p| p.rows.len()).sum::<usize>() > 20000
    {
        return Err(invalid("旧档版本或条数不支持"));
    }
    let mut events = vec![];
    let mut hints = vec![];
    let mut pools = vec![];
    let now = doc
        .exported_at
        .to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
    for p in doc.pools {
        let downloaded: HashSet<_> = p.downloaded_indices.iter().copied().collect();
        if p.summary_only_count != 0
            || p.rows.iter().any(|x| x.uncertain_span)
            || downloaded.len() != p.downloaded_indices.len()
            || downloaded
                .iter()
                .any(|x| *x < 0 || *x as usize >= p.rows.len())
        {
            return Err(invalid(
                "旧档存在无明细计数、存疑间隔或错误下载位置，请保留原档核对",
            ));
        }
        let snapshot: Snapshot = serde_json::from_value(
            json!({"name":p.name,"game":game,"catalog_pool_id":p.catalog_pool_id}),
        )
        .map_err(|_| storage())?;
        let old = p.catalog_pool_id.as_ref().map(|x| sync_id(&[archive, x]));
        let mut counts = HashMap::new();
        for (i, row) in p.rows.into_iter().enumerate() {
            let event_id = row.event_id.unwrap_or_else(|| {
                sync_id(&["normalize", archive, expected, &p.pool_id, &i.to_string()])
            });
            let downloaded = downloaded.contains(&(i as i32));
            let historical_id = old.as_ref().filter(|_| !downloaded).map(|pool| {
                let n = counts
                    .entry((row.agent_id.clone(), row.pull_span))
                    .or_insert(0usize);
                *n += 1;
                sync_id(&[
                    pool,
                    &row.agent_id,
                    &row.pull_span
                        .map_or_else(|| "null".to_owned(), |v| v.to_string()),
                    &n.to_string(),
                ])
            });
            hints.push(LegacyHint {
                event_id: event_id.clone(),
                downloaded,
                historical_id,
            });
            events.push(Event {
                event_id,
                pool_id: p.pool_id.clone(),
                pool_snapshot: snapshot.clone(),
                agent_snapshot: Agent {
                    agent_id: row.agent_id,
                    name: row.name,
                    temporary: false,
                    catalog_revision: None,
                    rarity: row.rarity,
                },
                pull_span: row.pull_span,
                sort_order: events.len() as i64 + 1,
                up_status: row.up_status,
                acquired_date: row.acquired_date.map(|v| v.to_string()),
                note: row.note,
                source: "legacy".into(),
                batch_id: None,
                created_at: now.clone(),
                updated_at: now.clone(),
                deleted_at: None,
                deleted_revision: None,
                import_batch_id: None,
                imported_at: None,
                batch_count_deducted: false,
            });
        }
        pools.push(Pool::new(p.pool_id, snapshot, p.progress))
    }
    let result = Backup {
        schema: SCHEMA.into(),
        exported_at: doc.exported_at,
        source_account: None,
        game: game.into(),
        archive_revision: 0,
        baseline: doc.baseline,
        current_pool_id: doc.current_pool_id,
        pools,
        temporary_agents: vec![],
        events,
        batches: vec![],
    };
    result.validate()?;
    if byte_size(&result)? > MAX_BYTES {
        return Err(too_large());
    }
    Ok((result, hints))
}

pub const PROTOCOL: &str = "yuanhub.recruitment.sync.v1";
/// Order and explicit nulls are part of a persisted request's identity.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyncInput {
    pub protocol: String,
    pub request_id: String,
    pub expected_account_id: String,
    pub game: String,
    pub local_archive_id: String,
    pub replica_id: String,
    pub local_revision: i64,
    pub local_digest: String,
    pub format: String,
    pub document: Option<String>,
    pub legacy_payload: Option<String>,
    pub pair_id: Option<String>,
    pub binding_epoch: Option<String>,
    pub direction: Option<String>,
    #[serde(default)]
    pub selection_ids: Vec<String>,
    pub preview_id: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pair {
    pub pair_id: String,
    pub user_id: String,
    pub account_id: String,
    pub connection_id: String,
    pub game: String,
    pub archive_epoch: String,
    pub local_archive_id: String,
    pub replica_id: String,
    pub binding_epoch: String,
    pub request_id: String,
    pub request_hash: String,
    pub slot: i32,
    #[serde(default)]
    pub base_generation: i64,
    pub pending_request_id: Option<String>,
    pub confirmed_revision: Option<i64>,
    pub confirmed_digest: Option<String>,
    #[serde(default)]
    pub preview_version: i64,
}
impl Pair {
    pub fn check_owner(
        &self,
        user: &str,
        account: &str,
        connection: &str,
        game: &str,
        epoch: &str,
    ) -> Result<()> {
        if self.user_id != user
            || self.account_id != account
            || self.connection_id != connection
            || self.game != game
            || self.archive_epoch != epoch
            || self.binding_epoch != sync_id(&[epoch, &self.replica_id, &self.local_archive_id])
        {
            return Err(err(
                409,
                "sync_target_mismatch",
                "同步目标、连接或配对不匹配",
            ));
        }
        Ok(())
    }
    pub fn check_retry(&self, input: &SyncInput) -> Result<()> {
        if self.request_id != input.request_id || self.request_hash != sync(input)? {
            return Err(err(409, "sync_request_conflict", "请求标识已用于其他内容"));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Base {
    pub id: String,
    pub pair_id: String,
    pub object_type: String,
    pub object_key: String,
    pub local_key: String,
    pub common_json: String,
    #[serde(default)]
    pub alias_only: bool,
    pub local_tombstone: Option<String>,
    pub hub_tombstone: Option<String>,
    pub deducted: Option<bool>,
}
pub struct Binding<'a> {
    pub pair: &'a Pair,
    pub input: &'a SyncInput,
    pub remote: &'a exchange::Backup,
    pub catalog_revision: &'a str,
    pub bases: &'a [Base],
    pub enabled: &'a std::collections::BTreeSet<String>,
    pub deductions: &'a std::collections::BTreeSet<String>,
}
impl Binding<'_> {
    pub fn digest(&self) -> Result<String> {
        let p = self.pair;
        let i = self.input;
        if let Some(n) = p.confirmed_revision
            && (i.format == "legacy"
                || i.local_revision < n
                || i.local_revision == n && p.confirmed_digest.as_ref() != Some(&i.local_digest))
        {
            return Err(err(
                409,
                "sync_repair_required",
                "本机版本倒退或内容不一致，请重新配对",
            ));
        }
        if p.base_generation > 0 && self.bases.is_empty() {
            return Err(err(409, "sync_repair_required", "共同基线失效，请重新配对"));
        }
        if self.bases.len() > 42001 {
            return Err(invalid("共同基线超过对象上限"));
        }
        if self
            .bases
            .iter()
            .map(|b| b.common_json.len())
            .sum::<usize>()
            > exchange::MAX_BYTES
        {
            return Err(err(413, "sync_too_large", "同步内容超限，不能截断处理"));
        }
        let mut bases: Vec<_> = self.bases.iter().collect();
        if bases.iter().any(|b| b.pair_id != p.pair_id) {
            return Err(err(
                409,
                "sync_target_mismatch",
                "同步目标、连接或配对不匹配",
            ));
        }
        bases.sort_by(|a, b| {
            a.object_type
                .encode_utf16()
                .cmp(b.object_type.encode_utf16())
                .then_with(|| a.object_key.encode_utf16().cmp(b.object_key.encode_utf16()))
        });
        // Only the short binding tuple is materialized. Hash the two unbounded inputs in place.
        let remote = sync(self.remote)?;
        let base = sync(&bases)?;
        sync(&BindingFields {
            ctx: self,
            remote,
            base,
        })
    }
}
struct BindingFields<'a> {
    ctx: &'a Binding<'a>,
    remote: String,
    base: String,
}
impl Serialize for BindingFields<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(22))?;
        let ctx = self.ctx;
        let p = ctx.pair;
        let i = ctx.input;
        macro_rules! fields{($($x:expr),+)=>{$(seq.serialize_element(&$x)?;)+}}
        fields!(
            PROTOCOL,
            p.user_id,
            p.account_id,
            p.connection_id,
            p.game,
            p.archive_epoch,
            p.pair_id,
            p.binding_epoch,
            p.local_archive_id,
            p.replica_id,
            p.base_generation,
            p.confirmed_revision,
            p.confirmed_digest,
            i.direction,
            i.local_revision,
            i.local_digest,
            i.format,
            self.remote,
            ctx.catalog_revision,
            self.base,
            ctx.enabled,
            ctx.deductions
        );
        seq.end()
    }
}
pub fn undo_plan<T: Serialize>(
    user: &str,
    account_key: &str,
    game: &str,
    batch: &str,
    after: &str,
    revision: i64,
    groups: &T,
) -> Result<String> {
    sync(&(user, account_key, game, batch, after, revision, groups))
}

pub fn string<T: Serialize + ?Sized>(v: &T) -> Result<String> {
    let mut buf = Vec::new();
    v.serialize(&mut serde_json::Serializer::with_formatter(
        &mut buf,
        Jackson {
            byte_generator: false,
        },
    ))
    .map_err(|_| storage())?;
    String::from_utf8(buf).map_err(|_| storage())
}
