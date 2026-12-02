package com.yuanhub.widget;

import java.time.Instant;
import java.time.LocalDate;
import java.time.temporal.ChronoUnit;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

final class ActivityTodoWidgetDemo {
    static String[] modes() {
        return new String[] {"当前账号", "演示：进行中", "演示：全部勾选", "演示：未订阅", "演示：订阅无清单",
            "演示：登录失效", "演示：订阅不可用"};
    }

    static boolean expired(int mode) {
        return mode == 5;
    }

    static JSONObject data(int mode, long now) {
        if (mode < 1 || mode >= modes().length) return null;
        try {
            Instant time = Instant.ofEpochMilli(now);
            LocalDate date = time.atZone(TodoWidgetWorker.BEIJING).toLocalDate();
            JSONArray items = new JSONArray();
            JSONArray unavailable = new JSONArray();
            if (mode == 6) {
                unavailable.put(new JSONObject().put("event_id", "demo-unavailable"));
            } else if (mode == 4) {
                items.put(record("demo-first", "楼主查岗", date, time.plus(18, ChronoUnit.HOURS), false));
            } else if (mode != 3) {
                items.put(record("demo-first", "楼主查岗", date, time.plus(18, ChronoUnit.HOURS), mode == 2,
                    "兑换限定头像框", "领取签到第 7 天奖励"));
                items.put(record("demo-second", "第四十六期", date, time.plus(15, ChronoUnit.DAYS), mode == 2,
                    "通关第 3 章「雀台夜宴」", "领取额外剧情奖励"));
                items.put(record("demo-third", "沧海焚舟", date, time.plus(20, ChronoUnit.DAYS), mode == 2,
                    "商店换完修为果", "换完活动商店的兵书", "完成第 10 关"));
                JSONObject last = items.getJSONObject(2).getJSONArray("checklist").getJSONObject(2);
                last.put("completed", true);
            }
            long updated = expired(mode) ? time.minus(1, ChronoUnit.DAYS).toEpochMilli() : now;
            JSONObject snapshot = new JSONObject().put("items", items).put("unavailable_items", unavailable)
                .put("subscribed_count", items.length() + unavailable.length()).put("updated", updated)
                .put("game", CalendarWidgetStore.DAIHAO);
            if (mode == 1 || mode == 3) {
                snapshot.put(ActivityTodoWidgetData.REDEEM_DEADLINES,
                    new JSONArray().put(time.plus(2, ChronoUnit.DAYS).toEpochMilli()).put(JSONObject.NULL));
            }
            ActivityTodoWidgetData.setOrder(snapshot);
            return snapshot;
        } catch (JSONException e) {
            throw new IllegalStateException("Invalid activity widget demo", e);
        }
    }

    private static JSONObject record(String id, String name, LocalDate start, Instant deadline, boolean done, String... titles)
        throws JSONException {
        JSONObject event = new JSONObject().put("title", name).put("game", CalendarWidgetStore.DAIHAO)
            .put("start_date", start.toString()).put("end_at", deadline.toString());
        JSONArray checklist = new JSONArray();
        for (int i = 0; i < titles.length; i++) {
            checklist.put(new JSONObject().put("id", "demo-" + i).put("title", titles[i]).put("completed", done));
        }
        return new JSONObject().put("event_id", id).put("item", event).put("subscribed", true).put("checklist", checklist);
    }
}
