package com.yuanhub.widget;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import androidx.work.Worker;
import java.io.IOException;
import java.io.OutputStream;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONException;
import org.json.JSONObject;

final class WidgetHttp {
    static final class Error extends IOException {
        final int status;

        Error(int status) {
            this.status = status;
        }
    }

    private final Worker worker;
    private volatile HttpsURLConnection connection;

    WidgetHttp(Worker worker) {
        this.worker = worker;
    }

    void disconnect() {
        HttpsURLConnection active = connection;
        if (active != null) active.disconnect();
    }

    JSONObject request(WidgetWriteState.Scope scope, Uri uri, JSONObject body, boolean calendar)
        throws IOException, JSONException {
        Context context = worker.getApplicationContext();
        SharedPreferences prefs = CalendarWidgetStore.data(context);
        CalendarWidgetStore.Session session;
        synchronized (CalendarWidgetStore.LOCK) {
            session = scope.session(prefs);
        }
        if (session == null || worker.isStopped()) throw new IOException();
        try {
            return execute(session, uri, body, calendar);
        } catch (Error e) {
            if (e.status != 401 || worker.isStopped()) throw e;
            synchronized (CalendarWidgetStore.LOCK) {
                if (scope.session(prefs) == null) throw new IOException();
            }
            WidgetSessionRefresh.Result refresh = WidgetSessionRefresh.refresh(context, session).join();
            if (refresh.session == null) throw new IOException();
            synchronized (CalendarWidgetStore.LOCK) {
                session = scope.session(prefs);
            }
            if (session == null || worker.isStopped()) throw new IOException();
            return execute(session, uri, body, calendar);
        }
    }

    private JSONObject execute(CalendarWidgetStore.Session session, Uri uri, JSONObject body, boolean calendar)
        throws IOException, JSONException {
        if (session.accessExpiresAt <= System.currentTimeMillis()) throw new Error(401);
        HttpsURLConnection active = (HttpsURLConnection) URI.create(uri.toString()).toURL().openConnection();
        connection = active;
        try {
            if (worker.isStopped()) throw new IOException();
            active.setInstanceFollowRedirects(false);
            active.setUseCaches(false);
            active.setConnectTimeout(10_000);
            active.setReadTimeout(10_000);
            active.setRequestProperty("Accept", "application/json");
            active.setRequestProperty("Authorization", "Bearer " + session.accessToken);
            if (body != null) {
                byte[] bytes = body.toString().getBytes(StandardCharsets.UTF_8);
                active.setRequestMethod("PUT");
                active.setRequestProperty("Content-Type", "application/json");
                if (calendar) active.setRequestProperty("X-Calendar-Origin", "android-widget");
                active.setDoOutput(true);
                active.setFixedLengthStreamingMode(bytes.length);
                try (OutputStream output = active.getOutputStream()) {
                    output.write(bytes);
                }
            }
            int status = active.getResponseCode();
            if (status != 200) throw new Error(status);
            JSONObject response = new JSONObject(CalendarWidgetWorker.readBody(active));
            status = response.getInt("status_code");
            if (status != 200) throw new Error(status);
            return response.getJSONObject("data");
        } finally {
            connection = null;
            active.disconnect();
        }
    }
}
