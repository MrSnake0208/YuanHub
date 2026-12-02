package com.yuanhub.widget;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import androidx.annotation.NonNull;
import androidx.work.ExistingPeriodicWorkPolicy;
import androidx.work.ExistingWorkPolicy;
import androidx.work.OneTimeWorkRequest;
import androidx.work.PeriodicWorkRequest;
import androidx.work.WorkManager;
import androidx.work.Worker;
import androidx.work.WorkerParameters;
import java.io.IOException;
import java.util.concurrent.TimeUnit;
import org.json.JSONException;
import org.json.JSONObject;

public final class ActivityTodoWidgetWorker extends Worker {
    private static final String PERIODIC = "activity-todo-widget-periodic";
    private static final String REFRESH = "activity-todo-widget-refresh";
    private final WidgetHttp http = new WidgetHttp(this);

    public ActivityTodoWidgetWorker(@NonNull Context context, @NonNull WorkerParameters params) {
        super(context, params);
    }

    static void schedule(Context context) {
        PeriodicWorkRequest periodic = new PeriodicWorkRequest.Builder(ActivityTodoWidgetWorker.class, 30, TimeUnit.MINUTES)
            .setInitialDelay(30, TimeUnit.MINUTES).setConstraints(TodoWidgetWorker.ONLINE).build();
        WorkManager.getInstance(context).enqueueUniquePeriodicWork(PERIODIC, ExistingPeriodicWorkPolicy.KEEP, periodic);
    }

    static void enqueueNow(Context context) {
        if (!ActivityTodoWidgetProvider.hasLiveWidgets(context)) return;
        OneTimeWorkRequest refresh = new OneTimeWorkRequest.Builder(ActivityTodoWidgetWorker.class)
            .setConstraints(TodoWidgetWorker.ONLINE).build();
        WorkManager.getInstance(context).enqueueUniqueWork(REFRESH, ExistingWorkPolicy.REPLACE, refresh);
    }

    static void cancelAll(Context context) {
        WorkManager manager = WorkManager.getInstance(context);
        manager.cancelUniqueWork(REFRESH);
        manager.cancelUniqueWork(PERIODIC);
    }

    @Override
    public void onStopped() {
        http.disconnect();
    }

    @NonNull
    @Override
    public Result doWork() {
        Context context = getApplicationContext();
        if (ActivityTodoWidgetProvider.hasLiveWidgets(context)) {
            WidgetWriteWorker.recoverUnscheduled(context, WidgetWriteState.Kind.ACTIVITY);
            refresh(context, http, null, "", this);
            ActivityTodoWidgetProvider.renderAll(context);
        }
        return Result.success();
    }

    static Uri.Builder subscriptionsUri(WidgetWriteState.Scope scope) {
        return Uri.parse(scope.base + "/v1/activity-calendar/subscriptions").buildUpon();
    }

    static void refresh(Context context, WidgetHttp http, WidgetWriteState.Scope expectedScope, String banner, Worker worker) {
        SharedPreferences prefs = CalendarWidgetStore.data(context);
        WidgetWriteState.Kind kind = WidgetWriteState.Kind.ACTIVITY;
        WidgetWriteState.Scope scope;
        String fence;
        synchronized (CalendarWidgetStore.LOCK) {
            scope = expectedScope == null ? WidgetWriteState.Scope.read(prefs) : expectedScope;
            if (scope == null || scope.session(prefs) == null) return;
            fence = WidgetWriteState.beginRead(prefs, kind);
        }
        if (fence == null) return;

        JSONObject snapshot = null;
        int status = 200;
        try {
            Uri uri = subscriptionsUri(scope).appendQueryParameter("account_id", scope.account).build();
            snapshot = http.request(scope, uri, null, false);
            snapshot.put("updated", System.currentTimeMillis());
            ActivityTodoWidgetData.setOrder(snapshot);
        } catch (WidgetHttp.Error e) {
            status = e.status;
        } catch (IOException | JSONException | IllegalArgumentException e) {
            status = -1;
        }
        if (!worker.isStopped()) {
            WidgetWriteState.saveRead(prefs, scope, kind, fence, snapshot, status, banner, status == 403 || status == 404);
        }
    }
}
