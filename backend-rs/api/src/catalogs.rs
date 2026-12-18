use crate::{security::Authenticated, wire::ApiResult};
use axum::{
    Json, Router,
    extract::{MatchedPath, Path, Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::*,
};
use md5::{Digest, Md5};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use yuanhub_application::{
    admin::Authorization,
    catalogs::{Op::*, *},
};
type App = (Arc<dyn Store>, Arc<Authorization>);
pub fn routes<S: Clone + Send + Sync + 'static>(
    store: Arc<dyn Store>,
    auth: Arc<Authorization>,
) -> Router<S> {
    Router::new()
        .route("/v1/activity-calendar", get(handle))
        .route(
            "/v1/activity-calendar/rewards/{id}",
            get(handle).put(handle),
        )
        .route("/v1/activity-calendar/rewards/{id}/edit", get(handle))
        .route(
            "/v1/activity-calendar/rewards/{id}/copy-sources/{sourceId}",
            get(handle),
        )
        .route("/v1/activity-calendar/rewards/{id}/preview", post(handle))
        .route("/v1/activity-calendar/subscriptions", get(handle))
        .route("/v1/activity-calendar/subscriptions/summary", get(handle))
        .route(
            "/v1/activity-calendar/subscriptions/{id}",
            get(handle).put(handle),
        )
        .route(
            "/v1/activity-calendar/subscriptions/{id}/completion",
            put(handle),
        )
        .route(
            "/v1/activity-calendar/subscriptions/{id}/progress",
            put(handle),
        )
        .route(
            "/v1/activity-calendar/subscriptions/{id}/rewards",
            put(handle),
        )
        .route(
            "/v1/activity-calendar/private-items",
            get(handle).post(handle),
        )
        .route(
            "/v1/activity-calendar/private-items/{id}",
            get(handle).put(handle).delete(handle),
        )
        .route("/v1/activity-calendar/suggestions", post(handle))
        .route("/v1/activity-calendar/suggestions/mine", get(handle))
        .route("/v1/activity-calendar/suggestions/{id}", get(handle))
        .route("/v1/admin/activity-calendar", get(handle).post(handle))
        .route("/v1/admin/activity-calendar/{id}", put(handle))
        .route("/v1/admin/activity-calendar/export", get(handle))
        .route(
            "/v1/admin/activity-calendar/classification-import/preview",
            post(handle),
        )
        .route(
            "/v1/admin/activity-calendar/classification-import/commit",
            post(handle),
        )
        .route("/v1/admin/activity-calendar/import/preview", post(handle))
        .route("/v1/admin/activity-calendar/import/commit", post(handle))
        .route("/v1/admin/activity-calendar/suggestions", get(handle))
        .route(
            "/v1/admin/activity-calendar/suggestions/{id}/accept",
            post(handle),
        )
        .route(
            "/v1/admin/activity-calendar/suggestions/{id}/reject",
            post(handle),
        )
        .route("/v1/achievements/suggestions", get(handle).post(handle))
        .route("/v1/achievements/suggestions/options", get(handle))
        .route("/v1/achievements/suggestions/{id}", get(handle))
        .route("/v1/admin/achievement-catalogs/suggestions", get(handle))
        .route(
            "/v1/admin/achievement-catalogs/suggestions/options",
            get(handle),
        )
        .route(
            "/v1/admin/achievement-catalogs/suggestions/{id}",
            get(handle),
        )
        .route(
            "/v1/admin/achievement-catalogs/suggestions/{id}/accept",
            post(handle),
        )
        .route(
            "/v1/admin/achievement-catalogs/suggestions/{id}/reject",
            post(handle),
        )
        .route("/v1/bonds/battle/records/{id}", patch(handle))
        .route("/v1/bonds/battle/batch", post(handle))
        .route("/v1/bonds/catalog", get(handle))
        .route("/v1/bonds/archive", get(handle))
        .route("/v1/bonds/records/{id}", patch(handle))
        .route("/v1/bonds/batch", post(handle))
        .route("/v1/bonds/export", get(handle))
        .route("/v1/bonds/import/preview", post(handle))
        .route("/v1/bonds/import/confirm", post(handle))
        .route("/v1/admin/bonds/catalog", get(handle))
        .route("/v1/admin/bonds/catalog/export", get(handle))
        .route("/v1/admin/bonds/catalog/{id}", post(handle))
        .route("/v1/achievements/catalog", get(handle))
        .route("/v1/achievements/archive", get(handle))
        .route("/v1/achievements/records/{id}", patch(handle))
        .route("/v1/achievements/batch", post(handle))
        .route("/v1/achievements/export", get(handle))
        .route("/v1/achievements/import/preview", post(handle))
        .route("/v1/achievements/import/confirm", post(handle))
        .route("/v1/admin/achievement-catalogs", get(handle))
        .route("/v1/admin/achievement-catalogs/export", get(handle))
        .route("/v1/admin/achievement-catalogs/{id}", post(handle))
        .route("/v1/level/catalog", get(handle))
        .route("/v1/level/catalog/{levelKey}", get(handle))
        .route("/v1/admin/level-catalog", get(handle).post(handle))
        .route("/v1/admin/level-catalog/{levelKey}", put(handle))
        .route("/v1/admin/level-catalog/{levelKey}/archive", post(handle))
        .route("/v1/admin/level-catalog/{levelKey}/restore", post(handle))
        .route("/v1/admin/level-catalog/{levelKey}/history", get(handle))
        .route("/v1/admin/level-catalog/import/preview", post(handle))
        .route("/v1/admin/level-catalog/import/commit", post(handle))
        .route("/v1/admin/level-catalog/export", get(handle))
        .route("/hub/ledger/catalog", get(handle))
        .route("/v1/admin/ledger", get(handle))
        .route("/v1/admin/ledger/packages", post(handle))
        .route("/v1/admin/ledger/packages/{id}", put(handle))
        .route("/v1/admin/ledger/campaigns", post(handle))
        .route("/v1/admin/ledger/campaigns/preview", post(handle))
        .route("/v1/admin/ledger/campaigns/{id}", put(handle))
        .route("/v1/admin/ledger/settings", put(handle))
        .route("/hub/ledger/plan", get(handle).post(handle))
        .route(
            "/hub/ledger/plan/{id}",
            get(handle).put(handle).delete(handle),
        )
        .route("/hub/ledger/purchases", get(handle).put(handle))
        .route("/v1/redeem-codes", get(handle))
        .route(
            "/v1/redeem-codes/{id}/redemption",
            put(handle).delete(handle),
        )
        .route("/v1/admin/redeem-codes", get(handle).post(handle))
        .route("/v1/admin/redeem-codes/batch/preview", post(handle))
        .route("/v1/admin/redeem-codes/batch", post(handle))
        .route("/v1/admin/redeem-codes/{id}", put(handle))
        .route("/v1/admin/redeem-codes/{id}/enabled", put(handle))
        .with_state((store, auth))
}
fn operation(path: &str, method: &str) -> Option<Op> {
    Some(match (path, method) {
        ("/v1/activity-calendar", "GET" | "HEAD") => Events,
        ("/v1/activity-calendar/rewards/{id}", "GET" | "HEAD") => Rewards,
        ("/v1/activity-calendar/rewards/{id}/edit", "GET" | "HEAD") => EditRewards,
        ("/v1/activity-calendar/rewards/{id}/copy-sources/{sourceId}", "GET" | "HEAD") => {
            CopyRewards
        }
        ("/v1/activity-calendar/rewards/{id}/preview", "POST") => PreviewRewards,
        ("/v1/activity-calendar/rewards/{id}", "PUT") => SaveRewards,
        ("/v1/activity-calendar/subscriptions", "GET" | "HEAD") => Subscriptions,
        ("/v1/activity-calendar/subscriptions/summary", "GET" | "HEAD") => Summary,
        ("/v1/activity-calendar/subscriptions/{id}", "GET" | "HEAD") => Subscription,
        ("/v1/activity-calendar/subscriptions/{id}", "PUT") => Subscribe,
        ("/v1/activity-calendar/subscriptions/{id}/completion", "PUT") => Completion,
        ("/v1/activity-calendar/subscriptions/{id}/progress", "PUT") => Progress,
        ("/v1/activity-calendar/subscriptions/{id}/rewards", "PUT") => Collect,
        ("/v1/activity-calendar/private-items", "GET" | "HEAD") => PrivateItems,
        ("/v1/activity-calendar/private-items/{id}", "GET" | "HEAD") => PrivateItem,
        ("/v1/activity-calendar/private-items", "POST") => NewPrivate,
        ("/v1/activity-calendar/private-items/{id}", "PUT") => EditPrivate,
        ("/v1/activity-calendar/private-items/{id}", "DELETE") => DeletePrivate,
        ("/v1/activity-calendar/suggestions", "POST") => SuggestEvent,
        ("/v1/activity-calendar/suggestions/mine", "GET" | "HEAD") => MyEvents,
        ("/v1/activity-calendar/suggestions/{id}", "GET" | "HEAD") => EventSuggestion,
        ("/v1/admin/activity-calendar", "GET" | "HEAD") => AdminEvents,
        ("/v1/admin/activity-calendar", "POST") => NewEvent,
        ("/v1/admin/activity-calendar/{id}", "PUT") => EditEvent,
        ("/v1/admin/activity-calendar/export", "GET" | "HEAD") => ExportEvents,
        ("/v1/admin/activity-calendar/classification-import/preview", "POST") => ClassPreview,
        ("/v1/admin/activity-calendar/classification-import/commit", "POST") => ClassCommit,
        ("/v1/admin/activity-calendar/import/preview", "POST") => EventPreview,
        ("/v1/admin/activity-calendar/import/commit", "POST") => EventCommit,
        ("/v1/admin/activity-calendar/suggestions", "GET" | "HEAD") => EventQueue,
        ("/v1/admin/activity-calendar/suggestions/{id}/accept", "POST") => AcceptEvent,
        ("/v1/admin/activity-calendar/suggestions/{id}/reject", "POST") => RejectEvent,
        ("/v1/achievements/suggestions", "GET" | "HEAD") => MyAchievements,
        ("/v1/achievements/suggestions", "POST") => SuggestAchievement,
        ("/v1/achievements/suggestions/options", "GET" | "HEAD") => SuggestOptions,
        ("/v1/achievements/suggestions/{id}", "GET" | "HEAD") => AchievementSuggestion,
        ("/v1/admin/achievement-catalogs/suggestions", "GET" | "HEAD") => AchievementQueue,
        ("/v1/admin/achievement-catalogs/suggestions/options", "GET" | "HEAD") => ReviewOptions,
        ("/v1/admin/achievement-catalogs/suggestions/{id}", "GET" | "HEAD") => ReviewAchievement,
        ("/v1/admin/achievement-catalogs/suggestions/{id}/accept", "POST") => AcceptAchievement,
        ("/v1/admin/achievement-catalogs/suggestions/{id}/reject", "POST") => RejectAchievement,
        ("/v1/bonds/battle/records/{id}", "PATCH") => BattleRecord,
        ("/v1/bonds/battle/batch", "POST") => BattleBatch,
        ("/v1/bonds/catalog", "GET" | "HEAD") => BondCatalog,
        ("/v1/bonds/archive", "GET" | "HEAD") => BondArchive,
        ("/v1/bonds/records/{id}", "PATCH") => BondRecord,
        ("/v1/bonds/batch", "POST") => BondBatch,
        ("/v1/bonds/export", "GET" | "HEAD") => BondExport,
        ("/v1/bonds/import/preview", "POST") => BondPreview,
        ("/v1/bonds/import/confirm", "POST") => BondConfirm,
        ("/v1/admin/bonds/catalog", "GET" | "HEAD") => AdminBond,
        ("/v1/admin/bonds/catalog/export", "GET" | "HEAD") => BondCatalogExport,
        ("/v1/admin/bonds/catalog/{id}", "POST") => BondAction,
        ("/v1/achievements/catalog", "GET" | "HEAD") => AchievementCatalog,
        ("/v1/achievements/archive", "GET" | "HEAD") => AchievementArchive,
        ("/v1/achievements/records/{id}", "PATCH") => AchievementRecord,
        ("/v1/achievements/batch", "POST") => AchievementBatch,
        ("/v1/achievements/export", "GET" | "HEAD") => AchievementExport,
        ("/v1/achievements/import/preview", "POST") => AchievementPreview,
        ("/v1/achievements/import/confirm", "POST") => AchievementConfirm,
        ("/v1/admin/achievement-catalogs", "GET" | "HEAD") => AdminAchievement,
        ("/v1/admin/achievement-catalogs/export", "GET" | "HEAD") => AchievementCatalogExport,
        ("/v1/admin/achievement-catalogs/{id}", "POST") => AchievementAction,
        ("/v1/level/catalog", "GET" | "HEAD") => Levels,
        ("/v1/level/catalog/{levelKey}", "GET" | "HEAD") => Level,
        ("/v1/admin/level-catalog", "GET" | "HEAD") => AdminLevels,
        ("/v1/admin/level-catalog", "POST") => CreateLevel,
        ("/v1/admin/level-catalog/{levelKey}", "PUT") => UpdateLevel,
        ("/v1/admin/level-catalog/{levelKey}/archive", "POST") => Archive,
        ("/v1/admin/level-catalog/{levelKey}/restore", "POST") => Restore,
        ("/v1/admin/level-catalog/{levelKey}/history", "GET" | "HEAD") => History,
        ("/v1/admin/level-catalog/import/preview", "POST") => PreviewImport,
        ("/v1/admin/level-catalog/import/commit", "POST") => CommitImport,
        ("/v1/admin/level-catalog/export", "GET" | "HEAD") => Export,
        ("/hub/ledger/catalog", "GET" | "HEAD") => Catalog,
        ("/v1/admin/ledger", "GET" | "HEAD") => AdminCatalog,
        ("/v1/admin/ledger/packages", "POST") => CreatePackage,
        ("/v1/admin/ledger/packages/{id}", "PUT") => UpdatePackage,
        ("/v1/admin/ledger/campaigns", "POST") => CreateCampaign,
        ("/v1/admin/ledger/campaigns/preview", "POST") => PreviewCampaign,
        ("/v1/admin/ledger/campaigns/{id}", "PUT") => UpdateCampaign,
        ("/v1/admin/ledger/settings", "PUT") => Settings,
        ("/hub/ledger/plan", "GET" | "HEAD") => Plans,
        ("/hub/ledger/plan", "POST") => CreatePlan,
        ("/hub/ledger/plan/{id}", "GET" | "HEAD") => Plan,
        ("/hub/ledger/plan/{id}", "PUT") => UpdatePlan,
        ("/hub/ledger/plan/{id}", "DELETE") => DeletePlan,
        ("/hub/ledger/purchases", "GET" | "HEAD") => Purchases,
        ("/hub/ledger/purchases", "PUT") => SetQuantity,
        ("/v1/redeem-codes", "GET" | "HEAD") => Codes,
        ("/v1/redeem-codes/{id}/redemption", "PUT") => Mark,
        ("/v1/redeem-codes/{id}/redemption", "DELETE") => Unmark,
        ("/v1/admin/redeem-codes", "GET" | "HEAD") => AdminCodes,
        ("/v1/admin/redeem-codes", "POST") => CreateCode,
        ("/v1/admin/redeem-codes/batch/preview", "POST") => PreviewCodes,
        ("/v1/admin/redeem-codes/batch", "POST") => BatchCodes,
        ("/v1/admin/redeem-codes/{id}", "PUT") => UpdateCode,
        ("/v1/admin/redeem-codes/{id}/enabled", "PUT") => Enable,
        _ => return None,
    })
}
pub fn registered(path: &str) -> bool {
    ["GET", "PUT", "POST", "DELETE", "PATCH"]
        .iter()
        .any(|m| operation(path, m).is_some())
}
pub(crate) fn failure(op: Op, Error(status, e): Error) -> Response {
    let http = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let fail = Json(ApiResult::fail(
        status.into(),
        Some(s(&e["message"]).into()),
    ));
    if e["code"] == "type_mismatch" {
        return fail.into_response();
    }
    match op {
        EditRewards | CopyRewards if status == 403 && e["code"] == "forbidden" => {
            Json(ApiResult::fail(403, Some("权限不足: activity_reward:write".into()))).into_response()
        }
        Plans | Plan | CreatePlan | DeletePlan | UpdatePlan | Purchases | SetQuantity => {
            fail.into_response()
        }
        Catalog | AdminCatalog | CreatePackage | UpdatePackage | CreateCampaign
        | UpdateCampaign | PreviewCampaign | Settings => (http, fail).into_response(),
        Codes | AdminCodes | Mark | Unmark | CreateCode | UpdateCode | PreviewCodes
        | BatchCodes | Enable => (
            http,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"error":e})),
        )
            .into_response(),
        _ => (http, Json(json!({"error":e}))).into_response(),
    }
}
pub(crate) fn public_response(data: ApiResult<Value>, tags: &str) -> Response {
    let Ok(bytes) = serde_json::to_vec(&data) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    public_bytes(bytes, tags)
}
pub(crate) fn public_bytes(bytes: Vec<u8>, tags: &str) -> Response {
    let weak = tag(&bytes);
    let unchanged = tags
        .split(',')
        .map(str::trim)
        .any(|t| t == "*" || t == weak || t == &weak[2..]);
    let headers = [
        (header::CACHE_CONTROL, "public, max-age=300"),
        (header::ETAG, &weak),
    ];
    if unchanged {
        return (StatusCode::NOT_MODIFIED, headers).into_response();
    }
    (headers, [(header::CONTENT_TYPE, "application/json")], bytes)
        .into_response()
}
fn tag(bytes: &[u8]) -> String {
    format!("W/\"0{}\"", md5_hex(bytes))
}
fn md5_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut h = String::new();
    for b in Md5::digest(bytes) {
        let _ = write!(h, "{b:02x}");
    }
    h
}
async fn handle(
    State((store, auth)): State<App>,
    path: MatchedPath,
    p: Option<Authenticated>,
    Path(params): Path<HashMap<String, String>>,
    req: Request,
) -> Response {
    let Some(op) = operation(path.as_str(), req.method().as_str()) else {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    };
    let mut query = HashMap::<String, String>::new();
    for (k, v) in url::form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes()) {
        // Spring binds a repeated scalar Boolean from the first array element.
        if op == Levels && matches!(k.as_ref(), "include_archived" | "open_only") {
            query.entry(k.into_owned()).or_insert_with(|| v.into_owned());
            continue;
        }
        query
            .entry(k.into_owned())
            .and_modify(|x| {
                x.push(',');
                x.push_str(&v)
            })
            .or_insert(v.into_owned());
    }
    query.remove("@origin");
    if matches!(op, AchievementCatalogExport | BondCatalogExport) && !query.contains_key("scope") {
        return failure(op, invalid("Missing query parameter: scope"));
    }
    if op == Levels {
        for name in ["include_archived", "open_only"] {
            if let Some(value) = query.get(name)
                && level::boolean(Some(value), false).is_err()
            {
                return crate::error::ApiError::TypeMismatch(format!(
                    "Method parameter '{name}': Failed to convert value of type 'java.lang.String' to required type 'boolean'; Invalid boolean value [{value}]"
                )).into_response();
            }
        }
    }
    query.remove("@source");
    query.remove("@editor");
    if let Some(source) = params.get("sourceId") {
        query.insert("@source".into(), source.clone());
    }
    if let Some(origin) = req
        .headers()
        .get("X-Calendar-Origin")
        .and_then(|h| h.to_str().ok())
        .filter(|x| len(x) <= 64)
    {
        query.insert("@origin".into(), origin.into());
    }
    let bond = path.as_str().contains("/bonds/");
    let achievement = path.as_str().contains("/achievement");
    let journal = bond || achievement || path.as_str().contains("/activity-calendar");
    let etag = op == Levels && req.method() == "GET";
    let tags = req
        .headers()
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect::<Vec<_>>()
        .join(",");
    let mut file = None;
    let body = if matches!(req.method().as_str(), "POST" | "PUT" | "PATCH") && op != Mark {
        let optional = matches!(op, Archive | Restore);
        let media = crate::strict::json_media(
            req.headers(),
            !matches!(
                op,
                CreateLevel
                    | UpdateLevel
                    | PreviewImport
                    | CommitImport
                    | CreateCode
                    | UpdateCode
                    | Enable
                    | BatchCodes
                    | PreviewCodes
            ),
        );
        let strict_media = crate::strict::json_media(req.headers(), false);
        let limit = if matches!(op, ClassPreview | ClassCommit) {
            20 * 1024 * 1024 * 6 + 4096
        } else if matches!(op, EventPreview | EventCommit) {
            6 * 1024 * 1024 + 4096
        } else if matches!(op, BondAction | AchievementAction) {
            2097152
        } else if bond {
            8388608 + 4096
        } else if achievement {
            16777216 + 4096
        } else {
            16777216
        };
        let Ok(bytes) = axum::body::to_bytes(req.into_body(), limit).await else {
            if op == AchievementAction {
                return failure(op, err(413, "catalog_too_large", "管理请求最多2MiB"));
            }
            if matches!(op, ClassPreview | ClassCommit | EventPreview | EventCommit) {
                return failure(op, invalid("导入文件过大"));
            }
            if bond {
                return failure(
                    op,
                    err(413, "bond_request_too_large", "羁绊请求超过大小限制"),
                );
            }
            if achievement {
                return failure(
                    op,
                    err(413, "achievement_import_too_large", "导入请求超过大小限制"),
                );
            }
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        if optional && bytes.is_empty() {
            Value::Null
        } else if !media || journal && !strict_media {
            return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
        } else {
            let mut parsed =
                if bond || matches!(op, ClassPreview | ClassCommit | EventPreview | EventCommit) {
                    serde_json::from_slice::<crate::strict::Unique>(&bytes).map(|v| v.0)
                } else {
                    serde_json::from_slice::<Value>(&bytes)
                };
            if let Ok(v) = &mut parsed
                && matches!(
                    op,
                    AchievementRecord | AchievementBatch | AchievementPreview | AchievementConfirm
                )
                && let Err(e) = journal::preserve_fractional_progress(
                    &bytes,
                    v,
                    matches!(op, AchievementPreview | AchievementConfirm),
                )
            {
                return failure(op, err(422, "achievement_invalid", s(&e.1["message"])));
            }
            if parsed.is_ok()
                && matches!(
                    op,
                    BondPreview | BondConfirm | AchievementPreview | AchievementConfirm
                )
            {
                match journal::fingerprint(&bytes, bond) {
                    Ok(f) => file = Some(f),
                    Err(e) => return failure(op, e),
                }
            }
            match parsed {
                Err(_) if journal && !bond && !achievement => {
                    return failure(op, invalid("请求字段或类型不符合活动日历要求"));
                }
                Err(_) if journal => {
                    return failure(
                        op,
                        err(
                            400,
                            "invalid_json",
                            if bond {
                                "JSON 损坏或包含重复字段"
                            } else {
                                "JSON 损坏"
                            },
                        ),
                    );
                }
                Ok(v)
                    if matches!(op, CreateLevel | UpdateLevel | Archive | Restore)
                        && !v.is_object()
                        && !(optional && v.is_null()) =>
                {
                    return failure(op, invalid("Invalid request"));
                }
                Ok(v) if optional || !v.is_null() => v,
                _ => {
                    return failure(
                        op,
                        invalid(
                            if matches!(
                                op,
                                CreateCode | UpdateCode | Enable | BatchCodes | PreviewCodes
                            ) {
                                "请求字段或类型不符合兑换码要求"
                            } else {
                                "JSON字段或类型不正确"
                            },
                        ),
                    );
                }
            }
        }
    } else {
        Value::Null
    };
    let c = Command {
        op,
        actor: p.map(|p| p.user_id().to_owned()).unwrap_or_default(),
        id: params
            .get("id")
            .cloned()
            .or_else(|| params.into_values().next())
            .unwrap_or_default(),
        query,
        body,
        file,
    };
    match execute(store.as_ref(), &auth, c).await {
        Err(mut e) => {
            if e.1["code"] == "schema_validation_failed" && (bond || achievement) {
                e.1["code"] = json!(if bond {
                    "invalid_bond_request"
                } else {
                    "achievement_invalid"
                });
            }
            if e.0 == 409 && matches!(s(&e.1["code"]), "conflict" | "duplicate") {
                let duplicate = e.1["code"] == "duplicate";
                match op {
                    Subscribe => e.1["message"] = json!("活动已被修改，请刷新后重试"),
                    AchievementRecord | AchievementBatch | AchievementConfirm => {
                        e.1["message"] = json!(if duplicate {
                            "档案已变化，请重新读取或预览"
                        } else {
                            "账号或档案正在被修改，请重新读取或预览"
                        });
                    }
                    BondRecord | BattleRecord | BondBatch | BattleBatch | BondConfirm => {
                        e.1["message"] = json!(if duplicate {
                            "档案版本冲突，请重新读取或预览"
                        } else {
                            "账号或目录正在修改，请重试"
                        });
                    }
                    Mark | Unmark => return failure(op, redeem::conflict()),
                    SetQuantity => return failure(op, err(409, "conflict", "账号或已购记录正在修改，请重试")),
                    _ => {}
                }
                e.1["code"] = json!(if bond {
                    "bond_conflict"
                } else if achievement {
                    "achievement_conflict"
                } else if matches!(op, NewPrivate | EditPrivate | DeletePrivate) {
                    "private_item_conflict"
                } else if journal {
                    "activity_calendar_version_conflict"
                } else {
                    return failure(op, e);
                });
            }
            failure(op, e)
        }
        Ok(v) => {
            let data = ApiResult::success(v);
            if etag {
                return public_response(data, &tags);
            }
            if bond
                || achievement
                || matches!(op, Catalog | AdminCatalog | Purchases | Codes | AdminCodes)
            {
                return ([(header::CACHE_CONTROL, "no-store")], Json(data)).into_response();
            }
            Json(data).into_response()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journal_routes() {
        assert_eq!(
            operation("/v1/bonds/battle/records/{id}", "PATCH"),
            Some(BattleRecord)
        );
        assert_eq!(
            operation("/v1/activity-calendar/subscriptions/summary", "GET"),
            Some(Summary)
        );
        assert!(!registered("/v1/bonds/suggestions"));
        assert!(!registered("/v1/admin/bonds"));
        assert_eq!(
            operation(
                "/v1/admin/achievement-catalogs/suggestions/{id}/accept",
                "POST"
            ),
            Some(AcceptAchievement)
        );
    }
    #[test]
    fn weak_etag() {
        assert_eq!(tag(b"abc"), "W/\"0900150983cd24fb0d6963f7d28e17f72\"");
    }
}
