// Invoked only by local parity runners against the local admin connection.
const run = process.env.PARITY_RUN;
if (!/^[0-9a-f]{24}$/.test(run)) throw Error("invalid run");
const names = side => ["maa", "hub"].map(kind => "parity_" + run + "_" + side + "_" + kind);
const own = [...names("kt"), ...names("rs")];
function existing() {
    const result = db.adminCommand({listDatabases: 1, nameOnly: true});
    if (!result.ok) throw Error("database list");
    return result.databases.map(d => d.name);
}
function seedRetention(hub, ids, userId) {
    const createdAt = new Date("2023-01-01T00:00:00Z");
    const ticket = {type: "FEEDBACK", reporterUserId: userId, content: "测试", createdAt, updatedAt: createdAt};
    hub.feedback_tickets.insertMany([
        {...ticket, _id: ids.device, status: "OPEN", clientInfo: {}, diagnostics: {}},
        {...ticket, _id: ids.ticket, status: "RESOLVED", closedAt: new Date("2024-02-29T00:00:00Z")},
        {...ticket, _id: "keep", status: "DISMISSED"}
    ]);
    hub.feedback_workflow_events.insertOne({_id: "sample", ticketId: ids.ticket});
    hub.feedback_agent_reviews.insertOne({_id: "sample", ticketId: ids.ticket});
    hub.feedback_supports.insertOne({_id: "sample", feedbackId: ids.ticket, userId});
    hub.notifications.insertOne({_id: ids.notification, userId, createdAt, kind: "FEEDBACK_REPLY",
        title: "测试", body: "测试", refType: "FEEDBACK", refId: ids.device, events: []});
    for (const id of [ids.upload, ids.retry]) {
        hub.hub_media.insertOne({_id: id, ownerUserId: userId, originalName: "sample.txt",
            mime: "text/plain", size: Long(4), storagePath: id + ".txt", createdAt,
            privateStorage: true, feedbackUpload: true, kind: "FILE",
            ...(id === ids.retry ? {status: "retiring", deletedAt: createdAt} : {status: "ready"})});
    }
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
        if (auth.boundaries) {
            return seedBoundaries(maa, hub, auth, time, game, author);
        }
        if (auth.runtime) {
            seedRecruitment(hub, auth, time, game, author);
            hub.sub_accounts.updateOne({_id:"sample"}, {$set: {
                shareToken:process.env.PARITY_SHARE, shareScopes:["operator","star"]}});
            const summary = {feature:"test", outcome:"ok", issueCodes:[], operatorIds:[], resourceVersion:"1"};
            hub.maayuan_diagnostic_events.insertMany(["old","keep"].map(_id => ({
                _id, userId:author, accountId:"sample", createdAt:_id === "old" ? time : new Date(auth.runtime),
                summary, manifestAssetId:_id, images:[], signatures:[]
            })));
            hub.hub_media.insertOne({_id:"pending",storageBackend:"cos",privateStorage:true,status:"pending",
                storagePath:"contributions/images/sample.jpg",contributionExpiresAt:time});
            return;
        }
        if (auth.mail) {
            for (const userName of auth.mail) maa.maa_user.insertOne({_id: userName, userName, status: 1,
                email: [userName, "example.com"].join("@"), password: auth.hash, pwdUpdateTime: time});
            return;
        }
        if (auth.rules) {
            hub.admin_role_bindings.insertOne({_id: author, roles: ["SUPER_ADMIN"], grantedAt: time,
                grantedBy: author, updatedAt: time, updatedBy: author, version: Long(0)});
            seedRetention(hub, auth.rules, author);
            return;
        }
        if (auth.sse) {
            hub.admin_role_bindings.insertOne({_id: author, roles: ["SUPER_ADMIN"], grantedAt: time,
                grantedBy: author, updatedAt: time, updatedBy: author, version: Long(0)});
            // Reject the final campaign save, after the enrollment and notification inserts.
            if (!auth.proxy) hub.createCollection("hub_beta_campaign", {validator: {grantedCount: {$ne: 1}}});
            hub.createCollection("sub_accounts", {validator: {name: {$ne: "回滚"}}});
            const profile = (userId, accountId) => ({_id: userId + "-" + accountId, userId, accountId,
                name: accountId, game, createdAt: time, updatedAt: time});
            hub.sub_accounts.insertMany([profile(author, "sample"), profile("second", "sample"),
                profile("second", "backup")]);
            const {current, expires, id} = auth.sse;
            hub.login_session.insertOne({_id: id, user: "second", start: Long(String(current)),
                current: Long(String(current)), expires: new Date(expires)});
            if (auth.proxy === "growth") {
                maa.maa_user.insertOne({_id:"third", userName:"third", status:1, pwdUpdateTime:time,
                    email:contact.replace(author,"third"), password:auth.hash});
                hub.admin_role_bindings.insertOne({_id:"third", roles:["SUPER_ADMIN"], grantedAt:time,
                    grantedBy:author, updatedAt:time, updatedBy:author, version:Long(0)});
                hub.operator_catalog.insertOne({_id:"sample", operatorId:"char_test", name:"示例", rarity:4,
                    prof:[], subProf:["sample"], games:[game], discs:[], starStones:[], catalogVersion:"test", createdAt:time});
            }
            if (auth.proxy) return;
            // 512 independent groups of eight and an unused key for the overflow request.
            const keys = Array.from({length: 513}, (_, i) => "stream" + i);
            maa.maa_user.insertMany(keys.map(userName => ({_id: userName, userName, status: 1,
                email: [userName, "example.com"].join("@"), password: auth.hash, pwdUpdateTime: time})));
            hub.login_session.insertMany(keys.map((user, i) => ({
                _id: "00000000-0000-4000-8000-" + String(i).padStart(12, "0"), user,
                start: Long(String(current)), current: Long(String(current)), expires: new Date(expires)
            })));
            hub.sub_accounts.insertMany(keys.map(key => profile(author, key)));
            return;
        }
        if (auth.beta || auth.openapi) {
            hub.admin_role_bindings.insertOne({_id: author, roles: ["SUPER_ADMIN"], grantedAt: time,
                grantedBy: author, updatedAt: time, updatedBy: author, version: Long(0)});
            if (auth.beta) {
                for (const userName of ["third", "fourth"]) maa.maa_user.insertOne({_id: userName, userName,
                    email: [userName, "example.com"].join("@"), password: auth.hash, status: 1, pwdUpdateTime: time});
                // Keep both readiness hooks out of the allocation transactions.
                hub.hub_beta_campaign.insertOne({_id: auth.beta, snapshotStatus: "EMPTY"});
                hub.hub_beta_snapshot_entries.insertOne({_id: "sample", campaignId: auth.beta,
                    snapshotId: "sample", userId: "fourth"});
                hub.createCollection("admin_audit_logs", {validator: {"after.beta.reason": {$ne: "拒绝重置"}}});
            } else {
                seedOpenApi(hub, time, game, author);
            }
            return;
        }
        if (auth.drafts) {
            // With automatic indexes disabled the identity store verifies this prerequisite at startup.
            if (auth.panelOff) maa.maa_user.createIndex({email:1}, {unique:true});
            seedDrafts(hub, auth.drafts, time);
            return;
        }
        if (auth.recruitment) {
            seedRecruitment(hub, auth, time, game, author);
            return;
        }
        if (auth.operator) {
            seedOperators(hub, auth, time, game, author);
            return;
        }
        if (auth.inventory) {
            seedInventory(hub, auth, time, game, author);
            return;
        }
        if (auth.ledger) {
            seedLedger(hub, time, game, author);
            return;
        }
        if (auth.media) {
            maa.maa_user.insertOne({_id: "agent", userName: "agent", email: "agent@example.com",
                password: auth.hash, status: 1, pwdUpdateTime: time});
            hub.admin_role_bindings.insertOne({_id: author, roles: ["SUPER_ADMIN"],
                grantedAt: time, grantedBy: author, updatedAt: time, updatedBy: author, version: Long(0)});
            hub.sub_accounts.insertOne({_id: "sample", userId: author, accountId: "sample",
                name: "测试", game, createdAt: time, updatedAt: time});
            hub.open_api_token.insertOne({_id: "sample", userId: author, accountId: "sample",
                token: "sha256:" + auth.uploadHash, scope: [20001], createTime: time});
            hub.integration_tokens.insertOne({_id: "analysis", ownerUserId: author, name: "测试",
                tokenHash: auth.reviewHash, scopes: ["feedback:read", "feedback:analysis:write", "diagnostics:read"],
                feedbackAreas: ["UI", "MAAYUAN"], enabled: true, createdAt: time});
            hub.createCollection("admin_audit_logs", {validator: {action: {$ne: "HELP_IMAGE_UPLOADED"}}});
            hub.createCollection("feedback_tickets", {validator: {title: {$ne: "rollback"}}});
            hub.createCollection("feedback_workflow_events", {validator: {note: {$ne: "rollback"}}});
            hub.createCollection("maayuan_diagnostic_receipts", {validator: {_id: {$ne: auth.blocked}}});
            return;
        }
        if (auth.content) {
            seedContent(maa, hub, auth, time);
            return;
        }
        hub.sub_accounts.insertOne({_id: "other", userId: "second", accountId: "other", name: "其他", game,
            createdAt: time, updatedAt: time});
        hub.admin_role_bindings.insertMany([author, "second"].map(_id => ({_id, roles: ["SUPER_ADMIN"],
            grantedAt: time, grantedBy: author, updatedAt: time, updatedBy: author, version: Long(0)})));
        hub.login_session.insertMany(auth.sessions.map(({_id, user, current, expires, previous}) => ({
            _id, user, start: Long(String(previous ?? current)), current: Long(String(current)), expires: new Date(expires),
            ...(previous ? {previous: Long(String(previous)), acknowledged: true} : {})
        })));
        if (auth.matrix) {
            // Distinct legacy String and ObjectId users, missing counters and password timestamp.
            const id = ObjectId("1234567890abcdef12345678");
            maa.maa_user.insertOne({_id:id,userName:"old",email:"old@example.com",status:new Int32(1),password:auth.hash});
            hub.admin_role_bindings.updateOne({_id:author},{$set:{version:new Int32(0)}});
            hub.admin_role_bindings.updateOne({_id:"second"},{$set:{roles:[]},$unset:{version:1}});
            maa.yuanhub_choices.insertOne({_id:"parity:second",revision:Long(0)});
            const schedule = {startDate:"2025-01-01",endDate:"2025-01-02",coinsPerMail:90};
            hub.sub_accounts.insertOne({_id:"sample",userId:author,accountId:"sample",game,name:"sample",
                createdAt:new Date("2024-02-29T00:00:00Z"),updatedAt:time,
                mailboxReserve:{version:Long(1),updatedAt:time,whiteCoinMails:[],whiteCoinSchedule:schedule}});
            hub.inventory_records.insertMany(["2024-12-31T15:59:59.999Z","2024-12-31T16:00:00Z"].map((at,i) => ({
                _id:"snap"+i,recordId:"snap"+i,userId:author,accountId:"sample",recordType:"stock_snapshot",
                entityType:"item",effectiveAt:new Date(at),receivedAt:new Date(at),producer:{platform:"parity"},
                snapshotScope:"listed",entries:[{id:"baijinbi",count:Long(100+i)}]
            })));
            return;
        }
        if (auth.edges) return;
        if (auth.signatures) {
            hub.sub_accounts.insertOne({_id:"sample", userId:author, accountId:"sample", name:"测试",
                game, createdAt:time, updatedAt:time});
            hub.open_api_token.insertOne({_id:"legacy",userId:author,accountId:"sample",token:auth.signatures,
                scope:[20001],createTime:time});
            return;
        }
        if (auth.account) {
            seedAccounts(hub, auth, time);
            return;
        }
        // Reject the audit insert after a role replacement to exercise transaction rollback.
        hub.createCollection("admin_audit_logs", {validator: {action: {$ne: "ROLE_REPLACED"}}});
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
        iconLink: "https://patchwiki.biligame.com/parity/fixture-icon.png",
        iconRevision: "rev", iconBytes: Binary.createFromBase64(process.env.PARITY_ICON, 0)});
    hub.entity_catalog.insertMany(items);
    hub.operator_catalog.insertOne({...common, _id:"char_fixture", operatorId:"char_fixture",
        name:"示例", rarity:4, games:[game], prof:[], subProf:[], discs:[], starStones:[],
        xinzhiLink:"", portraitLink:"https://example.com/blocked.png",
        avatarLink:"https://patchwiki.biligame.com/parity/fixture-avatar.png",
        avatarCrop:{x:-0.5,y:0.25,w:1.5,h:0.75,mask:"192x192",custom:true}});
    hub.operator_catalog.insertMany(resource("operator/operators.json").map(({id, discs, ...rest}) =>
        ({...common, _id: id, operatorId: id, subProf: [], prof: [], starStones: [], ...rest,
            discs: (discs || []).map(({ot_name, desp_aliases, ...disc}) =>
                ({...disc, otName: ot_name, ...(desp_aliases ? {despAliases: desp_aliases} : {})}))})));
}
const draftTables = ["battle_drafts", "battle_panel_drafts", "battle_presets"];
function seedDrafts(hub, payloads, time) {
    const game = "代号鸢";
    hub.admin_role_bindings.insertMany(["parity", "second"].map(_id => ({_id, roles: ["HELP_CENTER_EDITOR"],
        grantedAt: time, grantedBy: "parity", updatedAt: time, updatedBy: "parity", version: Long(0)})));
    hub.sub_accounts.insertMany([["parity","sample"], ["parity","last"], ["second","sample"]].map(
        ([userId,accountId]) => ({_id:userId+"-"+accountId, userId, accountId, name:accountId,
            game, createdAt:time, updatedAt:time})));
    for (const table of draftTables) {
        const preset = table === "battle_presets";
        const field = preset ? "name" : "title";
        hub.createCollection(table, {validator:{[field]:{$ne:"blocked"}}});
        const rows = Array.from({length:preset ? 49 : 99}, (_,slot) => {
            const name = "seed"+slot;
            const stamp = new Date(time.getTime()+slot+1);
            const row = {_id:name, userId:"parity", accountId:"last", game, slot:new Int32(slot),
                revision:Long(1), updatedAt:stamp, [field]:name,
                _class:"com.lhs.share.hub.repository.entity.Battle"+(preset ? "Preset" : "Draft")};
            if (preset) row.membersJson = JSON.stringify(payloads[table]);
            else Object.assign(row, {createdAt:stamp, payloadJson:JSON.stringify({...payloads[table], title:name})});
            return row;
        });
        hub.getCollection(table).insertMany(rows);
    }
}

