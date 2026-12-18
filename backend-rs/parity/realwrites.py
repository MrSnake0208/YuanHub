"""Write phase of realdata.py. Private bindings, HTTP bodies and BSON stay in memory."""
from collections import Counter, defaultdict
import json
import re
import time
import uuid
from urllib.parse import quote

from account import digest, instant
from auth import claims, compact, millis, sign
from content import UUID
from isolation import HERE, documents
from ledger import response_label, result
from media import MEDIA, multipart
from recruitment import command
from replay import Confirmed, compare, first_diff, send


def uid():
    return str(uuid.uuid4())


def data(reply):
    body = result(reply)
    return body.get("data", body) if isinstance(body, dict) else body


def both(value):
    return value if isinstance(value, tuple) else (value, value)


# Never print unknown keys, which include user-provided identifiers in maps.
FIELDS = set("""_id _class data id items entries records version revision length status code error
    requestIdentity requestHash userId accountId account_id name game updatedAt createdAt publishedAt
    created_at updated_at readAt effectiveAt receivedAt recordId transactionId storagePath revision
    inventory experience instance_id instanceId inventoryRevision inventory_revision operator_revision
    shareToken shareRevision shareScopes share_code shareViewGrants recruitmentFence state generation
    request_identity recoveryPointId recovery_point_id sourceRecoveryPointId next_cursor
    star_revision operation_id current operator transaction_id preview_token expires_at expiresAt
    payload payloadJson event_id record_id status_code count content_id summary cartItems customPackages
    responseJson beforeDigest afterDigest undoBatchId preview_id undo_batch_id
    discLoadouts targetDiscs status eventCount importBatchId import_batch_id import_id imported_at
    poolId importId archiveRevision archive_revision events pool_snapshot agent_snapshot pools
    planTargets plan_targets reset_id hiddenItems operatorPanelAutoFill mailboxReserve read_at
    document_hash message version items records inventory records total storagePath manifestAssetId
    mediaId media_id diagnosticEventId updatedBy updated_at value accessTime modifiedAt""".split())


def path_only(path):
    return re.sub(r"\.([a-zA-Z_0-9]+)", lambda m: m[0] if m[1] in FIELDS else ".*", path)


