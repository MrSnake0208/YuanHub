// Run only via realdata.py. Keep all documents in the local replica set.
// The sample returned over the private pipe contains only request bindings.
const prefix = process.env.REPLAY_PREFIX;
if (!/^replay_[0-9a-f]{12}_$/.test(prefix) || db.hello().setName !== "rs0") throw Error();
const kinds = ["hub", "maa"], sides = ["kt", "rs"];
const names = sides.flatMap(s => kinds.map(k => s + "_" + k));
const database = suffix => db.getSiblingDB(prefix + suffix);
const existing = () => db.adminCommand({listDatabases: 1, nameOnly: true}).databases
    .map(x => x.name).filter(n => n.startsWith(prefix)).map(n => n.slice(prefix.length)).sort();
const snapshots = names.map(n => "snap_" + n);
const canonical = x => EJSON.stringify(x, {relaxed: false});
const same = (a,b) => canonical(a) === canonical(b);
const action = process.env.REPLAY_ACTION;
const expected = action === "snapshot" ? names : [...names, ...snapshots];
if (!same(existing(), expected.sort())) throw Error();

function inspect(d) {
    const cols = d.getCollectionInfos().sort((a,b) => a.name.localeCompare(b.name));
    const hashes = d.runCommand({dbHash: 1}).collections;
    if (!hashes || Object.keys(hashes).length !== cols.length) throw Error();
    const meta = {};
    for (const {name, options, type} of cols) {
        if (type !== "collection") throw Error();
        const indexes = d[name].getIndexes().sort((a,b) => a.name.localeCompare(b.name));
        meta[name] = {options, indexes, count:d[name].countDocuments({}), hash:hashes[name]};
    }
    return meta;
}

function summary(meta) {
    const rows = Object.values(meta);
    return {collections:rows.length, indexes:rows.reduce((n,r)=>n+r.indexes.length,0),
            documents:rows.reduce((n,r)=>n+r.count,0)};
}

function copy(source, target, meta) {
    for (const [name, {options,indexes}] of Object.entries(meta)) {
        if (Object.keys(options).length) throw Error();
        source[name].aggregate([{$out:{db:target.getName(), coll:name}}]).toArray();
        const extra = indexes.filter(i=>i.name!=="_id_");
        if (extra.length && !target.runCommand({createIndexes:name, indexes:extra}).ok) throw Error();
    }
    if (!same(meta,inspect(target))) throw Error();
}

function snapshot() {
    const result = {};
    for (const kind of kinds) {
        const [a,b] = sides.map(side=>inspect(database(side+"_"+kind)));
        if (!same(a,b)) throw Error();
        for (const [name, meta] of Object.entries(a)) {
            for (const index of meta.indexes) {
                if (index.expireAfterSeconds == null) continue;
                const bound = new Date(Date.now()-1000*index.expireAfterSeconds);
                const query = {[Object.keys(index.key)[0]]:{$lte:bound}};
                if (sides.some(side=>database(side+"_"+kind)[name].countDocuments(query))) throw Error();
            }
        }
        result[kind] = summary(a);
        for (const side of sides) {
            const name = side+"_"+kind;
            copy(database(name), database("snap_"+name), a);
        }
    }
    return result;
}

function restore() {
    const result = {};
    for (const kind of kinds) {
        const [a,b] = sides.map(side=>inspect(database("snap_"+side+"_"+kind)));
        if (!same(a,b)) throw Error();
        for (const side of sides) {
            const name = side+"_"+kind;
            if (!database(name).dropDatabase().ok) throw Error();
            copy(database("snap_"+name),database(name),a);
        }
        result[kind] = summary(a);
    }
    return result;
}

function preflight() {
    for (const kind of kinds) {
        const base = inspect(database("snap_kt_"+kind));
        for (const suffix of ["snap_rs_", "kt_", "rs_"]) {
            if (!same(base,inspect(database(suffix+kind)))) throw Error();
        }
    }
    return true;
}

