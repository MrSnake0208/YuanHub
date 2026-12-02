package com.yuanhub.widget;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import androidx.annotation.NonNull;
import androidx.work.Constraints;
import androidx.work.Data;
import androidx.work.ExistingPeriodicWorkPolicy;
import androidx.work.ExistingWorkPolicy;
import androidx.work.NetworkType;
import androidx.work.OneTimeWorkRequest;
import androidx.work.PeriodicWorkRequest;
import androidx.work.WorkManager;
import androidx.work.Worker;
import androidx.work.WorkerParameters;
import java.io.IOException;
import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneId;
import java.util.UUID;
import java.util.concurrent.TimeUnit;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class TodoWidgetWorker extends Worker {
    static final ZoneId BEIJING = ZoneId.of("Asia/Shanghai");
    static final String ACCOUNT = "todo_account_id";
    static final String CACHE = "todo_cache";
    static final String STATUS = "todo_status";
    static final String CONTEXT = "todo_context";
    private static final String CACHED_PLAN = "todo_cached_plan";
    private static final String PERIODIC = "todo-widget-periodic";
    private static final String REFRESH = "todo-widget-refresh";
    private static final String TICK = "periodic_tick";
    static final Constraints ONLINE = new Constraints.Builder()
        .setRequiredNetworkType(NetworkType.CONNECTED).build();
    private final WidgetHttp http = new WidgetHttp(this);

    public TodoWidgetWorker(@NonNull Context context, @NonNull WorkerParameters params) {
        super(context, params);
    }

    static LocalDate businessDay(long now) {
        return Instant.ofEpochMilli(now).atZone(BEIJING).minusHours(5).toLocalDate();
    }

    static void setAccount(SharedPreferences prefs, SharedPreferences.Editor editor, String account, boolean replace, boolean renewed) {
        if (replace || !account.equals(prefs.getString(ACCOUNT, "")) || !prefs.contains(CONTEXT)) {
            editor.putString(ACCOUNT, account).putString(CONTEXT, UUID.randomUUID().toString()).remove(CACHED_PLAN);
            WidgetWriteState.clearAccount(editor);
        } else if (renewed && prefs.getInt(STATUS, 0) == 401) {
            editor.remove(STATUS);
        }
    }

    static void schedule(Context context) {
        PeriodicWorkRequest request = new PeriodicWorkRequest.Builder(TodoWidgetWorker.class, 30, TimeUnit.MINUTES)
            .setInitialDelay(30, TimeUnit.MINUTES)
            .setInputData(new Data.Builder().putBoolean(TICK, true).build())
            .setConstraints(ONLINE).build();
        WorkManager.getInstance(context).enqueueUniquePeriodicWork(PERIODIC, ExistingPeriodicWorkPolicy.KEEP, request);
    }

    static void enqueueNow(Context context) {
        enqueue(context, ExistingWorkPolicy.REPLACE);
    }

    private static void enqueue(Context context, ExistingWorkPolicy policy) {
        if (!TodoWidgetProvider.hasLiveWidgets(context)) return;
        OneTimeWorkRequest request = new OneTimeWorkRequest.Builder(TodoWidgetWorker.class)
            .setConstraints(ONLINE).build();
        WorkManager.getInstance(context).enqueueUniqueWork(REFRESH, policy, request);
    }

    static void cancelRefresh(Context context) {
        WorkManager.getInstance(context).cancelUniqueWork(REFRESH);
    }

    static void cancelAll(Context context) {
        WorkManager.getInstance(context).cancelUniqueWork(PERIODIC);
        cancelRefresh(context);
    }

    @Override
    public void onStopped() {
        http.disconnect();
    }

    @NonNull
    @Override
    public Result doWork() {
        Context context = getApplicationContext();
        if (getInputData().getBoolean(TICK, false)) {
            enqueue(context, ExistingWorkPolicy.KEEP);
        } else if (TodoWidgetProvider.hasLiveWidgets(context)) {
            WidgetWriteWorker.recoverUnscheduled(context, WidgetWriteState.Kind.TODAY);
            refresh(context, http, null, "", this);
            TodoWidgetProvider.renderAll(context);
        }
        return Result.success();
    }

    static void refresh(Context context, WidgetHttp http, WidgetWriteState.Scope expectedScope, String banner, Worker worker) {
        SharedPreferences prefs = CalendarWidgetStore.data(context);
        WidgetWriteState.Kind kind = WidgetWriteState.Kind.TODAY;
        WidgetWriteState.Scope scope;
        String fence;
        String cachedPlan;
        synchronized (CalendarWidgetStore.LOCK) {
            scope = expectedScope == null ? WidgetWriteState.Scope.read(prefs) : expectedScope;
            if (scope == null || scope.session(prefs) == null) return;
            fence = WidgetWriteState.beginRead(prefs, kind);
            cachedPlan = WidgetWriteState.json(prefs, CACHE).optString("plan_id", prefs.getString(CACHED_PLAN, ""));
        }
        if (fence == null) return;

        long now = System.currentTimeMillis();
        LocalDate date = businessDay(now);
        JSONObject snapshot = null;
        String plan = null;
        int status = 200;
        try {
            Uri workspaceUri = Uri.parse(scope.base + "/v1/operator/training-workspace").buildUpon()
                .appendQueryParameter("account_id", scope.account).build();
            JSONObject workspace = http.request(scope, workspaceUri, null, false);
            if (!scope.account.equals(workspace.getString("account_id"))) throw new JSONException("Wrong account");

            plan = workspace.isNull("active_plan_id") ? "" : workspace.getString("active_plan_id");
            snapshot = new JSONObject().put("date", date.toString()).put("updated", now);
            if (!plan.isEmpty()) {
                JSONArray plans = workspace.getJSONArray("plans");
                String name = null;
                for (int i = 0; i < plans.length(); i++) {
                    JSONObject entry = plans.getJSONObject(i);
                    if (plan.equals(entry.getString("id"))) {
                        name = entry.getString("name");
                        break;
                    }
                }
                if (name == null) throw new JSONException("Missing active plan");

                Uri tasksUri = tasksUri(scope, plan, date, null);
                JSONObject daily = http.request(scope, tasksUri, null, false);
                adoptDaily(snapshot.put("plan", name).put("plan_id", plan), daily, scope.account);
                JSONArray order = new JSONArray();
                for (TodoWidgetData.Task task : TodoWidgetData.read(snapshot).tasks) order.put(task.key());
                snapshot.put("order", order);
            }
        } catch (WidgetHttp.Error e) {
            status = e.status;
        } catch (IOException | JSONException | IllegalArgumentException e) {
            status = -1;
        }

        if (!worker.isStopped() && date.equals(businessDay(System.currentTimeMillis()))) {
            WidgetWriteState.saveRead(prefs, scope, kind, fence, snapshot, status, banner,
                status == 403 || status == 404 || status != 200 && plan != null && !plan.equals(cachedPlan));
        }
    }

    static Uri tasksUri(WidgetWriteState.Scope scope, String plan, LocalDate date, String entry) {
        Uri.Builder uri = Uri.parse(scope.base + "/v1/operator/training-plans").buildUpon()
            .appendPath(plan).appendPath("daily-tasks");
        if (entry != null) uri.appendPath(entry);
        return uri.appendQueryParameter("account_id", scope.account).appendQueryParameter("date", date.toString()).build();
    }

    static void adoptDaily(JSONObject snapshot, JSONObject daily, String account) throws JSONException {
        if (!account.equals(daily.getString("account_id")) || !snapshot.getString("plan_id").equals(daily.getString("plan_id"))
            || !snapshot.getString("date").equals(daily.getString("date"))) throw new JSONException("Wrong daily task scope");
        snapshot.put("version", daily.getLong("version")).put("tasks", daily.getJSONArray("tasks"))
            .put("reserve_tasks", daily.getJSONArray("reserve_tasks"));
    }
}