const recruitmentTables = ["sub_accounts", "recruitment_archives", "recruitment_events", "recruitment_batches",
    "recruitment_requests", "recruitment_sync_pairs", "recruitment_sync_bases", "recruitment_sync_previews",
    "recruitment_sync_receipts", "recruitment_sync_results", "recruitment_sync_batches"];
function seedRecruitment(hub, auth, time, game, userId) {
    hub.admin_role_bindings.insertMany([userId, "second"].map(_id => ({_id, roles: ["SUPER_ADMIN"],
        grantedAt: time, grantedBy: userId, updatedAt: time, updatedBy: userId, version: Long(0)})));
    hub.sub_accounts.insertMany(["sample", "backup"].map(accountId => ({_id: accountId, userId, accountId,
        name: accountId, game, createdAt: time, updatedAt: time, recruitmentFence: Long(0)})));
    const scope = [10001, 10002, 20004, 20001, 20007, 30004, 30005];
    hub.open_api_token.insertMany([
        {_id: "link", userId, accountId: "sample", token: auth.grants.link, scope, createTime: time,
         presetKind: "YUANASSIST", remark: "合成连接", authorizationVersion: Long(1),
         grantedScopes: [...scope, 50003, 50004], grantEvidence: "confirmed-v1"},
        {_id: "limited", userId, accountId: "backup", token: auth.grants.limited, scope: [50001], createTime: time}
    ]);
    hub.recruitment_catalog.insertOne({_id: "pool", game, name: "合成池", enabled: true, revision: Long(1),
        upAgents: [], upStatus: "unknown", updatedAt: time});
    hub.operator_catalog.insertOne({_id: "unit", operatorId: "unit", name: "合成", rarity: 5, games: [game],
        prof: [], subProf: [], discs: [], starStones: [], createdAt: time, catalogVersion: "test"});
}