// dbHash detects changes even if counts and _id sets are equal. In that case
// compare the BSON per id, retaining only counts and known top-level field names.
function difference(left, right) {
    const a = inspect(left), b = inspect(right);
    const result = {before:summary(a), after:summary(b), added:[], removed:[], options:[],
                    indexes:[], changes:{}};
    for (const name of new Set([...Object.keys(a), ...Object.keys(b)])) {
        if (!a[name]) result.added.push(name);
        if (!b[name]) result.removed.push(name);
        if (!same(a[name]?.options||{}, b[name]?.options||{})) result.options.push(name);
        const ix = coll => (coll?.indexes||[]).map(i=>canonical(i));
        const x = ix(a[name]), y = ix(b[name]);
        if (!same(x,y)) result.indexes.push([name,x.filter(i=>!y.includes(i)).length,y.filter(i=>!x.includes(i)).length]);
        if (a[name]?.hash === b[name]?.hash || !(a[name]?.count || b[name]?.count)) continue;
        const ids = new Map(), changed = new Set();
        let inserted=0, modified=0;
        if (a[name]) left[name].find().forEach(row=>ids.set(canonical(row._id),canonical(row)));
        if (b[name]) right[name].find().forEach(row=>{
            const key = canonical(row._id), old = ids.get(key);
            if (!old) inserted++;
            else if (old !== canonical(row)) {
                modified++;
                const before = JSON.parse(old), after = JSON.parse(canonical(row));
                for (const k of new Set([...Object.keys(before),...Object.keys(after)])) {
                    if (!same(before[k],after[k])) changed.add(
                        /^(createdAt|updatedAt|allocationRevision|version|revision|_class|status|generation|game|enabled|sortOrder|scope|expiresAt|publishedAt)$/.test(k) ? k : "*");
                }
            }
            ids.delete(key);
        });
        result.changes[name] = [a[name]?.count||0,b[name]?.count||0,inserted,ids.size,modified,[...changed]];
    }
    return result;
}

function maintenance() {
    const result = {};
    for (const kind of kinds) {
        for (const side of sides) {
            const name = side+"_"+kind;
            result[name] = difference(database("snap_"+name),database(name));
        }
        result[kind] = difference(database("kt_"+kind),database("rs_"+kind));
    }
    // Check the actual constraints and affected rows, not just the index counts.
    const [kt,rs] = sides.map(s=>database(s+"_hub"));
    const legacy = d=>d.sub_accounts.getIndexes().filter(i=>i.unique && same(i.key,{userId:1,name:1}));
    result.legacyUnique = legacy(kt).length===0 && legacy(rs).length===1 &&
        same(legacy(rs),legacy(database("snap_rs_hub")));
    const [left,right] = [kt,rs].map(d=>d.hub_beta_campaign.findOne());
    result.betaRevision = Number(left.allocationRevision)===Number(right.allocationRevision)+1;
    const shadow = database("kt_maa");
    result.emptyShadows = result.maa.indexes.every(([c])=>shadow[c].countDocuments({})===0);
    return result;
}

function cleanup() {
    for (const name of expected) if (!database(name).dropDatabase().ok) throw Error();
    return {remaining:existing().length};
}

const actions = {snapshot, restore, preflight, maintenance, sample, writers, undoFixture, changes, fingerprints, cleanup};
if (!Object.hasOwn(actions, action)) throw Error();
print(JSON.stringify(actions[action]()));

