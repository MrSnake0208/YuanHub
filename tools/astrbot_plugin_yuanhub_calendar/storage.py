"""Single scheduler per data directory. Commit claims before any QQ message POST."""
import fcntl
import json
import sqlite3
from dataclasses import asdict
from datetime import timedelta
from uuid import uuid4

from .schedule import Event, transition


class Store:
    def __init__(self, directory):
        directory.mkdir(parents=True, exist_ok=True)
        self.path = directory / "calendar.db"
        self.lock = (directory / "calendar.lock").open("a+")
        try:
            fcntl.flock(self.lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            self._open()
        except BaseException:
            self.close()
            raise

    def _open(self):
        new = self.lock.seek(0, 2) == 0
        if not new and (not self.path.exists() or self.path.stat().st_size == 0):
            raise RuntimeError("播报记录丢失，请先恢复备份")
        self.db = sqlite3.connect(self.path)
        self.db.row_factory = sqlite3.Row
        if self.db.execute("PRAGMA quick_check").fetchone()[0] != "ok":
            raise RuntimeError("播报记录损坏，请先恢复备份")
        if new:
            self.db.executescript("""
                CREATE TABLE IF NOT EXISTS sync_state (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                CREATE TABLE IF NOT EXISTS event_snapshots (
                    game TEXT, id TEXT, period TEXT, body TEXT, seen INTEGER, generation INTEGER,
                    PRIMARY KEY (game, id)
                );
                CREATE TABLE IF NOT EXISTS deliveries (
                    target TEXT, key TEXT, batch TEXT, kind TEXT, status TEXT,
                    attempts INTEGER, updated INTEGER, expires INTEGER, receipt TEXT, error TEXT,
                    PRIMARY KEY (target, key)
                );
                CREATE INDEX IF NOT EXISTS delivery_batch ON deliveries(batch);
                INSERT OR IGNORE INTO sync_state VALUES ('generation','0');
            """)
            self.lock.write("initialized\n")
            self.lock.flush()
        self.identity = self.path.stat().st_ino
        with self.db:
            self.db.execute("UPDATE deliveries SET status='unknown' WHERE status='sending'")
        self.generation = int(self.get("generation"))

    def close(self):
        if hasattr(self, "db"):
            self.db.close()
        self.lock.close()

    def get(self, key, default=None):
        row = self.db.execute("SELECT value FROM sync_state WHERE key=?", (key,)).fetchone()
        return row[0] if row else default

    def _set(self, key, value):
        self.db.execute("INSERT OR REPLACE INTO sync_state VALUES (?,?)", (key, str(value)))

    def paused(self, group):
        return self.get("pause:" + group.key) == "1"

    def pause(self, group, paused):
        if self.paused(group) == paused:
            return
        with self.db:
            self._set("pause:" + group.key, int(paused))
            if not paused:
                # 所有群暂停时没有同步，恢复后以首次成功拉取为准。
                self._set("scope:" + group.key, "")

    def baseline(self, group):
        return int(self.get("baseline:" + group.key, self.generation))

    def slot_done(self, group, slot, today):
        return self.get(slot + ":" + group.key) == str(today)

    def complete_slot(self, group, slot, today):
        with self.db:
            self._set(slot + ":" + group.key, today)

    def current(self):
        return [Event(**json.loads(row[0])) for row in self.db.execute(
            "SELECT body FROM event_snapshots WHERE generation=?", (self.generation,)
        )]

    def reset_disabled(self, groups):
        enabled = {"scope:" + g.key for g in groups if g.enabled}
        with self.db:
            for row in self.db.execute("SELECT key FROM sync_state WHERE key LIKE 'scope:%'").fetchall():
                if row[0] not in enabled:
                    self._set(row[0], "")

    def sync(self, events, groups, now):
        generation = self.generation + 1
        timestamp = int(now.timestamp())
        cutoff = int((now - timedelta(days=180)).timestamp())
        old = {(r["game"], r["id"]): Event(**json.loads(r["body"]))
               for r in self.db.execute("SELECT game,id,body FROM event_snapshots")}
        with self.db:
            for key, raw in events.items():
                item = transition(old.get(key), raw, now, generation)
                if not item or (item.deadline and item.deadline.timestamp() < cutoff and item.notice != "closed"):
                    continue
                self.db.execute("INSERT OR REPLACE INTO event_snapshots VALUES (?,?,?,?,?,?)",
                                (*key, item.period, json.dumps(asdict(item), ensure_ascii=False),
                                 min(timestamp, int(item.deadline.timestamp())) if item.end else timestamp, generation))
            for group in groups:
                # New groups and changes to the visible games start without an opening backlog.
                scope = json.dumps((group.games, group.categories, group.enabled))
                if self.get("scope:" + group.key) != scope:
                    self._set("scope:" + group.key, scope)
                    self._set("baseline:" + group.key, generation)
            self._set("generation", generation)
            self._set("synced", timestamp)
            if self.get("cleaned") != str(now.date()):
                self.db.execute("DELETE FROM event_snapshots WHERE seen < ?", (cutoff,))
                self.db.execute("""
                    DELETE FROM deliveries WHERE updated < ? AND status NOT IN ('sending','unknown')
                    AND substr(key,1,32) NOT IN (SELECT period FROM event_snapshots)
                """, (cutoff,))
                self._set("cleaned", now.date())
        self.generation = generation

    def delivered(self, target):
        return {r[0] for r in self.db.execute("""
            SELECT key FROM deliveries WHERE target=? AND status IN ('sent','sending','unknown')
        """, (target,))}

    def exhausted(self, target):
        return {r[0] for r in self.db.execute("""
            SELECT key FROM deliveries WHERE target=? AND
                (status='expired' OR (status='failed' AND attempts>=3))
        """, (target,))}

    def claim(self, target, keys, kind, now, expires):
        if self.path.stat().st_ino != self.identity:
            raise sqlite3.DatabaseError("播报记录已被替换")
        stamp, batch = int(now.timestamp()), uuid4().hex
        keys = set(keys)
        if not keys or expires <= now:
            return None
        with self.db:
            self.db.execute("BEGIN IMMEDIATE")
            for key in keys:
                row = self.db.execute("SELECT * FROM deliveries WHERE target=? AND key=?", (target, key)).fetchone()
                if row and (row["status"] != "failed" or row["attempts"] >= 3
                            or row["updated"] + 60 > stamp or row["expires"] <= stamp):
                    return None
            self.db.executemany("""
                INSERT INTO deliveries VALUES (?,?,?,?,'sending',1,?,?,NULL,NULL)
                ON CONFLICT(target,key) DO UPDATE SET batch=excluded.batch, status='sending',
                    attempts=attempts+1, updated=excluded.updated, error=NULL, expires=excluded.expires
            """, [(target, key, batch, kind, stamp, int(expires.timestamp())) for key in keys])
        return batch

    def finish(self, batch, status, receipt=None, error=None):
        with self.db:
            self.db.execute("""UPDATE deliveries SET status=?, receipt=?, error=?
                               WHERE batch=? AND status='sending'""", (status, receipt, error, batch))

    def expire(self, now):
        with self.db:
            self.db.execute("UPDATE deliveries SET status='expired' WHERE status='failed' AND expires<=?",
                            (int(now.timestamp()),))

    def history(self, target, limit=8):
        return self.db.execute("""
            SELECT kind,status,updated,error,attempts FROM deliveries WHERE target=?
            GROUP BY batch ORDER BY updated DESC LIMIT ?
        """, (target, limit)).fetchall()

    def counts(self, target, midnight):
        return dict(self.db.execute("""
            SELECT status, COUNT(DISTINCT batch) FROM deliveries
            WHERE target=? AND (updated>=? OR status='unknown') GROUP BY status
        """, (target, int(midnight.timestamp()))))
