package com.yuanhub.widget;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

final class TodoWidgetData {
    private static final String[] EXPERIENCE = {"新手", "初级", "中级", "高级", "终极", "实战", "鏖战", "绝境"};

    static final class Task {
        final String id;
        final String name;
        final String stage;
        final int count;
        final int completed;
        final int remaining;
        final int cost;
        final boolean reserve;
        final boolean saving;

        Task(String name, String stage, int count, int completed, int cost, boolean reserve) {
            this("", name, stage, count, completed, cost, reserve, false);
        }

        Task(String id, String name, String stage, int count, int completed, int cost, boolean reserve, boolean saving) {
            this.id = id;
            this.name = name;
            this.stage = stage;
            this.count = count;
            this.completed = completed;
            this.remaining = Math.max(0, count - completed);
            this.cost = cost;
            this.reserve = reserve;
            this.saving = saving;
        }

        String key() {
            return (reserve ? "reserve/" : "/") + id;
        }

        boolean done() {
            return remaining == 0;
        }
    }

    final LocalDate date;
    final long updated;
    final String plan;
    final List<Task> tasks;
    final int completed;
    final int stamina;
    final int remainingStamina;
    final String previewLabel;
    final long version;
    final boolean retainRows;

    TodoWidgetData(LocalDate date, long updated, String plan, List<Task> tasks, String previewLabel) {
        this(date, updated, plan, tasks, previewLabel, 0, false);
    }

    TodoWidgetData(LocalDate date, long updated, String plan, List<Task> tasks, String previewLabel,
        long version, boolean retainRows) {
        this.date = date;
        this.updated = updated;
        this.plan = plan;
        this.tasks = new ArrayList<>(tasks);
        if (!retainRows) this.tasks.sort(Comparator.comparing(Task::done));
        this.previewLabel = previewLabel;
        this.version = version;
        this.retainRows = retainRows;
        int finished = 0, spent = 0, left = 0;
        for (Task task : tasks) {
            if (task.done()) finished++;
            spent += Math.max(task.count, task.completed) * task.cost;
            left += task.remaining * task.cost;
        }
        completed = finished;
        stamina = spent;
        remainingStamina = left;
    }

    static TodoWidgetData read(JSONObject snapshot) throws JSONException {
        return read(snapshot, new JSONObject());
    }

    static TodoWidgetData read(JSONObject snapshot, JSONObject pending) throws JSONException {
        String plan = snapshot.optString("plan", "");
        List<Task> tasks = plan.isEmpty() ? Collections.emptyList() : new ArrayList<>();
        if (!plan.isEmpty()) {
            readTasks(tasks, snapshot.getJSONArray("tasks"), false, pending);
            readTasks(tasks, snapshot.getJSONArray("reserve_tasks"), true, pending);
        }
        JSONArray order = snapshot.optJSONArray("order");
        if (order != null) {
            java.util.Map<String, Integer> positions = new java.util.HashMap<>();
            for (int i = 0; i < order.length(); i++) positions.put(order.getString(i), i);
            tasks.sort(Comparator.comparingInt(task -> positions.getOrDefault(task.key(), Integer.MAX_VALUE)));
        }
        return new TodoWidgetData(LocalDate.parse(snapshot.getString("date")), snapshot.optLong("updated"), plan, tasks, "",
            snapshot.optLong("version"), snapshot.optBoolean("retain_rows") || pending.length() > 0);
    }

    private static void readTasks(List<Task> tasks, JSONArray rows, boolean reserve, JSONObject pending) throws JSONException {
        for (int i = 0; i < rows.length(); i++) {
            JSONObject row = rows.getJSONObject(i);
            String group = row.getString("group_id");
            int level = row.getInt("stage_level");
            String name;
            String stage = level + " 层";
            // Keep the native labels aligned with the Today page's trainingTaskView.
            switch (group) {
                case "fh": name = "风火历练"; break;
                case "ds": name = "地水历练"; break;
                case "yy": name = "阴阳历练"; break;
                case "experience":
                    if (level < 1 || level > EXPERIENCE.length) throw new JSONException("Unknown experience stage");
                    name = "经验历练";
                    stage = EXPERIENCE[level - 1];
                    break;
                default: throw new JSONException("Unknown training group");
            }
            int count = row.getInt("count");
            int completed = row.getInt("completed_count");
            int cost = row.getInt("cost_per");
            if (count < 0 || completed < 0 || cost < 0 || level < 1) throw new JSONException("Invalid training task");
            String id = row.optString("id");
            int increment = WidgetWriteState.pending(pending, reserve ? "reserve" : "", id);
            if (count > 0 || completed > 0) {
                tasks.add(new Task(id, name, stage, count, Math.max(completed, Math.min(count, completed + increment)),
                    cost, reserve, increment > 0));
            }
        }
    }
}
