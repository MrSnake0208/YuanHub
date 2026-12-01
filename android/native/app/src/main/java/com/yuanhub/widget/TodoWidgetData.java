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
        final String name;
        final String stage;
        final int count;
        final int completed;
        final int remaining;
        final int cost;
        final boolean reserve;

        Task(String name, String stage, int count, int completed, int cost, boolean reserve) {
            this.name = name;
            this.stage = stage;
            this.count = count;
            this.completed = completed;
            this.remaining = Math.max(0, count - completed);
            this.cost = cost;
            this.reserve = reserve;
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

    TodoWidgetData(LocalDate date, long updated, String plan, List<Task> tasks, String previewLabel) {
        this.date = date;
        this.updated = updated;
        this.plan = plan;
        this.tasks = new ArrayList<>(tasks);
        this.tasks.sort(Comparator.comparing(Task::done));
        this.previewLabel = previewLabel;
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
        String plan = snapshot.optString("plan", "");
        List<Task> tasks = plan.isEmpty() ? Collections.emptyList() : new ArrayList<>();
        if (!plan.isEmpty()) {
            readTasks(tasks, snapshot.getJSONArray("tasks"), false);
            readTasks(tasks, snapshot.getJSONArray("reserve_tasks"), true);
        }
        return new TodoWidgetData(LocalDate.parse(snapshot.getString("date")), snapshot.optLong("updated"), plan, tasks, "");
    }

    private static void readTasks(List<Task> tasks, JSONArray rows, boolean reserve) throws JSONException {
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
            if (count > 0 || completed > 0) tasks.add(new Task(name, stage, count, completed, cost, reserve));
        }
    }
}