function sample() {
    const h = database("kt_hub"), m = database("kt_maa");
    const id = value => value == null ? undefined : String(value);
    const users = new Set(m.maa_user.find({status:1},{_id:1}).sort({_id:1}).toArray().map(r=>id(r._id)));
    const admins = new Set(h.admin_role_bindings.find({},{_id:1}).toArray().map(r=>id(r._id)));
    const accounts = new Map(), selected = new Map(), strata = {};
    h.sub_accounts.find({}, {userId:1,accountId:1,game:1,shareToken:1}).sort({_id:1}).forEach(a=>{
        if (!accounts.has(a.userId)) accounts.set(a.userId,[]);
        accounts.get(a.userId).push(a);
    });
    // Allocate each user only once. Keep the actual account that qualified.
    function choose(label, limit, candidates) {
        strata[label] = 0;
        for (const {userId:u, accountId:a} of candidates) {
            if (strata[label] === limit) break;
            if (!users.has(u) || selected.has(u)) continue;
            const list = accounts.get(u)||[];
            const account = a ? list.find(x=>x.accountId===a) : list[0];
            if (a && !account) continue;
            selected.set(u,account);
            strata[label]++;
        }
    }
    function ranked(name) {
        return h[name].aggregate([{$group:{_id:{userId:"$userId",accountId:"$accountId"},n:{$sum:1}}},
            {$sort:{n:-1,_id:1}}]).toArray().map(r=>r._id);
    }
    const all = Array.from(accounts.values()).flat();
    const byUser = userId => ({userId});
    choose("admin", 12, Array.from(admins,byUser));
    choose("ledger", 12, ranked("hub_ledger_plan"));
    choose("share", 12, all.filter(x=>x.shareToken));
    choose("draft", 15, ranked("battle_drafts"));
    choose("multiple", 16, all.filter(x=>accounts.get(x.userId).length>1));
    choose("inventory", 30, ranked("inventory_records"));
    const operators = new Set(ranked("operator_current").map(x=>canonical(x)));
    choose("stars", 26, ranked("star_state_current").filter(x=>operators.has(canonical(x))));
    choose("recruitment", 25, ranked("recruitment_events"));
    choose("notifications", 15, ranked("notifications"));
    choose("diagnostics", 10, ranked("maayuan_diagnostic_events"));
    choose("archive", 10, ranked("achievement_archives"));
    choose("empty", 20, Array.from(users).filter(u=>!accounts.has(u)).map(byUser));
    choose("other", 200-selected.size, all);
    if (selected.size!==200) throw Error();

    const now = Date.now(), sessions = [], rows = [];
    const issue = h.maayuan_diagnostic_issues.findOne({}, {latestEventId:1});
    const diagnostic = issue && h.maayuan_diagnostic_events.findOne({_id:issue.latestEventId},{manifestAssetId:1});
    const attachments = new Map(h.feedback_tickets.aggregate([
        {$match:{reporterUserId:{$in:Array.from(selected.keys())}}},
        {$unwind:"$messages"}, {$unwind:"$messages.files"}, {$sort:{_id:1}},
        {$project:{reporterUserId:1,file:"$messages.files._id"}}
    ]).toArray().map(r=>[r.reporterUserId,r]));
    const level = h.level_catalog.findOne({}, {levelKey:1});
    const article = h.help_articles.findOne({}, {_id:1});
    const feedback = h.feedback_tickets.findOne({}, {_id:1});
    for (const [user,account] of selected) {
        const sid = require("crypto").randomUUID();
        const issued = Long(String(now));
        sessions.push({_id:sid,user,start:issued,current:issued,expires:new Date(now+604800000)});
        const owner = {userId:user}, scope = {...owner,accountId:account?.accountId||"absent"};
        const lookup = (table, filter=scope, field="_id") => id(h[table].findOne(filter,{[field]:1})?.[field]);
        const event = lookup("activity_calendar_subscriptions",scope,"eventId") ||
            lookup("activity_calendar_events",{game:account?.game||"absent"});
        const admin = admins.has(user);
        const ticket = attachments.get(user);
        rows.push({user,sid,issued:now,admin,account:account?.accountId,game:account?.game,
            draft:lookup("battle_drafts"),plan:lookup("hub_ledger_plan",owner),
            token:lookup("open_api_token",owner),ticket:id(ticket?._id)||lookup("feedback_tickets",{reporterUserId:user}),
            attachment:id(ticket?.file),
            submission:lookup("operator_panel_contribution_submission",{ownerUserId:user}),
            operator:lookup("operator_milestones",scope,"operatorId")||lookup("operator_annotation",scope,"operatorId"),
            training:lookup("operator_daily_tasks",scope,"planId"),operation:lookup("star_completion",scope,"operationId"),
            event,privateItem:lookup("activity_calendar_private_items"),suggestion:lookup("activity_calendar_suggestions",{submitterId:user}),
            ...(admin ? {issue:id(issue?._id),diagnostic:id(issue?.latestEventId),asset:id(diagnostic?.manifestAssetId),level:level?.levelKey,
                         article:id(article?._id),feedback:id(feedback?._id)} : {})});
    }
    const ids = sessions.map(s=>s._id);
    const stored = sides.map(side=>{
        const collection = database(side+"_hub").login_session;
        collection.insertMany(sessions);
        return collection.find({_id:{$in:ids}}).sort({_id:1}).toArray();
    });
    if (stored[0].length!==sessions.length || !same(...stored)) throw Error();
    return {strata,rows,share:all.find(a=>a.shareToken)?.shareToken, level:level?.levelKey,article:id(article?._id)};
}

// Exclude only the independently checked startup maintenance. Ignore empty index shadows.
function fingerprints() {
    return names.map(name=>{
        const d = database(name);
        const hashes = d.runCommand({dbHash:1}).collections;
        if (!hashes) throw Error();
        return Object.fromEntries(Object.entries(hashes).filter(([k])=>
            k!=="hub_beta_campaign" && d[k].estimatedDocumentCount()>0));
    });
}