class Replay:
    def __init__(self, sample, env, business):
        self.business = business
        self.start = time.time_ns()//1000000
        self.at = instant(self.start - 60000)
        self.ids = [{}, {}]
        self.counts = defaultdict(Counter)
        self.reads = []
        self.deferred = []
        self.rows = sample["rows"]
        self.upload = sample["upload"]
        self.failures = 0
        self.code = ("absent","absent")
        self.duplicates = {}
        self.fences = Counter()
        for n, row in enumerate(self.rows):
            row["n"] = n
            row["jwt"] = sign(env["SHARE_JWT_SECRET"].encode(),
                              claims(row["user"], row["sid"], row["issued"], row["issued"]))

    def bind(self, i, value, pattern, label):
        if not re.fullmatch(pattern, value) or self.ids[i].get(value, label) != label:
            raise ValueError()
        if value not in self.ids[i] and label in self.ids[i].values():
            raise ValueError()
        self.ids[i][value] = label

    def normalize(self, x, i, k=""):
        if isinstance(x, list):
            return [self.normalize(v,i,k) for v in x]
        if isinstance(x, dict):
            if set(x)=={"$date"}:
                t = int(x["$date"]["$numberLong"])
                for offset in ([30*86400000,90*86400000] if k=="diagnosticExpiresAt" else [600000] if k=="expiresAt" else [0]):
                    if self.start <= t-offset <= time.time_ns()//1000000:
                        return {"$date":{"$numberLong":"now+"+str(offset)}}
            return {self.ids[i].get(key,key):self.normalize(v,i,key) for key,v in x.items()}
        if isinstance(x, str):
            if x in self.ids[i]:
                return self.ids[i][x]
            if k=="responseJson":
                return compact(self.normalize(json.loads(x),i)).decode()
            if k in ("requestIdentity","request_identity","recordId","record_id","transactionId",
                     "_id","storagePath","url","download_url"):
                for raw, label in self.ids[i].items():
                    x = x.replace(raw,label)
            if k.endswith("_at") and x.endswith("Z"):
                for seconds in ([60,600] if k=="expires_at" else [0]):
                    if self.start <= millis(x)-seconds*1000 <= time.time_ns()//1000000:
                        return "now+"+str(seconds)
        return x

    def check(self, tag, group, pair, expected=200, known=None, cross=False):
        codes = tuple(map(self.business,pair))
        delta = compare(*pair, [])
        if delta and delta[0]=="bytes" and "non-JSON" not in delta and not pair[0][1].get("etag"):
            values = [result(r) if cross else self.normalize(result(r),i) for i,r in enumerate(pair)]
            field = first_diff(*values)
            delta = [path_only(field)] if field else []
        if isinstance(known, Confirmed):
            category = "b"
        elif codes != (expected,expected) or delta:
            category = "a" if 200 <= codes[0] < 300 and 500 <= codes[1] < 600 else "c"
            self.failures += 1
            print("unexpected",group,tag,category,*map(response_label,pair),delta[:1],flush=True)
        else:
            category = "equal"
        self.counts[group][category] += 1
        return category

    def call(self, tag, method, path, body=None, *, headers=None, expected=200, token=None, raw=False,
             capture=None, phase=None):
        row = self.row
        group = phase or row["group"]
        requests = []
        for p,b,h in zip(both(path),both(body),both(headers)):
            head = {"Authorization":"Bearer "+(token or row["jwt"]), **(h or {})}
            if b is not None and not raw:
                head["Content-Type"] = "application/json"
                b = compact(b)
            requests.append((method,p,head,b))
        pair = [send(port,*req) for port,req in zip(self.ports,requests)]
        codes = tuple(map(self.business,pair))
        values = tuple(map(data,pair))
        known = None
        if tag=="cross-game" and codes==(200,409) and pair[0][1]==pair[1][1] and (
                result(pair[1])==dict(error=dict(code="account_name_conflict",
                                                 message="这个游戏里已有同名账号，请换一个名称"))
                and values[0]["game"]==body["game"] and values[0]["name"]==body["name"]):
            if not re.fullmatch("acc_[0-9a-f]{32}",values[0]["id"]):
                raise ValueError()
            self.duplicates[values[0]["id"]] = (row["user"],body["game"],body["name"])
            known = Confirmed("D12")
        if tag=="duplicate" and group=="own" and codes==(200,200) and pair[0][1]==pair[1][1]:
            kept = [v for v in values[0] if v["id"] not in self.duplicates]
            if len(kept)+1==len(values[0]) and self.normalize(kept,0)==self.normalize(values[1],1):
                known = Confirmed("D12")
        if capture and codes==(200,200):
            for i, obj in enumerate(values):
                for key, pattern in capture.items():
                    value = obj["item"][key] if tag=="publish" else obj.get(key)
                    if value:
                        self.bind(i,value,pattern,f"@{row['n']}-{tag}-{key}")
        if codes==(200,200) and tag in ("synced","records","events","batches","diagnostic"):
            # Their generated references are bound by the next stage or the stored receipt.
            self.deferred.append((tag,group,pair))
        else:
            self.check(tag,group,pair,expected,known)
        if phase=="own" or tag in ("duplicate","append-retry","debit-retry"):
            self.reads.append((tag,requests,pair))
        if codes != (expected,expected) and not known:
            raise Rejected()
        return values

    def run(self, ports):
        self.ports = ports
        for row in sorted(self.rows,key=lambda r:r["group"]=="duplicate"):
            self.row = row
            self.a = row.get("account")
            self.q = "?account_id="+quote(self.a or "",safe="")
            self.game = row.get("game")
            try:
                self.scenario(row["group"])
            except (Rejected, AttributeError, KeyError, IndexError, TypeError, ValueError, StopIteration) as error:
                import traceback
                self.failures += 1
                print("incomplete",row["group"],type(error).__name__,
                      [f.lineno for f in traceback.extract_tb(error.__traceback__)],flush=True)
        print("writes complete",len(self.reads),"readbacks per side",flush=True)

    def read(self, tag, path):
        return self.call(tag,"GET",path,phase="own")

    def cross(self, ports):
        for tag, requests, pair in self.reads:
            for i,port in enumerate(ports):
                other = send(port,*requests[i])
                replies = [pair[i],other] if not i else [other,pair[i]]
                self.check(tag,("kt-rs","rs-kt")[i],replies,cross=True)

    def get(self, path):
        return self.call("prepare","GET",path,phase="prepare")[0]

    def scenario(self, group):
        r, q, game = self.row, self.q, self.game
        accounts = "/v1/accounts"
        if group=="admin":
            code = self.call("publish","POST","/v1/admin/redeem-codes",
                             dict(game="如鸢",code="REPLAY56",enabled=True,rewards="回放"),
                             capture={"id":"rc_"+UUID})
            self.code = tuple(x["item"]["id"] for x in code)
        elif group=="account":
            self.call("profile","POST","/user/update/info",dict(user_name="回放档案"+str(r["n"])))
            self.read("profile","/user/info?userId="+quote(r["user"],safe=""))
            self.call("legacy","PATCH",accounts+"/"+self.a,dict(operator_panel_auto_fill=False))
            created = self.call("create","POST",accounts,dict(name="回放",game=game),capture={"id":r"acc_[a-f0-9]{32}"})
            path = tuple(accounts+"/"+v["id"] for v in created)
            self.call("rename","PATCH",path,dict(name="回放二"))
            self.call("delete","DELETE",path)
            self.read("account",accounts)
        elif group=="duplicate":
            self.call("original","POST",accounts,dict(name="回放同名",game=game),capture={"id":r"acc_[a-f0-9]{32}"})
            self.call("same-game","POST",accounts,dict(name="回放同名",game=game),expected=409)
            self.call("cross-game","POST",accounts,dict(name="回放同名",game="如鸢" if game=="代号鸢" else "代号鸢"))
            self.read("duplicate",accounts)
        elif group=="preferences":
            path = "/v1/nav/preferences/desktop"
            version = self.get(path)["version"]
            self.call("save","PUT",path,dict(schema_version=1,expected_version=version,hidden_items=["star","operator"]))
            self.read("preferences",path)
        elif group=="ledger":
            path = "/hub/ledger/plan/"+r["plan"]
            self.call("edit","PUT",path,dict(name="回放",account_id=self.a,initial_points=7,
                                             version="ru" if game=="如鸢" else "daihao"))
            self.read("plan",path)
            self.read("plans","/hub/ledger/plan"+q)
        elif group=="draft":
            path = "/v1/battle-drafts/"+r["draft"]+q
            old = self.get(path)
            self.call("save","PUT",path,dict(revision=old["revision"],draft=dict(old["draft"],title="回放")))
            self.read("draft",path)
            self.read("drafts","/v1/battle-drafts"+q)
        elif group=="notifications":
            path = "/v1/notifications"
            self.call("read","PATCH",path+"/"+r["notification"]+"/read")
            self.read("notifications",path)
            self.read("unread",path+"/unread-count")
        elif group=="redeem":
            path = tuple("/v1/redeem-codes/"+v+"/redemption"+q for v in self.code)
            self.call("redeem","PUT",path)
            self.read("redeem","/v1/redeem-codes"+q+"&game="+game)
        elif group=="mailbox":
            path = "/v1/inventory/mailbox-reserve"
            version = self.call("sync","POST",path+"/sync"+q)[0]["version"]
            saved = self.call("reserve","PUT",path+q,dict(expected_version=version,
                white_coin_mails=[dict(count=3,coins_per_mail=100)],fu_chuan_mail_count=2,
                white_coin_schedule=None,fu_chuan_schedule=None))[0]
            self.call("claim","POST",path+"/claim"+q,dict(expected_version=saved["version"],operation_id=uid(),
                selection=dict(white_coin_mail_counts=[1],fu_chuan_mail_count=1)))
            self.read("reserve",path+q)
            self.stock_reads()
        elif group in ("share","shareNew"):
            path = "/v1/accounts/share/v2"+q
            version = self.get(path)["version"]
            if group=="share":
                self.call("revoke","DELETE",path,headers={"If-Match":version})
            else:
                self.call("enable","PATCH",path,dict(scope="operator",enabled=True,acknowledged=True),
                          headers={"If-Match":version},capture={"share_code":UUID,"version":r'"[A-Za-z0-9_-]{43}\.[A-Za-z0-9_-]{43}"'})
            self.read("settings",path)
        elif group=="diagnostics":
            packet = json.loads((HERE/"diagnostics.json").read_text())["manifest"]
            packet.update(event_id=uid(),run_id=uid(),images=[],occurred_at=self.at)
            parts = [r["user"].encode(), self.a.encode(), b"multipart", compact(packet)]
            self.receipt = (packet["event_id"], digest(b"".join(len(x).to_bytes(8,"big")+x for x in parts)))
            payload = multipart([("manifest","manifest.json","application/json",compact(packet))])
            for tag in ("accepted","duplicate"):
                reply = self.call(tag,"POST","/open-api/maayuan/diagnostics",payload,raw=True,token=self.upload,
                                  headers={"Content-Type":"multipart/form-data; boundary=parity"})
                if any(x["status"]!=tag for x in reply):
                    raise ValueError()
            self.row = next(x for x in self.rows if x["group"]=="admin")
            self.read("diagnostic","/v1/admin/maayuan-diagnostics/events/"+packet["event_id"])
        elif group=="inventory":
            self.stock(dict(baijinbi=333),reward=True)
            self.stock_reads()
        elif group=="operator":
            self.operator()
        elif group=="star":
            self.star()
        elif group=="undo":
            self.undo()
        elif group=="recruitment":
            self.recruitment()
        else:
            raise ValueError()

    def stock_reads(self):
        self.read("inventory","/v1/inventory/current"+self.q)
        self.read("records","/v1/inventory/records"+self.q+"&details=true&include_total=true")

    def stock(self, items, reward=False):
        record = dict(account_id=self.a,record_id=uid(),record_type="stock_snapshot",snapshot_scope="listed",
                      effective_at=self.at,entity_type="item",entries=[dict(id=k,count=n) for k,n in items.items()])
        doc = dict(format="myshare-inventory-exchange",version=2,exported_at=self.at,
                   producer=dict(platform="yuanhub"),records=[record])
        path = "/v1/inventory/import"
        self.call("listed","POST",path,doc)
        if reward:
            doc["records"] = [dict(account_id=self.a,record_id=uid(),record_type="reward_delta",
                effective_at=instant(self.start+offset),entity_type="item",entries=[dict(id="baijinbi",count=7)])
                for offset in (-90000,-30000)]
            for tag in ("reward","retry"):
                replies = self.call(tag,"POST",path,doc)
                if any(x["duplicates"]!=(2 if tag=="retry" else 0) or
                       (tag=="reward" and x["history_only"]!=1) for x in replies):
                    raise ValueError()

    def operator(self):
        unit = self.row["unit"]
        base = dict(account_id=self.a,game=self.game,operator_id=unit)
        self.stock(dict(bingshucanjuan=500))
        path = "/v1/operator/"
        doc = dict(format="myshare-operator-exchange",version=2,exported_at=self.at,producer=dict(platform="yuanhub"),
            records=[dict(account_id=self.a,game=self.game,record_id=uid(),record_type="operator_snapshot",
                          effective_at=self.at,snapshot_scope="listed",entries=[dict(id=unit,elite=1,starLevel=1,level=5)])])
        self.call("import","POST",path+"import",doc)
        self.fences[self.row["user"],self.a] += 1
        current = self.get(path+"current"+self.q)
        entry = next(x for x in current if x["game"]==self.game)["entries"][unit]
        upgrade = dict(base,dimension="level",target=7,expected_operator_revision=entry["revision"])
        preview = self.call("upgrade-preview","POST",path+"upgrades/preview",upgrade,
                            capture={"preview_token":"upgrade_preview_[0-9a-f]{32}"})
        if not all(x["available"] for x in preview):
            raise ValueError()
        self.call("upgrade","POST",path+"upgrades/execute",
                  tuple(dict(upgrade,preview_token=p["preview_token"],expected_inventory_revision=p["inventory_revision"])
                        for p in preview),headers={"Idempotency-Key":uid()},capture={"transaction_id":"upgrade_[0-9a-f]{32}"})
        self.fences[self.row["user"],self.a] += 1
        reset = self.call("reset-preview","POST",path+"resets/preview",base,capture={"preview_token":"reset_preview_"+UUID})
        if any(x["blockers"] for x in reset):
            raise ValueError()
        self.call("reset","POST",path+"resets/execute",
                  tuple(dict(account_id=self.a,game=self.game,preview_token=p["preview_token"],confirmed_game_preview=True)
                        for p in reset),headers={"Idempotency-Key":uid()},capture={"id":"reset_[0-9]{13}_"+UUID})
        self.read("operator",path+"current"+self.q)
        self.read("resets",path+"resets"+self.q+"&game="+self.game+"&operator_id="+unit)
        self.stock_reads()

    def star(self):
        self.stock(dict(jiezhuping=11))
        path = "/v1/star-state/"
        state = self.get(path+"current"+self.q)
        commands = json.loads((HERE/"operator.json").read_text())["commands"]
        doc = dict(commands["sync"],scan_id=uid(),experience=dict(orange=1,purple=0,white=0))
        self.call("sync","POST","/v1/star/inventory-sync"+self.q,dict(document=doc,game=self.game,
                  source_format="local-ocr",expected_generation=state["generation"],expected_revision=state["revision"]),
                  capture={"recovery_point_id":UUID})
        # The sync generates a fresh instance, used again in the target and the receipt identity.
        states = self.call("synced","GET",path+"current"+self.q,phase="prepare")
        targets = []
        for i,s in enumerate(states):
            stone = s["inventory"][0]
            key = stone["instance_id"]
            self.bind(i,key,UUID,"@stone-"+str(self.row["n"]))
            targets.append(dict(expected_generation=s["generation"],expected_revision=s["revision"],
                                inventory=[dict(stone,breakthrough_stage=1)],plan_targets={key:20},
                                experience=doc["experience"],bag={}))
        self.call("targets","PATCH",path+"current"+self.q,tuple(targets))
        ctx = self.call("context","GET",path+"completion-context"+self.q,phase="prepare")
        op = uid()
        payload = tuple(dict(commands["consume"],account_id=self.a,game=self.game,operation_id=op,
            expected_generation=x["state"]["generation"],expected_star_revision=x["state"]["revision"],
            expected_inventory_revision=x["inventory_revision"],stars=[dict(commands["consume"]["stars"][1],
                instance_id=x["state"]["inventory"][0]["instance_id"])]) for x in ctx)
        for tag in ("debit","debit-retry"):
            replies = self.call(tag,"POST",path+"completions",payload)
            if any(x["bottle_balances"]["jiezhuping"]!=1 for x in replies):
                raise ValueError()
        self.read("completion",path+"completions/"+op+self.q)
        self.read("stars",path+"current"+self.q)
        self.read("points",path+"recovery-points"+self.q)
        self.stock_reads()

    def undo(self):
        path = "/v1/recruitment/"
        batch = self.row["batch"]
        def exports():
            docs = self.call("export","GET",path+"export"+self.q,phase="prepare")
            return tuple(digest(compact(dict(d,exported_at=instant(0)))) for d in docs)
        initial = exports()
        if initial[0]!=initial[1] or not self.seed_digest(initial[0]):
            raise ValueError()
        body = dict(protocol="yuanhub.recruitment.sync.v1",account_id=self.a,game=self.game,
                    request_id=uid(),sync_batch_id=batch,expected_hub_revision=1)
        previews = self.call("undo-preview","POST",path+"sync/undo/preview",body,capture={"preview_id":UUID})
        key = uid()
        commits = tuple(dict(body,request_id=key,preview_id=p["preview_id"],plan_hash=p["plan_hash"]) for p in previews)
        for i,b in enumerate(commits):
            self.bind(i,digest(compact(b)),"[a-f0-9]{64}","@undo-request")
        result = self.call("undo","POST",path+"sync/undo/commit",commits,capture={"undo_batch_id":UUID})
        if any(x["status"]!="UNDONE" or x["hub_revision"]!=2 for x in result):
            raise ValueError()
        for i,h in enumerate(exports()):
            self.bind(i,h,"[a-f0-9]{64}","@undo-digest")
        batches = self.read("sync-batches",path+"sync/batches"+self.q)
        if any(x["items"][0]["status"]!="undone" for x in batches):
            raise ValueError()
        self.read("undo-archive",path+"archive"+self.q)

    def recruitment(self):
        path = "/v1/recruitment/"
        batch, event, pool = uid(), uid(), self.row["pool"]
        doc = dict(schema="yuanhub.recruitment.import.v1",game=self.game,
                   events=[dict(event_id=event,catalog_pool_id=pool,agent_id=self.row["unit"],
                                pull_span=8,batch_id=batch,note=None)],
                   batches=[dict(batch_id=batch,catalog_pool_id=pool,total_pull_count=10)])
        body = dict(account_id=self.a,document=doc,options=dict(state_strategy="keep_current",confirm_count_change=True))
        preview = self.call("append-preview","POST",path+"import/preview",body,
                            capture={"preview_token":"recruitment_preview_"+UUID})
        request = uid()
        commits = tuple(dict(body,preview_token=p["preview_token"],document_hash=p["document_hash"],
                             expected_revision=p["target_revision"],request_id=request) for p in preview)
        for i,b in enumerate(commits):
            if digest(command(doc))!=b["document_hash"]:
                raise ValueError()
            self.bind(i,digest(command(["recruitment_import",b])),"[a-f0-9]{64}","@request-"+str(self.row["n"]))
        for tag in ("append","append-retry"):
            replies = self.call(tag,"POST",path+"import/commit",commits)
            if any(x["event_ids"]!=[event] for x in replies):
                raise ValueError()
        rev = replies[0]["archive_revision"]
        for operation in ("batch_delete","batch_restore"):
            details = dict(batch_id=batch)
            if operation=="batch_delete":
                details["confirm_total_pull_count"] = 10
            rev = self.call(operation,"POST",path+"commands",dict(account_id=self.a,expected_revision=rev,
                            request_id=uid(),operation=operation,data=details))[0]["archive_revision"]
        for route in ("archive","events","batches"):
            self.read(route,path+route+self.q)

