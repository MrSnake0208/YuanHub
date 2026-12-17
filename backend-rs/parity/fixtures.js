// Invoked only by run.py against the local admin connection.
const run = process.env.PARITY_RUN;
if (!/^[0-9a-f]{24}$/.test(run)) throw Error("invalid run");
const names = side => ["maa", "hub"].map(kind => "parity_" + run + "_" + side + "_" + kind);
const own = [...names("kt"), ...names("rs")];
function existing() {
    const result = db.adminCommand({listDatabases: 1, nameOnly: true});
    if (!result.ok) throw Error("database list");
    return result.databases.map(d => d.name);
}
function seed(maa, hub) {
    const time = new Date("2025-01-01T00:00:00Z");
    const author = "parity";
    const game = "如鸢";
    const contact = [author, "example.com"].join("@");
    const auth = JSON.parse(process.env.PARITY_AUTH || "null");
    maa.maa_user.insertOne({_id: author, userName: author, email: contact, password: auth?.hash || "!", status: 1, pwdUpdateTime: time});
    if (auth) {
        maa.maa_user.insertOne({_id: "second", userName: "second", email: ["second", "example.com"].join("@"),
            password: auth.hash, status: 1, pwdUpdateTime: time, followingCount: 2, fansCount: 3});
        if (auth.content) {
            seedContent(maa, hub, auth, time);
            return;
        }
        hub.sub_accounts.insertOne({_id: "other", userId: "second", accountId: "other", name: "其他", game,
            createdAt: time, updatedAt: time});
        hub.admin_role_bindings.insertMany([author, "second"].map(_id => ({_id, roles: ["SUPER_ADMIN"],
            grantedAt: time, grantedBy: author, updatedAt: time, updatedBy: author, version: Long(0)})));
        // Reject the audit insert after a role replacement to exercise transaction rollback.
        hub.createCollection("admin_audit_logs", {validator: {action: {$ne: "ROLE_REPLACED"}}});
        hub.login_session.insertMany(auth.sessions.map(({_id, user, current, expires, previous}) => ({
            _id, user, start: Long(String(previous ?? current)), current: Long(String(current)), expires: new Date(expires),
            ...(previous ? {previous: Long(String(previous)), acknowledged: true} : {})
        })));
    }
    maa.demo.insertOne({_id: "sample", name: "sample", createdAt: time});
    hub.hub_post.insertOne({_id: "sample", userId: author, title: "示例", content: "正文", createdAt: time});
    const audit = {createdBy: author, createdAt: time, updatedBy: author, updatedAt: time, version: Long(1)};
    hub.redeem_codes.insertOne({...audit, _id: "sample", game, code: "SAMPLE", rewards: "示例", enabled: true});
    hub.recruitment_catalog.insertOne({_id: "sample", game, name: "示例", revision: Long(1),
        enabled: true, upAgents: [], upStatus: "unknown", updatedAt: time, updatedBy: author});
    hub.changelog_entries.insertOne({...audit, _id: "chg_sample", publishedRevision: {
        revision: Long(1), title: "示例", versionLabel: "v1", mediaIds: [], notify: true,
        body: {type: "doc", content: [{type: "paragraph", content: [{type: "text", text: "正文"}]}]},
        authoredBy: author, submittedBy: author, submittedAt: time, approvedBy: "reviewer", publishedAt: time}});
    hub.sub_accounts.insertOne({_id: "sample", userId: author, accountId: "sample", name: "示例", game,
        createdAt: time, updatedAt: time, shareToken: process.env.PARITY_SHARE, shareScopes: ["operator", "star"]});
    const content = {title: "使用说明", markdown: "正文", aliases: [], pageKeys: ["inventory"], sortOrder: 0};
    hub.help_articles.insertOne({_id: "guide", working: content, version: Long(1), lastRevision: Long(1),
        published: {content, revision: Long(1), publishedAt: time, publishedBy: author}});
    hub.level_catalog.insertOne({_id: "sample", levelKey: "sample", game, catOne: "甲", catTwo: "乙", catThree: "丙",
        name: "示例", levelId: "a", stageId: "b", createdBy: author, updatedBy: author, createdAt: time, updatedAt: time,
        isOpen: true, status: "ACTIVE", sortOrder: 0, revision: Long(1), calendarSchedules: []});
    const resource = file => JSON.parse(require("fs").readFileSync(process.env.PARITY_RESOURCES + "/" + file, "utf8"));
    // Both services seed missing rows at their own wall time. Pin dates before either boots.
    const ledger = resource("ledger/catalog-v1.json");
    function ledgerRow({id, ...fields}) {
        const row = {_id: id, version: Long(0), updatedAt: time};
        for (const [key, value] of Object.entries(fields)) {
            const name = key.replace(/_([a-z])/g, (_, c) => c.toUpperCase());
            if (value == null) continue;
            if (name === "tiers") row.tiers = value.map(({sort_id, ...t}) => ({sortId: sort_id || 0, enabled: true, ...t}));
            else if (name.endsWith("At")) row[name] = new Date(value);
            else if (name === "contentId") row[name] = Long(value);
            else row[name] = value;
        }
        return row;
    }
    hub.hub_ledger_packages.insertMany(ledger.packages.map(p => ledgerRow({enabled: true, extra: "", ...p})));
    hub.hub_ledger_campaigns.insertMany(ledger.campaigns.map(ledgerRow));
    hub.hub_ledger_settings.insertOne(ledgerRow({...ledger.settings, id: "default"}));
    const common = {catalogVersion: "2025-01-01", createdAt: time};
    const items = resource("inventory/items.json").map(({id, name, category}) =>
        ({...common, _id: id, entityType: "item", entityId: id, name, category}));
    items.push({...common, _id: "sample", entityType: "item", entityId: "sample", name: "示例",
        iconRevision: "rev", iconBytes: Binary.createFromBase64(process.env.PARITY_ICON, 0)});
    hub.entity_catalog.insertMany(items);
    hub.operator_catalog.insertMany(resource("operator/operators.json").map(({id, discs, ...rest}) =>
        ({...common, _id: id, operatorId: id, subProf: [], prof: [], starStones: [], ...rest,
            discs: (discs || []).map(({ot_name, desp_aliases, ...disc}) =>
                ({...disc, otName: ot_name, ...(desp_aliases ? {despAliases: desp_aliases} : {})}))})));
}
function seedContent(maa, hub, auth, time) {
    const roles = {parity: ["SUPER_ADMIN"], editor: ["CHANGELOG_EDITOR", "CHANGELOG_REVIEWER"],
        reviewer: ["CHANGELOG_REVIEWER"]};
    for (const userName of ["editor", "reviewer"]) {
        maa.maa_user.insertOne({_id: userName, userName, email: [userName, "example.com"].join("@"),
            password: auth.hash, status: 1, pwdUpdateTime: time});
    }
    hub.admin_role_bindings.insertMany(Object.entries(roles).map(([_id, roles]) => ({_id, roles,
        grantedAt: time, grantedBy: "parity", updatedAt: time, updatedBy: "parity", version: Long(0)})));
    // Fail the final insert, after the article/history or approval has been written.
    hub.createCollection("admin_audit_logs", {validator: {$nor: [
        {targetResource: "blocked"}, {action: "CHANGELOG_PUBLISHED", actorUserId: "reviewer"}
    ]}});
    hub.help_articles.insertOne({_id: "guide", version: Long(1), lastRevision: Long(0),
        working: {title: "旧版", markdown: "初稿", aliases: [], pageKeys: [], sortOrder: 0}});
    // Not ready until the isolated reset. Neither startup hook can allocate a slot.
    hub.hub_beta_campaign.insertOne({_id: auth.campaign, snapshotStatus: "EMPTY"});
    const recent = new Date(auth.recent);
    hub.notifications.insertMany(["second", "parity"].map(userId => ({
        _id: "seed_" + userId, userId, kind: "BETA_GRANTED", title: "旧通知", body: "提醒",
        refType: "BETA", refId: "previous", createdAt: recent, eventCount: 2, messageIndex: 1,
        events: [0, 1].map(n => ({kind: "BETA_GRANTED", summary: String(n), createdAt: new Date(+recent + n)})),
        _class: "com.lhs.share.hub.repository.entity.Notification",
        ...(userId === "parity" ? {legacyMarker: "keep"} : {})
    })));
}

