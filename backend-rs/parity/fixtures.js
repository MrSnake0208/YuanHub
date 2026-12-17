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
    maa.maa_user.insertOne({_id: author, userName: author, email: contact, password: "!", status: 1, pwdUpdateTime: time});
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
function snapshot(name) {
    const database = db.getSiblingDB(name);
    return Object.fromEntries(database.getCollectionNames().sort().filter(c => c !== "parity_owner").map(c =>
        [c, EJSON.stringify(database.getCollection(c).find().sort({_id: 1}).toArray(), {relaxed: false})]));
}
function main() {
    const present = existing();
    const owned = name => db.getSiblingDB(name).parity_owner.findOne({_id: run}) !== null;
    switch (process.env.PARITY_ACTION) {
        case "list":
            if (!db.runCommand({ping: 1}).ok || own.some(name => present.includes(name))) throw Error("preflight");
            return present;
        case "seed":
            if (own.some(name => present.includes(name))) throw Error("collision");
            for (const name of own) db.getSiblingDB(name).parity_owner.insertOne({_id: run});
            for (const side of ["kt", "rs"]) seed(...names(side).map(name => db.getSiblingDB(name)));
            return own;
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
