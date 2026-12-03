package com.yuanhub.widget;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Bundle;
import android.util.SizeF;
import com.yuanhub.MainActivity;
import java.time.DateTimeException;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class ActivityTodoWidgetProvider extends AppWidgetProvider {
    public static final String OPEN_ACTIVITY = "com.yuanhub.widget.OPEN_ACTIVITY_TODO";
    public static final String OPEN_LOGIN = "com.yuanhub.widget.OPEN_LOGIN";
    public static final String OPEN_BETA = "com.yuanhub.widget.OPEN_BETA";
    public static final String OPEN_REDEEM_CODES = "com.yuanhub.widget.OPEN_REDEEM_CODES";
    public static final String EVENT = "event";
    public static final String GAME = "game";
    public static final String START = "start";
    public static final String TASK = "task";

    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] widgetIds) {
        for (int id : widgetIds) render(context, manager, id, manager.getAppWidgetOptions(id));
        if (hasLiveWidgets(context)) ActivityTodoWidgetWorker.schedule(context);
    }

    @Override
    public void onAppWidgetOptionsChanged(Context context, AppWidgetManager manager, int widgetId, Bundle options) {
        render(context, manager, widgetId, options);
    }

    @Override
    public void onDeleted(Context context, int[] widgetIds) {
        SharedPreferences.Editor editor = options(context).edit();
        for (int id : widgetIds) editor.remove(Integer.toString(id)).remove("demo_" + id);
        editor.apply();
        if (!hasLiveWidgets(context)) ActivityTodoWidgetWorker.cancelAll(context);
    }

    @Override
    public void onDisabled(Context context) {
        ActivityTodoWidgetWorker.cancelAll(context);
    }

    static SharedPreferences options(Context context) {
        return context.getSharedPreferences("activity_todo_widget_options", Context.MODE_PRIVATE);
    }

    private static int[] widgetIds(Context context) {
        return AppWidgetManager.getInstance(context).getAppWidgetIds(new ComponentName(context, ActivityTodoWidgetProvider.class));
    }

    static boolean hasLiveWidgets(Context context) {
        for (int id : widgetIds(context)) {
            if (!isDemo(options(context).getInt(Integer.toString(id), 0))) return true;
        }
        return false;
    }

    private static boolean isDemo(int mode) {
        return mode > 0 && mode < ActivityTodoWidgetDemo.modes().length;
    }

    static void renderAll(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        for (int id : widgetIds(context)) render(context, manager, id, manager.getAppWidgetOptions(id));
    }

    static void render(Context context, AppWidgetManager manager, int widgetId, Bundle options) {
        synchronized (CalendarWidgetStore.LOCK) {
            long now = System.currentTimeMillis();
            int mode = options(context).getInt(Integer.toString(widgetId), 0);
            WidgetWriteState.Kind kind = WidgetWriteState.Kind.ACTIVITY;
            SharedPreferences prefs = CalendarWidgetStore.data(context);
            CalendarWidgetStore.Session session = CalendarWidgetStore.session(prefs);
            int status = prefs.getInt(kind.status, 0);
            String revision = "", banner = "";
            JSONObject pending = new JSONObject();
            JSONObject snapshot = null;
            ActivityTodoWidgetViews.State state = ActivityTodoWidgetViews.State.READY;

            if (isDemo(mode)) {
                snapshot = demoSnapshot(context, widgetId, mode, now);
                revision = "demo-" + mode;
                if (ActivityTodoWidgetDemo.expired(mode)) state = ActivityTodoWidgetViews.State.EXPIRED;
            } else {
                boolean expired = prefs.contains("rejected_session") || session != null && session.expiresAt <= now;
                if (expired) state = ActivityTodoWidgetViews.State.EXPIRED;
                else if (session == null) state = ActivityTodoWidgetViews.State.SIGN_IN;
                else if (status == 403) state = ActivityTodoWidgetViews.State.FORBIDDEN;
                else if (status == 404 || prefs.getString(TodoWidgetWorker.ACCOUNT, "").isEmpty()) state = ActivityTodoWidgetViews.State.NO_ACCOUNT;
                if (state == ActivityTodoWidgetViews.State.READY || expired) {
                    snapshot = WidgetWriteState.json(prefs, kind.cache);
                    pending = WidgetWriteState.json(prefs, kind.pending);
                    revision = prefs.getString(kind.revision, "");
                    banner = prefs.getString(kind.banner, "");
                }
            }
            ActivityTodoWidgetData data = null;
            try {
                if (snapshot != null && snapshot.length() > 0) {
                    data = new ActivityTodoWidgetData(snapshot, pending, now, state == ActivityTodoWidgetViews.State.EXPIRED);
                }
            } catch (JSONException | DateTimeException ignored) {
                // The next refresh can replace an unreadable cache.
            }
            String demoSaving = isDemo(mode) ? WidgetActions.demoSaving(widgetId) : "";
            boolean showRedeem = state == ActivityTodoWidgetViews.State.READY && (isDemo(mode) || status == 200);
            ActivityTodoWidgetViews views = new ActivityTodoWidgetViews(context, widgetId, data, state, revision, banner, now, demoSaving, showRedeem);
            manager.updateAppWidget(widgetId, TodoWidgetProvider.responsive(options, views::render,
                new SizeF(120, 120), new SizeF(360, 200), new SizeF(360, 278)));
        }
    }

    private static JSONObject demoSnapshot(Context context, int widgetId, int mode, long now) {
        SharedPreferences prefs = options(context);
        String key = "demo_" + widgetId;
        JSONObject data = WidgetWriteState.json(prefs, key);
        if (data.length() == 0) {
            data = ActivityTodoWidgetDemo.data(mode, now);
            if (data != null) prefs.edit().putString(key, data.toString()).apply();
        }
        return data;
    }

    static boolean demoClick(Context context, int widgetId, String event, String entry, String revision) {
        SharedPreferences prefs = options(context);
        int mode = prefs.getInt(Integer.toString(widgetId), 0);
        if (!isDemo(mode)) return false;
        if (!revision.equals("demo-" + mode) || ActivityTodoWidgetDemo.expired(mode)) return true;
        try {
            JSONObject data = demoSnapshot(context, widgetId, mode, System.currentTimeMillis());
            JSONArray items = data.getJSONArray("items");
            JSONObject record = items.getJSONObject(WidgetWriteWorker.rowIndex(items, "event_id", event));
            JSONArray checklist = record.getJSONArray("checklist");
            JSONObject target = checklist.getJSONObject(WidgetWriteWorker.rowIndex(checklist, "id", entry));
            target.put("completed", !target.getBoolean("completed"));
            data.put("retain_rows", true);
            prefs.edit().putString("demo_" + widgetId, data.toString()).apply();
            AppWidgetManager manager = AppWidgetManager.getInstance(context);
            WidgetActions.showDemoSaving(widgetId, event + "/" + entry,
                () -> render(context, manager, widgetId, manager.getAppWidgetOptions(widgetId)));
        } catch (JSONException | WidgetHttp.Error ignored) {
            // Demo state is local to this widget.
        }
        return true;
    }

    static Intent openIntent(Context context, ActivityTodoWidgetData.Event event, boolean mine) {
        Intent intent = new Intent(context, MainActivity.class).setAction(OPEN_ACTIVITY);
        if (event != null) {
            intent.putExtra(EVENT, event.id).putExtra(GAME, event.game).putExtra(START, event.start.toString());
        }
        if (mine) intent.putExtra(TASK, "todo");
        return intent;
    }

    static PendingIntent open(Context context, Intent intent, int widgetId) {
        if (intent.hasExtra(EVENT) || intent.hasExtra(TASK)) {
            intent.setData(new Uri.Builder().scheme("yuanhub-widget").authority("activity")
                .appendQueryParameter(EVENT, intent.getStringExtra(EVENT))
                .appendQueryParameter(TASK, intent.getStringExtra(TASK)).build());
        }
        return PendingIntent.getActivity(context, widgetId, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }
}