// Capture the original documents before exchanging them. Leave indexes and validators
// in place, never move identities or sessions. The next write consumes the other writer's rows.
function contentState(exchange) {
    const collections = ["demo", "hub_post", "hub_user_nav_preferences", "hub_user_today_preferences",
        "notifications", "hub_beta_campaign", "hub_beta_enrollments", "hub_beta_snapshot_entries",
        "changelog_entries", "help_articles", "help_article_revisions", "help_category_catalog",
        "hub_media", "admin_audit_logs"];
    const states = [{}, {}];
    const sides = ["kt", "rs"].map(side => names(side).map(name => db.getSiblingDB(name)));
    const existing = sides.map(pair => pair.map(database => new Set(database.getCollectionNames())));
    const canonical = rows => EJSON.stringify(rows, {relaxed: false});
    for (const name of collections) {
        const index = name === "demo" ? 0 : 1;
        const pair = sides.map(dbs => dbs[index].getCollection(name));
        const rows = pair.map(c => c.find().toArray());
        for (const [i, c] of pair.entries()) {
            const indexes = existing[i][index].has(name) ? c.getIndexes() : [];
            states[i][name] = {rows: JSON.parse(canonical(rows[i])),
                indexes: indexes.map(({key, ...options}) => ({...options, key: Object.entries(key)}))
                    .sort((a, b) => a.name.localeCompare(b.name))};
        }
        // Even when two writes happen in the same millisecond, read the peer's copy.
        if (!exchange || rows.every(documents => !documents.length)) continue;
        for (const [i, c] of pair.entries()) {
            const incoming = rows[1-i];
            c.deleteMany({});
            if (incoming.length) c.insertMany(incoming);
            if (canonical(c.find().toArray()) !== canonical(incoming)) throw Error("content exchange");
        }
    }
    return states;
}
function snapshot(name) {
    const database = db.getSiblingDB(name);
    return Object.fromEntries(database.getCollectionNames().sort().filter(c => c !== "parity_owner").map(c =>
        [c, EJSON.stringify(database.getCollection(c).find().sort({_id: 1}).toArray(), {relaxed: false})]));
}
function authState(side) {
    const [maa, hub] = names(side).map(name => db.getSiblingDB(name));
    const rows = collection => collection.find().sort({_id: 1}).toArray();
    const sessions = hub.login_session;
    return EJSON.serialize({
        sessions: rows(sessions),
        ttl: sessions.getIndexes().some(i => i.key.expires === 1 && Object.keys(i.key).length === 1 &&
            Number(i.expireAfterSeconds) === 0),
        roles: rows(hub.admin_role_bindings), audit: rows(hub.admin_audit_logs),
        choices: rows(maa.yuanhub_choices), events: rows(maa.yuanhub_choice_events),
        accounts: rows(hub.sub_accounts), users: rows(maa.maa_user),
        beta: rows(hub.hub_beta_enrollments),
    }, {relaxed: false});
}
function main() {
    const present = existing();
    const owned = name => db.getSiblingDB(name).parity_owner.findOne({_id: run}) !== null;
    switch (process.env.PARITY_ACTION) {
        case "list":
            if (!db.runCommand({ping: 1}).ok || own.some(name => present.includes(name))) throw Error("preflight");
            return present.length;
        case "seed":
            if (own.some(name => present.includes(name))) throw Error("collision");
            for (const name of own) db.getSiblingDB(name).parity_owner.insertOne({_id: run});
            for (const side of ["kt", "rs"]) seed(...names(side).map(name => db.getSiblingDB(name)));
            return own;
        case "auth":
            if (!own.every(owned)) throw Error("ownership");
            return ["kt", "rs"].map(authState);
        case "content":
        case "exchange":
            if (!own.every(owned)) throw Error("ownership");
            return contentState(process.env.PARITY_ACTION === "exchange");
        case "compare":
            if (!own.every(owned)) throw Error("ownership");
            return names("kt").map((name, i) => {
                const a = snapshot(name), b = snapshot(names("rs")[i]);
                return [...new Set([...Object.keys(a), ...Object.keys(b)])].filter(k => a[k] !== b[k]).length;
            });
        case "drop": {
            const dropped = [];
            for (const name of own) {
                if (!present.includes(name) || !owned(name)) continue;
                db.getSiblingDB(name).dropDatabase();
                dropped.push(name);
            }
            const remaining = existing();
            if (own.some(name => remaining.includes(name))) throw Error("cleanup");
            return dropped;
        }
        default: throw Error("invalid action");
    }
}
print(JSON.stringify(main()));
