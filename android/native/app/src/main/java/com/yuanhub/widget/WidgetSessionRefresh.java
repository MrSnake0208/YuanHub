package com.yuanhub.widget;

import android.content.Context;
import android.content.SharedPreferences;
import com.yuanhub.widget.CalendarWidgetStore.Session;
import com.yuanhub.widget.CalendarWidgetStore.Tokens;
import java.io.IOException;
import java.io.OutputStream;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONException;
import org.json.JSONObject;

final class WidgetSessionRefresh {
    private static final ExecutorService NETWORK = Executors.newSingleThreadExecutor();
    private static String flightRevision;
    private static CompletableFuture<Result> flight;

    static final class Result {
        final int status;
        final Session session;
        final JSONObject userInfo;

        Result(int status, Session session, JSONObject userInfo) {
            this.status = status;
            this.session = session;
            this.userInfo = userInfo;
        }
    }

    static CompletableFuture<Result> refresh(Context context, Session expected) {
        SharedPreferences prefs = CalendarWidgetStore.data(context);
        synchronized (CalendarWidgetStore.LOCK) {
            Session current = CalendarWidgetStore.session(prefs);
            if (current == null || !current.matches(expected.userId, expected.apiBase, expected.sessionId)) {
                boolean rejected = CalendarWidgetStore.rejected(prefs, expected.userId, expected.apiBase, expected.sessionId);
                return CompletableFuture.completedFuture(new Result(rejected ? 401 : -1, null, null));
            }
            if (!current.revision.equals(expected.revision)) {
                return CompletableFuture.completedFuture(new Result(200, current, null));
            }
            if (current.refreshToken.isEmpty()) return CompletableFuture.completedFuture(new Result(-1, null, null));
            if (current.revision.equals(flightRevision) && !flight.isDone()) return flight;
            flightRevision = current.revision;
            flight = CompletableFuture.supplyAsync(() -> rotate(context, prefs, current), NETWORK);
            // Release token-bearing results once all current callers have their future.
            CompletableFuture<Result> pending = flight;
            pending.whenComplete((result, error) -> {
                synchronized (CalendarWidgetStore.LOCK) {
                    if (flight == pending) {
                        flightRevision = null;
                        flight = null;
                    }
                }
            });
            return pending;
        }
    }

    private static Result rotate(Context context, SharedPreferences prefs, Session expected) {
        int status;
        Tokens next = null;
        JSONObject userInfo = null;
        HttpsURLConnection connection = null;
        try {
            connection = (HttpsURLConnection) URI.create(expected.apiBase + "/user/refresh").toURL().openConnection();
            connection.setInstanceFollowRedirects(false);
            connection.setUseCaches(false);
            connection.setConnectTimeout(10_000);
            connection.setReadTimeout(10_000);
            connection.setRequestMethod("POST");
            connection.setRequestProperty("Content-Type", "application/json");
            connection.setDoOutput(true);
            byte[] body = new JSONObject().put("refresh_token", expected.refreshToken).toString().getBytes(StandardCharsets.UTF_8);
            connection.setFixedLengthStreamingMode(body.length);
            try (OutputStream out = connection.getOutputStream()) {
                out.write(body);
            }
            status = connection.getResponseCode();
            if (status == 200) {
                JSONObject response = new JSONObject(CalendarWidgetWorker.readBody(connection));
                status = response.getInt("status_code");
                if (status == 200) {
                    JSONObject data = response.getJSONObject("data");
                    userInfo = data.getJSONObject("user_info");
                    next = new Tokens(data.getString("token"), data.getString("refresh_token"), userInfo.getString("id"));
                    if (!expected.matches(userInfo.getString("id"), expected.apiBase, next.sessionId)
                        || expected.newerThan(next)) return new Result(-1, null, null);
                }
            }
        } catch (IOException | JSONException | IllegalArgumentException e) {
            return new Result(-1, null, null);
        } finally {
            if (connection != null) connection.disconnect();
        }

        synchronized (CalendarWidgetStore.LOCK) {
            if (!expected.revision.equals(prefs.getString("revision", ""))) return new Result(-1, null, null);
            SharedPreferences.Editor editor = prefs.edit();
            String revision = CalendarWidgetStore.nextRevision(prefs);
            if (next != null) {
                next.write(editor).putString("revision", revision);
                if (prefs.getInt("access_status", 0) == 401) editor.remove("access_status");
                if (prefs.getInt(TodoWidgetWorker.STATUS, 0) == 401) editor.remove(TodoWidgetWorker.STATUS);
                return editor.commit() ? new Result(200, CalendarWidgetStore.session(prefs), userInfo) : new Result(-1, null, null);
            }
            if (status != 401 && status != 403) return new Result(-1, null, null);
            // Keep the rejected identity and confirmed todo snapshots for the locked widget state.
            editor.clear().putString("rejected_session", expected.sessionId).putString("user_id", expected.userId)
                .putString("api_base", expected.apiBase).putString("revision", revision);
            for (WidgetWriteState.Kind kind : WidgetWriteState.Kind.values()) {
                String snapshot = prefs.getString(kind.cache, "");
                if (!snapshot.isEmpty()) editor.putString(kind.cache, snapshot);
            }
            if (!editor.commit()) return new Result(-1, null, null);
        }
        CalendarWidgetProvider.renderAll(context);
        TodoWidgetProvider.renderAll(context);
        ActivityTodoWidgetProvider.renderAll(context);
        return new Result(status, null, null);
    }

    private WidgetSessionRefresh() {}
}
