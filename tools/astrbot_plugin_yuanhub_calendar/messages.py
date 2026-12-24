import re
from dataclasses import dataclass, field
from datetime import date, timedelta
from io import BytesIO
from pathlib import Path

from .schedule import GAMES, instant

SECTIONS = ("今日截止", "明日截止", "即将截止", "提前结束", "活动取消", "时间调整", "恢复进行", "活动开启", "进行中")
HEADINGS = {"今天": "今日活动", "morning": "今日活动", "evening": "活动截止提醒", "updates": "活动动态"}
FONTS = ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
         "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", "/System/Library/Fonts/PingFang.ttc")


def label(value, today, *, deadline=False):
    if not value:
        return "未定"
    day = date.fromisoformat(value[:10])
    prefix = {today: "今天", today + timedelta(days=1): "明天"}.get(day, day.strftime("%m/%d"))
    if len(value) == 10:
        return prefix + ("截止" if deadline else "") + "（时间未注明）"
    return prefix + " " + instant(value).strftime("%H:%M") + (" 截止" if deadline else "")


def timing(item, section, today):
    end = label(item.end, today, deadline=section not in ("时间调整", "提前结束", "活动开启"))
    if section == "时间调整":
        return f"截止 {label(item.previous, today)} → {end}"
    if section == "活动取消":
        return ""
    if section == "提前结束":
        return f"已于{end}结束"
    if section == "活动开启":
        return label(item.start, today) + (" ～ " + end if item.end else " 开启")
    return end if item.end else "长期开放"


def activity_row(item, title, games, now):
    day = item.last_day
    day_label = "长期"
    if day:
        offset = (day - now.date()).days
        day_label = {0: "今天", 1: "明天"}.get(offset, "周" + "一二三四五六日"[day.weekday()])
    deadline = item.deadline if item.end and len(item.end) > 10 else None
    return {
        "title": title, "games": [g for g in GAMES if g in games],
        "date": day.strftime("%m/%d") if day else "", "day": day_label,
        "time": deadline.strftime("%H:%M") if deadline else "",
        "soon": item.before(now, now + timedelta(hours=72)),
    }


@dataclass
class Page:
    heading: str
    rows: list = field(default_factory=list)
    keys: list = field(default_factory=list)
    activities: list = field(default_factory=list)

    def query_card(self, slot, games, now, index, total):
        ending = slot == "快结束了"
        title = "快结束了" if ending else "活动日历"
        if slot in ("如鸢活动", "代号鸢活动"):
            title = slot
        elif not ending and len(games) == 1:
            title = games[0] + "活动"
        today = f"{now.month} 月 {now.day} 日 周" + "一二三四五六日"[now.weekday()]
        return {
            "slot": "ending" if ending else "calendar", "title": title,
            "solo": title in ("如鸢活动", "代号鸢活动"),
            "date": now.strftime("%m/%d") if ending else today,
            "rows": self.activities,
            "page": f"{index}/{total}" if total > 1 else "",
        }

    def text(self, markdown=False):
        lines = [f"## {self.heading}" if markdown else self.heading]
        previous = None
        for section, title, detail in self.rows:
            if section == "进行中":
                section, detail = detail, ""
            if section != previous:
                lines.extend(["", f"**{section}**", ""] if markdown else ["", f"【{section}】"])
                previous = section
            lines.append(("- " if markdown else "") + title + (" · " + detail if detail else ""))
        return "\n".join(lines)


def pages(reminders, slot, now):
    # 折叠同一期的多个提醒，但保留每个服、每个事项的防重键。
    items = {}
    for entry in sorted(reminders, key=lambda r: (SECTIONS.index(r.section), r.event.end or "z", r.event.title)):
        item = entry.event
        _, keys, sections = items.setdefault(item.period, (entry, [], []))
        keys.append(entry.key)
        sections.append(entry.section)
    rows = {}
    for entry, keys, sections in items.values():
        item = entry.event
        title = item.title
        if item.subtype == "AGENT_TRAINING" and re.fullmatch(r"第\s*[零〇一二三四五六七八九十百千两\d]+\s*期", title.strip()):
            title = title.strip() + "密探特训"
        identity = (tuple(sections), title, item.source, item.category, item.subtype,
                    item.start, item.end, item.previous)
        groups = rows.setdefault(identity, [])
        if not groups or item.game in groups[-1][0]:
            groups.append((set(), entry, []))
        groups[-1][0].add(item.game)
        groups[-1][2].extend(keys)
    if slot == "evening" and not any("即将截止" in sections for _, _, sections in items.values()):
        slot = "updates"
    heading = f"{HEADINGS.get(slot, slot)} · {now.month} 月 {now.day} 日"
    page = Page(heading)
    for (sections, title, *_), groups in rows.items():
        display_title = " ".join(title.split())
        title = display_title.translate(str.maketrans("@<>[]*_#`\\~", "＠＜＞［］＊＿＃｀＼～"))
        for games, entry, keys in groups:
            game = "双服" if len(games) == 2 else entry.event.game
            detail = timing(entry.event, sections[-1], now.date())
            if len(sections) > 1:
                detail = sections[-1] + " · " + detail
            row = (entry.section, f"〔{game}〕{title}", detail)
            if page.rows and (len(page.rows) >= 10 or len(page.text(markdown=True)) + len(str(row)) > 850):
                yield page
                page = Page(heading + "（续）")
            page.rows.append(row)
            if entry.section == "进行中":
                page.activities.append(activity_row(entry.event, display_title, games, now))
            page.keys.extend(keys)
    if page.rows:
        yield page


def morning_png(page, font_path):
    from PIL import Image, ImageDraw, ImageFont

    font = font_path or next((path for path in FONTS if Path(path).is_file()), None)
    if not font:
        return None
    large, body, small = (ImageFont.truetype(font, size) for size in (54, 39, 34))
    ink, accent = "#463624", "#864511"
    lines = []
    y = 218
    previous = ""
    for section, title, detail in page.rows:
        if previous != section:
            y += 25
            lines.append((y, section, body, accent))
            y += 68
            previous = section
        line = ""
        for char in title:
            if body.getlength(line + char) > 920:
                lines.append((y, line, body, ink))
                y += 56
                line = ""
            line += char
        lines.append((y, line, body, ink))
        y += 56
        if detail:
            lines.append((y, detail, small, "#68543A"))
            y += 52
        y += 14
    if y > 4000:
        return None
    card = Image.new("RGB", (1080, y + 68), "#F6E8D0")
    draw = ImageDraw.Draw(card)
    draw.rounded_rectangle((24, 24, 1056, y + 44), 32, fill="#FFF8EC")
    draw.text((76, 52), "YuanHub   /   北京时间", fill=accent, font=small)
    draw.text((74, 108), page.heading, fill=ink, font=large)
    draw.line((76, 211, 1004, 211), fill="#E2A55A", width=3)
    for top, text, face, color in lines:
        draw.text((76, top), text, font=face, fill=color)
    buf = BytesIO()
    card.save(buf, format="PNG")
    return buf.getvalue()
