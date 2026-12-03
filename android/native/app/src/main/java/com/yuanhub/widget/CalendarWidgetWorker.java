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
import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.time.DateTimeException;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalTime;
import java.time.ZoneId;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public class CalendarWidgetWorker extends Worker {
    private static final String PERIODIC = "calendar-widget-periodic";
    private static final String REFRESH = "calendar-widget-refresh";
    private static final String PERIODIC_TICK = "periodic_tick";
    private static final ZoneId SERVER_ZONE = ZoneId.of("Asia/Shanghai");
    private static final int MAX_AVATAR_BYTES = 500 * 1024;
    private static final Constraints ONLINE = new Constraints.Builder()
        .setRequiredNetworkType(NetworkType.CONNECTED).build();
    private volatile HttpsURLConnection activeConnection;

    public CalendarWidgetWorker(@NonNull Context context, @NonNull WorkerParameters parameters) {
        super(context, parameters);
    }

    static void schedule(Context context) {
        PeriodicWorkRequest work = new PeriodicWorkRequest.Builder(CalendarWidgetWorker.class, 3, TimeUnit.HOURS)
            .setInitialDelay(3, TimeUnit.HOURS)
            .setInputData(new Data.Builder().putBoolean(PERIODIC_TICK, true).build())
            .setConstraints(ONLINE)
            .build();
        WorkManager.getInstance(context).enqueueUniquePeriodicWork(PERIODIC, ExistingPeriodicWorkPolicy.KEEP, work);
    }

    static void enqueueNow(Context context) {
        enqueue(context, ExistingWorkPolicy.REPLACE);
    }

    private static void enqueue(Context context, ExistingWorkPolicy policy) {
        if (CalendarWidgetProvider.games(context).isEmpty()) return;
        OneTimeWorkRequest work = new OneTimeWorkRequest.Builder(CalendarWidgetWorker.class)
            .setConstraints(ONLINE)
            .build();
        WorkManager.getInstance(context).enqueueUniqueWork(REFRESH, policy, work);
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
        HttpsURLConnection connection = activeConnection;
        if (connection != null) connection.disconnect();
    }

    @NonNull
    @Override
    public Result doWork() {
        Context context = getApplicationContext();
        if (getInputData().getBoolean(PERIODIC_TICK, false)) {
            enqueue(context, ExistingWorkPolicy.KEEP);
            return Result.success();
        }

        SharedPreferences prefs = CalendarWidgetStore.data(context);
        CalendarWidgetStore.Session session;
        synchronized (CalendarWidgetStore.LOCK) {
            session = CalendarWidgetStore.session(prefs);
        }
        if (session != null) update(context, prefs, session);
        CalendarWidgetProvider.renderAll(context);
        return Result.success();
    }

    private void update(Context context, SharedPreferences prefs, CalendarWidgetStore.Session session) {
        JSONArray catalog = null;
        Map<String, String> resolvedAvatars = new HashMap<>();
        for (String game : CalendarWidgetProvider.games(context)) {
            boolean renewed = false;
            int status;
            JSONArray items = null;
            while (true) {
                if (isStopped()) return;
                status = CalendarWidgetStore.UNAUTHORIZED;
                if (session.accessExpiresAt > System.currentTimeMillis()) {
                    Uri uri = Uri.parse(session.apiBase + "/v1/activity-calendar").buildUpon()
                        .appendQueryParameter("game", game)
                        .appendQueryParameter("category", "ACTIVITY,RECRUITMENT")
                        .appendQueryParameter("from", LocalDate.now(SERVER_ZONE).toString())
                        .build();
                    try {
                        HttpsURLConnection connection = (HttpsURLConnection) URI.create(uri.toString()).toURL().openConnection();
                        activeConnection = connection;
                        try {
                            connection.setInstanceFollowRedirects(false);
                            connection.setUseCaches(false);
                            connection.setConnectTimeout(10_000);
                            connection.setReadTimeout(10_000);
                            connection.setRequestProperty("Accept", "application/json");
                            connection.setRequestProperty("Authorization", "Bearer " + session.accessToken);
                            if (!canLoad(prefs, session)) return;
                            status = connection.getResponseCode();
                            if (status == 200) {
                                JSONObject response = new JSONObject(readBody(connection));
                                status = response.getInt("status_code");
                                if (status == 200) items = calendarItems(response, game);
                            }
                        } finally {
                            activeConnection = null;
                            connection.disconnect();
                        }
                    } catch (IOException | JSONException | DateTimeException | IllegalArgumentException | ArithmeticException e) {
                        status = CalendarWidgetStore.NETWORK_ERROR;
                    }
                }
                if (status != CalendarWidgetStore.UNAUTHORIZED) break;
                if (renewed || isStopped()) return;
                session = WidgetSessionRefresh.refresh(context, session).join().session;
                if (session == null) return;
                renewed = true;
            }
            if (items != null && canLoad(prefs, session)) {
                try {
                    List<CalendarWidgetItem> pools =
                        CalendarWidgetItem.pools(CalendarWidgetItem.read(items, System.currentTimeMillis()));
                    // Cache the pools the largest layout can show, including after a resize.
                    int limit = Math.min(pools.size(), 1 + CalendarWidgetViews.MAX_TALL_ROWS);
                    for (int i = 0; i < limit && canLoad(prefs, session); i++) {
                        CalendarWidgetItem pool = pools.get(i);
                        List<String> names = pool.upNames();
                        if (names.isEmpty()) continue;
                        if (catalog == null) catalog = loadCatalog(session.apiBase);
                        pool.json.put("avatars", loadAvatars(context, session.apiBase, catalog, game, names, resolvedAvatars));
                    }
                } catch (JSONException ignored) {
                    // Calendar rendering can still use the names and initial placeholders.
                }
            }
            synchronized (CalendarWidgetStore.LOCK) {
                if (isStopped() || !session.revision.equals(prefs.getString("revision", ""))) break;
                CalendarWidgetStore.saveResult(prefs, game, status, items);
            }
            if (status == CalendarWidgetStore.FORBIDDEN) break;
        }
    }

    private boolean canLoad(SharedPreferences prefs, CalendarWidgetStore.Session session) {
        return !isStopped() && session.revision.equals(prefs.getString("revision", ""));
    }

    private JSONArray loadCatalog(String apiBase) {
        try {
            HttpsURLConnection connection = openPublic(apiBase + "/v1/operator/catalog");
            try {
                if (connection.getResponseCode() == 200) {
                    JSONObject result = new JSONObject(readBody(connection));
                    if (result.getInt("status_code") == 200) return result.getJSONObject("data").getJSONArray("operators");
                }
            } finally {
                activeConnection = null;
                connection.disconnect();
            }
        } catch (IOException | JSONException | IllegalArgumentException ignored) {
            // The public catalog is optional for the calendar.
        }
        return new JSONArray();
    }

    private JSONArray loadAvatars(Context context, String apiBase, JSONArray catalog, String game, List<String> names,
        Map<String, String> resolvedAvatars) {
        JSONArray avatars = new JSONArray();
        for (String name : names) {
            JSONObject entry = CalendarWidgetAvatars.find(catalog, game, name);
            String path = entry == null ? "" : entry.optString("avatar");
            String key = "";
            if (!isStopped() && path.matches("/avatar/char_[A-Za-z0-9_]+\\.webp")) {
                String url = apiBase + path;
                String version = entry.optString("avatarSha256");
                String cacheKey = CalendarWidgetAvatars.key(url, version);
                key = resolvedAvatars.computeIfAbsent(cacheKey, id ->
                    CalendarWidgetAvatars.read(context, id) != null || downloadAvatar(context, url, id) ? id : "");
            }
            avatars.put(key);
        }
        return avatars;
    }

    private boolean downloadAvatar(Context context, String url, String key) {
        try {
            HttpsURLConnection connection = openPublic(url);
            try {
                if (connection.getResponseCode() != 200 || connection.getContentLength() > MAX_AVATAR_BYTES) return false;
                try (InputStream source = connection.getInputStream()) {
                    ByteArrayOutputStream image = new ByteArrayOutputStream();
                    byte[] buffer = new byte[8192];
                    int count;
                    while ((count = source.read(buffer)) != -1) {
                        if (image.size() + count > MAX_AVATAR_BYTES) return false;
                        image.write(buffer, 0, count);
                    }
                    return CalendarWidgetAvatars.save(context, key, image.toByteArray());
                }
            } finally {
                activeConnection = null;
                connection.disconnect();
            }
        } catch (IOException | IllegalArgumentException ignored) {
            return false;
        }
    }

    private HttpsURLConnection openPublic(String url) throws IOException {
        HttpsURLConnection connection = (HttpsURLConnection) URI.create(url).toURL().openConnection();
        connection.setInstanceFollowRedirects(false);
        connection.setConnectTimeout(4_000);
        connection.setReadTimeout(4_000);
        activeConnection = connection;
        if (isStopped()) {
            activeConnection = null;
            connection.disconnect();
            throw new IOException("Widget refresh was cancelled");
        }
        return connection;
    }

    static String readBody(HttpsURLConnection connection) throws IOException {
        try (BufferedReader reader = new BufferedReader(new InputStreamReader(connection.getInputStream(), StandardCharsets.UTF_8))) {
            StringBuilder body = new StringBuilder();
            char[] buffer = new char[8192];
            int count;
            while ((count = reader.read(buffer)) != -1) {
                if (body.length() + count > 4 * 1024 * 1024) throw new IOException("Widget response exceeds size limit");
                body.append(buffer, 0, count);
            }
            return body.toString();
        }
    }

    private static JSONArray calendarItems(JSONObject response, String game) throws JSONException {
        JSONArray raw = response.getJSONObject("data").getJSONArray("items");
        JSONArray items = new JSONArray();
        long now = System.currentTimeMillis();
        for (int i = 0; i < raw.length(); i++) {
            JSONObject item = raw.getJSONObject(i);
            String category = item.getString("category");
            if (!game.equals(item.getString("game")) || (!"ACTIVITY".equals(category) && !"RECRUITMENT".equals(category))) continue;
            String title = item.getString("title").replaceAll("\\s+", " ").trim();
            if (title.isEmpty()) continue;
            long start = boundary(item, "start", false);
            long end = item.isNull("end_date") ? Long.MAX_VALUE : boundary(item, "end", true);
            if (end <= now || end < start) continue;
            JSONObject cached = new JSONObject().put("title", title).put("category", category).put("start", start).put("end", end);
            if ("RECRUITMENT".equals(category)) {
                cached.put("pool_type", item.optString("pool_type")).put("up_agent_names", item.optJSONArray("up_agent_names"));
            }
            items.put(cached);
        }
        return items;
    }

    private static long boundary(JSONObject item, String prefix, boolean end) throws JSONException {
        if (!item.isNull(prefix + "_at")) return Instant.parse(item.getString(prefix + "_at")).toEpochMilli();
        LocalDate date = LocalDate.parse(item.getString(prefix + "_date"));
        if (!item.isNull(prefix + "_time")) {
            ZoneId zone = item.isNull("time_zone") ? SERVER_ZONE : ZoneId.of(item.getString("time_zone"));
            return date.atTime(LocalTime.parse(item.getString(prefix + "_time"))).atZone(zone).toInstant().toEpochMilli();
        }
        // Date-only events use the calendar's Shanghai day, including the whole end date.
        return (end ? date.plusDays(1) : date).atStartOfDay(SERVER_ZONE).toInstant().toEpochMilli();
    }
}
