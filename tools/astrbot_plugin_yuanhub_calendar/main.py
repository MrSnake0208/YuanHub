import asyncio
import base64
import hashlib
import json
import sqlite3
from collections import OrderedDict
from datetime import datetime, timedelta
from random import randint

import aiohttp
from astrbot.api import AstrBotConfig, logger
from astrbot.api.event import AstrMessageEvent, filter
from astrbot.api.message_components import Image
from astrbot.api.star import Context, Star, StarTools
from botpy.errors import AuthenticationFailedError, ForbiddenError, NotFoundError, SequenceNumberError
from botpy.http import Route

from .calendar_api import fetch, fetch_avatars, fetch_pools
from .messages import morning_png, pages
from .pools import FOOTER, pool_text
from .schedule import MEALS, ZONE, at, read_groups, reminders
from .storage import Store

PLUGIN = "astrbot_plugin_yuanhub_calendar"
CARD_CACHE_BYTES = 16 * 1024 * 1024
REJECTED = (AuthenticationFailedError, ForbiddenError, NotFoundError, SequenceNumberError)
POOL_QUERIES = {"卡池", "如鸢卡池", "代号鸢卡池"}
QUERIES = {"今天", "活动日历", "快结束了", "如鸢活动", "代号鸢活动", *POOL_QUERIES}
QUERY_ALIASES = (QUERIES - {"今天"}) | {"/" + name for name in QUERIES}
PREVIEWS = {"早报预览": "morning", "晚报预览": "evening"}
GROUP_PREVIEWS = {"进膳预览", *PREVIEWS}
COMMANDS = {"播报状态", "同步活动", "播报记录", "暂停播报", "恢复播报", *GROUP_PREVIEWS}


def clock():
    return datetime.now(ZONE)


def command(event, choices):
    words = event.get_message_str().split()
    return max((name for name in choices if words and words[0].endswith(name)), key=len, default="")


def meal_text(group, slot):
    if slot == "last" and group.times[slot] != "23:30":
        return "🌙 每日进膳提醒\n今天的进膳 23:59 就结束啦，还没领体力的记得去领哦～"
    return MEALS[slot]