class Rejected(Exception):
    pass


def compare_storage(run, changes):
    grouped = defaultdict(lambda:[[],[]])
    counts = Counter()
    totals = Counter()
    for i,diff in enumerate(changes):
        for name, docs in diff.items():
            table = name.split(".")[1]
            for old,new in docs:
                row = new or old
                owner = row.get("userId",row.get("ownerUserId"))
                if table=="maa_user":
                    owner = str(row["_id"].get("$oid")) if isinstance(row["_id"],dict) else row["_id"]
                if table=="login_session":
                    owner = row["user"]
                grouped[name,owner][i].append((old,new))
                if table=="sub_accounts" and row.get("accountId") in run.duplicates:
                    continue
                if old or not new:
                    continue
                for field,pattern in {"importBatchId":"import_"+UUID,"manifestAssetId":MEDIA}.items():
                    if field in row and not (field=="importBatchId" and row[field]==run.undo_batch):
                        run.bind(i,row[field],pattern,"@"+field+str(owner))
                for collection,pattern in {"star_completion":"star_completion_"+UUID,
                                           "redeem_code_records":"rcr_"+UUID}.items():
                    if table==collection:
                        run.bind(i,row["_id"],pattern,"@"+collection+str(owner))
    for (name,owner),sides in grouped.items():
        table = name.split(".")[1]
        category = "equal"
        values = []
        for i,docs in enumerate(sides):
            rows = []
            for old,new in docs:
                if not i:
                    totals[table] += 1
                if table=="hub_beta_campaign" and not i and old and new and (
                        int(new["allocationRevision"]["$numberLong"])==int(old["allocationRevision"]["$numberLong"])+1
                        and dict(old,updatedAt=new["updatedAt"],allocationRevision=new["allocationRevision"])==new):
                    category = "D83"
                    continue
                if table=="sub_accounts" and not i and not old and new["accountId"] in run.duplicates:
                    if run.duplicates[new["accountId"]] != (new["userId"],new["game"],new["name"]):
                        raise ValueError()
                    category = "D12"
                    continue
                if table=="sub_accounts" and i and old and new and (owner,new["accountId"]) in run.fences:
                    field, = new["recruitmentFence"]
                    n = int(new["recruitmentFence"][field])-run.fences[owner,new["accountId"]]
                    if n!=int(next(iter(old.get("recruitmentFence",{"$numberInt":"0"}).values())))+1:
                        raise ValueError()
                    new = dict(new,recruitmentFence={field:str(n)})
                    category = "D48/D49"
                if (table=="notifications" and not i and old and new and "eventCount" not in old
                        and "events" not in old and new==dict(old,readAt=new["readAt"],
                        eventCount={"$numberInt":"1"},events=[])):
                    new = dict(old,readAt=new["readAt"])
                    category = "D09"
                if (table=="maayuan_diagnostic_receipts" and i and not old and new
                        and (new["_id"],new.get("requestHash"))==run.receipt):
                    new = dict(new)
                    del new["requestHash"]
                    category = "D84"
                if new and not old and isinstance(new["_id"],dict) and set(new["_id"])=={"$oid"}:
                    new = dict(new,_id={"$oid":"new"})
                rows.append([run.normalize(old,i),run.normalize(new,i)])
            values.append(sorted(rows,key=lambda r:json.dumps(r,sort_keys=True)))
        delta = first_diff(*values)
        if delta:
            category = "c"
            run.failures += 1
            print("storage",name,list(map(len,sides)),path_only(delta),flush=True)
        counts[category] += 1
    print("storage groups",counts,"documents",totals,flush=True)