const openTables = ["sub_accounts","open_api_token","operator_match_connection","open_api_upload_receipts",
    "inventory_current","inventory_records","inventory_revision","operator_current","operator_records",
    "star_loadout_current","star_state_current"];
function seedOpenApi(hub, time, game, userId) {
    // Reach the ownership check even though there is no active campaign.
    hub.admin_role_bindings.insertOne({_id:"second", roles:["HELP_CENTER_EDITOR"],
        grantedAt:time, grantedBy:userId, updatedAt:time, updatedBy:userId, version:Long(0)});
    hub.sub_accounts.insertMany(["upload","stale"].map((accountId,n) => ({
        _id:accountId, userId, accountId, game, name:accountId, createdAt:new Date(+time+n),
        updatedAt:time, recruitmentFence:Long(0)})));
    hub.sub_accounts.insertOne({_id:"other",userId:"second",accountId:"upload",game,name:"other",createdAt:time,updatedAt:time});
    hub.entity_catalog.insertOne({_id:"fixture_x",entityType:"item",entityId:"fixture_x",
        name:"同名",category:"测试",catalogVersion:"test",createdAt:time});
    hub.operator_catalog.insertOne({_id:"unit",operatorId:"unit",name:"合成",rarity:4,games:[game],
        prof:[],subProf:[],discs:[],starStones:[],createdAt:time,catalogVersion:"test"});
    hub.operator_current.insertOne({_id:"stale",userId,accountId:"stale",game,updatedAt:time,
        entries:{unit:{elite:1,level:5,starLevel:1,discs:[],starStones:[]}}});
    for (const accountId of ["upload","stale"]) {
        const owner = {_id:userId+":"+accountId,userId,accountId,revision:Long(1),updatedAt:time};
        hub.star_state_current.insertOne({...owner,generation:Long(1),planTargets:[],loadoutFence:Long(0),
            inventory:[{instanceId:"private-star",kind:"main",name:"测试星",quality:"orange",level:10}],
            experience:{orange:1,purple:0,white:0},bag:{}});
        hub.star_loadout_current.insertOne({...owner,generation:Long(accountId === "stale" ? 0 : 1),
            loadouts:[{operatorId:"unit",slots:{main1:"private-star"}}]});
    }
    hub.createCollection("open_api_upload_receipts");
}
function seedInventory(hub, auth, time, game, userId) {
    hub.admin_role_bindings.insertMany([userId, "second"].map(_id => ({_id, roles: ["SUPER_ADMIN"],
        grantedAt: time, grantedBy: userId, updatedAt: time, updatedBy: userId, version: Long(0)})));
    const accounts = ["sample", "legacy", "blocked", "mail", "late", "linked", "upload", "draw", "bottles"];
    hub.sub_accounts.insertMany(accounts.map(accountId => {
        const row = {_id: accountId, userId, accountId, game, name: accountId, createdAt: time, updatedAt: time,
            recruitmentFence: Long(0)};
        if (accountId === "legacy") row.mailboxReserve = {version: Long(2), updatedAt: time};
        if (accountId === "late") {
            const schedule = {startDate: "2025-02-01", endDate: "2025-02-03", throughDate: "2025-02-01"};
            row.mailboxReserve = {version: Long(1), updatedAt: time, whiteCoinMails: [{count: 0, coinsPerMail: 90}],
                fuChuanMailCount: 0, whiteCoinSchedule: {...schedule, coinsPerMail: 90}, fuChuanSchedule: schedule};
        }
        return row;
    }));
    hub.open_api_token.insertOne({_id: "fixture", userId, accountId: "upload", token: "sha256:" + auth.uploadHash,
        scope: [10001, 10002], createTime: time});
    const items = JSON.parse(require("fs").readFileSync(process.env.PARITY_RESOURCES + "/inventory/items.json", "utf8"));
    items.push(...["fixture_x", "fixture_y", "fixture_z"].map(id => ({id, name: "同名", category: "测试"})));
    hub.entity_catalog.insertMany(items.map(({id, name, category}) => ({_id: id, entityType: "item",
        entityId: id, name, category, catalogVersion: "2025-01-01", createdAt: time})));
    // Abort only after stock + log, claim + import, or consumption + stock have been attempted.
    hub.createCollection("inventory_revision", {validator: {accountId: {$ne: "blocked"}}});
    hub.createCollection("mailbox_reserve_history", {validator: {recordId: {$ne: "yuanhub:mail:1:blocked"}}});
    hub.createCollection("star_completion", {validator: {operationId: {$ne: "blocked"}}});
    hub.createCollection("open_api_upload_receipts", {validator: {$nor: [{_id: auth.blocked, accepted: true}]}});
    const stock = (accountId, entityType, entries) => ({_id: userId + ":" + accountId + ":" + entityType,
        userId, accountId, entityType, entries, updatedAt: time});
    hub.inventory_current.insertMany([
        stock("sample", "agent", {fixture_x: {count: Long(77)}}),
        stock("legacy", "item", {fixture_x: {}, fixture_y: {count: Long(42)}}),
        {...stock("linked", "item", {fixture_x: {count: Long(13)}}), fullBaselineAt: time}
    ]);
    // Inventory-side history only. No operator command or catalog is needed for replay.
    const log = (i, recordId, recordType, n, extra = {}) => ({
        _id: ObjectId(String(i).padStart(24, "0")), userId, accountId: "linked", entityType: "item",
        recordId, recordType, producer: {platform: "fixture"}, effectiveAt: new Date(+time + i),
        receivedAt: new Date(+time + i), stockEffect: "applied", entries: [{id: "fixture_x", count: Long(n)}],
        _class: "com.lhs.share.hub.repository.entity.InventoryRecord", ...extra
    });
    hub.inventory_records.insertMany([
        log(0, "base", "stock_snapshot", 10, {snapshotScope: "full"}),
        log(1, "upgrade:upgrade_one:item", "consumption_delta", 4, {transactionId: "upgrade_one"}),
        log(2, "upgrade:upgrade_one:undo:item", "resource_delta", 4, {transactionId: "upgrade_one"}),
        log(3, "upgrade:upgrade_two:item", "consumption_delta", 3, {transactionId: "upgrade_two"}),
        log(4, "reset:reset_one:item", "resource_delta", 4, {transactionId: "reset_one"}),
        log(5, "gain", "reward_delta", 2),
        log(6, "old", "reward_delta", 7, {accountId: "legacy"})
    ]);
    hub.star_state_current.insertOne({_id: userId + ":bottles", userId, accountId: "bottles", generation: Long(0),
        revision: Long(3), updatedAt: time, inventory: [{instanceId: "sample", kind: "main", name: "测试",
            quality: "orange", level: 10}], planTargets: [{instanceId: "sample", targetLevel: 20}],
        experience: {orange: 1, purple: 0, white: 0}, bag: {}, loadoutFence: Long(0)});
}

const operatorTables = ["sub_accounts", "operator_current", "operator_records", "operator_organization",
    "operator_correction_records", "operator_v3_import_records", "operator_scan_reviews", "operator_milestones",
    "operator_upgrade_transaction", "operator_reset_transactions", "inventory_current", "inventory_records",
    "inventory_revision", "open_api_upload_receipts", "star_state_current", "star_loadout_current",
    "star_recovery_points", "star_completion", "star_inventory_syncs", "star_plan_inheritance_pending",
    "operator_reserve_workspaces", "operator_training_receipts", "operator_panel_contribution",
    "operator_panel_contribution_submission", "hub_media"];