class YuanHubCalendar(Star):
    def __init__(self, context: Context, config: AstrBotConfig):
        super().__init__(context)
        self.platform_id = config["platform_id"].strip()
        self.groups = read_groups(config)
        self.base = config["api_base"].strip()
        self.font = config["font_path"].strip()
        self.markdown = config["markdown"] is True
        self.lock = asyncio.Lock()
        self.render_lock = asyncio.Lock()
        self.card_cache = OrderedDict()
        self.card_day = None
        self.pool_lock = asyncio.Lock()
        self.pool_cache = {}
        self.task = self.store = None
        self.error = ""

    async def initialize(self):
        self.store = Store(StarTools.get_data_dir(PLUGIN))
        self.store.reset_disabled(self.groups.values())
        self.task = asyncio.create_task(self.run())

    async def terminate(self):
        if self.task:
            self.task.cancel()
            await asyncio.gather(self.task, return_exceptions=True)
        if self.store:
            self.store.close()

    async def refresh(self):
        try:
            events = await fetch(self.base)
        except Exception as exc:
            self.error = str(exc) if type(exc) is RuntimeError else type(exc).__name__
            logger.warning(f"[YuanHub 日历] 同步失败 {self.error}")
            return False
        self.store.sync(events, self.groups.values(), clock())
        self.error = ""
        return True

    def live_groups(self):
        return [g for g in self.groups.values() if g.enabled and not self.store.paused(g)]

    def current_group(self, event):
        key = f"{self.platform_id}:GroupMessage:{(event.get_group_id() or '').upper()}"
        return next((g for g in self.live_groups() if g.key == key), None)

    async def run(self):
        first = True
        while True:
            try:
                async with self.lock:
                    await self.tick(clock(), first)
                    first = False
            except (sqlite3.Error, OSError) as exc:
                logger.error(f"[YuanHub 日历] 存储异常，已停止自动投递 {type(exc).__name__}")
                return
            except Exception as exc:
                logger.error(f"[YuanHub 日历] 调度异常 {type(exc).__name__}")
            await asyncio.sleep(60 - clock().timestamp() % 60)

    async def tick(self, now, first):
        self.store.expire(now)
        groups = self.live_groups()
        for group in groups:
            for slot in MEALS:
                if not group.due(slot, now):
                    continue
                end = group.clock(slot, now.date()) + timedelta(minutes=5)
                end = min(end, now.replace(hour=23, minute=59, second=0, microsecond=0))
                await self.send(group, [f"{slot}:{now.date()}"], slot, meal_text(group, slot), end)
        if not self.base or not groups:
            return
        slots = {g.key: next((slot for slot in ("morning", "evening")
                              if g.due(slot, now) and not self.store.slot_done(g, slot, now.date())), None)
                 for g in groups}
        # 正点开启前再读一次，避免按已经延期的旧日程发消息。
        synced = int(self.store.get("synced", 0))
        opening = any(item.enabled and synced < item.starts.timestamp() <= now.timestamp()
                      for item in self.store.current())
        if not (first or opening or now.minute % 15 == 0 or any(slots.values())):
            return
        if not await self.refresh():
            return
        now = clock()
        events = self.store.current()
        for group in groups:
            slot = slots[group.key]
            if slot and group.due(slot, now):
                if await self.broadcast(group, events, slot, now):
                    self.store.complete_slot(group, slot, now.date())
                continue
            await self.broadcast(group, events, "updates", now)

    def plan(self, group, events, slot, now, preview=False):
        rows = reminders(events, group, now, slot, self.store.baseline(group),
                         self.store.delivered(group.key), preview=preview)
        if not preview:
            exhausted = self.store.exhausted(group.key)
            rows = [r for r in rows if r.key not in exhausted]
        return pages(rows, slot, now)

    async def broadcast(self, group, events, slot, now):
        complete = True
        for page in self.plan(group, events, slot, now):
            expiry = (group.clock(slot, now.date()) + timedelta(hours=1)
                      if slot != "updates" else now + timedelta(hours=24))
            deadlines = [e.deadline for e in events if e.active(now) and e.end
                         and any(k.startswith(e.period + ":") for k in page.keys)]
            if deadlines:
                expiry = min(expiry, *deadlines)
            if not await self.send(group, page.keys, slot, page.text(self.markdown), expiry, page):
                complete = False
        return complete

    async def _render_png(self, socket, data):
        async with aiohttp.ClientSession(
            connector=aiohttp.UnixConnector(path=str(socket)),
            timeout=aiohttp.ClientTimeout(total=10), trust_env=False,
        ) as session:
            url = "http://localhost/pools" if data["slot"] == "pools" else "http://localhost/card"
            async with session.post(url, json=data, allow_redirects=False) as response:
                if response.status != 200:
                    raise RuntimeError("本机渲染器未返回图片")
                return await response.read()

    async def card(self, group, slot, page=None):
        socket = self.store.path.parent / "renderer" / "card.sock"
        try:
            html = socket.is_socket()
            if not html and slot != "morning":
                return None
            now = clock()
            data = {"slot": slot, "date": f"{now.month} 月 {now.day} 日"}
            if not html:
                data.update(heading=page.heading, rows=page.rows)
            elif slot == "pools":
                data["date"] += " 周" + "一二三四五六日"[now.weekday()]
                avatars = await fetch_avatars(self.base, page, self.store.path.parent / "avatars")
                data.update(rows=page, avatars=avatars, footer=FOOTER)
            elif slot in ("calendar", "ending"):
                data = page
            else:
                data.update(time=group.times[slot] or now.strftime("%H:%M"),
                            rows=page.rows if page else [],
                            continued=bool(page and page.heading.endswith("（续）")))

            # 只复用筛选后的成图。头像可能乱序返回，字典顺序不影响画面。
            key = hashlib.sha256(json.dumps(data, sort_keys=True).encode()).digest()
            async with self.render_lock:
                if clock().date() != now.date():
                    return None
                if self.card_day != now.date():
                    self.card_cache.clear()
                    self.card_day = now.date()
                if key in self.card_cache:
                    self.card_cache.move_to_end(key)
                    return self.card_cache[key]
                if html:
                    png = await self._render_png(socket, data)
                else:
                    png = await asyncio.to_thread(morning_png, page, self.font)
                if not png or not png.startswith(b"\x89PNG\r\n\x1a\n") or len(png) > 3_750_000:
                    return None
                self.card_cache[key] = png
                while sum(map(len, self.card_cache.values())) > CARD_CACHE_BYTES:
                    self.card_cache.popitem(last=False)
                return png
        except Exception as exc:
            logger.warning(f"[YuanHub 日历] 图片生成失败 {type(exc).__name__}")
        return None

    async def payload(self, http, openid, group, text, slot, page):
        if slot in MEALS or slot in PREVIEWS.values():
            try:
                png = await self.card(group, slot, page)
                if png:
                    route = Route("POST", "/v2/groups/{group_openid}/files", group_openid=openid)
                    result = await http.request(route, retry_time=2, json={
                        "file_type": 1, "file_name": "yuanhub.png", "srv_send_msg": False,
                        "file_data": base64.b64encode(png).decode("ascii"),
                    })
                    if isinstance(result, dict) and result.get("file_info"):
                        return {"msg_type": 7, "media": {"file_info": result["file_info"]}}
            except Exception as exc:
                logger.warning(f"[YuanHub 日历] {slot} 改用文字 {type(exc).__name__}")
        if self.markdown and page:
            return {"msg_type": 2, "markdown": {"content": text}}
        return {"msg_type": 0, "content": text}

    async def send(self, group, keys, slot, text, expires, page=None):
        batch = self.store.claim(group.key, keys, slot, clock(), expires)
        if not batch:
            return False
        submitted = False
        try:
            platform = self.context.get_platform_inst(self.platform_id)
            if not platform or platform.meta().name != "qq_official":
                raise RuntimeError("QQ 适配器未启动")
            http = platform.client.api._http
            openid = group.key.split(":")[-1]
            payload = await self.payload(http, openid, group, text, slot, page)
            route = Route("POST", "/v2/groups/{group_openid}/messages", group_openid=openid)
            if clock() >= expires:
                self.store.finish(batch, "expired")
                return False
            submitted = True
            # botpy 默认断线重试。直接使用最后一次尝试，结果不明时禁止二次提交。
            result = await http.request(route, retry_time=2, json={"msg_seq": randint(1, 10000), **payload})
            receipt = result.get("id") if isinstance(result, dict) else None
        except Exception as exc:
            status = "unknown" if submitted and not isinstance(exc, REJECTED) else "failed"
            self.store.finish(batch, status, error=type(exc).__name__)
            logger.warning(f"[YuanHub 日历] {slot} {status} {type(exc).__name__}")
            return False
        self.store.finish(batch, "sent" if receipt else "unknown", receipt)
        return bool(receipt)

    async def pool_reply(self, group, games):
        async with self.pool_lock:
            now = clock()
            cached = self.pool_cache.get(games)
            if cached and cached[0].date() == now.date() and 0 <= (now - cached[0]).total_seconds() < 60:
                return cached[1]
            try:
                rows = await fetch_pools(self.base, games, now.date())
            except Exception as exc:
                logger.warning(f"[YuanHub 日历] 招募目录读取失败 {type(exc).__name__}")
                return "暂时查不到卡池，稍后再试试吧～"
            if rows:
                reply = await self.card(group, "pools", rows) if len(rows) <= 10 else None
                reply = reply or pool_text(rows)
            else:
                reply = "今天没有开放的限时卡池哦～"
            if clock().date() != now.date():
                return "日期刚刚更新，请再查一次哦～"
            self.pool_cache[games] = now, reply
            return reply

    @filter.command("今天", alias=QUERY_ALIASES)
    async def query(self, event: AstrMessageEvent):
        if event.get_platform_id() != self.platform_id or event.is_private_chat():
            return
        group = self.current_group(event)
        slot = command(event, QUERIES)
        if not group or not slot:
            return
        if slot in POOL_QUERIES:
            games = tuple(g for g in group.games if slot in ("卡池", g + "卡池"))
            if not games or "RECRUITMENT" not in group.categories or len(event.get_message_str().split()) != 1:
                return
            reply = await self.pool_reply(group, games)
            if self.current_group(event) != group:
                return
            if isinstance(reply, bytes):
                yield event.chain_result([Image.fromBytes(reply)])
            else:
                yield event.plain_result(reply)
            return
        now = clock()
        if not self.base or now.timestamp() - int(self.store.get("synced", 0)) > 1200:
            yield event.plain_result("暂时无法读取活动日历，请稍后再试。")
            return
        results = list(self.plan(group, self.store.current(), slot, now))
        if not results:
            yield event.plain_result("目前没有符合条件的活动哦～")
            return
        for index, page in enumerate(results, 1):
            data = page.query_card(slot, group.games, now, index, len(results))
            image = await self.card(group, data["slot"], data)
            if self.current_group(event) != group:
                return
            if clock().date() != now.date():
                yield event.plain_result("日期刚刚更新，请再查一次哦～")
                return
            if image:
                yield event.chain_result([Image.fromBytes(image)])
            else:
                yield event.plain_result(page.text(markdown=True)).use_markdown(True)

    @filter.permission_type(filter.PermissionType.ADMIN)
    @filter.command("播报状态", alias=COMMANDS - {"播报状态"})
    async def manage(self, event: AstrMessageEvent, name: str = ""):
        if event.get_platform_id() != self.platform_id:
            return
        action = command(event, COMMANDS)
        async with self.lock:
            if not event.is_private_chat():
                if action not in GROUP_PREVIEWS or name or not event.is_admin():
                    return
                group = self.current_group(event)
                if not group:
                    return
                name = group.name
            replies = await self.admin(action, name)
        for reply in replies:
            if isinstance(reply, bytes):
                yield event.chain_result([Image.fromBytes(reply)])
            elif action in PREVIEWS:
                yield event.plain_result(reply).use_markdown(True)
            else:
                yield event.plain_result(reply)

    async def admin(self, action, name):
        if action == "同步活动":
            return ["日历已刷新。" if await self.refresh() else f"同步失败 {self.error}"]
        if action == "播报状态":
            stamp = int(self.store.get("synced", 0))
            last = str(datetime.fromtimestamp(stamp, ZONE)) if stamp else "尚未同步"
            lines = ["调度已停止" if self.task.done() else "调度运行中", "最近同步 " + last]
            now = clock()
            events = self.store.current()
            if stamp:
                active = sum(e.active(now) for e in events)
                future = sum(e.enabled and e.starts > now for e in events)
                lines.append(f"上次日历中进行中 {active} 项，未到开始时间 {future} 项")
            if self.error:
                lines.append("最近错误 " + self.error)
            for g in self.groups.values():
                state = "未开启" if not g.enabled else "已暂停" if self.store.paused(g) else "已开启"
                counts = self.store.counts(g.key, at(now.date(), "00:00"))
                lines.append(f"{g.name} · {state}　今日已发 {counts.get('sent', 0)}，"
                             f"失败 {counts.get('failed', 0)}，累计待确认 {counts.get('unknown', 0)}")
            return ["\n".join(lines)]
        group = self.groups.get(name)
        if not group:
            return ["请在指令后加空格和群别名。可用群：" + "、".join(self.groups)]
        if action in ("暂停播报", "恢复播报"):
            self.store.pause(group, action == "暂停播报")
            return [f"{group.name} 已{action}。" + ("" if group.enabled else "群配置开关仍关闭。")]
        if action == "播报记录":
            return ["\n".join(
                f"{datetime.fromtimestamp(r['updated'], ZONE):%m-%d %H:%M} {r['kind']} {r['status']} "
                f"×{r['attempts']} {r['error'] or ''}" for r in self.store.history(group.key)
            ) or "尚无投递记录。"]
        if action == "进膳预览":
            replies = []
            for slot in MEALS:
                if group.times[slot]:
                    image = await self.card(group, slot)
                    replies.append(image or f"{group.times[slot]} {meal_text(group, slot)}")
            return replies or ["本群没有开启进膳提醒。"]
        if action in PREVIEWS:
            if not await self.refresh():
                return [f"同步失败 {self.error}"]
            slot = PREVIEWS[action]
            now = clock()
            replies = []
            for page in self.plan(group, self.store.current(), slot, now, True):
                card = await self.card(group, slot, page)
                replies.append(card or page.text(markdown=True))
            return replies or ["当前没有需要播报的活动。"]
        return ["未识别的播报指令。"]
