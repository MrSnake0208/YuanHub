"""Public recruitment catalog, grouped by game and Beijing calendar date."""
import re
from datetime import date
from itertools import groupby
from operator import itemgetter

TYPES = {
    "choice": "自选", "select": "自选", "zhaoying": "照影", "rerun": "复刻",
    "limited": "限定", "限时": "限定", "重逢限定": "限定", "傅融地宫": "限定",
    "permanent": "常驻", "standard": "常驻",
}
FOOTER = "具体开关时刻以游戏内公告为准"


def pool_type(pool):
    value = (pool.get("pool_type") or "").strip().lower()
    if pool.get("allow_custom_up") is True:
        return "自选"
    if re.fullmatch(r"(?:自选|照影|复刻|限定|常驻)+(?:卡池|招募)?", value):
        return next(label for label in ("自选", "照影", "复刻", "限定", "常驻") if label in value)
    return TYPES.get(value, "招募")


def active_pools(payload, game, today):
    if payload["status_code"] != 200 or not isinstance(payload["data"]["pools"], list):
        raise ValueError("无法读取招募目录")
    rows = []
    for pool in payload["data"]["pools"]:
        name = pool["name"].strip()
        if (pool["game"] != game or pool["enabled"] is not True or pool.get("hidden")
                or not name or name in ("绣衣天下", "繡衣天下")):
            continue
        try:
            start = date.fromisoformat(pool.get("start_date") or "")
            end = date.fromisoformat(pool.get("end_date") or "")
        except ValueError:
            continue
        if not start <= today <= end:
            continue
        kind = pool_type(pool)
        agents = []
        if kind != "自选" and pool.get("up_status") in ("verified", "partial"):
            for agent in pool.get("up_agents", []):
                if agent["active"] and agent["name"].strip():
                    agents.append({"name": agent["name"].strip(), "id": agent.get("operator_id")})
        days = (end - today).days
        rows.append({
            "game": game, "name": name, "type": kind, "agents": agents,
            "start": start.strftime("%m/%d"), "end": end.strftime("%m/%d"),
            "days": days, "remaining": ("今天截止", "明天截止")[days] if days < 2 else f"剩 {days} 天",
        })
    return sorted(rows, key=itemgetter("days"))


def pool_text(rows):
    lines = ["当前卡池"]
    for game, pools in groupby(rows, key=itemgetter("game")):
        lines.append(f"【{game}】")
        for pool in pools:
            agents = "、".join(a["name"] for a in pool["agents"])
            up = " · UP 自选" if pool["type"] == "自选" else (f" · {agents}" if agents else "")
            lines.append(f'{pool["name"]}（{pool["type"]}）{up}\n'
                         f'{pool["start"]}–{pool["end"]} · {pool["remaining"]}')
    return "\n".join([*lines, FOOTER])
