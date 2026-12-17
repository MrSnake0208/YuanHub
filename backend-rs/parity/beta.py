"""T2. Contenders are compared by committed queue position, independent of thread order."""
import re

from auth import compact, millis
from content import UUID
from ledger import outcome, result
from replay import send
from transactions import Transactions, parallel


class Beta(Transactions):
    tables = dict(campaign="hub_beta_campaign", entries="hub_beta_enrollments",
                  snapshot="hub_beta_snapshot_entries", notices="notifications", audit="admin_audit_logs")

    def __init__(self,auth,env,suite):
        super().__init__(auth,env,suite)
        self.campaign = "yuanhub-beta-local-parity"
        env.update(YUANHUB_BETA_LOCAL_TEST="true",YUANHUB_BETA_CAMPAIGN_ID=self.campaign)
        auth.fixture.update(beta=self.campaign)
        self.queue = ""
        self.base = 99

    def request(self,i,route,user,patch=None):
        method,path = self.routes[route]
        headers = {"Authorization":"Bearer "+self.auth.tokens[i][user]["token"]}
        body = None
        if route == "join":
            body = dict(campaign_id=self.campaign,rules_version="v1",accepted_terms=True,
                        accept_waitlist=True,intent_tags=[])
        elif method == "PUT":
            body = dict(reason="调整名额")
        if body:
            headers["Content-Type"] = "application/json"
            body.update(patch or {})
        return send(self.ports[i],method,path,headers,compact(body) if body else None)

    def commands(self,i,events):
        # A different user can win on each side. Only align that exact user segment.
        commands = []
        for cmd,key,ttl in super().commands(i,events):
            for role,user in self.values[i].items():
                key = key.replace(b"access-limit:user:"+user.encode()+b":",
                                  b"access-limit:user:"+role.encode()+b":")
            commands.append((cmd,key,ttl))
        return sorted(commands)

    def write(self,i,step):
        if "race" in step:
            a,b = step["race"]
            return parallel(lambda:self.request(i,"join",a),lambda:self.request(i,"join",b))
        actor = step.get("as","parity")
        return [self.request(i,step["route"],self.values[i].get(actor,actor),step.get("body"))]

    def check(self,i,step,replies,before,state,delta):
        ids = self.ids[i]
        campaign = state[self.tables["campaign"]]["rows"][0]
        old = before[self.tables["campaign"]]["rows"][0]
        entries = sorted(state[self.tables["entries"]]["rows"],key=lambda r:int(r["queueSequence"]["$numberLong"]))
        if "race" in step:
            users = [e["userId"] for e in entries]
            if sorted(users) != sorted(step["race"]):
                raise RuntimeError("missing last-slot contender")
            self.values[i].update(winner=users[0],waiter=users[1])
            ids.update({users[0]:"winner",users[1]:"waiter"})
            if users != step["race"]:
                replies.reverse()
            if [(result(r).get("data") or {}).get("enrollment_status") for r in replies] != ["ACTIVE","WAITING"]:
                delta.append("last-slot responses")
        self.queue = step.get("queue",self.queue)
        statuses = dict(ACTIVE="A",WAITING="W",WITHDRAWN="X")
        actual = " ".join(e["queueSequence"]["$numberLong"]+":"+statuses[e["status"]] for e in entries)
        if actual != self.queue:
            delta.append("queue sequence/status")
        previous = {e["userId"]:e for e in before[self.tables["entries"]]["rows"]}
        for e in entries:
            user = e["userId"]
            if not re.fullmatch(UUID,e["_id"]) or e["campaignId"] != self.campaign:
                delta.append("enrollment identity")
            ids[e["_id"]] = "entry-"+ids.get(user,user)
            if user in previous and any(e[k] != previous[user][k] for k in ("_id","createdAt","shareSnapshotEligible")):
                delta.append("requeue identity")
        notices = state["notifications"]["rows"]
        active = sorted(e["userId"] for e in entries if e["status"]=="ACTIVE")
        if sorted(r["userId"] for r in notices) != active:
            delta.append("grant notification recipients")
        for row in notices:
            if (not re.fullmatch("ntf_[a-f0-9]{24}",row["_id"]) or row["refId"] != self.campaign
                    or row["kind"] != "BETA_GRANTED"):
                delta.append("notification identity")
            ids[row["_id"]] = "notice-"+ids.get(row["userId"],row["userId"])
        logs = state[self.tables["audit"]]["rows"]
        prior = before[self.tables["audit"]]["rows"]
        changed = int("audit" in step.get("change",""))
        if len(logs) != len(prior)+changed or logs[:len(prior)] != prior:
            delta.append("audit append")
        for n,row in enumerate(logs):
            ids[row["_id"]["$oid"]] = "audit-"+str(n)
        for key,inc in (("configVersion",changed),("allocationRevision",step.get("revision",0))):
            if int(campaign[key]["$numberLong"]) != int(old[key]["$numberLong"])+inc:
                delta.append(key)
        if step["route"] in ("reset","self") and changed:
            self.base = 0
        if campaign["grantedCount"] != {"$numberInt":str(self.base+len(active))}:
            delta.append("grant count")
        if step["case"] == "reserved" and (campaign["reservedRemaining"] != {"$numberInt":"24"}
                or [e.get("slotPool") for e in entries] != ["SHARE_RESERVED"]):
            delta.append("reserved pool")
        if step["route"] in ("reset","self") and changed:
            locked = int(campaign["snapshotLockedAt"]["$date"]["$numberLong"])
            data = result(replies[0]).get("data") or {}
            if "snapshot_locked_at" in data and millis(data["snapshot_locked_at"]) == locked:
                ids[data["snapshot_locked_at"]] = "locked"
            if state[self.tables["snapshot"]]["rows"] or entries or notices:
                delta.append("reset residue")

    def reads_for(self,step):
        return ["admin","audit",*[key+"@"+u for u in self.suite["users"][1:] for key in ("me","notifications")]]

    def read(self,i,writer,read,state,delta):
        route,_,user = read.partition("@")
        reply = self.request(i,route,user or "parity")
        data = outcome(reply,{},delta) or {}
        entries = state[self.tables["entries"]]["rows"]
        if route == "notifications":
            ids = [r["_id"] for r in state["notifications"]["rows"] if r["userId"] == user]
            if [r.get("id") for r in data.get("notifications",[])] != ids:
                delta.append("notification list")
        if route == "me":
            entry = next((e for e in entries if e["userId"]==user),{})
            if data.get("enrollment_status") != entry.get("status","NOT_JOINED"):
                delta.append("me status")
        if route == "admin":
            if data.get("waiting_count") != sum(e["status"]=="WAITING" for e in entries):
                delta.append("waiting count")
        if route in ("admin","me"):
            campaign = state[self.tables["campaign"]]["rows"][0]
            if data.get("campaign",{}).get("granted_count") != int(campaign["grantedCount"]["$numberInt"]):
                delta.append("campaign count")
        return reply
