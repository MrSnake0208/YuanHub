import json
import unittest
from dataclasses import replace
from datetime import datetime, timedelta
from pathlib import Path
from tempfile import TemporaryDirectory

from ..messages import pages
from ..schedule import (CATEGORIES, DEFAULT_TIMES, GAMES, ZONE, Event, Group,
                        parse_snapshot, read_groups, reminders)
from ..storage import Store

DAY = datetime(2026, 12, 23, 9, tzinfo=ZONE)
GROUP = Group("one", "一群", GAMES, CATEGORIES, DEFAULT_TIMES, True)
OTHER = replace(GROUP, key="two", name="二群")
EVENT = Event("如鸢", "a", "活动", "LEVEL", "ACTIVITY", "WHITE_PIGEON",
              "2026-12-23T09:00:00+08:00", "2026-12-24T04:59:00+08:00")


class Calendar(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name)
        self.db = Store(self.directory)
        self.addCleanup(lambda: self.db.close())

    def sync(self, *items, now=DAY, groups=(GROUP, OTHER)):
        self.db.sync({(i.game, i.id): i if i.enabled else None for i in items}, groups, now)

    def plan(self, slot="updates", now=DAY, group=GROUP):
        return reminders(self.db.current(), group, now, slot, self.db.baseline(group),
                         self.db.delivered(group.key))

    def claim(self, keys, group=GROUP, now=DAY):
        return self.db.claim(group.key, keys, "morning", now, DAY + timedelta(hours=1))

    def test_group_configuration_and_meal_windows(self):
        schema = json.loads((Path(__file__).parents[1] / "_conf_schema.json").read_text())
        row = {k: v["default"] for k, v in schema["groups"]["templates"]["group"]["items"].items()}
        row.update(name="群", openid="A" * 32)
        config = {"groups": [row], "platform_id": "qq"}
        group = read_groups(config)["群"]
        self.assertFalse(group.enabled)
        for slot, hour, minute in [("first", 11, 0), ("second", 16, 0), ("last", 23, 30)]:
            start = DAY.replace(hour=hour, minute=minute)
            self.assertFalse(group.due(slot, start - timedelta(seconds=1)))
            self.assertTrue(group.due(slot, start))
            self.assertTrue(group.due(slot, start + timedelta(minutes=2)))
            self.assertFalse(group.due(slot, start + timedelta(minutes=5)))
        row["second"] = "15:59"
        with self.assertRaises(ValueError):
            read_groups(config)

    def test_snapshot_validation_rejects_private_partial_stale_or_duplicate_data(self):
        row = dict(game="如鸢", id="a", category="ACTIVITY", enabled=True, title="标题",
                   source_type="LEVEL", time_zone="Asia/Shanghai",
                   start_at="2026-12-23T01:00:00Z", start_date="2026-12-23")
        data = dict(complete=True, generated_at=DAY.isoformat(), items=[row])
        payload = {"status_code": 200, "data": data}
        self.assertEqual(parse_snapshot(payload, DAY)["如鸢", "a"].starts, DAY)
        for invalid in (dict(complete=False), dict(items=[row, row]),
                        dict(items=[dict(row, source_type="PRIVATE_ITEM")]),
                        dict(generated_at=(DAY - timedelta(hours=2)).isoformat())):
            with self.assertRaises(ValueError):
                parse_snapshot(dict(payload, data={**data, **invalid}), DAY)

    def test_initial_baseline_is_per_group_and_never_replays(self):
        self.sync(EVENT, groups=(GROUP,))
        self.assertEqual(self.plan(), [])
        self.sync(EVENT, replace(EVENT, id="b"))
        self.assertEqual([r.event.id for r in self.plan()], ["b"])
        self.assertEqual(self.plan(group=OTHER), [])
        self.assertTrue(self.plan("evening", DAY.replace(hour=20)))

    def test_future_event_waits_and_morning_receipt_survives_restart(self):
        self.sync(EVENT, now=DAY - timedelta(days=1))
        self.assertEqual(self.plan(now=DAY - timedelta(minutes=1)), [])
        self.sync(EVENT)
        page, = pages(self.plan("morning"), "morning", DAY)
        self.assertEqual(len(page.rows), 1)
        self.assertEqual(len(page.keys), 2)
        self.db.finish(self.claim(page.keys), "sent", "receipt")
        self.assertEqual(self.db.counts(GROUP.key, DAY), {"sent": 1})
        self.db.close()
        self.db = Store(self.directory)
        self.sync(EVENT)
        self.assertEqual(self.plan("morning"), [])
        self.assertEqual(self.plan(), [])
        self.assertEqual(len(self.plan(group=OTHER)), 1)
        self.assertTrue(self.plan("evening", DAY.replace(hour=20)))

    def test_unknown_delivery_never_retries_or_blocks_another_group(self):
        keys = ["first:2026-12-23"]
        self.assertTrue(self.claim(keys))
        self.db.close()
        self.db = Store(self.directory)
        self.assertEqual(self.db.history(GROUP.key)[0]["status"], "unknown")
        self.assertIsNone(self.claim(keys))
        self.assertTrue(self.claim(keys, OTHER))

    def test_clear_failure_retries_with_backoff_and_limit(self):
        keys = ["last:2026-12-23"]
        for minute in range(3):
            now = DAY + timedelta(minutes=minute)
            batch = self.claim(keys, now=now)
            self.assertIsNotNone(batch)
            self.db.finish(batch, "failed")
            self.assertIsNone(self.claim(keys, now=now))
        self.assertIsNone(self.claim(keys, now=DAY + timedelta(minutes=4)))

    def test_database_loss_and_duplicate_schedulers_fail_closed(self):
        with self.assertRaises(BlockingIOError):
            Store(self.directory)
        self.db.close()
        (self.directory / "calendar.db").unlink()
        with self.assertRaises(RuntimeError):
            Store(self.directory)

    def test_explicit_cancel_only_after_announcement_missing_is_not_cancel(self):
        self.sync()
        self.sync(EVENT)
        self.db.finish(self.claim([self.plan()[0].key]), "sent")
        self.sync()
        self.assertEqual(self.plan(), [])
        self.sync(replace(EVENT, enabled=False))
        self.assertEqual(self.plan()[0].section, "活动取消")
        self.assertEqual(self.plan(group=OTHER), [])

    def test_historical_edits_silent_reopen_and_new_cycle(self):
        old = replace(EVENT, start="2026-11-01T09:00:00+08:00", end="2026-11-23T04:59:00+08:00")
        self.sync(old)
        self.sync(replace(old, end="2026-11-24T04:59:00+08:00"))
        self.assertEqual(self.plan(), [])
        period = self.db.current()[0].period
        self.sync(EVENT)
        self.assertNotEqual(self.plan()[0].event.period, period)
        self.assertEqual(self.plan()[0].section, "活动开启")

    def test_title_only_silent_change_deadline_and_early_close(self):
        self.sync(EVENT)
        self.sync(replace(EVENT, title="修正"))
        self.assertEqual(self.plan(), [])
        self.sync(replace(EVENT, end="2026-12-25T12:00:00+08:00"))
        self.assertEqual(self.plan()[0].section, "时间调整")
        self.sync(replace(EVENT, end="2026-12-23T10:00:00+08:00"), now=DAY.replace(hour=11))
        self.assertEqual(self.plan(now=DAY.replace(hour=11))[0].section, "提前结束")

    def test_future_replacement_uses_a_new_period_even_if_loaded_before_old_end(self):
        self.sync()
        self.sync(EVENT)
        self.db.finish(self.claim([self.plan()[0].key]), "sent")
        later = replace(EVENT, start="2026-12-25T09:00:00+08:00", end="2026-12-26T04:59:00+08:00")
        self.sync(later)
        self.assertEqual(self.plan(), [])
        self.sync(later, now=later.starts)
        self.assertEqual(self.plan(now=later.starts)[0].section, "活动开启")

    def test_reopening_an_expired_period_notifies_even_if_opening_was_sent(self):
        self.sync()
        self.sync(EVENT)
        self.db.finish(self.claim([self.plan()[0].key]), "sent")
        tomorrow = DAY + timedelta(days=1)
        self.sync(EVENT, now=tomorrow)
        self.sync(replace(EVENT, end="2026-12-25T04:59:00+08:00"), now=tomorrow)
        self.assertEqual(self.plan(now=tomorrow)[0].section, "恢复进行")

    def test_morning_and_evening_bounds(self):
        self.assertTrue(GROUP.due("morning", DAY))
        self.assertFalse(GROUP.due("morning", DAY.replace(hour=8)))
        self.sync(*(replace(EVENT, id=hour, end=f"2026-12-24T{hour}:00+08:00")
                    for hour in ("04:59", "09:00", "09:01")))
        rows = self.plan("evening", DAY.replace(hour=20))
        self.assertEqual({r.event.id for r in rows}, {"04:59", "09:00"})
        self.assertEqual(self.plan("今天", DAY + timedelta(days=2)), [])

    def test_two_games_merge_only_identical_periods_and_keep_keys(self):
        other = replace(EVENT, game="代号鸢")
        self.sync(EVENT, other)
        page, = pages(self.plan("morning"), "morning", DAY)
        self.assertIn("双服", page.text())
        self.assertEqual(len(page.keys), 2)
        self.sync(EVENT, replace(other, end="2026-12-24T05:00:00+08:00"))
        page, = pages(self.plan("今天"), "今天", DAY)
        self.assertEqual(len(page.rows), 2)
        self.assertNotIn("双服", page.text())

    def test_training_period_titles_merge_for_display_only(self):
        training = replace(EVENT, title="第二十九期", subtype="AGENT_TRAINING")
        full = replace(training, game="代号鸢", title="第二十九期密探特训")
        self.sync(training, full)
        page, = pages(self.plan("morning"), "morning", DAY)
        self.assertEqual([row[1] for row in page.rows], ["〔双服〕第二十九期密探特训"])
        self.assertEqual(len(set(page.keys)), 2)
        self.assertEqual({e.title for e in self.db.current()}, {training.title, full.title})
        self.sync(replace(training, title="第30期"), replace(EVENT, id="other", title="第二十九期"))
        page, = pages(self.plan("今天"), "今天", DAY)
        self.assertEqual({row[1] for row in page.rows}, {"〔如鸢〕第30期密探特训", "〔如鸢〕第二十九期"})

    def test_date_only_never_invents_time(self):
        self.sync()
        self.sync(replace(EVENT, start="2026-12-22", end="2026-12-24"))
        self.assertEqual(self.plan(), [])
        page, = pages(self.plan("morning"), "morning", DAY)
        self.assertIn("时间未注明", page.text())
        self.assertNotIn("23:59", page.text())
        self.assertEqual(self.plan("evening", DAY.replace(hour=20)), [])

    def test_query_cards_share_inclusive_72_hour_window_and_date_only_rules(self):
        limit = DAY + timedelta(hours=72)
        self.sync(
            replace(EVENT, id="edge", title="边界", end=limit.isoformat()),
            replace(EVENT, id="late", title="稍晚", end=(limit + timedelta(seconds=1)).isoformat()),
            replace(EVENT, id="day", title="仅日期", end="2026-12-24"),
            replace(EVENT, id="day3", title="仅日期第三天", end="2026-12-26"),
            replace(EVENT, id="long", title="长期", end=None),
            replace(EVENT, id="past", end=DAY.isoformat()),
            replace(EVENT, id="future", start=(DAY + timedelta(minutes=1)).isoformat()),
            replace(EVENT, id="minute", title="即将", end=(DAY + timedelta(seconds=30)).isoformat()),
        )
        calendar, = pages(self.plan("活动日历"), "活动日历", DAY)
        ending, = pages(self.plan("快结束了"), "快结束了", DAY)
        self.assertEqual(len(calendar.activities), 6)
        self.assertEqual(ending.activities, [r for r in calendar.activities if r["soon"]])
        rows = {r["title"]: r for r in ending.activities}
        self.assertEqual(set(rows), {"边界", "仅日期", "即将"})
        self.assertEqual(rows["仅日期"]["time"], "")
        self.assertEqual(calendar.activities[-1]["date"], "")
