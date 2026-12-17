"""X5. Only the two owned Hub databases and temporary files under this run."""
import json
import re
import shutil
import subprocess

from auth import compact
from isolation import HOST, TARGET, clean_env
from replay import Confirmed, compare, first_diff, send


def bundle(version, game):
    # A complete synthetic series, no mapping to a published operator.
    def table(keys):
        return {str(k): {} for k in keys}
    op = dict(id=version+":operator:1", version=version, sourceId="1", operatorId=None,
              rarity=3, maxStar=19, base={"hp": 123}, experience=table(range(1, 101)),
              breakthrough=table(range(10)), star=table(range(1, 20, 6)), awake=None,
              potential={str(k): dict(step=k, attributes={}) for k in range(1, 18)}, potentialExtra={})
    stars = []
    for quality, level in enumerate([30, 40, 50, 60, 60], 1):
        source = "101"+str(quality)
        stars.append(dict(id=version+":star:"+source, version=version, sourceId=source, series=101,
                          quality=quality, kind="main", name="测试", maxLevel=level,
                          levels=table(range(1, level+1)), breakthrough=table(range(level//10))))
    return dict(ruleSet=dict(id=version, games=[game], operatorCount=1, starCount=5, kizunas=[]),
                operators=[op], stars=stars)


def known_rejection(case, kotlin, rust):
    if case == "unconfirmed":
        message = "Retention operation stopped. Recheck the inventory before retrying.\n"
        return rust == message and kotlin == message.replace("stopped.", "stopped (IllegalStateException).")
    errors = {
        "missing": ("java.nio.file.NoSuchFileException: ", "/absent.json", "Cannot read private rule file"),
        "duplicate": ("org.springframework.dao.DuplicateKeyException: ", "E11000",
                      "Import failed; check indexes and version before retrying"),
        "unknown": ("java.lang.IllegalArgumentException: ", "Rule version does not exist", "Invalid or missing panel version"),
    }
    prefix, detail, expected = errors[case]
    return (rust == expected+"\n" and kotlin.startswith('Exception in thread "main" '+prefix)
            and detail in kotlin and "\tat com.lhs.share.hub.service.operator.PanelRulesMaintenance.main(" in kotlin)


class Rules:
    def __init__(self, auth, env, cfg, root, run, java, missing):
        if not re.fullmatch("[0-9a-f]{24}", run):
            raise ValueError("invalid run")
        self.auth, self.cfg, self.root, self.run, self.java = auth, cfg, root, run, java[:-1]
        self.missing = missing
        self.folder = root/"rules"
        self.file = self.folder/"battle.json"
        self.ids = auth.fixture["rules"] = cfg["retire"]
        env.update(PARITY_SUITE="rules")
        self.notes = []

    def prepare(self):
        self.folder.mkdir()
        # No private engine bundle is shipped. Both services check file presence only.
        if not self.missing:
            shutil.copyfile(self.root/"BOOT-INF/classes/star/wear-restrictions.json", self.file)
        if self.file.is_file() == self.missing:
            raise RuntimeError("unexpected rule file state")
        self.notes.append("入战规则路径" + ("缺失" if self.missing else "为共享临时文件") + "，引擎路径缺失。")

    def command(self, side, panel, args, confirm=True):
        work = self.root/side
        database = f"parity_{self.run}_{side}_hub"
        uri = f"mongodb://{HOST}:27017/{database}?directConnection=true"
        env = clean_env(work)
        if panel:
            env["PANEL_HUB_MONGO_URI"] = uri
            entry, binary = "operator.PanelRulesMaintenance", "panel_rules_maintenance"
        else:
            entry, binary = "media.FeedbackRetentionCommand", "feedback_retention"
            env.update(RETENTION_HUB_MONGO_URI=uri, RETENTION_EXPECTED_DATABASE=database,
                       SHARE_MEDIA_DIR=str(work/"data/media"), SHARE_PRIVATE_MEDIA_DIR=str(work/"data/private-media"))
            if args[0] == "apply":
                action = args[1]
                ident = self.ids[action]
                env.update(RETENTION_OBJECT_ID=ident, RETENTION_CONFIRM=(
                    f"reviewed:{database}:{action}:{ident}" if confirm else "missing"))
        cmd = [*self.java, "com.lhs.share.hub.service."+entry] if side == "kt" else [TARGET/"release"/binary]
        result = subprocess.run([*cmd, *args], cwd=work, env=env, timeout=45, capture_output=True)
        # JVM diagnostics may include paths. Never copy them to reports.
        lines = result.stdout.decode().splitlines()
        return result.returncode, lines[-1] if lines else "", result.stderr.decode(errors="replace")

    def step(self, case, panel, args, expected, changes=(), confirm=True):
        results = [self.command(side, panel, args, confirm) for side in ("kt", "rs")]
        delta = []
        codes = [r[0] for r in results]
        if expected is None:
            if codes != [1, 1] or not all(err.strip() for _, _, err in results):
                delta.append("expected rejection")
            elif results[0][2] != results[1][2]:
                if known_rejection(case, results[0][2], results[1][2]):
                    delta.append(Confirmed("b D82 stderr"))
                else:
                    delta.append("c stderr")
        elif any((code, line) != (0, expected) for code, line, _ in results):
            delta.append("exit/stdout")
        states = self.mongo("rules")
        different = first_diff(*states)
        if different:
            delta.append("BSON "+different)
        for i, state in enumerate(states):
            if {k for k in state if state[k] != self.before[i][k]} != set(changes):
                delta.append("unexpected collections")
            if case == "import":
                for k, n, indexes in [("panel_rule_sets", 1, 1), ("operator_panel_rules", 1, 3), ("star_panel_rules", 5, 2)]:
                    if len(state[k]["rows"]) != n or len(state[k]["indexes"]) != indexes:
                        delta.append("import count/index "+k)
                if state["panel_rule_sets"]["rows"][0]["_id"] != {"$oid": self.cfg["version"]}:
                    delta.append("version type")
            if case == "activate":
                active = [r for r in state["panel_rule_sets"]["rows"] if r["_id"] == "active:"+self.cfg["game"]]
                if len(active) != 1 or active[0]["version"] != self.cfg["version"]:
                    delta.append("active pointer")
            if case == "device":
                row = next(r for r in state["feedback_tickets"]["rows"] if r["_id"] == self.ids["device"])
                if "clientInfo" in row or "diagnostics" in row:
                    delta.append("device fields")
            if case in ("upload", "retry", "notification", "ticket"):
                for table in changes:
                    prior = self.before[i][table]["rows"]
                    remaining = [r for r in prior if r["_id"] != self.ids[case]] if table in (
                        "notifications", "feedback_tickets", "hub_media") else []
                    if state[table]["rows"] != remaining:
                        delta.append("unexpected deletion "+table)
        if case == "upload":
            self.uploaded = False
        for path in self.files:
            if path.exists() != self.uploaded or self.uploaded and path.read_bytes() != b"test":
                delta.append("private volume")
        self.before = states
        line = f"{case} exit {codes} " + (", ".join(delta) or "OK")
        self.notes.append(line)
        print(line, flush=True)
        return "panel" if panel else "retention", "X5", case, delta

    def offline(self):
        self.before = self.mongo("rules")
        self.files = []
        self.uploaded = True
        for side in ("kt", "rs"):
            private = self.root/side/"data/private-media"
            private.mkdir(exist_ok=True)
            file = private/(self.ids["upload"]+".txt")
            file.write_bytes(b"test")
            self.files.append(file)
        game, version = self.cfg["game"], self.cfg["version"]
        file = self.folder/"bundle.json"
        file.write_bytes(compact(bundle(version, game)))
        yield self.step("missing", True, ["import", self.folder/"absent.json"], None)
        yield self.step("import", True, ["import", file], f"Imported {version}; not activated",
                        ["panel_rule_sets", "operator_panel_rules", "star_panel_rules"])
        yield self.step("duplicate", True, ["import", file], None)
        yield self.step("activate", True, ["activate", game, version], f"Activated {version} for {game}",
                        ["panel_rule_sets"])
        yield self.step("repeat", True, ["activate", game, version], f"Activated {version} for {game}")
        yield self.step("unknown", True, ["activate", game, "unknown"], None)
        def inventory(n):
            return (f"{{device={n}, ticket={n}, upload={n}, retry={n}, notification={n}, "
                    "unknownClosure=1, reviewedContribution=0, pendingDiagnostic=0}")
        yield self.step("before", False, ["inspect"], inventory(1))
        yield self.step("unconfirmed", False, ["apply", "device"], None, confirm=False)
        for action, tables in [
            ("device", ["feedback_tickets"]), ("notification", ["notifications"]),
            ("upload", ["hub_media"]), ("retry", ["hub_media"]),
            ("ticket", ["feedback_tickets", "feedback_agent_reviews", "feedback_workflow_events", "feedback_supports"])
        ]:
            yield self.step(action, False, ["apply", action], "Requested retention action completed.", tables)
        yield self.step("after", False, ["inspect"], inventory(0))

    def replay(self, ports, caches, mongo):
        self.mongo = mongo
        login = dict(route="login", case="login", user="parity", pair="parity")
        yield from self.auth.replay(dict(routes=self.cfg["routes"], steps=[login]), ports, caches, None)
        replies = [send(p, "GET", "/actuator/health/readiness", {}) for p in ports]
        delta = compare(*replies, [])
        if any(s != 200 or json.loads(body)["status"] != "UP" for s, _, body in replies):
            delta.append("not ready")
        yield "ready", "X5", "UP", delta
        for route, status, body in self.cfg["panel"]:
            method, path = self.cfg["routes"][route]
            error = "battle_rules_unavailable" if status == 503 else "invalid_battle_panel"
            replies = []
            for i, port in enumerate(ports):
                headers = {"Authorization": "Bearer "+self.auth.tokens[i]["parity"]["token"]}
                if body:
                    headers["Content-Type"] = "application/json"
                replies.append(send(port, method, path, headers, compact(body) if body else None))
            delta = compare(*replies, [])
            if any(s != status or "no-store" not in h["cache-control"] or
                   json.loads(b).get("error", {}).get("code") != error for s, h, b in replies):
                delta.append("unexpected panel error")
            self.notes.append(f"{route} {status} {error} " + (", ".join(delta) or "OK"))
            yield route, "X5", error, delta
        if not self.missing:
            yield from self.offline()

    def summary(self, rows):
        return [f"X5 一致 {sum(not row[-1] for row in rows)}/{len(rows)}（含登录）。", *self.notes]
