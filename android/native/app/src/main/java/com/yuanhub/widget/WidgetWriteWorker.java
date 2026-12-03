package com.yuanhub.widget;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import androidx.annotation.NonNull;
import androidx.work.OneTimeWorkRequest;
import androidx.work.OutOfQuotaPolicy;
import androidx.work.WorkInfo;
import androidx.work.WorkManager;
import androidx.work.Worker;
import androidx.work.WorkerParameters;
import java.io.IOException;
import java.time.LocalDate;
import java.util.Iterator;
import java.util.UUID;
import java.util.concurrent.ExecutionException;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class WidgetWriteWorker extends Worker {
    static final String QUEUE = "widget-writes";
    static final String KIND = "kind";
    private final WidgetHttp http = new WidgetHttp(this);

    public WidgetWriteWorker(@NonNull Context context, @NonNull WorkerParameters params) {
        super(context, params);
    }

    @Override
    public void onStopped() {
        http.disconnect();
    }

    @NonNull
    @Override
    public Result doWork() {
        Context context = getApplicationContext();
        WidgetWriteState.Kind kind = WidgetWriteState.Kind.valueOf(getInputData().getString(KIND));
        SharedPreferences prefs = CalendarWidgetStore.data(context);
        String id = getId().toString();
        WidgetWriteState.Scope scope;
        JSONObject snapshot;
        JSONObject operation;
        synchronized (CalendarWidgetStore.LOCK) {
            scope = WidgetWriteState.Scope.read(prefs);
            operation = WidgetWriteState.json(prefs, kind.pending).optJSONObject(id);
            if (scope == null || operation == null) return Result.success();
            snapshot = WidgetWriteState.json(prefs, kind.cache);
        }

        JSONObject updated = null;
        int status = -1;
        try {
            String group = operation.getString("group");
            String entry = operation.getString("entry");
            if (kind == WidgetWriteState.Kind.ACTIVITY) {
                toggleActivity(snapshot, scope, group, entry);
            } else {
                incrementToday(snapshot, scope, group, entry);
            }
            updated = snapshot.put("updated", System.currentTimeMillis()).put("retain_rows", true);
            status = 200;
        } catch (WidgetHttp.Error e) {
            status = e.status;
        } catch (IOException | JSONException | IllegalArgumentException ignored) {
            // The confirmed snapshot is kept if the write cannot be confirmed.
        }
        if (isStopped()) return Result.success();

        synchronized (CalendarWidgetStore.LOCK) {
            JSONObject pending = WidgetWriteState.json(prefs, kind.pending);
            if (scope.session(prefs) == null || pending.remove(id) == null) return Result.success();
            SharedPreferences.Editor editor = prefs.edit().putString(kind.fence, UUID.randomUUID().toString());
            if (status == 409 || status == 403 || status == 404) {
                WidgetWriteState.invalidate(editor, kind);
                editor.putString(kind.banner, WidgetWriteState.SAVING);
            } else {
                editor.putString(kind.pending, pending.toString());
                if (updated != null) editor.putString(kind.cache, updated.toString());
                else editor.putString(kind.banner, kind.failure);
            }
            editor.commit();
        }

        if (status == 409 || status == 403 || status == 404) {
            if (kind == WidgetWriteState.Kind.ACTIVITY) {
                ActivityTodoWidgetWorker.refresh(context, http, scope, WidgetWriteState.CONFLICT, this);
            } else {
                TodoWidgetWorker.refresh(context, http, scope, WidgetWriteState.CONFLICT, this);
            }
        }
        render(context, kind);
        return Result.success();
    }

    private void toggleActivity(JSONObject snapshot, WidgetWriteState.Scope scope, String group, String entry)
        throws IOException, JSONException {
        JSONArray items = snapshot.getJSONArray("items");
        int index = rowIndex(items, "event_id", group);
        JSONObject record = items.getJSONObject(index);
        if (!record.getBoolean("subscribed") || record.isNull("item") || record.optBoolean("manual_completed")
            || new ActivityTodoWidgetData.Event(record).deadline <= System.currentTimeMillis()) {
            throw new WidgetHttp.Error(409);
        }
        JSONArray checklist = record.getJSONArray("checklist");
        JSONObject target = checklist.getJSONObject(rowIndex(checklist, "id", entry));
        boolean done = !target.getBoolean("completed");
        target.put("completed", done);
        long version = record.getLong("version");
        JSONObject body = new JSONObject().put("account_id", scope.account).put("expected_version", version)
            .put("completed", false).put("checklist", checklist).put("progress_mode", "checklist");
        Uri uri = ActivityTodoWidgetWorker.subscriptionsUri(scope).appendPath(group).appendPath("progress").build();
        JSONObject result = http.request(scope, uri, body, true);
        JSONArray saved = result.getJSONArray("checklist");
        if (!group.equals(result.getString("event_id")) || result.getLong("version") <= version
            || !result.getBoolean("subscribed") || saved.getJSONObject(rowIndex(saved, "id", entry)).getBoolean("completed") != done) {
            throw new JSONException("Unexpected checklist response");
        }
        items.put(index, result);
    }

    private void incrementToday(JSONObject snapshot, WidgetWriteState.Scope scope, String group, String entry)
        throws IOException, JSONException {
        LocalDate date = LocalDate.parse(snapshot.getString("date"));
        if (!TodoWidgetWorker.businessDay(System.currentTimeMillis()).equals(date)) throw new WidgetHttp.Error(409);
        String list = "reserve".equals(group) ? "reserve_tasks" : "tasks";
        JSONArray rows = snapshot.getJSONArray(list);
        JSONObject row = rows.getJSONObject(rowIndex(rows, "id", entry));
        int completed = row.getInt("completed_count") + 1;
        if (completed > row.getInt("count")) throw new WidgetHttp.Error(409);
        long version = snapshot.getLong("version");
        JSONObject body = new JSONObject().put("expected_version", version).put("completed_count", completed);
        if ("reserve".equals(group)) body.put("source", group);
        JSONObject result = http.request(scope, TodoWidgetWorker.tasksUri(scope, snapshot.getString("plan_id"), date, entry), body, false);
        JSONArray saved = result.getJSONArray(list);
        if (result.getLong("version") <= version
            || saved.getJSONObject(rowIndex(saved, "id", entry)).getInt("completed_count") != completed) {
            throw new JSONException("Unexpected daily task response");
        }
        TodoWidgetWorker.adoptDaily(snapshot, result, scope.account);
    }

    static int rowIndex(JSONArray rows, String field, String value) throws JSONException, WidgetHttp.Error {
        for (int i = 0; i < rows.length(); i++) {
            if (value.equals(rows.getJSONObject(i).optString(field))) return i;
        }
        throw new WidgetHttp.Error(409);
    }

    static OneTimeWorkRequest request(WidgetWriteState.Kind kind) {
        return new OneTimeWorkRequest.Builder(WidgetWriteWorker.class)
            .setInputData(new androidx.work.Data.Builder().putString(KIND, kind.name()).build())
            .setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST).build();
    }

    @Override
    public androidx.work.ForegroundInfo getForegroundInfo() {
        return WidgetWriteReceiver.foreground(getApplicationContext());
    }

    static void render(Context context, WidgetWriteState.Kind kind) {
        if (kind == WidgetWriteState.Kind.ACTIVITY) ActivityTodoWidgetProvider.renderAll(context);
        else TodoWidgetProvider.renderAll(context);
    }

    static void recoverUnscheduled(Context context, WidgetWriteState.Kind kind) {
        SharedPreferences prefs = CalendarWidgetStore.data(context);
        JSONObject pending = WidgetWriteState.json(prefs, kind.pending);
        Iterator<String> keys = pending.keys();
        while (keys.hasNext()) {
            String id = keys.next();
            JSONObject operation = pending.optJSONObject(id);
            if (operation == null || System.currentTimeMillis() - operation.optLong("queued") < 30_000) continue;
            try {
                WorkInfo work = WorkManager.getInstance(context).getWorkInfoById(UUID.fromString(id)).get();
                if (work == null || work.getState().isFinished()) rollbackEnqueue(context, kind, id);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                return;
            } catch (ExecutionException | IllegalArgumentException ignored) {
                return;
            }
        }
    }

    static void rollbackEnqueue(Context context, WidgetWriteState.Kind kind, String id) {
        synchronized (CalendarWidgetStore.LOCK) {
            SharedPreferences prefs = CalendarWidgetStore.data(context);
            JSONObject pending = WidgetWriteState.json(prefs, kind.pending);
            if (pending.remove(id) == null) return;
            prefs.edit().putString(kind.pending, pending.toString())
                .putString(kind.fence, UUID.randomUUID().toString()).putString(kind.banner, kind.failure).commit();
        }
        render(context, kind);
    }
}
