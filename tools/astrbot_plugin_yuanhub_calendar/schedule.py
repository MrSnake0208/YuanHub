"""Beijing calendar rules. No network or AstrBot dependencies."""
import re
from dataclasses import dataclass, replace
from datetime import date, datetime, time, timedelta
from uuid import uuid4
from zoneinfo import ZoneInfo

ZONE = ZoneInfo("Asia/Shanghai")
GAMES = ("如鸢", "代号鸢")
CATEGORIES = ("ACTIVITY", "RECRUITMENT", "LOGIN", "SHOP", "MAINTENANCE", "OTHER")
MEALS = {
    "first": "🍚 每日进膳\n可以领取 60 体力啦，记得在 23:59 前领取哦～",
    "second": "🍚 每日进膳\n第二份 60 体力可以领取啦，中午没领的也可以一起领哦～",
    "last": "🌙 每日进膳提醒\n今天的进膳还有半小时就结束啦，还没领体力的记得去领哦～",
}
DEFAULT_TIMES = {"morning": "09:00", "evening": "20:00", "first": "11:00", "second": "16:00", "last": "23:30"}


def instant(value):
    dt = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if dt.tzinfo is None:
        raise ValueError("时间戳缺少时区")
    return dt.astimezone(ZONE)


def at(day, clock):
    return datetime.combine(day, time.fromisoformat(clock), ZONE)


@dataclass(frozen=True)
class Group:
    key: str
    name: str
    games: tuple
    categories: tuple
    times: dict
    enabled: bool = False
    openings: bool = True
    changes: bool = True
    permanent: bool = False

    def includes(self, event):
        return event.game in self.games and event.category in self.categories

    def clock(self, slot, day):
        return at(day, self.times[slot] or DEFAULT_TIMES[slot])

    def due(self, slot, now):
        start = self.clock(slot, now.date())
        duration = 5 if slot in MEALS else 60
        return bool(self.times[slot]) and start <= now < start + timedelta(minutes=duration)


def read_groups(config):
    platform = config["platform_id"].strip()
    groups = {}
    rows = config["groups"]
    for row in [rows] if isinstance(rows, dict) else rows:
        name, openid = row["name"].strip(), row["openid"].strip()
        if not platform or not re.fullmatch(r"[0-9A-Fa-f]{32}", openid):
            raise ValueError("请检查平台 ID 和群 OpenID")
        if not name or name.split() != [name] or name in groups:
            raise ValueError("群别名须唯一且不能有空格")
        key = f"{platform}:GroupMessage:{openid.upper()}"
        if any(g.key == key for g in groups.values()):
            raise ValueError("不能重复添加同一群")
        games = GAMES if row["game"] == "双服" else (row["game"],)
        categories = tuple(row.get("categories", CATEGORIES))
        if not set(games) <= set(GAMES) or not set(categories) <= set(CATEGORIES):
            raise ValueError("游戏或活动类别无效")
        times = {k: row.get(k, value).strip() for k, value in DEFAULT_TIMES.items()}
        if any(t and not re.fullmatch(r"(?:[01]\d|2[0-3]):[0-5]\d", t) for t in times.values()):
            raise ValueError("提醒时间请填 HH:mm 或留空")
        if (times["morning"] or "09:00") >= (times["evening"] or "20:00"):
            raise ValueError("早报时间必须早于晚报")
        if any(t and not minimum <= t < "23:59" for t, minimum in (
            (times["first"], "11:00"), (times["second"], "16:00"), (times["last"], "16:00")
        )):
            raise ValueError("进膳提醒须在对应领取时段内")
        groups[name] = Group(key, name, games, categories, times, row.get("enabled") is True,
                             row.get("openings", True), row.get("changes", True), row.get("permanent", False))
    return groups


@dataclass(frozen=True)
class Event:
    game: str
    id: str
    title: str
    source: str
    category: str
    subtype: str
    start: str
    end: str | None
    enabled: bool = True
    period: str = ""
    notice: str = ""
    revision: int = 0
    previous: str | None = None
    changed: int = 0

    @property
    def starts(self):
        # 只有开始日期时，当天不猜测开放时刻。次日才可列为进行中。
        if len(self.start) == 10:
            return at(date.fromisoformat(self.start) + timedelta(days=1), "00:00")
        return instant(self.start)

    @property
    def deadline(self):
        if not self.end:
            return None
        if len(self.end) == 10:
            return at(date.fromisoformat(self.end) + timedelta(days=1), "00:00")
        return instant(self.end)

    @property
    def last_day(self):
        return date.fromisoformat(self.end[:10]) if self.end else None

    def active(self, now):
        return self.enabled and self.starts <= now and (not self.end or self.deadline > now)

    def before(self, now, horizon):
        if not self.end:
            return False
        if len(self.end) == 10:
            return now.date() <= self.last_day < horizon.date()
        return now < self.deadline <= horizon


