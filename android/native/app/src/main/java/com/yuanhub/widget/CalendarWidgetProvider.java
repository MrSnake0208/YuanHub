package com.yuanhub.widget;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import android.os.Bundle;
import android.util.SizeF;
import android.widget.RemoteViews;
import com.yuanhub.BuildConfig;
import com.yuanhub.MainActivity;
import com.yuanhub.R;
import java.time.Instant;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONException;

public class CalendarWidgetProvider extends AppWidgetProvider {
    public static final String OPEN_CALENDAR = "com.yuanhub.widget.OPEN_CALENDAR";
    public static final String EXTRA_GAME = "com.yuanhub.widget.GAME";
    private static final int WIDE_WIDTH = 250;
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
            if (CalendarWidgetStore.DAIHAO.equals(game) || CalendarWidgetStore.RUYUAN.equals(game)) games.add(game);
            if (!BuildConfig.DEBUG && CalendarWidgetStore.demoPoolCount(game) > 0) games.add(CalendarWidgetStore.DAIHAO);
        }
        return games;
    }

    private static int[] widgetIds(Context context) {
        return AppWidgetManager.getInstance(context).getAppWidgetIds(new ComponentName(context, CalendarWidgetProvider.class));
    }

    static void render(Context context, AppWidgetManager manager, int widgetId, Bundle options) {
        synchronized (CalendarWidgetStore.LOCK) {
            SharedPreferences prefs = CalendarWidgetStore.data(context);
            String selected = CalendarWidgetStore.options(context).getString(Integer.toString(widgetId), CalendarWidgetStore.DAIHAO);
            int demoPools = BuildConfig.DEBUG ? CalendarWidgetStore.demoPoolCount(selected) : 0;
            boolean demo = demoPools > 0;
            String game = CalendarWidgetStore.RUYUAN.equals(selected) ? CalendarWidgetStore.RUYUAN : CalendarWidgetStore.DAIHAO;
            Intent intent = new Intent(context, MainActivity.class).setAction(OPEN_CALENDAR).putExtra(EXTRA_GAME, game);
            PendingIntent openCalendar = PendingIntent.getActivity(
                context, widgetId, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);

            CalendarWidgetStore.Session session = CalendarWidgetStore.session(prefs);
            long now = System.currentTimeMillis();
            long updated = demo ? now : prefs.getLong("updated_" + game, 0);
            int accessStatus = prefs.getInt("access_status", 0);
            boolean expired = session != null && (session.expiresAt <= now || accessStatus == CalendarWidgetStore.UNAUTHORIZED);
            int state = 0;
            List<CalendarWidgetItem> rows = Collections.emptyList();
            String meta = "";

            if (!demo && session == null) {
                state = R.string.widget_sign_in;
            } else if (!demo && accessStatus == CalendarWidgetStore.FORBIDDEN) {
                state = R.string.widget_beta_required;
            } else if (updated == 0) {
                state = expired || prefs.getInt("status_" + game, 0) == 0
                    ? R.string.widget_open_to_update : R.string.widget_unavailable;
            } else {
                try {
                    JSONArray items = demo ? CalendarWidgetItem.demo(context, now, demoPools)
                        : new JSONArray(prefs.getString("items_" + game, "[]"));
                    rows = CalendarWidgetItem.read(items, now);
                    if (rows.isEmpty()) state = expired ? R.string.widget_open_to_update : R.string.widget_empty;
                } catch (JSONException e) {
                    state = R.string.widget_unavailable;
                }
                String time = UPDATE_TIME.withZone(ZoneId.systemDefault()).format(Instant.ofEpochMilli(updated));
                meta = expired && !demo ? context.getString(R.string.widget_open_to_update)
                    : context.getString(R.string.widget_updated, time);
            }

            CalendarWidgetViews widget = new CalendarWidgetViews(context, game, openCalendar, rows, state, meta, now);
            RemoteViews views;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                Map<SizeF, RemoteViews> sizes = new LinkedHashMap<>();
                List<SizeF> hostSizes = options.getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES);
                if (hostSizes == null || hostSizes.isEmpty()) {
                    hostSizes = Arrays.asList(new SizeF(150, 150), new SizeF(WIDE_WIDTH, 150), new SizeF(330, 230));
                }
                for (SizeF size : hostSizes) sizes.put(size, renderSize(widget, size.getWidth(), size.getHeight()));
                views = new RemoteViews(sizes);
            } else {
                int width = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 0);
                int height = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 0);
                views = renderSize(widget, width <= 0 ? 330 : width, height <= 0 ? 150 : height);
            }
            manager.updateAppWidget(widgetId, views);
        }
    }

    private static RemoteViews renderSize(CalendarWidgetViews widget, float width, float height) {
        if (width < WIDE_WIDTH) return widget.render(R.layout.calendar_widget_compact, width, height);
        // Launchers use different cell heights. Reserve the banner for taller wide slots.
        boolean tall = height >= 175 && height >= width * 0.66f;
        return widget.render(tall ? R.layout.calendar_widget_tall : R.layout.calendar_widget, width, height);
    }
}
