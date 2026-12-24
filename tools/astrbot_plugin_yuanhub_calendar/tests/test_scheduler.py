"""Drive the minute scheduler with a fixed clock and local receipts only."""
import sys
import unittest
from dataclasses import replace
from datetime import timedelta
from importlib import import_module
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import AsyncMock, MagicMock, Mock, call, patch

from .test_calendar import DAY, EVENT
from ..pools import active_pools, pool_text
from ..storage import Store


def decorator(*args, **kwargs):
    return lambda method: method


class Star:
    def __init__(self, context):
        self.context = context


class Rejected(Exception):
    pass


def scheduler_module():
    filters = SimpleNamespace(command=decorator, permission_type=decorator, PermissionType=Mock())
    modules = {
        "astrbot.api": Mock(), "astrbot.api.event": Mock(filter=filters),
        "astrbot.api.star": Mock(Star=Star), "astrbot.api.message_components": Mock(),
        "botpy.http": Mock(), "botpy.errors": SimpleNamespace(AuthenticationFailedError=Rejected,
            ForbiddenError=Rejected, NotFoundError=Rejected, SequenceNumberError=Rejected),
        "aiohttp": Mock(),
    }
    with patch.dict(sys.modules, modules):
        return import_module("..main", __package__)


class Scheduler(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.module = scheduler_module()
        self.now = DAY
        self.feed = {}
        self.module.clock = lambda: self.now
        self.module.fetch = AsyncMock(side_effect=lambda base: self.feed)
        self.request = AsyncMock(return_value={"id": "ok"})
        platform = Mock()
        platform.meta.return_value.name = "qq_official"
        platform.client.api._http.request = self.request
        ctx = Mock()
        ctx.get_platform_inst.return_value = platform
        self.bot = self.module.YuanHubCalendar(ctx, {
            "platform_id": "test", "font_path": "", "api_base": "https://example.com", "markdown": False,
            "groups": [{"name": "one", "openid": "a" * 32, "enabled": True, "game": "双服"}],
        })
        self.bot.card = AsyncMock(return_value=None)
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.bot.store = Store(Path(tmp.name))
        self.addCleanup(self.bot.store.close)

    async def tick(self, hour, minute=0, first=False):
        self.now = DAY.replace(hour=hour, minute=minute)
        await self.bot.tick(self.now, first)

    def message(self, command, *, admin=True, group="a" * 32, platform="test"):
        event = Mock()
        event.get_message_str.return_value = "#" + command
        event.get_platform_id.return_value = platform
        event.is_private_chat.return_value = group is None
        event.get_group_id.return_value = group
        event.is_admin.return_value = admin
        event.plain_result.side_effect = lambda text: SimpleNamespace(
            use_markdown=lambda enabled: (text, enabled))
        return event

    async def query_replies(self, command="卡池", **options):
        event = self.message(command, admin=False, **options)
        event.plain_result.side_effect = lambda text: text
        event.chain_result.return_value = "image"
        return [r async for r in self.bot.query(event)]

    async def test_qq_panel_slash_aliases_only_for_public_queries(self):
        for name in self.module.QUERIES:
            self.assertIn("/" + name, self.module.QUERY_ALIASES)
            event = self.message(name, admin=False)
            event.get_message_str.return_value = "/" + name
            self.assertEqual(self.module.command(event, self.module.QUERIES), name)
        self.assertFalse(self.module.QUERY_ALIASES.intersection("/" + name for name in self.module.COMMANDS))
        self.module.fetch_pools = AsyncMock(return_value=[])
        event = self.message("如鸢卡池", admin=False)
        event.get_message_str.return_value = "/如鸢卡池"
        self.assertEqual(len([reply async for reply in self.bot.query(event)]), 1)
        self.module.fetch_pools.assert_awaited_once_with(self.bot.base, ("如鸢",), DAY.date())
        event.is_private_chat.return_value = True
        self.assertEqual([reply async for reply in self.bot.query(event)], [])

    async def test_pool_scope_before_lookup_and_after_pause(self):
        group = self.bot.groups["one"]
        self.module.fetch_pools = AsyncMock(return_value=[])
        for options in ({"platform": "other"}, {"group": None}, {"group": "b" * 32}):
            self.assertEqual(await self.query_replies(**options), [])
        self.assertEqual(await self.query_replies("卡池 two"), [])
        for change in ({"enabled": False}, {"categories": ("ACTIVITY",)}, {"games": ("如鸢",)}):
            self.bot.groups["one"] = replace(group, **change)
            self.assertEqual(await self.query_replies("代号鸢卡池"), [])
        self.module.fetch_pools.assert_not_awaited()
        self.module.fetch_pools.side_effect = lambda *_: self.bot.store.pause(group, True) or []
        self.assertEqual(await self.query_replies(), [])
        self.assertEqual(await self.query_replies(), [])
        self.module.fetch_pools.assert_awaited_once_with(self.bot.base, ("如鸢",), DAY.date())

    async def test_pool_queries_separate_games_cache_and_receipts(self):
        group = self.bot.groups["one"]
        self.bot.groups["two"] = replace(group, name="two", games=("代号鸢",),
                                         key="test:GroupMessage:" + "B" * 32)
        self.module.fetch_pools = AsyncMock(return_value=[{"game": "如鸢"}])
        self.bot.card.return_value = b"png"
        for command in ("卡池", "卡池", "如鸢卡池", "代号鸢卡池"):
            self.assertEqual(await self.query_replies(command), ["image"])
        self.assertEqual(await self.query_replies(group="b" * 32), ["image"])
        self.assertEqual(await self.query_replies("如鸢卡池", group="b" * 32), [])
        self.assertEqual([c.args[1] for c in self.module.fetch_pools.await_args_list],
                         [("如鸢", "代号鸢"), ("如鸢",), ("代号鸢",)])
        self.assertEqual(self.bot.card.await_count, 3)
        self.now += timedelta(seconds=60)
        self.module.fetch_pools.side_effect = [RuntimeError(), [], []]
        self.assertIn("稍后", (await self.query_replies())[0])
        self.assertIn("没有开放", (await self.query_replies())[0])
        self.now = DAY.replace(hour=23, minute=59, second=59)
        self.module.fetch_pools.side_effect = None
        await self.query_replies()
        self.now += timedelta(seconds=1)
        await self.query_replies()
        self.assertEqual(self.module.fetch_pools.await_args.args[2], self.now.date())
        self.assertEqual(self.bot.store.history(group.key), [])
        self.request.assert_not_called()
        self.module.fetch.assert_not_called()

    async def test_public_catalog_filters_and_falls_back_to_grouped_text(self):
        pool = dict(name="同名池", game="如鸢", start_date="2026-12-23", end_date="2026-12-24",
                    enabled=True, pool_type="limited", up_status="partial", up_agents=[
                        dict(name="甲", active=True, id="slot", operator_id="char_001_a"),
                        dict(name="乙", active=False), dict(name="丙", active=True)])
        rows = [pool, dict(pool, game="代号鸢", end_date="2027-01-01"),
                dict(pool, name="自选池", allow_custom_up=True, end_date="2026-12-23"),
                dict(pool, name="复刻池", pool_type="复刻招募", end_date="2026-12-30")]
        rows.extend(dict(pool, **change) for change in (
            {"name": "绣衣天下"}, {"enabled": False}, {"hidden": True}, {"start_date": None},
            {"end_date": None}, {"start_date": "2026-12-24"}, {"end_date": "2026-12-22"}))
        payload = {"status_code": 200, "data": {"pools": rows}}
        selected = active_pools(payload, "如鸢", DAY.date())
        self.assertEqual([p["type"] for p in selected], ["自选", "限定", "复刻"])
        self.assertEqual([p["days"] for p in selected], [0, 1, 7])
        self.assertEqual(selected[0]["agents"], [])
        self.assertEqual(selected[1]["agents"], [{"name": "甲", "id": "char_001_a"}, {"name": "丙", "id": None}])
        session = MagicMock()
        self.module.aiohttp.ClientSession = MagicMock()
        self.module.aiohttp.ClientSession.return_value.__aenter__.return_value = session
        reply = session.get.return_value.__aenter__.return_value
        reply.status = 200
        reply.json = AsyncMock(return_value=payload)
        text, = await self.query_replies()
        self.assertEqual(session.get.call_args_list, [
            call(self.bot.base + "/v1/recruitment/catalog", params={"game": game}, allow_redirects=False)
            for game in ("如鸢", "代号鸢")])
        self.assertEqual(text, pool_text(selected + active_pools(payload, "代号鸢", DAY.date())))
        self.assertEqual(text.count("同名池"), 2)
        self.assertIn("剩 9 天", text)
        self.assertIn("UP 自选", text)
        self.assertNotIn("双服", text)

    async def test_pool_card_only_fetches_matching_public_avatars(self):
        agents = [{"name": "甲", "id": "char_001_a"}, {"name": "乙", "id": "char_../other"}]
        rows = [{"game": game, "agents": agents} for game in ("如鸢", "代号鸢")]
        public, renderer = MagicMock(), MagicMock()
        avatar = public.get.return_value.__aenter__.return_value
        avatar.status = 200
        avatar.headers = {"Last-Modified": "Wed, 23 Dec 2026 01:00:00 GMT"}
        avatar.content = MagicMock()
        avatar.content.iter_chunked.return_value.__aiter__.return_value = [b"RIFF1234", b"WEBP"]
        image = renderer.post.return_value.__aenter__.return_value
        image.status = 200
        image.read = AsyncMock(return_value=b"\x89PNG\r\n\x1a\n")
        self.module.aiohttp.ClientSession = MagicMock(side_effect=[
            MagicMock(__aenter__=AsyncMock(return_value=session)) for session in (public, renderer)])
        with patch.object(Path, "is_socket", return_value=True):
            png = await self.module.YuanHubCalendar.card(self.bot, self.bot.groups["one"], "pools", rows)
        self.assertEqual(png, image.read.return_value)
        public.get.assert_called_once_with("https://example.com/avatar/char_001_a.webp", headers={}, allow_redirects=False)
        self.assertEqual(renderer.post.call_args.args, ("http://localhost/pools",))
        data = renderer.post.call_args.kwargs["json"]
        self.assertEqual(set(data), {"date", "slot", "rows", "avatars", "footer"})
        self.assertEqual(set(data["avatars"]), {"char_001_a"})

    async def test_avatar_cache_reuse_revalidation_and_refresh(self):
        directory = self.bot.store.path.parent / "avatars"
        rows = [{"agents": [{"id": "char_001_a"}]}]
        session = MagicMock()
        self.module.aiohttp.ClientSession = MagicMock()
        self.module.aiohttp.ClientSession.return_value.__aenter__.return_value = session
        response = session.get.return_value.__aenter__.return_value
        response.status = 200
        modified = "Wed, 23 Dec 2026 01:00:00 GMT"
        response.headers = {"Last-Modified": modified}
        response.content = MagicMock()
        chunks = response.content.iter_chunked.return_value.__aiter__
        chunks.return_value = [b"RIFF1234WEBPfirst"]

        async def load(seconds):
            with patch("time.time", return_value=seconds):
                return await self.module.fetch_avatars(self.bot.base, rows, directory)

        first = await load(0)
        self.assertIn("char_001_a", first)
        self.assertEqual(await load(86399), first)
        self.assertEqual(session.get.call_count, 1)
        response.status = 304
        self.assertEqual(await load(86400), first)
        self.assertEqual(session.get.call_args.kwargs["headers"], {"If-Modified-Since": modified})
        self.assertEqual(await load(86500), first)
        self.assertEqual(session.get.call_count, 2)
        self.assertEqual(response.content.iter_chunked.call_count, 1)
        response.status = 503
        self.assertEqual(await load(172800), first)
        response.status = 200
        chunks.return_value = [b"RIFF1234WEBPsecond"]
        second = await load(172801)
        self.assertNotEqual(first, second)
        self.assertEqual(await load(172802), second)
        self.assertEqual(session.get.call_count, 4)

    async def test_group_previews_do_not_consume_or_repeat_scheduled_messages(self):
        self.feed = {(EVENT.game, EVENT.id): EVENT}
        for action, hour in (("早报预览", 9), ("晚报预览", 20)):
            self.now = DAY.replace(hour=hour)
            before = self.request.await_count
            for _ in range(2):
                (text, markdown), = [r async for r in self.bot.manage(self.message(action))]
                self.assertTrue(markdown)
                self.assertIn("明天 04:59", text)
            self.assertEqual(self.request.await_count, before)
            await self.tick(hour)
            await self.tick(hour, 1)
            self.assertEqual(self.request.await_count, before + 1)
        private = self.message("晚报预览 one", group=None)
        self.assertEqual([r async for r in self.bot.manage(private, "one")], [(text, True)])

    async def test_group_preview_cannot_manage_or_select_other_groups(self):
        group = self.bot.groups["one"]
        self.bot.groups["two"] = replace(group, name="two", key="test:GroupMessage:" + "B" * 32)
        self.bot.admin = AsyncMock(return_value=[])
        for action, name, options in (
            ("晚报预览", "", {"admin": False}), ("早报预览", "", {"platform": "other"}),
            ("晚报预览", "", {"group": "c" * 32}), ("早报预览 two", "two", {}),
            ("进膳预览", "", {"admin": False}), ("进膳预览 two", "two", {}),
            ("暂停播报 one", "one", {}), ("播报状态", "", {}), ("同步活动", "", {}),
        ):
            event = self.message(action, **options)
            self.assertEqual([r async for r in self.bot.manage(event, name)], [])
        self.bot.store.pause(group, True)
        self.assertEqual([r async for r in self.bot.manage(self.message("晚报预览"))], [])
        self.bot.groups["one"] = replace(group, enabled=False)
        self.bot.store.pause(group, False)
        self.assertEqual([r async for r in self.bot.manage(self.message("早报预览"))], [])
        self.bot.admin.assert_not_awaited()
        event = self.message("晚报预览", group="b" * 32)
        self.assertEqual([r async for r in self.bot.manage(event)], [])
        self.bot.admin.assert_awaited_once_with("晚报预览", "two")

    async def test_meal_preview_uses_group_slots_without_fetch_or_delivery(self):
        group = self.bot.groups["one"]
        group.times["second"] = ""
        self.bot.card.side_effect = [b"first", None]
        event = self.message("进膳预览")
        event.plain_result.side_effect = lambda text: text
        replies = [r async for r in self.bot.manage(event)]
        self.assertEqual([c.args for c in self.bot.card.await_args_list], [(group, "first"), (group, "last")])
        event.chain_result.assert_called_once()
        self.assertIn("23:30", replies[1])
        self.assertEqual(self.bot.store.history(group.key), [])
        self.module.fetch.assert_not_called()
        self.request.assert_not_called()
        self.bot.card.side_effect = None
        await self.tick(11)
        await self.tick(11, 1, first=True)
        self.assertEqual(self.request.await_count, 1)

    async def test_all_five_cards_upload_without_sending_then_post_only_once(self):
        self.feed = {(EVENT.game, EVENT.id): EVENT}
        self.bot.card.return_value = b"image"
        self.request.side_effect = [{"file_info": "stored"}, {"id": "receipt"}] * 5
        await self.tick(8, first=True)
        for i, (hour, minute) in enumerate(((9, 0), (11, 0), (16, 0), (20, 0), (23, 30)), 1):
            await self.tick(hour, minute)
            await self.tick(hour, minute + 1, first=True)
            self.assertEqual(self.request.await_count, i * 2)
            upload, send = self.request.await_args_list[-2:]
            self.assertFalse(upload.kwargs["json"]["srv_send_msg"])
            self.assertEqual(send.kwargs["json"]["msg_type"], 7)
            self.assertEqual(send.kwargs["json"]["media"], {"file_info": "stored"})
        self.assertEqual([c.args[1] for c in self.bot.card.await_args_list],
                         ["morning", "first", "second", "evening", "last"])

    async def test_activity_images_obey_game_scope_and_pause(self):
        events = [EVENT, replace(EVENT, game="代号鸢"), replace(EVENT, id="b", title="单服")]
        self.feed = {(e.game, e.id): e for e in events}
        await self.bot.refresh()
        self.bot.card.return_value = b"png"
        for name in ("今天", "活动日历", "快结束了", "如鸢活动", "代号鸢活动"):
            event = self.message(name, admin=False)
            event.get_message_str.return_value = "/" + name
            self.assertEqual([r async for r in self.bot.query(event)], [event.chain_result.return_value])
            _, slot, data = self.bot.card.await_args.args
            self.assertEqual(slot, "ending" if name == "快结束了" else "calendar")
            if name in ("如鸢活动", "代号鸢活动"):
                self.assertTrue(data["solo"])
                self.assertEqual(data["title"], name)
                self.assertTrue(all(r["games"] == [name[:-2]] for r in data["rows"]))
            else:
                self.assertFalse(data["solo"])
                self.assertEqual(len(data["rows"]), 2)
                self.assertIn(["如鸢", "代号鸢"], [r["games"] for r in data["rows"]])
        group = self.bot.groups["one"]
        self.bot.groups["one"] = replace(group, games=("代号鸢",))
        self.assertEqual(await self.query_replies("今天"), ["image"])
        data = self.bot.card.await_args.args[2]
        self.assertEqual(data["title"], "代号鸢活动")
        self.assertEqual(len(data["rows"]), 1)
        self.assertIn("没有符合条件", (await self.query_replies("如鸢活动"))[0])
        self.assertEqual(await self.query_replies("活动日历", group="b" * 32), [])
        self.assertEqual(await self.query_replies("活动日历", group=None), [])
        self.bot.card.side_effect = lambda *_: self.bot.store.pause(group, True) or b"png"
        self.assertEqual(await self.query_replies("快结束了"), [])
        self.assertEqual(self.bot.store.history(group.key), [])
        self.request.assert_not_called()

    async def test_activity_pages_fall_back_individually(self):
        self.feed = {(EVENT.game, str(i)): replace(EVENT, id=str(i), title=f"活动{i:02}")
                     for i in range(11)}
        await self.bot.refresh()
        self.bot.card.side_effect = [b"png", None]
        event = self.message("活动日历", admin=False)
        first, (text, markdown) = [r async for r in self.bot.query(event)]
        self.assertEqual(first, event.chain_result.return_value)
        self.assertTrue(markdown)
        self.assertIn("活动10", text)
        self.assertNotIn("活动09", text)
        cards = [c.args[2] for c in self.bot.card.await_args_list]
        self.assertEqual([c["page"] for c in cards], ["1/2", "2/2"])
        self.assertEqual([len(c["rows"]) for c in cards], [10, 1])
        self.assertEqual([r["title"] for c in cards for r in c["rows"]], [f"活动{i:02}" for i in range(11)])

    async def test_group_query_groups_deadlines_without_claiming_delivery(self):
        events = [EVENT, replace(EVENT, id="b", title="另一个活动"),
                  replace(EVENT, id="c", start="2026-12-22", end="2026-12-23", title="未标时间")]
        self.feed = {(e.game, e.id): e for e in events}
        await self.bot.refresh()
        # An older renderer rejects the new card type.
        del self.bot.card
        session = MagicMock()
        session.post.return_value.__aenter__.return_value.status = 400
        self.module.aiohttp.ClientSession = MagicMock()
        self.module.aiohttp.ClientSession.return_value.__aenter__.return_value = session
        with patch.object(Path, "is_socket", return_value=True):
            (text, markdown), = [r async for r in self.bot.query(self.message("今天", admin=False))]
        self.assertEqual(session.post.call_args.args, ("http://localhost/card",))
        data = session.post.call_args.kwargs["json"]
        self.assertEqual(data["slot"], "calendar")
        self.assertEqual(len(data["rows"]), 3)
        self.assertTrue(markdown)
        self.assertIn("**今天截止（时间未注明）**", text)
        self.assertEqual(text.count("**明天 04:59 截止**"), 1)
        self.assertEqual(text.count("- 〔如鸢〕"), 3)
        self.assertEqual(self.bot.store.history(self.bot.groups["one"].key), [])
        self.request.assert_not_called()

    async def test_one_morning_and_one_evening_before_early_deadline(self):
        self.feed = {(EVENT.game, EVENT.id): EVENT}
        await self.tick(8, first=True)
        self.request.assert_not_called()
        await self.tick(9)
        await self.tick(9, 1, first=True)
        await self.tick(9, 15)
        self.assertEqual(self.request.await_count, 1)
        self.assertIn("今日活动", self.request.call_args.kwargs["json"]["content"])
        await self.tick(20)
        await self.tick(20, 1, first=True)
        self.assertEqual(self.request.await_count, 2)
        self.assertIn("明天 04:59", self.request.call_args.kwargs["json"]["content"])

    async def test_meals_still_send_once_when_calendar_is_down(self):
        self.module.fetch.side_effect = TimeoutError()
        for hour, minute in ((11, 0), (16, 0), (23, 30)):
            await self.tick(hour, minute)
            await self.tick(hour, minute + 1)
        self.assertEqual(self.request.await_count, 3)
        self.assertEqual([call.kwargs["json"]["content"] for call in self.request.await_args_list],
                         list(self.module.MEALS.values()))

    async def test_pause_survives_reload_and_preview_does_not_claim(self):
        self.feed = {(EVENT.game, EVENT.id): EVENT}
        await self.tick(8, first=True)
        await self.bot.admin("早报预览", "one")
        self.request.assert_not_called()
        await self.bot.admin("暂停播报", "one")
        path = self.bot.store.path.parent
        self.bot.store.close()
        self.bot.store = Store(path)
        self.addCleanup(self.bot.store.close)
        await self.tick(9)
        await self.tick(11)
        self.request.assert_not_called()
        await self.bot.admin("恢复播报", "one")
        await self.tick(16)
        self.assertEqual(self.request.await_count, 1)

    async def test_unconfirmed_post_never_retried_but_rejected_post_can_retry(self):
        self.request.side_effect = [TimeoutError(), Rejected(), {"id": "ok"}]
        await self.tick(11)
        await self.tick(11, 2)
        self.assertEqual(self.request.await_count, 1)
        await self.tick(16)
        await self.tick(16, 2)
        self.assertEqual(self.request.await_count, 3)
        group = self.bot.groups["one"]
        self.assertEqual([r["status"] for r in self.bot.store.history(group.key)], ["sent", "unknown"])

    async def test_prior_day_feed_never_posts_a_postponed_activity(self):
        self.feed = {(EVENT.game, EVENT.id): EVENT}
        await self.tick(8, first=True)
        self.feed = {}
        await self.tick(9)
        await self.tick(20)
        self.request.assert_not_called()

    async def test_failed_image_upload_falls_back_before_single_message_post(self):
        self.bot.card = AsyncMock(return_value=b"image")
        self.request.side_effect = [TimeoutError(), {"id": "receipt"}]
        self.feed = {(EVENT.game, EVENT.id): EVENT}
        await self.tick(8, first=True)
        await self.tick(9)
        self.assertEqual(self.request.await_count, 2)
        self.assertFalse(self.request.await_args_list[0].kwargs["json"]["srv_send_msg"])
        self.assertEqual(self.request.call_args.kwargs["json"]["msg_type"], 0)
        await self.tick(9, 2, first=True)
        self.assertEqual(self.request.await_count, 2)

    async def test_opening_between_poll_intervals_does_not_wait_or_repeat(self):
        event = replace(EVENT, start="2026-12-23T12:07:00+08:00")
        self.feed = {(event.game, event.id): event}
        await self.tick(8, first=True)
        await self.tick(9)
        await self.tick(12)
        self.request.assert_not_called()
        await self.tick(12, 7)
        await self.tick(12, 15)
        self.assertEqual(self.request.await_count, 1)
        self.assertIn("活动开启", self.request.call_args.kwargs["json"]["content"])
