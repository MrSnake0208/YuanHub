"""Drive the minute scheduler with a fixed clock and local receipts only."""
import sys
import unittest
from dataclasses import replace
from importlib import import_module
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import AsyncMock, Mock, patch

from .test_calendar import DAY, EVENT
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

    async def test_group_query_groups_deadlines_without_claiming_delivery(self):
        events = [EVENT, replace(EVENT, id="b", title="另一个活动"),
                  replace(EVENT, id="c", start="2026-12-22", end="2026-12-23", title="未标时间")]
        self.feed = {(e.game, e.id): e for e in events}
        await self.bot.refresh()
        (text, markdown), = [r async for r in self.bot.query(self.message("今天", admin=False))]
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