def exercise(root, prefix, commands, env, services, mongo, business):
    env.update(TZ="Asia/Shanghai",
               YUANHUB_FEATURE_DATA_SYNC="true",YUANHUB_FEATURE_SYNC_DOWNLOAD="true")
    for side in ("kt","rs"):
        work = root/side
        work.mkdir()
        env["YUANHUB_DOCUMENTS_SHA256"] = documents(work)
    with services(root,prefix,commands,env) as (ports,caches,_):
        maintenance = mongo(root,prefix,"maintenance")
        if not maintenance["legacyUnique"] or not maintenance["betaRevision"]:
            raise ValueError()
        sample = mongo(root,prefix,"writers")
        print("strata",Counter(r["group"] for r in sample["rows"]),flush=True)
        run = Replay(sample,env,business)
        run.seed_digest = lambda value: mongo(root,prefix,"undoFixture",value)
        run.undo_batch = next(r["batch"] for r in run.rows if r["group"]=="undo")
        diag = next(r for r in run.rows if r["group"]=="diagnostics")
        for cache in caches:
            cache.diagnostic = diag["user"].encode(),diag["account"].encode()
        run.run(ports)
    compare_storage(run,mongo(root,prefix,"changes"))
    for args in run.deferred:
        run.check(*args)
    before = mongo(root,prefix,"fingerprints")
    with services(root,prefix,commands[::-1],env) as (ports,caches,_):
        for cache in caches:
            cache.diagnostic = diag["user"].encode(),diag["account"].encode()
        run.cross(ports)
    after = mongo(root,prefix,"fingerprints")
    changed = sum(a.get(n)!=b.get(n) for a,b in zip(before,after) for n in a.keys()|b.keys())
    print("cross changed collections",changed,flush=True)
    run.failures += changed
    print("all",dict(run.counts),"failures",run.failures,flush=True)
    return int(bool(run.failures))
