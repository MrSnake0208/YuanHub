package com.yuanhub.widget;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Build;
import androidx.work.ExistingWorkPolicy;
import androidx.work.ForegroundInfo;
import androidx.work.OneTimeWorkRequest;
import androidx.work.WorkManager;
import com.yuanhub.MainActivity;
import com.yuanhub.R;
import java.util.concurrent.ExecutionException;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class WidgetWriteReceiver extends BroadcastReceiver {
    private static final String WIDGET = "widget";
    private static final String GROUP = "group";
    private static final String ENTRY = "entry";
    private static final String REVISION = "revision";

    static PendingIntent button(Context context, WidgetWriteState.Kind kind, int widgetId, int position,
        String group, String entry, String revision) {
        // Intent identity includes the revision so an old RemoteViews cannot acquire the new row's extras.
        Uri identity = new Uri.Builder().scheme("yuanhub-widget").authority(kind.name())
            .appendPath(Integer.toString(widgetId)).appendPath(revision).appendPath(group).appendPath(entry).build();
        Intent intent = new Intent(context, WidgetWriteReceiver.class).setAction(kind.name()).setData(identity)
            .putExtra(WIDGET, widgetId).putExtra(GROUP, group).putExtra(ENTRY, entry).putExtra(REVISION, revision);
        return PendingIntent.getBroadcast(context, 31 * widgetId + position, intent,
            PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        WidgetWriteState.Kind kind;
        try {
            kind = WidgetWriteState.Kind.valueOf(intent.getAction());
        } catch (IllegalArgumentException | NullPointerException ignored) {
            return;
        }
        String group = intent.getStringExtra(GROUP);
        String entry = intent.getStringExtra(ENTRY);
        String revision = intent.getStringExtra(REVISION);
        int widgetId = intent.getIntExtra(WIDGET, AppWidgetManager.INVALID_APPWIDGET_ID);
        if (group == null || entry == null || entry.isEmpty() || revision == null || revision.isEmpty()) return;
        synchronized (CalendarWidgetStore.LOCK) {
            if (kind == WidgetWriteState.Kind.ACTIVITY
                ? ActivityTodoWidgetProvider.demoClick(context, widgetId, group, entry, revision)
                : TodoWidgetProvider.demoClick(context, widgetId, group, entry, revision)) return;
            if (enqueue(context, kind, group, entry, revision)) return;
        }
        Intent open = kind == WidgetWriteState.Kind.ACTIVITY ? ActivityTodoWidgetProvider.openIntent(context, null, false)
            : new Intent(context, MainActivity.class).setAction(TodoWidgetProvider.OPEN_TODAY);
        context.startActivity(open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    private static boolean enqueue(Context context, WidgetWriteState.Kind kind, String group, String entry, String revision) {
        SharedPreferences prefs = CalendarWidgetStore.data(context);
        if (!revision.equals(prefs.getString(kind.revision, "")) || WidgetWriteState.Scope.read(prefs) == null
            || prefs.getInt(kind.status, 0) == 401 || prefs.getInt(kind.status, 0) == 403) return false;
        JSONObject pending = WidgetWriteState.json(prefs, kind.pending);
        JSONObject snapshot = WidgetWriteState.json(prefs, kind.cache);
        try {
            if (kind == WidgetWriteState.Kind.ACTIVITY) {
                JSONArray items = snapshot.getJSONArray("items");
                JSONObject record = items.getJSONObject(WidgetWriteWorker.rowIndex(items, "event_id", group));
                JSONArray checklist = record.getJSONArray("checklist");
                WidgetWriteWorker.rowIndex(checklist, "id", entry);
            } else {
                JSONArray rows = snapshot.getJSONArray("reserve".equals(group) ? "reserve_tasks" : "tasks");
                JSONObject row = rows.getJSONObject(WidgetWriteWorker.rowIndex(rows, "id", entry));
                if (row.getInt("completed_count") + WidgetWriteState.pending(pending, group, entry) >= row.getInt("count")) return true;
            }
            OneTimeWorkRequest request = WidgetWriteWorker.request(kind);
            String id = request.getId().toString();
            pending.put(id, new JSONObject().put("group", group).put("entry", entry).put("queued", System.currentTimeMillis()));
            if (!prefs.edit().putString(kind.pending, pending.toString()).putString(kind.fence, id).commit()) {
                WidgetWriteWorker.rollbackEnqueue(context, kind, id);
                return false;
            }
            WidgetWriteWorker.render(context, kind);
            try {
                // APPEND semantics, with a fresh chain after sign-out cancels the previous one.
                var queued = WorkManager.getInstance(context).enqueueUniqueWork(
                    WidgetWriteWorker.QUEUE, ExistingWorkPolicy.APPEND_OR_REPLACE, request).getResult();
                queued.addListener(() -> {
                    try {
                        queued.get();
                    } catch (InterruptedException e) {
                        Thread.currentThread().interrupt();
                        WidgetWriteWorker.rollbackEnqueue(context, kind, id);
                    } catch (ExecutionException | java.util.concurrent.CancellationException e) {
                        WidgetWriteWorker.rollbackEnqueue(context, kind, id);
                    }
                }, androidx.core.content.ContextCompat.getMainExecutor(context));
            } catch (IllegalStateException e) {
                WidgetWriteWorker.rollbackEnqueue(context, kind, id);
            }
            return true;
        } catch (JSONException | WidgetHttp.Error ignored) {
            return false;
        }
    }

    @SuppressWarnings("deprecation")
    static ForegroundInfo foreground(Context context) {
        String channel = "widget-save";
        Notification.Builder notification;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            NotificationManager manager = context.getSystemService(NotificationManager.class);
            manager.createNotificationChannel(new NotificationChannel(channel, "桌面待办", NotificationManager.IMPORTANCE_LOW));
            notification = new Notification.Builder(context, channel);
        } else {
            notification = new Notification.Builder(context);
        }
        return new ForegroundInfo(2401, notification.setSmallIcon(R.drawable.todo_widget_icon_done)
            .setContentTitle(context.getString(R.string.app_name)).setContentText(WidgetWriteState.SAVING).build());
    }
}