// Only the private Python pipe receives bindings and changed BSON. No body is logged.
function writers() {
    const h = database("kt_hub"), m = database("kt_maa"), crypto = require("crypto");
    const active = new Set(h.hub_beta_enrollments.distinct("userId",{status:"ACTIVE"}));
    const users = new Set(m.maa_user.find({status:1},{_id:1}).toArray().map(x=>String(x._id)));
    const byUser = new Map(), selected = new Set(), rows = [], sessions = [];
    const all = h.sub_accounts.find({}, {userId:1,accountId:1,game:1,shareToken:1,
        operatorPanelAutoFill:1,recruitmentFence:1}).sort({_id:1}).toArray();
    for (const a of all) {
        if (!byUser.has(a.userId)) byUser.set(a.userId,[]);
        byUser.get(a.userId).push(a);
    }
    const now = Date.now(), issued = Long(String(now));
    function pick(group, candidates, limit=2, bind=()=>({})) {
        let count = 0;
        for (const c of candidates) {
            const u = c.userId;
            if (!users.has(u) || selected.has(u) || (group!=="admin" && !active.has(u))) continue;
            const list = byUser.get(u)||[];
            const a = list.find(x=>!c.accountId || x.accountId===c.accountId);
            if (!a && group!=="admin") continue;
            const extra = bind(c,a,list);
            if (!extra) continue;
            const sid = crypto.randomUUID();
            selected.add(u);
            sessions.push({_id:sid,user:u,start:issued,current:issued,expires:new Date(now+604800000)});
            rows.push({group,user:u,sid,issued:now,account:a?.accountId,game:a?.game,...extra});
            if (++count===limit) break;
        }
        if (!count) throw Error("missing-stratum-"+group);
    }
    const sorted = (name,query={},fields={})=>h[name].find(query,fields).sort({_id:1}).toArray();
    const ranked = name=>h[name].aggregate([{$group:{_id:{userId:"$userId",accountId:"$accountId"},n:{$sum:1}}},
        {$sort:{n:-1,_id:1}}]).toArray().map(r=>r._id);
    pick("admin",sorted("admin_role_bindings",{roles:"SUPER_ADMIN"}).map(x=>({userId:String(x._id)})),1);
    pick("preferences",sorted("hub_user_nav_preferences",{layoutMode:"desktop"}));
    pick("ledger",sorted("hub_ledger_plan"),2,c=>({plan:String(c._id)}));
    pick("draft",sorted("battle_drafts"),2,c=>({draft:String(c._id)}));
    pick("notifications",sorted("notifications",{readAt:null},{userId:1}),2,c=>({notification:String(c._id)}));
    pick("diagnostics",ranked("maayuan_diagnostic_events"),1);
    pick("share",all.filter(x=>x.shareToken));
    pick("shareNew",all.filter(x=>!x.shareToken));
    pick("account",all.filter(x=>!("operatorPanelAutoFill" in x)),2,(_,a,list)=>list.length<8?{}:null);
    pick("duplicate",all,2,(_,a,list)=>list.length===1?{}:null);
    pick("redeem",all.filter(a=>a.game==="如鸢"));
    pick("inventory",ranked("inventory_records"));
    pick("mailbox",sorted("sub_accounts",{mailboxReserve:{$exists:true}},{userId:1,accountId:1}));
    pick("star",sorted("star_state_current",{"inventory.0":{$exists:true},
        "inventory.0.breakthroughStage":{$exists:false}},{userId:1,accountId:1}),2,
        c=>h.star_plan_inheritance_pending.findOne({userId:c.userId,accountId:c.accountId,resolution:null})?null:{});
    const agents = sorted("operator_catalog",{rarity:5,spOf:null},{operatorId:1,games:1});
    pick("operator",sorted("operator_current",{}, {userId:1,accountId:1,game:1}),2,(c,a)=>{
        if (a.game!==c.game) return null;
        const entries = h.operator_current.findOne({_id:c._id}).entries;
        const unit = agents.find(x=>x.games.includes(a.game) && entries[x.operatorId] &&
            !("levelBreakthroughStage" in entries[x.operatorId]));
        return unit ? {unit:unit.operatorId} : null;
    });
    pick("recruitment",ranked("recruitment_events"),2,(_,a)=>{
        const pool = h.recruitment_catalog.findOne({game:a.game,enabled:true,hidden:{$ne:true}},{_id:1});
        const unit = agents.find(x=>x.games.includes(a.game));
        return pool && unit ? {pool:String(pool._id),unit:unit.operatorId} : null;
    });
    pick("undo",all,1,c=>{
        const q = {userId:c.userId,accountId:c.accountId};
        if (["recruitment_archives","recruitment_events","recruitment_batches","recruitment_sync_batches"]
            .some(n=>h[n].findOne(q,{_id:1}))) return null;
        return {batch:crypto.randomUUID(),event:crypto.randomUUID()};
    });
    const upload = crypto.randomBytes(24).toString("hex");
    const diag = rows.find(r=>r.group==="diagnostics");
    const grant = {_id:crypto.randomUUID(),userId:diag.user,accountId:diag.account,scope:[20001],
        token:"sha256:"+crypto.createHash("sha256").update(upload).digest("hex"),createTime:new Date(now)};
    for (const side of sides) {
        const d = database(side+"_hub");
        seedUndo(d,rows.find(r=>r.group==="undo"),new Date(now-60000));
        d.login_session.insertMany(sessions);
        d.open_api_token.insertOne(grant);
        if (!same(d.open_api_token.findOne({_id:grant._id}),grant) ||
            !same(d.login_session.find({_id:{$in:sessions.map(s=>s._id)}}).sort({_id:1}).toArray(),
                sessions.sort((a,b)=>a._id<b._id?-1:1))) throw Error();
    }
    return {rows,upload};
}