function seedOperators(hub, auth, time, game, userId) {
    hub.admin_role_bindings.insertMany([userId, "second"].map(_id => ({_id,
        roles: [_id === userId ? "SUPER_ADMIN" : "HELP_CENTER_EDITOR"],
        grantedAt: time, grantedBy: userId, updatedAt: time, updatedBy: userId, version: Long(0)})));
    const accounts = ["sample", "legacy", "upload", "train", "scan", "sync", "blocked", "bottles"];
    hub.sub_accounts.insertMany(accounts.map(accountId => ({_id: accountId, userId, accountId, game,
        name: accountId, createdAt: time, updatedAt: time, recruitmentFence: Long(0)})));
    hub.open_api_token.insertMany(Object.entries(auth.grants).map(([accountId, token]) => ({
        _id: accountId === "upload" ? "fixture" : accountId, userId, accountId, token,
        scope: {upload: [20002], train: [20006], scan: [20004], sync: [30003]}[accountId], createTime: time
    })));
    hub.operator_catalog.insertOne({_id: "unit", operatorId: "unit", name: "合成", rarity: 4, games: [game],
        prof: [], subProf: [], discs: [], starStones: [], createdAt: time, catalogVersion: "test"});
    const items = auth.boundaries
        ? ["baijinbi","fuchuan","jiezhuping","jiezheping","jieyangping","bingshucanjuan"]
            .map(id => ({id,name:id,category:"测试"}))
        : JSON.parse(require("fs").readFileSync(process.env.PARITY_RESOURCES + "/inventory/items.json", "utf8"));
    hub.entity_catalog.insertMany(items.map(({id, name, category}) => ({_id: id, entityType: "item",
        entityId: id, name, category, catalogVersion: "test", createdAt: time})));
    hub.operator_current.insertOne({_id: "legacy", userId, accountId: "legacy", game, updatedAt: time,
        entries: {unit: {elite: 1, level: 5, starLevel: 1, discs: [], starStones: []}}});
    hub.operator_reserve_workspaces.insertOne({_id: userId + ":train", userId, accountId: "train",
        gameSnapshot: game, revision: Long(1), updatedAt: time,
        payloadJson: JSON.stringify({plans: [{id: "first", name: "合成"}]})});
    hub.inventory_current.insertMany(["sample", "bottles"].map(accountId => ({
        _id: userId + ":" + accountId + ":item", userId, accountId, entityType: "item", updatedAt: time,
        fullBaselineAt: time, entries: accountId === "sample" ? {bingshucanjuan: {count: Long(500)}} :
            {jiezhuping: {count: Long(11)}}
    })));
    // Fail the receipt or final write after the other mutations in the same transaction.
    for (const [name, validator] of Object.entries({
        operator_organization: {accountId: {$ne: "blocked"}},
        operator_records: {recordId: {$ne: "blocked"}},
        operator_upgrade_transaction: {idempotencyKey: {$ne: "blocked"}},
        operator_reset_transactions: {idempotencyKey: {$ne: "blocked"}},
        operator_v3_import_records: {recordId: {$ne: "blocked"}},
        star_completion: {operationId: {$ne: "blocked"}},
        star_inventory_syncs: {scanId: {$ne: auth.blockedScan}},
        operator_training_receipts: {_id: {$ne: auth.blockedTraining}},
        operator_panel_contribution_submission: {$nor: [{status: "accepted", adoptedIds: "level-2"}]},
        open_api_upload_receipts: {$nor: [{_id: auth.blocked, accepted: true}]}
    })) hub.createCollection(name, {validator});
}

const ledgerTables = ["sub_accounts", "level_catalog", "level_catalog_revisions", "hub_ledger_plan",
    "hub_ledger_purchases", "redeem_codes", "redeem_code_records", "activity_calendar_events",
    "activity_calendar_private_items", "activity_calendar_subscriptions", "achievement_archives",
    "bond_archives", "bond_catalogs", "stronghold_record", "inventory_records"];

