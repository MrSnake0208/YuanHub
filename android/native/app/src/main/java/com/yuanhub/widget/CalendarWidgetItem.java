package com.yuanhub.widget;

import android.content.Context;
import com.yuanhub.BuildConfig;
import com.yuanhub.R;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.TimeUnit;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

final class CalendarWidgetItem {
    private static final long URGENT_WINDOW = TimeUnit.DAYS.toMillis(2);

    final JSONObject json;
    final String title;
    final boolean pool;
    final boolean upcoming;
    final long changeAt;
    private final long start;
    private final long end;

    private CalendarWidgetItem(JSONObject json, long now) throws JSONException {
        this.json = json;
        title = json.getString("title");
        pool = "RECRUITMENT".equals(json.getString("category"));
        start = json.getLong("start");
        end = json.getLong("end");
        upcoming = start > now;
        changeAt = upcoming ? start : end;
    }

    static List<CalendarWidgetItem> read(JSONArray items, long now) throws JSONException {
        List<CalendarWidgetItem> rows = new ArrayList<>();
        for (int i = 0; i < items.length(); i++) {
            CalendarWidgetItem row = new CalendarWidgetItem(items.getJSONObject(i), now);
            if (row.end > now) rows.add(row);
        }
        rows.sort(Comparator.comparingLong(row -> row.changeAt));
        return rows;
    }

    static List<CalendarWidgetItem> pools(List<CalendarWidgetItem> rows) {
        List<CalendarWidgetItem> pools = new ArrayList<>();
        for (CalendarWidgetItem row : rows) if (row.pool) pools.add(row);
        pools.sort(Comparator.comparing((CalendarWidgetItem row) -> row.upcoming)
            .thenComparingLong(row -> row.changeAt));
        return pools;
    }

    int poolLabel(boolean shortLabel) {
        String type = json.optString("pool_type").trim().toLowerCase(Locale.ROOT);
        boolean limited = type.matches("限定(?:卡池|招募)?") || "limited".equals(type)
            || "限时".equals(type) || "重逢限定".equals(type) || "傅融地宫".equals(type);
        return limited ? (shortLabel ? R.string.widget_limited : R.string.widget_limited_pool) : R.string.widget_pool;
    }

    boolean urgent(long now) {
        return !upcoming && end != Long.MAX_VALUE && end - now <= URGENT_WINDOW;
    }

    List<String> upNames() {
        JSONArray names = json.optJSONArray("up_agent_names");
        List<String> result = new ArrayList<>(2);
        for (int i = 0; names != null && i < names.length() && result.size() < 2; i++) {
            String name = names.optString(i, "").trim();
            if (!name.isEmpty() && !result.contains(name)) result.add(name);
        }
        return result;
    }

    String avatarFile(int index) {
        JSONArray avatars = json.optJSONArray("avatars");
        return avatars == null ? "" : avatars.optString(index, "");
    }

    int progress(long now) {
        return end == Long.MAX_VALUE || end <= start || upcoming
            ? 0 : (int) Math.round(100.0 * (now - start) / (end - start));
    }

    boolean hasProgress() {
        return !upcoming && end != Long.MAX_VALUE && end > start;
    }

    String countdown(Context context, long now, boolean shortTime) {
        if (changeAt == Long.MAX_VALUE) return context.getString(R.string.widget_ongoing);
        long minutes = Math.max(1, TimeUnit.MILLISECONDS.toMinutes(changeAt - now));
        long days = minutes / (24 * 60);
        long hours = minutes / 60 % 24;
        if (shortTime) {
            String duration = days > 0 ? context.getString(R.string.widget_short_days, days)
                : hours > 0 ? context.getString(R.string.widget_short_hours, hours)
                : context.getString(R.string.widget_short_minutes, minutes);
            return context.getString(upcoming ? R.string.widget_starts_short : R.string.widget_remaining_short, duration);
        }
        String duration;
        if (days > 0) {
            duration = hours > 0
                ? context.getString(R.string.widget_duration_days_hours, days, hours)
                : context.getString(R.string.widget_duration_days, days);
        } else if (hours > 0) {
            duration = context.getString(R.string.widget_duration_hours, hours);
        } else {
            duration = context.getString(R.string.widget_duration_minutes, minutes);
        }
        return context.getString(upcoming ? R.string.widget_starts_in : R.string.widget_remaining, duration);
    }

    static JSONArray demo(Context context, long now, int poolCount) throws JSONException {
        JSONArray items = new JSONArray()
            .put(demoItem(context, R.string.widget_sample_hero, now, 25, 92)
                .put("category", "RECRUITMENT").put("pool_type", "limited")
                .put("up_agent_names", new JSONArray().put("刘表").put("蔡琰")))
            .put(demoItem(context, R.string.widget_sample_next, now, 198, 0));
        if (BuildConfig.DEBUG && poolCount >= 2) {
            items.put(demoItem(context, R.string.widget_sample_second_pool, now, 147, 56)
                .put("category", "RECRUITMENT").put("pool_type", "limited")
                .put("up_agent_names", new JSONArray().put("张邈")));
            if (poolCount >= 3) {
                items.put(demoItem(context, R.string.widget_sample_upcoming_pool, now, 192, 0)
                    .put("category", "RECRUITMENT").put("pool_type", "limited"));
            }
            return items.put(demoItem(context, R.string.widget_sample_third, now, 360, 48));
        }
        return items.put(demoItem(context, R.string.widget_sample_third, now, 361, 48))
            .put(demoItem(context, R.string.widget_sample_fourth, now, 481, 28));
    }

    private static JSONObject demoItem(Context context, int title, long now, int hours, int progress) throws JSONException {
        long remaining = TimeUnit.HOURS.toMillis(hours);
        long start = progress == 0 ? now + remaining : now - remaining * progress / (100 - progress);
        long end = progress == 0 ? start + TimeUnit.DAYS.toMillis(7) : now + remaining;
        return new JSONObject().put("title", context.getString(title)).put("category", "ACTIVITY")
            .put("start", start).put("end", end);
    }
}
