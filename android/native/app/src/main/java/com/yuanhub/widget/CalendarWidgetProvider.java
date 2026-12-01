package com.yuanhub.widget;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.view.View;
import android.widget.RemoteViews;
import com.yuanhub.MainActivity;
import com.yuanhub.R;
import java.time.Instant;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public class CalendarWidgetProvider extends AppWidgetProvider {
    public static final String OPEN_CALENDAR = "com.yuanhub.widget.OPEN_CALENDAR";
    public static final String EXTRA_GAME = "com.yuanhub.widget.GAME";
    private static final DateTimeFormatter UPDATE_TIME = DateTimeFormatter.ofPattern("HH:mm");

    @Override
    public void onEnabled(Context context) {
        CalendarWidgetWorker.schedule(context);
    }

    @Override
    public void onDisabled(Context context) {
        CalendarWidgetWorker.cancelAll(context);
    }

    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] widgetIds) {
        for (int widgetId : widgetIds) render(context, manager, widgetId, manager.getAppWidgetOptions(widgetId));
    }

    @Override
    public void onAppWidgetOptionsChanged(Context context, AppWidgetManager manager, int widgetId, Bundle options) {
        render(context, manager, widgetId, options);
    }

    @Override
    public void onDeleted(Context context, int[] widgetIds) {
        SharedPreferences.Editor editor = CalendarWidgetStore.options(context).edit();
        for (int widgetId : widgetIds) editor.remove(Integer.toString(widgetId));
        editor.apply();
    }

    static void renderAll(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        for (int widgetId : widgetIds(context)) render(context, manager, widgetId, manager.getAppWidgetOptions(widgetId));
    }

    static Set<String> games(Context context) {
        Set<String> games = new LinkedHashSet<>();
        SharedPreferences options = CalendarWidgetStore.options(context);
        for (int widgetId : widgetIds(context)) {
            String game = options.getString(Integer.toString(widgetId), null);
            if (game != null) games.add(game);
        }
        return games;
    }

    private static int[] widgetIds(Context context) {
        return AppWidgetManager.getInstance(context).getAppWidgetIds(new ComponentName(context, CalendarWidgetProvider.class));
    }

    static void render(Context context, AppWidgetManager manager, int widgetId, Bundle options) {
        synchronized (CalendarWidgetStore.LOCK) {
            SharedPreferences prefs = CalendarWidgetStore.data(context);
            CalendarWidgetStore.Session session = CalendarWidgetStore.session(prefs);
            String game = CalendarWidgetStore.options(context).getString(Integer.toString(widgetId), CalendarWidgetStore.DAIHAO);
            RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.calendar_widget);
            views.setTextViewText(R.id.widget_game, game);
            views.removeAllViews(R.id.widget_items);
            views.setViewVisibility(R.id.widget_message, View.GONE);
            Intent intent = new Intent(context, MainActivity.class).setAction(OPEN_CALENDAR).putExtra(EXTRA_GAME, game);
            views.setOnClickPendingIntent(android.R.id.background, PendingIntent.getActivity(
                context, widgetId, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));

            long now = System.currentTimeMillis();
            long updated = prefs.getLong("updated_" + game, 0);
            int accessStatus = prefs.getInt("access_status", 0);
            boolean forbidden = accessStatus == CalendarWidgetStore.FORBIDDEN;
            boolean expired = session != null && (session.expiresAt <= now || accessStatus == CalendarWidgetStore.UNAUTHORIZED);
            if (session != null && !forbidden && updated != 0) {
                renderItems(context, views, prefs.getString("items_" + game, "[]"), now, options);
            }

            CharSequence footer;
            if (session == null) {
                footer = context.getText(R.string.widget_sign_in);
            } else if (forbidden) {
                footer = context.getText(R.string.widget_beta_required);
            } else if (expired) {
                footer = context.getText(R.string.widget_open_to_update);
            } else if (updated != 0) {
                String time = UPDATE_TIME.withZone(ZoneId.systemDefault()).format(Instant.ofEpochMilli(updated));
                footer = context.getString(R.string.widget_updated, time);
            } else {
                footer = context.getText(prefs.getInt("status_" + game, 0) == 0 ? R.string.widget_waiting : R.string.widget_unavailable);
            }
            views.setTextViewText(R.id.widget_footer, footer);
            manager.updateAppWidget(widgetId, views);
        }
    }

    private static void renderItems(Context context, RemoteViews views, String json, long now, Bundle options) {
        List<Row> rows = new ArrayList<>();
        try {
            JSONArray items = new JSONArray(json);
            for (int i = 0; i < items.length(); i++) {
                JSONObject item = items.getJSONObject(i);
                long end = item.getLong("end");
                if (end <= now) continue;
                long start = item.getLong("start");
                rows.add(new Row(item.getString("title"), "RECRUITMENT".equals(item.getString("category")), start > now, start > now ? start : end));
            }
        } catch (JSONException e) {
            views.setTextViewText(R.id.widget_message, context.getText(R.string.widget_unavailable));
            views.setViewVisibility(R.id.widget_message, View.VISIBLE);
            return;
        }
        if (rows.isEmpty()) {
            views.setTextViewText(R.id.widget_message, context.getText(R.string.widget_empty));
            views.setViewVisibility(R.id.widget_message, View.VISIBLE);
            return;
        }
        rows.sort(Comparator.comparingLong(row -> row.changeAt));

        float fontScale = Math.max(1f, context.getResources().getConfiguration().fontScale);
        boolean narrow = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 260) / fontScale < 220;
        float height = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 120) / fontScale;
        int rowLimit = height >= 140 ? 4 : height >= 112 ? 3 : height >= 91 ? 2 : 1;
        if (narrow) rowLimit = Math.min(rowLimit, 2);
        for (int i = 0; i < Math.min(rows.size(), rowLimit); i++) {
            Row row = rows.get(i);
            RemoteViews item = new RemoteViews(context.getPackageName(), R.layout.calendar_widget_row);
            item.setTextViewText(R.id.widget_item_title, row.title);
            item.setTextViewText(R.id.widget_item_countdown, context.getString(R.string.widget_item_detail,
                context.getText(row.pool ? R.string.widget_pool : R.string.widget_activity), countdown(context, row, now, narrow)));
            views.addView(R.id.widget_items, item);
        }
    }

    private static String countdown(Context context, Row row, long now, boolean narrow) {
        if (row.changeAt == Long.MAX_VALUE) return context.getString(R.string.widget_ongoing);
        long minutes = Math.max(1, TimeUnit.MILLISECONDS.toMinutes(row.changeAt - now));
        long days = minutes / (24 * 60);
        long hours = minutes / 60 % 24;
        String duration;
        if (days > 0) {
            duration = !narrow && hours > 0
                ? context.getString(R.string.widget_duration_days_hours, days, hours)
                : context.getString(R.string.widget_duration_days, days);
        } else if (hours > 0) {
            duration = context.getString(R.string.widget_duration_hours, hours);
        } else {
            duration = context.getString(R.string.widget_duration_minutes, minutes);
        }
        return context.getString(row.upcoming ? R.string.widget_starts_in : R.string.widget_remaining, duration);
    }

    private static final class Row {
        final String title;
        final boolean pool;
        final boolean upcoming;
        final long changeAt;

        Row(String title, boolean pool, boolean upcoming, long changeAt) {
            this.title = title;
            this.pool = pool;
            this.upcoming = upcoming;
            this.changeAt = changeAt;
        }
    }
}
