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
import java.time.DateTimeException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BiFunction;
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
        for (int widgetId : widgetIds) {
            editor.remove(Integer.toString(widgetId)).remove("demo_" + widgetId);
        }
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
            int mode = options(context).getInt(Integer.toString(widgetId), 0);
            TodoWidgetData data = demoData(context, widgetId, mode, now);
            String revision = data == null ? "" : "demo-" + mode;
            String banner = "";
            TodoWidgetViews.State state = TodoWidgetDemo.expired(mode) ? TodoWidgetViews.State.EXPIRED : TodoWidgetViews.State.SYNC;
            if (data == null) {
                SharedPreferences prefs = CalendarWidgetStore.data(context);
                CalendarWidgetStore.Session session = CalendarWidgetStore.session(prefs);
                int status = prefs.getInt(TodoWidgetWorker.STATUS, 0);
                WidgetWriteState.Kind kind = WidgetWriteState.Kind.TODAY;
                boolean expired = prefs.contains("rejected_session") || session != null && session.expiresAt <= now
                    || status == 401;
                if (expired) state = TodoWidgetViews.State.EXPIRED;
                else if (session == null) state = TodoWidgetViews.State.SIGN_IN;
                else if (status == 403) state = TodoWidgetViews.State.FORBIDDEN;
                else if (prefs.getString(TodoWidgetWorker.ACCOUNT, "").isEmpty() || status == 404) state = TodoWidgetViews.State.NO_PLAN;
                if (expired || state == TodoWidgetViews.State.SYNC) {
                    try {
                        JSONObject cached = WidgetWriteState.json(prefs, kind.cache);
                        if (cached.length() > 0) {
                            TodoWidgetData result = TodoWidgetData.read(cached, WidgetWriteState.json(prefs, kind.pending));
                            if (expired || TodoWidgetWorker.businessDay(now).equals(result.date)) data = result;
                        }
                    } catch (JSONException | DateTimeException ignored) {
                        // A corrupt or obsolete cache needs a fresh read.
                    }
                    revision = prefs.getString(kind.revision, "");
                    banner = prefs.getString(kind.banner, "");
                }
            }

            Intent intent = new Intent(context, MainActivity.class).setAction(state == TodoWidgetViews.State.EXPIRED
                ? ActivityTodoWidgetProvider.OPEN_LOGIN : OPEN_TODAY);
            PendingIntent openToday = PendingIntent.getActivity(
                context, widgetId, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
            TodoWidgetViews widget = new TodoWidgetViews(context, data, state, openToday, widgetId, revision, banner);
            manager.updateAppWidget(widgetId, responsive(options, widget::render,
                new SizeF(120, 112), new SizeF(250, 112), new SizeF(330, 220)));
        }
    }

    static RemoteViews responsive(Bundle options, BiFunction<Float, Float, RemoteViews> render, SizeF... fallback) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            List<SizeF> sizes = options.getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES);
            if (sizes == null || sizes.isEmpty()) sizes = Arrays.asList(fallback);
            Map<SizeF, RemoteViews> layouts = new LinkedHashMap<>();
            for (SizeF size : sizes) layouts.put(size, render.apply(size.getWidth(), size.getHeight()));
            return new RemoteViews(layouts);
        }
        int width = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 0);
        int height = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 0);
        return render.apply(width > 0 ? width : fallback[1].getWidth(), height > 0 ? height : fallback[1].getHeight());
    }

    private static TodoWidgetData demoData(Context context, int widgetId, int mode, long now) {
        TodoWidgetData demo = TodoWidgetDemo.data(mode, now);
        if (demo == null) return null;
        JSONObject counts = WidgetWriteState.json(options(context), "demo_" + widgetId);
        List<TodoWidgetData.Task> tasks = new ArrayList<>();
        for (int i = 0; i < demo.tasks.size(); i++) {
            TodoWidgetData.Task task = demo.tasks.get(i);
            String id = Integer.toString(i);
            tasks.add(new TodoWidgetData.Task(id, task.name, task.stage, task.count,
                counts.optInt(id, task.completed), task.cost, task.reserve, id.equals(WidgetActions.demoSaving(widgetId))));
        }
        return new TodoWidgetData(demo.date, demo.updated, demo.plan, tasks, demo.previewLabel, 1, counts.length() > 0);
    }

    static boolean demoClick(Context context, int widgetId, String group, String id, String revision) {
        SharedPreferences prefs = options(context);
        int mode = prefs.getInt(Integer.toString(widgetId), 0);
        TodoWidgetData demo = demoData(context, widgetId, mode, System.currentTimeMillis());
        if (demo == null) return false;
        if (!revision.equals("demo-" + mode) || TodoWidgetDemo.expired(mode)) return true;
        String key = "demo_" + widgetId;
        JSONObject counts = WidgetWriteState.json(prefs, key);
        for (TodoWidgetData.Task task : demo.tasks) {
            if (!id.equals(task.id) || task.done()) continue;
            try {
                counts.put(id, task.completed + 1);
                prefs.edit().putString(key, counts.toString()).apply();
                AppWidgetManager manager = AppWidgetManager.getInstance(context);
                WidgetActions.showDemoSaving(widgetId, id, () -> render(context, manager, widgetId, manager.getAppWidgetOptions(widgetId)));
            } catch (JSONException ignored) {
                // Demo state is local to this widget.
            }
            break;
        }
        return true;
    }
}