function changes() {
    const out = [];
    const crypto = require("crypto");
    for (const side of sides) {
        const diff = {};
        for (const kind of kinds) {
            const before = database("snap_"+side+"_"+kind), after = database(side+"_"+kind);
            const hashes = d=>d.runCommand({dbHash:1}).collections;
            const a = hashes(before), b = hashes(after);
            for (const name of new Set([...Object.keys(a),...Object.keys(b)])) {
                if (a[name]===b[name]) continue;
                const docs = [], old = new Map();
                // Only retain fingerprints for unchanged documents in large collections.
                const hash = doc=>crypto.createHash("sha256").update(canonical(doc)).digest("hex");
                if (a[name]) before[name].find().forEach(d=>old.set(canonical(d._id),hash(d)));
                if (b[name]) after[name].find().forEach(d=>{
                    const id = canonical(d._id), previous = old.get(id);
                    if (!previous || previous!==hash(d)) {
                        const original = previous ? before[name].findOne({_id:d._id}) : null;
                        docs.push([original, d]);
                    }
                    old.delete(id);
                });
                for (const id of old.keys()) docs.push([before[name].findOne({_id:EJSON.parse(id)}),null]);
                if (docs.length) diff[kind+"."+name] = JSON.parse(canonical(docs));
            }
        }
        out.push(diff);
    }
    return out;
}

// The backup predates sync history. Seed one legacy upload only on an unused archive.
function seedUndo(d,row,at) {
    const {user:userId,account:accountId,game,batch,event} = row;
    const owner = {userId,accountId}, id = userId+":"+accountId;
    const snapshot = {name:"回放",game,catalogPoolId:"fixture",upAgentIds:[],upStatus:"unknown",
        upAgentNames:[],unmappedUpAgentNames:[],upAgents:[],allowCustomUp:false,allowCumulativeChoice:false};
    d.recruitment_archives.insertOne({_id:id,...owner,gameSnapshot:game,archiveRevision:Long(1),
        baseline:Long(0),pools:[{poolId:"fixture",snapshot,progress:Long(0),wishAgentIds:[],
        cumulativeChoiceAgentIds:[]}],temporaryAgents:[],nextEventOrder:Long(2),updatedAt:at});
    d.recruitment_events.insertOne({_id:id+":"+event,...owner,eventId:event,poolId:"fixture",
        poolSnapshot:snapshot,agentSnapshot:{agentId:"fixture",name:"回放",temporary:false,rarity:5},
        pullSpan:Long(8),sortOrder:Long(1),upStatus:"unknown",source:"external",createdAt:at,
        updatedAt:at,importBatchId:batch,importedAt:at,batchCountDeducted:false});
    d.recruitment_sync_batches.insertOne({_id:batch,...owner,game,syncBatchId:batch,connectionId:"fixture",
        requestId:event,requestHash:"0".repeat(64),planHash:"0".repeat(64),committedAt:at,
        undoExpiresAt:new Date(at.getTime()+604800000),beforeRevision:Long(0),afterRevision:Long(1),
        beforeDigest:"0".repeat(64),afterDigest:"fixture",before:Long(0),after:Long(8),
        changes:[{groupId:"fixture",poolId:"fixture",catalogPoolId:"fixture",createdPool:true,
            progress:Long(0),eventIds:[event],selection:"apply",batchIds:[],actions:[]}]});
}

function undoFixture() {
    const value = process.env.REPLAY_DIGEST;
    if (!/^[a-f0-9]{64}$/.test(value)) throw Error();
    for (const side of sides) {
        const c = database(side+"_hub").recruitment_sync_batches;
        const q = {connectionId:"fixture",afterDigest:"fixture",requestHash:"0".repeat(64)};
        if (c.countDocuments(q)!==1 || c.updateOne(q,{$set:{afterDigest:value}}).modifiedCount!==1) throw Error();
    }
    return true;
}
