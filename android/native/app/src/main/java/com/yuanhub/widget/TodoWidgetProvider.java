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
import com.yuanhub.MainActivity;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONException;
import org.json.JSONObject;

public final class TodoWidgetProvider extends AppWidgetProvider {
    public static final String OPEN_TODAY = "com.yuanhub.widget.OPEN_TODAY";

    @Override
    public void onDisabled(Context context) {
        TodoWidgetWorker.cancelAll(context);
    }

    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] widgetIds) {
        for (int widgetId : widgetIds) render(context, manager, widgetId, manager.getAppWidgetOptions(widgetId));
        if (hasLiveWidgets(context)) TodoWidgetWorker.schedule(context);
    }

    @Override
    public void onAppWidgetOptionsChanged(Context context, AppWidgetManager manager, int widgetId, Bundle options) {
        render(context, manager, widgetId, options);
    }

    @Override
    public void onDeleted(Context context, int[] widgetIds) {
        SharedPreferences.Editor editor = options(context).edit();
        for (int widgetId : widgetIds) editor.remove(Integer.toString(widgetId));
        editor.apply();
        if (!hasLiveWidgets(context)) TodoWidgetWorker.cancelAll(context);
    }

    static SharedPreferences options(Context context) {
        return context.getSharedPreferences("todo_widget_options", Context.MODE_PRIVATE);
    }

    private static int[] widgetIds(Context context) {
        return AppWidgetManager.getInstance(context).getAppWidgetIds(new ComponentName(context, TodoWidgetProvider.class));
    }

    static boolean hasLiveWidgets(Context context) {
        SharedPreferences options = options(context);
        for (int widgetId : widgetIds(context)) {
            int mode = options.getInt(Integer.toString(widgetId), 0);
            if (mode <= 0 || mode >= TodoWidgetDemo.modes().length) return true;
        }
        return false;
    }

    static void renderAll(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        for (int widgetId : widgetIds(context)) render(context, manager, widgetId, manager.getAppWidgetOptions(widgetId));
    }

    static void render(Context context, AppWidgetManager manager, int widgetId, Bundle options) {
        synchronized (CalendarWidgetStore.LOCK) {
            long now = System.currentTimeMillis();
            TodoWidgetData data = TodoWidgetDemo.data(options(context).getInt(Integer.toString(widgetId), 0), now);
            TodoWidgetViews.State state = TodoWidgetViews.State.SYNC;
            if (data == null) {
                SharedPreferences prefs = CalendarWidgetStore.data(context);
                CalendarWidgetStore.Session session = CalendarWidgetStore.session(prefs);
                int status = prefs.getInt(TodoWidgetWorker.STATUS, 0);
                if (session == null) state = TodoWidgetViews.State.SIGN_IN;
                else if (session.expiresAt <= now || status == 401) state = TodoWidgetViews.State.EXPIRED;
                else if (status == 403) state = TodoWidgetViews.State.FORBIDDEN;
                else if (prefs.getString(TodoWidgetWorker.ACCOUNT, "").isEmpty() || status == 404) state = TodoWidgetViews.State.NO_PLAN;
                else {
                    try {
                        String cached = prefs.getString(TodoWidgetWorker.CACHE, "");
                        if (!cached.isEmpty()) {
                            TodoWidgetData result = TodoWidgetData.read(new JSONObject(cached));
                            if (TodoWidgetWorker.businessDay(now).equals(result.date)) data = result;
                        }
                    } catch (JSONException | java.time.DateTimeException ignored) {
                        // A corrupt or obsolete cache needs a fresh read.
                    }
                }
            }

            Intent intent = new Intent(context, MainActivity.class).setAction(OPEN_TODAY);
            PendingIntent openToday = PendingIntent.getActivity(
                context, widgetId, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
            TodoWidgetViews widget = new TodoWidgetViews(context, data, state, openToday);
            RemoteViews views;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                List<SizeF> sizes = options.getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES);
                if (sizes == null || sizes.isEmpty()) {
                    sizes = Arrays.asList(new SizeF(120, 112), new SizeF(250, 112), new SizeF(330, 220));
                }
                Map<SizeF, RemoteViews> layouts = new LinkedHashMap<>();
                for (SizeF size : sizes) layouts.put(size, widget.render(size.getWidth(), size.getHeight()));
                views = new RemoteViews(layouts);
            } else {
                int width = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 0);
                int height = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 0);
                views = widget.render(width > 0 ? width : 330, height > 0 ? height : 150);
            }
            manager.updateAppWidget(widgetId, views);
        }
    }
}
