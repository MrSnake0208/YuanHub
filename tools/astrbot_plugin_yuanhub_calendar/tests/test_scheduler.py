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
