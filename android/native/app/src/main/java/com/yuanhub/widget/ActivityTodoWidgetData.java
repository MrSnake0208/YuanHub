package com.yuanhub.widget;

import java.time.Instant;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

final class ActivityTodoWidgetData {
    static final long DAY = 86_400_000;
    static final String REDEEM_DEADLINES = "redeem_deadlines";

    static final class Event {
        final String id;
        final String title;
        final String game;
        final LocalDate start;
        final long deadline;

        Event(JSONObject record) throws JSONException {
            JSONObject item = record.getJSONObject("item");
            id = record.getString("event_id");
            title = item.getString("title");
            game = item.getString("game");
            start = LocalDate.parse(item.getString("start_date"));
            deadline = !item.isNull("end_at") ? Instant.parse(item.getString("end_at")).toEpochMilli()
                : !item.isNull("end_date") ? LocalDate.parse(item.getString("end_date")).plusDays(1)
                    .atStartOfDay(TodoWidgetWorker.BEIJING).toInstant().toEpochMilli() : Long.MAX_VALUE;
        }
    }

    static final class Task {
        final Event event;
        final String id;
        final String title;
        final boolean done;
        final boolean saving;

        Task(Event event, JSONObject entry, JSONObject pending) throws JSONException {
            this.event = event;
            id = entry.getString("id");
            title = entry.getString("title");
            int changes = WidgetWriteState.pending(pending, event.id, id);
            done = entry.getBoolean("completed") ^ (changes % 2 == 1);
            saving = changes > 0;
        }

        String key() {
            return event.id + "/" + id;
        }
    }

    private static final Comparator<Task> DEFAULT_ORDER = Comparator
        .comparing((Task task) -> task.done).thenComparingLong(task -> task.event.deadline);

    final List<Task> tasks = new ArrayList<>();
    final int subscribed;
    final int unavailable;
    final int totalPending;
    final int remaining;
    final long updated;
    final boolean retainRows;
    final String game;
    final Event firstEmpty;
    final Task nearest;
    final int redeemCount;
    final long redeemDeadline;

    ActivityTodoWidgetData(JSONObject snapshot, JSONObject pending, long now, boolean expired) throws JSONException {
        updated = snapshot.getLong("updated");
        subscribed = snapshot.getInt("subscribed_count");
        unavailable = snapshot.getJSONArray("unavailable_items").length();
        totalPending = snapshot.optInt("total_pending", subscribed);
        retainRows = snapshot.optBoolean("retain_rows") || pending.length() > 0;
        Map<String, Task> byKey = new LinkedHashMap<>();
        Event empty = null;
        String selectedGame = "";
        JSONArray records = snapshot.getJSONArray("items");
        for (int i = 0; i < records.length(); i++) {
            JSONObject record = records.getJSONObject(i);
            if (!record.getBoolean("subscribed") || record.isNull("item")) continue;
            Event event = new Event(record);
            selectedGame = event.game;
            if (record.optBoolean("manual_completed") || !expired && event.deadline <= now) continue;
            JSONArray checklist = record.getJSONArray("checklist");
            if (checklist.length() == 0 && (empty == null || event.deadline < empty.deadline)) empty = event;
            for (int j = 0; j < checklist.length(); j++) {
                Task task = new Task(event, checklist.getJSONObject(j), pending);
                byKey.put(task.key(), task);
            }
        }
        firstEmpty = empty;
        game = snapshot.isNull("game") ? selectedGame : snapshot.getString("game");
        JSONArray order = snapshot.optJSONArray("order");
        if (order != null) {
            for (int i = 0; i < order.length(); i++) {
                Task task = byKey.remove(order.getString(i));
                if (task != null) tasks.add(task);
            }
        }
        List<Task> unordered = new ArrayList<>(byKey.values());
        unordered.sort(DEFAULT_ORDER);
        tasks.addAll(unordered);

        int left = 0;
        Task first = null;
        for (Task task : tasks) {
            if (task.done) continue;
            left++;
            if (first == null || task.event.deadline < first.event.deadline) first = task;
        }
        remaining = left;
        nearest = first;

        int count = 0;
        long deadline = Long.MAX_VALUE;
        JSONArray deadlines = snapshot.optJSONArray(REDEEM_DEADLINES);
        if (deadlines != null) {
            for (int i = 0; i < deadlines.length(); i++) {
                if (deadlines.isNull(i)) {
                    count++;
                } else {
                    long candidate = deadlines.optLong(i, Long.MIN_VALUE);
                    if (candidate > now) {
                        count++;
                        deadline = Math.min(deadline, candidate);
                    }
                }
            }
        }
        redeemCount = count;
        redeemDeadline = deadline;
    }

    static void setOrder(JSONObject snapshot) throws JSONException {
        JSONArray order = new JSONArray();
        ActivityTodoWidgetData data = new ActivityTodoWidgetData(snapshot, new JSONObject(), Long.MIN_VALUE, false);
        for (Task task : data.tasks) order.put(task.key());
        snapshot.put("order", order);
    }
}
