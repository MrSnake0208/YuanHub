use super::*;
use level::*;
fn defaults(r: &mut Value) {
    for (k, x) in [
        ("status", json!("ACTIVE")),
        ("is_open", json!(true)),
        ("sort_order", json!(0)),
        ("revision", json!(0)),
        ("calendar_schedules", json!([])),
        ("updated_at", r["created_at"].clone()),
    ] {
        if r[k].is_null() {
            r[k] = x
        }
    }
}
impl Catalogs {
    pub(super) async fn levels(&self, c: Command) -> Result<Value> {
        let filter = if matches!(c.op, Level | History) {
            doc! {"levelKey":&c.id}
        } else {
            doc! {}
        };
        let load = self.list(LEVEL, filter, doc! {"sortOrder":1,"levelKey":1});
        let mut rows = if c.op == Levels {
            self.public_levels.get("", load).await?
        } else {
            load.await?
        };
        for r in &mut rows {
            defaults(r)
        }
        let mut latest = rows
            .iter()
            .map(|r| instant(&r["updated_at"]))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .max();
        let version = latest.map_or(json!("0"), |d| json!(d));
        if matches!(c.op, Levels | AdminLevels | Export) {
            let admin = c.op == AdminLevels;
            let export = c.op == Export;
            let mut out = vec![];
            let archived = export || boolean(c.param("include_archived"), admin)?;
            let open = !export && boolean(c.param("open_only"), false)?;
            if !export && let Some(g) = c.param("game") {
                game(g.trim())?
            }
            let q = c.param("q").unwrap_or_default().trim().to_lowercase();
            for r in &rows {
                if !export
                    && ((!archived && r["status"] != "ACTIVE")
                        || (open && r["is_open"] != true)
                        || ["game", "cat_one", "cat_two"]
                            .iter()
                            .any(|k| c.param(k).is_some_and(|t| r[*k] != t.trim()))
                        || ![
                            "game",
                            "cat_one",
                            "cat_two",
                            "cat_three",
                            "name",
                            "level_id",
                            "stage_id",
                        ]
                        .iter()
                        .any(|k| s(&r[*k]).to_lowercase().contains(&q)))
                {
                    continue;
                }
                out.push(project(r, admin, export))
            }
            return Ok(if admin {
                json!(out)
            } else if export {
                json!({"format":"yuanhub-level-catalog","version":1,"catalog_version":version,"levels":out})
            } else {
                json!({"catalog_version":version,"levels":out})
            });
        }
        let old = if c.id.is_empty() {
            &Value::Null
        } else {
            rows.iter().find(|r|r["level_key"]==c.id).ok_or_else(||Error(404,json!({"code":"level_not_found","message":"Level not found","level_key":c.id})))?
        };
        if c.op == Level {
            return Ok(project(old, false, false));
        }
        if c.op == History {
            let mut records = self
                .list(HISTORY, doc! {"levelKey":&c.id}, doc! {"occurredAt":-1})
                .await?;
            for r in &mut records {
                for k in ["before", "after"] {
                    if !r[k].is_null() {
                        defaults(&mut r[k]);
                        r[k] = project(&r[k], false, true)
                    }
                }
                *r = fields(
                    r,
                    "id level_key action revision actor_user_id before after occurred_at",
                )
            }
            return Ok(json!(records));
        }
        let mut summary = Value::Null;
        let (changes, action) = if matches!(c.op, CommitImport | PreviewImport) {
            let p = prepare(&c.body, &rows)?;
            summary = p.summary;
            summary["catalog_version"] = version;
            if c.op == PreviewImport {
                return Ok(summary);
            }
            let bad = summary["error_count"] != 0;
            if bad || summary["conflict_count"] != 0 {
                return Err(err(
                    if bad { 422 } else { 409 },
                    if bad {
                        "level_import_invalid"
                    } else {
                        "level_import_conflict"
                    },
                    "Level catalog import contains invalid or conflicting entries",
                ));
            }
            (p.changes, "IMPORT")
        } else {
            let status = matches!(c.op, Archive | Restore);
            if !old.is_null() {
                let query = c
                    .param("expected_revision")
                    .filter(|t| status && !t.is_empty())
                    .map(|t| {
                        t.trim()
                            .parse::<i64>()
                            .map_err(|_| invalid("expected_revision is required"))
                    })
                    .transpose()?;
                expected(
                    old,
                    &query.map_or_else(|| c.body["expected_revision"].clone(), |x| json!(x)),
                )?
            }
            let (v, action) = if status {
                let (name, action) = if c.op == Archive {
                    ("ARCHIVED", "ARCHIVE")
                } else {
                    ("ACTIVE", "RESTORE")
                };
                if old["status"] == name {
                    return Ok(project(old, true, false));
                }
                let mut v = snapshot(old);
                v["status"] = json!(name);
                (v, action)
            } else {
                let mut v = single(&c.body, old)?;
                if rows.iter().any(|r| {
                    r["level_key"] != old["level_key"]
                        && r["game"] == v["game"]
                        && (r["stage_id"] == v["stage_id"] || r["level_id"] == v["level_id"])
                }) {
                    return Err(conflict(&old["level_key"]));
                }
                v["level_key"] = old["level_key"].clone();
                (v, if old.is_null() { "CREATE" } else { "UPDATE" })
            };
            (vec![(old.clone(), v)], action)
        };
        let mut tx = self.begin().await?;
        for (old, mut v) in changes {
            let now = Utc::now();
            let now = latest
                .filter(|d| *d >= now)
                .map_or(now, |d| d + chrono::Duration::nanoseconds(1));
            latest = Some(now);
            if v["level_key"].is_null() {
                v["level_key"] = json!(format!("lvl_{}", Uuid::new_v4().simple()))
            }
            let key = s(&v["level_key"]).to_owned();
            v["updated_at"] = json!(now);
            v["updated_by"] = json!(c.actor);
            let revision = old["revision"]
                .as_i64()
                .unwrap_or(-1)
                .checked_add(1)
                .ok_or_else(storage)?;
            v["revision"] = json!(revision);
            let map = |e| {
                let e = mongo(e);
                if e.0 == 409 {
                    conflict(&v["level_key"])
                } else {
                    e
                }
            };
            if old.is_null() {
                v["created_at"] = json!(now);
                v["created_by"] = json!(c.actor);
                self.rows(LEVEL)
                    .insert_one(write(&v, "level.LevelCatalogEntity")?)
                    .session(&mut tx)
                    .await
                    .map_err(|e| {
                        let e = mongo(e);
                        if e.0 == 409 {
                            conflict(&v["level_key"])
                        } else {
                            e
                        }
                    })?;
            } else {
                let mut set = write(&v, "level.LevelCatalogEntity")?;
                set.remove("_class");
                if v["end_time"].is_null() {
                    set.insert("endTime", Bson::Null);
                }
                if self
                    .rows(LEVEL)
                    .update_one(
                        doc! {"levelKey":&key,"revision":revision-1},
                        doc! {"$set":set},
                    )
                    .session(&mut tx)
                    .await
                    .map_err(map)?
                    .matched_count
                    != 1
                {
                    return Err(changed(&key));
                }
                v["created_at"] = old["created_at"].clone();
                v["created_by"] = old["created_by"].clone();
            }
            let record = json!({"level_key":key,"action":action,"revision":revision,"actor_user_id":c.actor,"before":if old.is_null(){Value::Null}else{snapshot(&old)},"after":snapshot(&v),"occurred_at":now});
            self.rows(HISTORY)
                .insert_one(write(&record, "level.LevelCatalogRevisionEntity")?)
                .session(&mut tx)
                .await
                .map_err(mongo)?;
            if action == "IMPORT" {
                summary["catalog_version"] = json!(chrono::DateTime::from_timestamp_millis(
                    now.timestamp_millis()
                ))
            } else {
                summary = project(&v, true, false)
            }
        }
        self.public_levels.invalidate(None);
        tx.commit_transaction().await.map_err(mongo)?;
        Ok(summary)
    }
}