function seedLedger(hub, time, game, userId) {
    const audit = {createdAt: time, updatedAt: time, createdBy: userId, updatedBy: userId};
    hub.admin_role_bindings.insertOne({_id: userId, roles: ["SUPER_ADMIN"], grantedAt: time,
        grantedBy: userId, updatedBy: userId, updatedAt: time, version: Long(0)});
    // Let the second user reach ownership checks without granting these editor roles.
    hub.admin_role_bindings.insertOne({_id: "second", roles: ["HELP_CENTER_EDITOR"], grantedAt: time,
        grantedBy: userId, updatedBy: userId, updatedAt: time, version: Long(0)});
    hub.sub_accounts.insertMany(["sample", "blocked", "legacy"].map(accountId => ({
        _id: accountId, userId, accountId, game, name: accountId, createdAt: time, updatedAt: time,
        recruitmentFence: Long(0)
    })));
    // Reject the business write after the account fence, or the history after the level insert.
    hub.createCollection("level_catalog_revisions", {validator: {levelKey: {$ne: "lvl_block"}}});
    for (const name of ["hub_ledger_purchases", "redeem_code_records", "activity_calendar_subscriptions",
        "achievement_archives", "bond_archives", "stronghold_record"]) {
        hub.createCollection(name, {validator: {accountId: {$ne: "blocked"}}});
    }
    hub.level_catalog.insertOne({...audit, _id: "old", levelKey: "lvl_old", game, catOne: "测试",
        catTwo: "", catThree: "", name: "测试旧版", levelId: "old", stageId: "old", revision: Long(3),
        status: "ACTIVE", endTime: new Date("2024-12-31T20:59:59.999Z")});
    hub.hub_ledger_packages.insertOne({_id: "ru:4294967297", game: "ru", contentId: Long("4294967297"),
        quotaBatch: "test", name: "测试", category: "测试", limit: 3, points: 1, draws: 0.125,
        enabled: true, updatedAt: time, version: Long(0)});
    hub.hub_ledger_plan.insertOne({_id: ObjectId("1234567890abcdef12345678"), userId, version: "ru",
        name: "旧方案", createdAt: time, updatedAt: time});
    hub.redeem_codes.insertOne({...audit, _id: "test", game, code: "SAMPLE", rewards: "测试",
        enabled: true, version: Long(3), startAt: new Date("2023-12-31T21:00:00.123Z")});
    hub.activity_calendar_events.insertOne({...audit, _id: "old", game, category: "OTHER", subtype: "OTHER",
        title: "旧活动", startDate: new Date("2023-12-31T16:30:00.000Z"), enabled: true,
        timeZone: "Asia/Shanghai", version: Long(3)});
    const content = {game, categories: [{categoryId: "test", name: "测试"}],
        entries: [{achievementId: "test", game, categoryId: "test", name: "测试", condition: "测试",
            sort: 1, target: Long("1000000000000")}]};
    hub.achievement_catalogs.insertOne({_id: game, revision: Long(1), draft: content,
        published: {version: "test", content, publishedAt: time, publishedBy: userId}});
    const members = ["test-a", "test-b"];
    hub.operator_catalog.insertMany(members.map(operatorId => ({_id: operatorId, operatorId, name: operatorId,
        rarity: 4, games: [game], prof: [], subProf: [], discs: [], starStones: [], catalogVersion: "test", createdAt: time})));
    const entry = {bondId: "bond_00000000000000000000000000000001", game, members, action: "gather",
        weather: "sunny", effect: "positive", status: "active"};
    hub.bond_catalogs.insertOne({_id: game, revision: Long(1), writeFence: Long(7), identities: [entry],
        published: {game, catalogVersion: "test", entries: [entry], publishedAt: time, publishedBy: userId}});
    const legacy = {userId, accountId: "legacy", game, version: Long(4)};
    hub.achievement_archives.insertOne({...legacy, _id: "ach_old", records: [{achievementId: "test",
        status: "completed", completedOn: new Date("2024-02-28T16:00:00Z"), progress: 1.25,
        updatedAt: time, revision: Long(5), source: "manual"}]});
    hub.bond_archives.insertOne({...legacy, _id: "bond_archive:parity:legacy",
        records: [{bondId: entry.bondId, triggered: true, source: "manual", updatedAt: time}]});
    hub.stronghold_record.insertOne({_id: "parity:legacy", userId, accountId: "legacy",
        payloadJson: JSON.stringify({schema_version: 1, levels: {}, active: {}}),
        revision: Long("9007199254740990"), updatedAt: time});
    const snapshot = (id, at, n, accountId = "sample") => ({
        _id: id, recordId: id, userId, accountId, recordType: "stock_snapshot", entityType: "item",
        effectiveAt: new Date(at), receivedAt: new Date(at), producer: {platform: "test"},
        snapshotScope: "listed", entries: [{id: "baijinbi", count: Long(n)}]
    });
    hub.inventory_records.insertMany([
        snapshot("before", "2023-12-31T15:59:59.999Z", "1"), snapshot("start", "2023-12-31T16:00:00Z", "2"),
        snapshot("end", "2024-12-31T15:59:59.999Z", "9007199254740991"),
        snapshot("next", "2024-12-31T16:00:00Z", "0"),
        snapshot("overflow", "2024-02-29T00:00:00Z", "9007199254740992", "legacy")
    ]);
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

const accountTables = ["sub_accounts", "retired_share_codes", "share_revocations",
    "operator_match_connection", "open_api_token", "operator_current", "operator_organization"];
// SubAccountService.delete, in repository order. Two sync children have only pairId.
const cascade = [
    "hub_ledger_plan", "hub_ledger_purchases", "mailbox_reserve_history", "mailbox_deliveries",
    "inventory_current", "inventory_records", "inventory_deleted_records", "inventory_agent_favorites",
    "operator_current", "operator_records", "operator_correction_records", "operator_v3_import_records",
    "operator_scan_reviews", "operator_annotation", "operator_growth_target", "operator_heart_target",
    "operator_upgrade_transaction", "operator_reset_transactions", "star_completion", "star_inventory_syncs",
    "star_plan_inheritance_pending", "inventory_revision", "operator_training_workspace", "operator_reserve_workspaces",
    "operator_training_receipts", "operator_stamina_schedule", "operator_daily_tasks", "operator_milestones",
    "operator_relationships", "operator_planner_import", "stronghold_record", "operator_organization",
    "star_loadout_current", "star_state_current", "star_recovery_points", "recruitment_archives",
    "recruitment_events", "recruitment_batches", "recruitment_requests", "recruitment_sync_bases",
    "recruitment_sync_results", "recruitment_sync_previews", "recruitment_sync_receipts", "recruitment_sync_batches",
    "recruitment_sync_pairs", "activity_calendar_subscriptions", "activity_calendar_private_items",
    "redeem_code_records", "achievement_archives", "bond_archives", "open_api_token", "sub_accounts"
];
function seedAccounts(hub, auth, time) {
    const owner = {userId: "parity", accountId: "shared"};
    const game = "如鸢";
    hub.sub_accounts.insertMany(["parity", "second"].map(userId => ({
        ...owner, userId, _id: "shared-" + userId, name: "双归属", game, createdAt: new Date(+time + 1),
        updatedAt: time, recruitmentFence: Long(0), legacyMarker: "keep"
    })));
    hub.createCollection("retired_share_codes", {validator: {_id: {$ne: auth.blockedDigest}}});
    // One synthetic member is enough to check projection, filtering and tag confirmation.
    hub.operator_catalog.insertOne({_id: "unit", operatorId: "unit", name: "示例", rarity: 4, games: [game],
        prof: [], subProf: [], discs: [], starStones: [], catalogVersion: "fixture", createdAt: time});
    hub.operator_current.insertOne({...owner, _id: "box", game, updatedAt: time,
        entries: {unit: {starLevel: 1, elite: 1, level: 10, discs: [], starStones: [], discLoadouts: []}}});
    hub.operator_organization.insertOne({...owner, _id: "tags", revision: Long(7), updatedAt: time,
        payloadJson: JSON.stringify({tags: [{id: "a", name: "甲", operator_ids: ["unit", "missing", "unit"]},
            {id: "b", name: "A组", operator_ids: ["unit"]}, {id: "c", name: "隐藏", operator_ids: ["missing"]}]})});
}
function seedCascade(hub, auth) {
    if (new Set(cascade).size !== 52) throw Error("cascade table count");
    const owners = [["parity", "blocked"], ["parity", "remove"], ["second", "remove"], ["second", "blocked"]];
    for (const name of cascade) {
        const rows = owners.map(([userId, accountId], slot) => {
            const _id = userId + "-" + accountId;
            const time = new Date(Date.UTC(2025, 1, slot + 1));
            const owner = {_id, userId, accountId};
            if (name === "sub_accounts") return {...owner, name: accountId, game: "如鸢", createdAt: time,
                updatedAt: time, recruitmentFence: Long(5), ...(userId === "parity" ? {shareToken: auth[accountId]} : {})};
            if (name === "open_api_token") return {...owner, token: auth.legacy[slot], scope: [20001], createTime: time};
            // Spring also indexes the embedded original record in a deleted-record backup.
            if (name === "inventory_deleted_records") return {...owner, recordId: _id, deletedAt: time,
                record: {userId, accountId, recordId: _id}};
            if (name === "inventory_agent_favorites") return {...owner, agentId: _id, createdAt: time};
            if (name === "recruitment_sync_pairs") return {...owner, slot, game: "如鸢", connectionId: _id,
                archiveEpoch: _id, localArchiveId: _id, replicaId: _id, bindingEpoch: _id, requestId: _id, requestHash: _id};
            if (["recruitment_sync_bases", "recruitment_sync_results"].includes(name)) return {_id, pairId: _id};
            return {...owner, slot, previewId: _id, marker: {owner: _id, version: Long(2)}};
        });
        try {
            hub.getCollection(name).insertMany(rows);
        } catch (error) {
            throw Error("seed " + name + " " + (error.code || 0));
        }
    }
}

// Capture the original documents before exchanging them. Leave indexes and validators
// in place, never move identities or sessions. The next write consumes the other writer's rows.
function businessState(exchange, accounts = false, deletion = false, selected = null) {
    const collections = selected ?? (accounts ? [...new Set([...accountTables, ...(deletion ? cascade : [])])] :
        ["demo", "hub_post", "hub_user_nav_preferences", "hub_user_today_preferences",
        "notifications", "hub_beta_campaign", "hub_beta_enrollments", "hub_beta_snapshot_entries",
        "changelog_entries", "help_articles", "help_article_revisions", "help_category_catalog",
        "hub_media", "admin_audit_logs"]);
    const states = [{}, {}];
    const sides = ["kt", "rs"].map(side => names(side).map(name => db.getSiblingDB(name)));
    const existing = sides.map(pair => pair.map(database => new Set(database.getCollectionNames())));
    const canonical = rows => EJSON.stringify(rows, {relaxed: false});
    for (const name of collections) {
        const index = ["demo","yuanhub_choices","yuanhub_choice_events","yuanhub_registration"].includes(name) ? 0 : 1;
        const pair = sides.map(dbs => dbs[index].getCollection(name));
        const rows = pair.map(c => c.find().toArray());
        for (const [i, c] of pair.entries()) {
            const check = !accounts || ["sub_accounts", "share_revocations", "operator_match_connection", "open_api_token"].includes(name);
            const indexes = check && existing[i][index].has(name) ? c.getIndexes() : [];
            states[i][name] = {rows: JSON.parse(canonical(rows[i])),
                indexes: indexes.map(({key, ...options}) => ({...options, key: Object.entries(key)}))
                    .sort((a, b) => a.name.localeCompare(b.name))};
        }
        // Even when two writes happen in the same millisecond, read the peer's copy.
        if (!exchange || rows.every(documents => !documents.length)) continue;
        for (const [i, c] of pair.entries()) {
            const incoming = rows[exchange === "sameKt" ? 0 : exchange === "sameRs" ? 1 : 1-i];
            c.deleteMany({});
            if (incoming.length) c.insertMany(incoming);
            if (canonical(c.find().toArray()) !== canonical(incoming)) throw Error("business exchange");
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
// Called only after fixtures.js has reserved or verified all four owned databases.
function seedBoundaries(maa, hub, auth, time, game, userId) {
    seedOperators(hub, auth, time, game, userId);
    hub.sub_accounts.deleteMany({accountId:{$in:["scan","legacy","sync","blocked"]}});
    hub.sub_accounts.insertMany(["last","mail"].map(accountId => ({
        _id:accountId, userId, accountId, game:accountId==="last" ? "代号鸢" : game,
        name:accountId, createdAt:time, updatedAt:time
    })));
    hub.sub_accounts.updateOne({_id:"sample"}, {$set:{
        shareToken:process.env.PARITY_SHARE, shareScopes:["operator","star"]}});
    hub.open_api_token.updateOne({_id:"fixture"}, {$set:{scope:[10001,10002]}});
    hub.sub_accounts.insertOne({_id:"other",userId:"second",accountId:"other",game,name:"other",createdAt:time,updatedAt:time});
    hub.open_api_token.insertOne({_id:"other",userId:"second",accountId:"other",
        token:"sha256:"+auth.otherHash,scope:[20001],createTime:time});
    hub.open_api_token.insertOne({_id:"diag", userId, accountId:"sample",
        token:"sha256:"+auth.uploadHash, scope:[20001], createTime:time});
    hub.entity_catalog.insertMany(["fixture_x","fixture_y"].map(id => ({
        _id:id, entityType:"item", entityId:id, name:"同名", category:"测试", catalogVersion:"test", createdAt:time
    })));
    hub.login_session.insertMany(auth.sessions.map(({_id,user,current,expires}) => ({
        _id,user,start:Long(String(current)),current:Long(String(current)),expires:new Date(expires)
    })));
    maa.maa_user.insertOne({_id:"third",userName:"third",email:"third@example.com",
        password:auth.hash,status:1,pwdUpdateTime:time});
    hub.admin_role_bindings.updateOne({_id:"second"}, {$set:{roles:["CHANGELOG_EDITOR"]}});
    hub.hub_beta_campaign.insertOne({_id:auth.campaign,snapshotStatus:"EMPTY"});
    hub.hub_beta_snapshot_entries.insertOne({_id:"sample",campaignId:auth.campaign,snapshotId:"sample",userId:"second"});
    const audit = {createdAt:time,updatedAt:time,createdBy:userId,updatedBy:userId};
    hub.redeem_codes.insertOne({...audit,_id:"test",game,code:"SAMPLE",rewards:"测试",enabled:true,
        version:Long(3),startAt:new Date("2023-12-31T21:00:00.123Z")});
    hub.activity_calendar_events.insertOne({...audit,_id:"old",game,category:"OTHER",subtype:"OTHER",
        title:"旧活动",startDate:new Date("2023-12-31T16:30:00.000Z"),enabled:true,timeZone:"Asia/Shanghai",version:Long(3)});
    for (const [table, payload] of Object.entries(auth.payloads)) {
        if (!["battle_drafts","battle_panel_drafts"].includes(table)) throw Error("draft table");
        hub.getCollection(table).insertMany(Array.from({length:99}, (_,slot) => {
            const title = "seed"+slot;
            return {_id:title,userId,accountId:"last",game:"代号鸢",slot:new Int32(slot),revision:Long(1),
                updatedAt:time,createdAt:time,title,payloadJson:JSON.stringify({...payload,title}),
                _class:"com.lhs.share.hub.repository.entity.BattleDraft"};
        }));
    }
}

function boundaryState(maa, hub, action) {
    // Only reset this suite's synthetic rows between the two independent scenarios.
    if (action === "boundaryStart" || action === "boundaryReset") {
        const tables = ["sub_accounts","inventory_current","operator_reserve_workspaces","open_api_token",
            "hub_beta_campaign","battle_drafts","battle_panel_drafts","operator_current"];
        if (action === "boundaryStart") {
            for (const table of tables) hub.parity_initial.insertOne({_id:table,rows:hub.getCollection(table).find().toArray()});
        } else {
            for (const table of tables) {
                const rows = hub.parity_initial.findOne({_id:table}).rows;
                hub.getCollection(table).deleteMany({});
                if (rows.length) hub.getCollection(table).insertMany(rows);
            }
            for (const table of ["hub_beta_enrollments","notifications","retired_share_codes","share_revocations",
                "hub_user_nav_preferences","admin_audit_logs","changelog_entries","feedback_tickets","hub_media",
                "maayuan_diagnostic_events","maayuan_diagnostic_receipts","maayuan_diagnostic_storage",
                "maayuan_diagnostic_issues","redeem_code_records","activity_calendar_subscriptions",
                "inventory_records","inventory_revision","star_completion","star_state_current","operator_records",
                "operator_training_receipts","mailbox_reserve_history","open_api_upload_receipts"]) {
                hub.getCollection(table).deleteMany({});
            }
            maa.yuanhub_choices.deleteMany({});
            maa.yuanhub_choice_events.deleteMany({});
            maa.yuanhub_registration.deleteMany({});
            maa.maa_user.deleteMany({userName:"boundlost"});
        }
        hub.help_articles.replaceOne({_id:"guide"}, {_id:"guide",version:Long(1),lastRevision:Long(0),
            working:{title:"旧版",markdown:"初稿",aliases:[],pageKeys:[],sortOrder:0}}, {upsert:true});
        hub.help_article_revisions.deleteMany({articleId:"guide"});
        return true;
    }
    const owner = accountId => ({userId:"parity",accountId});
    const count = (name, query={}) => hub.getCollection(name).countDocuments(query);
    const stock = (a,k) => Number(hub.inventory_current.findOne({...owner(a),entityType:"item"})?.entries?.[k]?.count ?? -1);
    const changes = a => [count("inventory_records",owner(a)),Number(hub.inventory_revision.findOne(owner(a))?.revision ?? -1)];
    const choice = maa.yuanhub_choice_events.findOne({owner:"parity:second"});
    const ticket = hub.feedback_tickets.findOne();
    const stars = hub.star_completion.findOne(owner("bottles"));
    const upload = hub.open_api_upload_receipts.findOne();
    const reserved = hub.open_api_upload_receipts.findOne({accepted:false});
    const training = hub.operator_training_receipts.findOne();
    const event = hub.maayuan_diagnostic_events.findOne(owner("sample"));
    const receipt = hub.maayuan_diagnostic_receipts.findOne();
    const registered = maa.maa_user.findOne({userName:/^bound(lost|race)$/});
    const actor = registered && "parity:"+registered._id.toString();
    return {
        register:[maa.maa_user.countDocuments({userName:/^bound(lost|race)$/}),
            maa.yuanhub_registration.countDocuments({submitted:true,generation:Long(1)}),
            maa.yuanhub_choices.countDocuments({_id:actor,revision:Long(1)}),
            maa.yuanhub_choice_events.countDocuments({owner:actor,action:"register"})],
        choice:[maa.yuanhub_choices.countDocuments({_id:"parity:second",revision:Long(1)}),
            maa.yuanhub_choice_events.countDocuments({owner:"parity:second"}),choice?._id,choice?.requestDigest],
        beta:[count("hub_beta_enrollments"),count("hub_beta_enrollments",{userId:"third",status:"ACTIVE",queueSequence:Long(100)}),
            Number(hub.hub_beta_campaign.findOne()?.grantedCount),count("notifications",{userId:"third"})],
        account:[count("sub_accounts",{userId:"parity",name:"新档案"})],
        share:[count("retired_share_codes"),count("share_revocations",{status:"completed"}),
            count("sub_accounts",{...owner("sample"),shareToken:{$type:"string"}})],
        nav:[count("hub_user_nav_preferences"),Number(hub.hub_user_nav_preferences.findOne()?.version)],
        help:[count("help_articles",{_id:"guide",version:Long(2),"working.title":"修订"}),
            count("help_article_revisions",{articleId:"guide"}),count("admin_audit_logs",{action:"HELP_ARTICLE_SAVED"})],
        approve:[count("changelog_entries",{publishedRevision:{$type:"object"}}),count("admin_audit_logs",{action:"CHANGELOG_PUBLISHED"})],
        attach:[count("feedback_tickets"),ticket ? count("hub_media",{feedbackTicketId:ticket._id.toString()}) : 0],
        diagnosis:[count("maayuan_diagnostic_receipts"),count("maayuan_diagnostic_events"),count("maayuan_diagnostic_issues"),
            event && event._id === receipt?._id ? event._id : null],
        calendar:[count("activity_calendar_subscriptions",owner("sample"))],
        redeem:[count("redeem_code_records",owner("sample"))],
        inventory:[...changes("sample"),stock("sample","fixture_x"),stock("sample","fixture_y")],
        mail:[...changes("mail"),stock("mail","baijinbi"),stock("mail","fuchuan"),
            Number(hub.sub_accounts.findOne(owner("mail"))?.mailboxReserve?.version),
            count("mailbox_reserve_history",{recordId:{$type:"string"}})],
        star:[...changes("bottles"),stock("bottles","jiezhuping"),count("star_completion"),
            !!stars && count("inventory_records",{...owner("bottles"),transactionId:stars._id})===1],
        operator:[count("operator_records",{...owner("sample"),recordId:"first"}),
            Number(hub.operator_current.findOne(owner("sample"))?.entries?.unit?.level)],
        training:[count("operator_training_receipts"),training?._id,training?.runId],
        upload:[...changes("upload"),stock("upload","fixture_x"),count("open_api_upload_receipts"),
            upload?.accepted,upload?._id,upload?.hash],
        team:[count("battle_drafts"),count("battle_drafts",{...owner("last"),slot:99})],
        panel:[count("battle_panel_drafts"),count("battle_panel_drafts",{...owner("last"),slot:99})],
        reserved:[reserved?._id,reserved?.hash,reserved?.accepted],
        revoke:[count("open_api_upload_receipts",{accepted:true}),count("inventory_records",owner("upload")),
            stock("upload","fixture_x")]
    };
}

function main() {
    const present = existing();
    const owned = name => db.getSiblingDB(name).parity_owner.findOne({_id: run}) !== null;
    switch (process.env.PARITY_ACTION) {
        case "list":
            if (!db.runCommand({ping: 1}).ok || own.some(name => present.includes(name))) throw Error("preflight");
            return present.length;
        case "rehearsalList":
            return present.filter(n => /^parity_/.test(n)).length;
        case "benchConnections":
            if (!own.every(owned)) throw Error("ownership");
            return db.serverStatus().connections.current;
        case "rehearsal": {
            if (!own.every(owned)) throw Error("ownership");
            const [maa, hub] = names("kt").map(name => db.getSiblingDB(name));
            const indexes = {};
            for (const database of [maa, hub]) {
                for (const name of database.getCollectionNames().sort()) {
                    for (const index of database.getCollection(name).getIndexes()) {
                        indexes[[database === maa ? "maa" : "hub", name, index.name].join("/")] =
                            EJSON.stringify(index, {relaxed:false});
                    }
                }
            }
            const rows = {};
            for (const table of ["sub_accounts", "hub_user_nav_preferences", "hub_ledger_plan",
                    "inventory_current", "inventory_records", "inventory_revision", "operator_current",
                    "operator_records", "operator_upgrade_transaction", "star_state_current",
                    "recruitment_archives", "recruitment_requests", "battle_drafts", "notifications",
                    "maayuan_diagnostic_receipts", "maayuan_diagnostic_events", "hub_media", "yuanhub_registration"]) {
                const database = table === "yuanhub_registration" ? maa : hub;
                rows[table] = EJSON.serialize(database.getCollection(table).find().sort({_id:1}).toArray(), {relaxed:false});
            }
            return {indexes, rows};
        }
        case "seed":
            if (own.some(name => present.includes(name))) throw Error("collision");
            for (const name of own) db.getSiblingDB(name).parity_owner.insertOne({_id: run});
            for (const side of ["kt", "rs"]) seed(...names(side).map(name => db.getSiblingDB(name)));
            return own;
        case "swapChoices":
            if (!own.every(owned)) throw Error("ownership");
            return businessState(true,false,false,["yuanhub_choices","yuanhub_choice_events"]);
        case "auth":
            if (!own.every(owned)) throw Error("ownership");
            return ["kt", "rs"].map(authState);
        case "matrixIndexes": {
            if (!own.every(owned)) throw Error("ownership");
            const tables = [["maa_user","yuanhub_registration","yuanhub_choices","yuanhub_choice_events"],
                ["login_session","admin_role_bindings","hub_beta_campaign","hub_beta_enrollments","hub_beta_snapshot_entries"]];
            const indexes = {};
            names("kt").forEach((name,i) => {
                const database = db.getSiblingDB(name);
                const present = database.getCollectionNames();
                for (const table of tables[i]) {
                    indexes[table] = present.includes(table) ? database.getCollection(table).getIndexes()
                        .map(({key,...options}) => ({...options,key:Object.entries(key)}))
                        .sort((a,b) => a.name.localeCompare(b.name)) : [];
                }
            });
            return indexes;
        }
        case "swapReceipts":
            if (!own.every(owned)) throw Error("ownership");
            return businessState(true,false,false,["yuanhub_registration","maayuan_diagnostic_receipts"]);
        case "boundaryStart":
        case "boundaryReset":
        case "boundaryState":
            if (!own.every(owned)) throw Error("ownership");
            return ["kt","rs"].map(side => boundaryState(...names(side).map(name => db.getSiblingDB(name)),
                process.env.PARITY_ACTION));
        case "runtime":
            if (!own.every(owned)) throw Error("ownership");
            return ["kt","rs"].map(side => {
                const hub = db.getSiblingDB(names(side)[1]);
                return {
                    revision: Number(hub.hub_beta_campaign.findOne()?.allocationRevision || 0),
                    diagnostics: hub.maayuan_diagnostic_events.distinct("_id").sort(),
                    pending: hub.hub_media.countDocuments({_id:"pending",status:"pending"}),
                    fence: Number(hub.sub_accounts.findOne({_id:"sample"}).recruitmentFence),
                    archives: hub.recruitment_archives.find({}, {_id:0, userId:1, accountId:1,
                        archiveRevision:1, baseline:1}).toArray().map(row => ({...row,
                            archiveRevision:Number(row.archiveRevision), baseline:Number(row.baseline)})),
                    receipts: hub.recruitment_requests.find({}, {_id:0, userId:1, accountId:1,
                        requestId:1, requestHash:1, archiveRevision:1}).sort({archiveRevision:1}).toArray()
                        .map(row => ({...row, archiveRevision:Number(row.archiveRevision)}))
                };
            });
        case "growthBad":
        case "growthActive":
        case "growthSwitch":
        case "growthAudit":
            if (!own.every(owned)) throw Error("ownership");
            return ["kt","rs"].map(side => {
                const hub = db.getSiblingDB(names(side)[1]);
                const action = process.env.PARITY_ACTION;
                if (action === "growthAudit") {
                    return hub.admin_audit_logs.find({action:/^OPERATOR_GROWTH_/}).sort({_id:1}).toArray().map(r => {
                        const keys = Object.keys(r).sort().join(" ");
                        if (keys !== "_class _id action actorUserId occurredAt targetResource" ||
                            r._class !== "com.lhs.share.hub.repository.entity.AdminAuditLog" ||
                            !(r.occurredAt instanceof Date) || !(r._id instanceof ObjectId)) return null;
                        return [r.actorUserId, r.action, r.targetResource];
                    });
                }
                const curve = n => ({plan:[2], level:[[0,0],[n,1]], br:[[0,0]], potential:[[1,1]],
                    star:[[2,3,1000]], alternate:[4]});
                const payload = JSON.stringify({tiers:{4:{base:{sample:[10,20]},curves:[curve(1),curve(2)]}},
                    refs:[{name:"ref", job:"sample", rarity:4, index:1, alternate:false, sparse:false}],
                    extras:{1:[1000,0]}, awake:[0,0]});
                const version = action === "growthBad" ? "bad" : action === "growthActive" ? "test" : "next";
                const sha256 = version === "bad" ? "invalid" : require("crypto").createHash("sha256").update(payload).digest("hex");
                hub.operator_growth_models.insertOne({_id:version, payload, sha256});
                hub.operator_growth_model_states.replaceOne({_id:"active"}, {version}, {upsert:true});
                return version;
            });
        case "sse":
        case "sseRecover":
            if (!own.every(owned)) throw Error("ownership");
            return ["kt","rs"].map(side => {
                const hub = db.getSiblingDB(names(side)[1]);
                const state = EJSON.serialize({
                    accounts: hub.sub_accounts.find({accountId: {$in: ["sample", "backup"]}}).sort({_id: 1}).toArray(),
                    notifications: hub.notifications.find().toArray(),
                    entries: hub.hub_beta_enrollments.find().toArray(),
                    granted: hub.hub_beta_campaign.findOne().grantedCount
                }, {relaxed: false});
                if (process.env.PARITY_ACTION === "sseRecover" &&
                    !hub.runCommand({collMod: "hub_beta_campaign", validator: {}}).ok) throw Error("sse validator");
                return state;
            });
        case "openapi":
        case "rejectUpload":
        case "swapOpenapi": {
            if (!own.every(owned)) throw Error("ownership");
            const action = process.env.PARITY_ACTION;
            for (const side of ["kt","rs"]) {
                const hub = db.getSiblingDB(names(side)[1]);
                const validator = action === "rejectUpload" ? {accepted:false} : {};
                if (!hub.runCommand({collMod:"open_api_upload_receipts",validator}).ok) throw Error("upload validator");
            }
            return businessState(action === "swapOpenapi",false,false,openTables);
        }
        case "beta":
        case "rejectNotification":
        case "swapBeta": {
            if (!own.every(owned)) throw Error("ownership");
            const action = process.env.PARITY_ACTION;
            for (const side of ["kt","rs"]) {
                const hub = db.getSiblingDB(names(side)[1]);
                if (action === "beta") {
                    const at = new Date("2025-01-01T00:00:00Z");
                    hub.hub_beta_campaign.updateOne({snapshotStatus: "EMPTY"}, {$set: {
                        snapshotId:"sample", snapshotStatus:"READY", snapshotLockedAt:at, snapshotAt:at,
                        snapshotCount:Long(1), startsAt:at, reservedUntil:new Date(+at + 72*3600000),
                        accessMode:"BETA", admissionsPaused:false, initialCapacity:100, capacity:100,
                        reservedInitial:25, reservedGrantedCount:25, reservedRemaining:0, releasedCount:0,
                        releasedAt:at, grantedCount:99, nextQueueSequence:Long(99),
                        allocationRevision:Long(0), configVersion:Long(0), updatedAt:at
                    }});
                } else if (hub.getCollectionNames().includes("notifications")) {
                    const validator = action === "rejectNotification" ? {userId: {$ne:"fourth"}} : {};
                    if (!hub.runCommand({collMod:"notifications", validator}).ok) throw Error("notification validator");
                }
            }
            return businessState(action === "swapBeta", false, false, ["hub_beta_campaign",
                "hub_beta_enrollments","hub_beta_snapshot_entries","notifications","admin_audit_logs"]);
        }
        case "drafts":
        case "swapDrafts":
            if (!own.every(owned)) throw Error("ownership");
            return businessState(process.env.PARITY_ACTION === "swapDrafts", false, false, draftTables);
        case "recruitment":
        case "swapRecruitment":
        case "sameKt":
        case "sameRs":
        case "oldRecruitment":
        case "rejectImport":
        case "rejectPreview":
        case "rejectBatch":
        case "rejectResult":
        case "rejectAck":
        case "recoverRecruitment": {
            if (!own.every(owned)) throw Error("ownership");
            const action = process.env.PARITY_ACTION;
            const failures = {rejectImport: "recruitment_requests", rejectPreview: "recruitment_sync_previews",
                rejectBatch: "recruitment_sync_batches", rejectResult: "recruitment_sync_results",
                rejectAck: "recruitment_sync_bases"};
            for (const side of ["kt", "rs"]) {
                const hub = db.getSiblingDB(names(side)[1]);
                if (action === "oldRecruitment") {
                    const result = hub.open_api_token.updateOne({_id: "link", accountId: "sample", userId: "parity"},
                        {$unset: {authorizationVersion: "", grantedScopes: "", grantEvidence: ""}});
                    if (result.modifiedCount !== 1) throw Error("legacy grant");
                    // Old append-only rows had no tombstone or batch action metadata.
                    hub.recruitment_sync_bases.updateMany({}, {$unset: {
                        aliasOnly: "", localTombstone: "", hubTombstone: "", deducted: ""}});
                    hub.recruitment_sync_batches.updateMany({}, {$unset: {
                        "changes.$[].batchIds": "", "changes.$[].actions": ""}});
                }
                const targets = action === "recoverRecruitment" ? Object.values(failures) :
                    failures[action] ? [failures[action]] : [];
                for (const collMod of targets) {
                    const validator = failures[action] ? {_id: {$exists: false}} : {};
                    if (!hub.runCommand({collMod, validator}).ok) throw Error("validator");
                }
            }
            const exchange = ["sameKt","sameRs","swapRecruitment"].includes(action) && action;
            return businessState(exchange, false, false, recruitmentTables);
        }
        case "operatorImages":
        case "itemImages": {
            if (!own.every(owned)) throw Error("ownership");
            return ["kt", "rs"].map(side => {
                const hub = db.getSiblingDB(names(side)[1]);
                if (process.env.PARITY_ACTION === "itemImages") {
                    return hub.entity_catalog.findOne({entityType:"item",entityId:"parity_image"},
                        {_id:0,_class:1,iconLink:1,updatedBy:1});
                }
                return hub.operator_catalog.findOne({operatorId:"char_parity_image"},
                    {_id:0,_class:1,xinzhiLink:1,portraitLink:1,portraitCrop:1,avatarLink:1,avatarCrop:1});
            });
        }
        case "operator":
        case "swapOperator":
            if (!own.every(owned)) throw Error("ownership");
            return businessState(process.env.PARITY_ACTION === "swapOperator", false, false, operatorTables);
        case "inventory":
        case "swapInventory":
            if (!own.every(owned)) throw Error("ownership");
            return businessState(process.env.PARITY_ACTION === "swapInventory", false, false,
                ["sub_accounts", "inventory_current", "inventory_records", "inventory_deleted_records",
                 "inventory_revision", "mailbox_reserve_history", "mailbox_deliveries", "open_api_upload_receipts"]);
        case "ledger":
        case "swapLedger":
            if (!own.every(owned)) throw Error("ownership");
            return businessState(process.env.PARITY_ACTION === "swapLedger", false, false, ledgerTables);
        case "media":
        case "swapMedia":
        case "decimalLog":
        case "fullBudget": {
            if (!own.every(owned)) throw Error("ownership");
            const action = process.env.PARITY_ACTION;
            for (const side of ["kt", "rs"]) {
                const hub = db.getSiblingDB(names(side)[1]);
                if (action === "decimalLog") {
                    const event = hub.maayuan_diagnostic_events.findOne({});
                    const assetId = "med_0000000000000001";
                    const size = Long(25);
                    hub.hub_media.insertOne({_id: assetId, originalName: "sample.log.gz", kind: "FILE",
                        privateStorage: true, ownerUserId: event.userId, diagnosticEventId: event._id,
                        createdAt: event.createdAt, diagnosticExpiresAt: new Date(+event.createdAt + 30 * 86400000),
                        mime: "application/gzip", size, status: "ready", feedbackUpload: false,
                        storagePath: "diagnostic-" + assetId + ".log.gz",
                        _class: "com.lhs.share.hub.repository.entity.MediaAsset"});
                    hub.maayuan_diagnostic_events.updateOne({_id: event._id}, {$set: {
                        "trace.0.score": Decimal128.fromString("0.625"), log: {assetId, size, status: "ready"}
                    }});
                }
                if (action === "fullBudget") {
                    hub.maayuan_diagnostic_storage.updateOne({_id: "images"}, {$set: {bytes: Long("10737418240")}});
                }
            }
            return businessState(action === "swapMedia", false, false, ["hub_media", "feedback_access_grants",
                "feedback_tickets", "feedback_workflow_events", "feedback_agent_reviews", "notifications",
                "admin_audit_logs", "maayuan_diagnostic_storage", "maayuan_diagnostic_events",
                "maayuan_diagnostic_issues", "maayuan_diagnostic_receipts", "integration_tokens"]);
        }
        case "content":
        case "exchange":
            if (!own.every(owned)) throw Error("ownership");
            return businessState(process.env.PARITY_ACTION === "exchange");
        case "account":
        case "swapAccounts":
        case "cascade":
        case "swapCascade":
        case "ambiguous": {
            if (!own.every(owned)) throw Error("ownership");
            const action = process.env.PARITY_ACTION;
            for (const side of ["kt", "rs"]) {
                const hub = db.getSiblingDB(names(side)[1]);
                if (action === "cascade") seedCascade(hub, JSON.parse(process.env.PARITY_AUTH));
                if (action === "ambiguous") {
                    const hex = "1234567890abcdef12345678";
                    const time = new Date("2025-03-01T00:00:00Z");
                    hub.sub_accounts.insertMany(["parity", "second"].map(userId => ({
                        _id: userId === "parity" ? hex : ObjectId(hex), userId, accountId: "ambiguous",
                        name: "歧义", game: "如鸢", dailyZhuyuPreference: "zhuyu", createdAt: time, updatedAt: time
                    })));
                }
            }
            return businessState(action.startsWith("swap"), true, action === "cascade" || action === "swapCascade");
        }
        case "rules":
            if (!own.every(owned)) throw Error("ownership");
            return businessState(false, false, false, ["panel_rule_sets", "operator_panel_rules", "star_panel_rules",
                "hub_media", "feedback_tickets", "feedback_workflow_events", "feedback_agent_reviews",
                "feedback_supports", "notifications"]);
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