def parse_snapshot(payload, now):
    data = payload["data"]
    if (payload["status_code"] != 200 or data["complete"] is not True
            or not isinstance(data["items"], list)
            or abs((instant(data["generated_at"]) - now).total_seconds()) > 300):
        raise ValueError("日历快照不完整或过期")
    events = {}
    for row in data["items"]:
        game, uid = row["game"], row["id"]
        key = game, uid
        if (game not in GAMES or not isinstance(uid, str) or not uid.strip()
                or key in events or type(row["enabled"]) is not bool):
            raise ValueError("活动标识或状态无效")
        if not row["enabled"]:
            events[key] = None
            continue
        if (row["source_type"] not in ("MANUAL", "LEVEL", "RECRUITMENT_POOL")
                or row["category"] not in CATEGORIES or not isinstance(row["title"], str)
                or not row["title"].strip() or len(row["title"]) > 120
                or not isinstance(row.get("subtype") or "", str)):
            raise ValueError("活动类型或标题无效")
        bounds = []
        for part in ("start", "end"):
            day, stamp = row.get(part + "_date"), row.get(part + "_at")
            if day is None and part == "end" and stamp is None:
                bounds.append(None)
                continue
            day = date.fromisoformat(day)
            if stamp is None:
                bounds.append(day.isoformat())
            else:
                local = instant(stamp)
                if local.astimezone(ZoneInfo(row["time_zone"])).date() != day:
                    raise ValueError("活动日期与时间戳不符")
                bounds.append(local.isoformat())
        start, end = bounds
        if end and ((len(start) == 10) != (len(end) == 10) or start > end):
            raise ValueError("活动起止时间无效")
        events[key] = Event(game, uid, row["title"], row["source_type"],
                            row["category"], row.get("subtype") or "", start, end)
    return events


def transition(old, item, now, generation):
    """Keep the pending change across refreshes until each group has consumed it."""
    if item is None:
        if not old or not old.enabled:
            return old
        item = replace(old, enabled=False)
    if old and old.end and item.start != old.start and item.starts >= old.deadline:
        old = None  # 同 ID 在上一期结束后开启独立周期。
    if not old:
        item = replace(item, period=uuid4().hex)
    else:
        item = replace(item, period=old.period, notice=old.notice, previous=old.previous,
                       changed=old.changed, revision=old.revision)
    action = ""
    if not item.enabled:
        action = "cancel" if old.active(now) else ""
    elif item.starts > now:
        return replace(item, notice="")
    elif not item.active(now):
        action = "closed" if old and old.active(now) else ""
    elif old and not old.active(now) and old.starts <= now:
        action = "restore"
    elif not old or not old.notice or (old.notice == "listed" and len(item.start) > 10):
        action = "open" if len(item.start) > 10 else "listed"
    elif old.end != item.end:
        action = "change"
    else:
        return item
    if not action:
        if old and old.notice in ("closed", "cancel") and old.enabled == item.enabled:
            return item
        return replace(item, notice="")
    changed = now
    if action == "open" and old and old.start == item.start:
        changed = item.starts
    return replace(item, notice=action, revision=generation, changed=int(changed.timestamp()),
                   previous=old.end if old else None)


@dataclass(frozen=True)
class Reminder:
    event: Event
    section: str
    key: str


def reminders(events, group, now, slot, baseline, delivered, *, preview=False):
    """One event can consume an opening and a deadline in the same message."""
    today = now.date()
    tomorrow = today + timedelta(days=1)
    morning = group.clock("morning", today)
    next_morning = group.clock("morning", tomorrow) if now >= morning else morning
    daytime = morning <= now < at(today, "23:00")
    result = []
    for item in events:
        if not group.includes(item):
            continue
        active = item.active(now)
        if slot in ("今天", "活动日历", "快结束了", "如鸢活动", "代号鸢活动"):
            if not active or (slot in ("如鸢活动", "代号鸢活动") and not slot.startswith(item.game)):
                continue
            if slot == "快结束了" and not item.before(now, now + timedelta(hours=72)):
                continue
            result.append(Reminder(item, "进行中", ""))
            continue

        def add(section, suffix):
            key = item.period + ":" + suffix
            if preview or key not in delivered:
                result.append(Reminder(item, section, key))

        if active and item.end and item.category != "MAINTENANCE" and item.subtype != "MAINTENANCE":
            if slot == "morning" and item.last_day in (today, tomorrow):
                add("今日截止" if item.last_day == today else "明日截止", f"am:{today}:{item.end}")
            if slot == "evening" and item.before(now, next_morning):
                add("即将截止", f"pm:{today}:{item.end}")
        if item.revision <= baseline or not item.notice:
            continue
        if not daytime and not (active and item.before(now, next_morning)):
            continue
        if now.timestamp() - item.changed > 86400:
            continue
        if item.notice == "open":
            if active and group.openings and (item.end or group.permanent):
                add("活动开启", "open")
        elif group.changes and item.notice != "listed":
            if item.notice == "cancel" and not any(k.startswith(item.period + ":") for k in delivered):
                continue
            section = {"closed": "提前结束", "cancel": "活动取消",
                       "change": "时间调整", "restore": "恢复进行"}[item.notice]
            add(section, f"change:{item.revision}")
    return result
