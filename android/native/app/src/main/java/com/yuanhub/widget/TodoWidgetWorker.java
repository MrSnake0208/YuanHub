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
import java.net.URI;
import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneId;
import java.util.UUID;
import java.util.concurrent.TimeUnit;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class TodoWidgetWorker extends Worker {
    static final ZoneId BEIJING = ZoneId.of("Asia/Shanghai");
    static final String ACCOUNT = "todo_account_id";
    static final String CACHE = "todo_cache";
    static final String STATUS = "todo_status";
    private static final String CONTEXT = "todo_context";
    private static final String CACHED_PLAN = "todo_cached_plan";
    private static final String PERIODIC = "todo-widget-periodic";
    private static final String REFRESH = "todo-widget-refresh";
    private static final String TICK = "periodic_tick";
    private static final Constraints ONLINE = new Constraints.Builder()
        .setRequiredNetworkType(NetworkType.CONNECTED).build();
    private volatile HttpsURLConnection connection;

    public TodoWidgetWorker(@NonNull Context context, @NonNull WorkerParameters params) {
        super(context, params);
    }

    static LocalDate businessDay(long now) {
        return Instant.ofEpochMilli(now).atZone(BEIJING).minusHours(5).toLocalDate();
    }

    static boolean setAccount(SharedPreferences prefs, String account, boolean renewed) {
        if (!account.equals(prefs.getString(ACCOUNT, ""))) {
            return prefs.edit().putString(ACCOUNT, account).putString(CONTEXT, UUID.randomUUID().toString())
                .remove(CACHE).remove(CACHED_PLAN).remove(STATUS).commit();
        }
        return !renewed || prefs.getInt(STATUS, 0) != 401 || prefs.edit().remove(STATUS).commit();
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
        HttpsURLConnection active = connection;
        if (active != null) active.disconnect();
    }

    @NonNull
    @Override
    public Result doWork() {
        Context context = getApplicationContext();
        if (getInputData().getBoolean(TICK, false)) {
            enqueue(context, ExistingWorkPolicy.KEEP);
            return Result.success();
        }

        SharedPreferences prefs = CalendarWidgetStore.data(context);
        CalendarWidgetStore.Session session;
        String account;
        String revision;
        synchronized (CalendarWidgetStore.LOCK) {
            session = CalendarWidgetStore.session(prefs);
            account = prefs.getString(ACCOUNT, "");
            revision = prefs.getString(CONTEXT, "");
        }
        long now = System.currentTimeMillis();
        if (!TodoWidgetProvider.hasLiveWidgets(context) || session == null || session.expiresAt <= now
            || account.isEmpty() || prefs.getInt(STATUS, 0) == 401) {
            TodoWidgetProvider.renderAll(context);
            return Result.success();
        }

        LocalDate date = businessDay(now);
        JSONObject snapshot = null;
        String plan = null;
        int status = 200;
        try {
            Uri workspaceUri = Uri.parse(session.apiBase + "/v1/operator/training-workspace").buildUpon()
                .appendQueryParameter("account_id", account).build();
            JSONObject workspace = get(workspaceUri, session);
            if (!account.equals(workspace.getString("account_id"))) throw new JSONException("Wrong account");

            plan = workspace.isNull("active_plan_id") ? "" : workspace.getString("active_plan_id");
            snapshot = new JSONObject().put("date", date.toString()).put("updated", now);
            if (!plan.isEmpty() && current(prefs, session, revision)) {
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

                Uri tasksUri = Uri.parse(session.apiBase + "/v1/operator/training-plans").buildUpon()
                    .appendPath(plan).appendPath("daily-tasks").appendQueryParameter("account_id", account)
                    .appendQueryParameter("date", date.toString()).build();
                JSONObject daily = get(tasksUri, session);
                if (!account.equals(daily.getString("account_id")) || !plan.equals(daily.getString("plan_id"))
                    || !date.toString().equals(daily.getString("date"))) throw new JSONException("Wrong daily task scope");
                snapshot.put("plan", name).put("tasks", daily.getJSONArray("tasks"))
                    .put("reserve_tasks", daily.getJSONArray("reserve_tasks"));
                TodoWidgetData.read(snapshot);
            }
        } catch (HttpError e) {
            status = e.status;
        } catch (IOException | JSONException | IllegalArgumentException e) {
            status = -1;
        }

        synchronized (CalendarWidgetStore.LOCK) {
            long finished = System.currentTimeMillis();
            if (current(prefs, session, revision) && date.equals(businessDay(finished))) {
                SharedPreferences.Editor editor = prefs.edit().putInt(STATUS, status);
                if (status == 200 && snapshot != null) {
                    editor.putString(CACHE, snapshot.toString()).putString(CACHED_PLAN, plan);
                } else if (status == 401 || status == 403 || status == 404
                    || plan != null && !plan.equals(prefs.getString(CACHED_PLAN, ""))) {
                    editor.remove(CACHE).remove(CACHED_PLAN);
                }
                editor.apply();
            }
        }
        TodoWidgetProvider.renderAll(context);
        return Result.success();
    }

    private boolean current(SharedPreferences prefs, CalendarWidgetStore.Session session, String revision) {
        return !isStopped() && session.revision.equals(prefs.getString("revision", ""))
            && revision.equals(prefs.getString(CONTEXT, ""));
    }

    private JSONObject get(Uri uri, CalendarWidgetStore.Session session) throws IOException, JSONException {
        HttpsURLConnection active = (HttpsURLConnection) URI.create(uri.toString()).toURL().openConnection();
        connection = active;
        try {
            if (isStopped() || session.expiresAt <= System.currentTimeMillis()) throw new HttpError(401);
            active.setInstanceFollowRedirects(false);
            active.setUseCaches(false);
            active.setConnectTimeout(10_000);
            active.setReadTimeout(10_000);
            active.setRequestProperty("Accept", "application/json");
            active.setRequestProperty("Authorization", "Bearer " + session.accessToken);
            int status = active.getResponseCode();
            if (status != 200) throw new HttpError(status);
            JSONObject response = new JSONObject(CalendarWidgetWorker.readBody(active));
            status = response.getInt("status_code");
            if (status != 200) throw new HttpError(status);
            return response.getJSONObject("data");
        } finally {
            connection = null;
            active.disconnect();
        }
    }

    private static final class HttpError extends IOException {
        final int status;

        HttpError(int status) {
            this.status = status;
        }
    }
}
