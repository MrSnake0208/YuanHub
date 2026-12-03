package com.yuanhub;

import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.net.Uri;
import android.os.Bundle;
import com.getcapacitor.BridgeActivity;
import com.getcapacitor.CapConfig;
import com.yuanhub.widget.ActivityTodoWidgetProvider;
import com.yuanhub.widget.CalendarWidgetProvider;
import com.yuanhub.widget.TodoWidgetProvider;
import com.yuanhub.widget.YuanHubWidgetPlugin;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneId;
import org.json.JSONException;
import org.json.JSONObject;

public class MainActivity extends BridgeActivity {
    private boolean creatingBridge;

    @Override
    public void onCreate(Bundle savedInstanceState) {
        registerPlugin(YuanHubWidgetPlugin.class);
        config = widgetSafeConfig(widgetPath(getIntent()));
        creatingBridge = true;
        super.onCreate(savedInstanceState);
        creatingBridge = false;
    }

    @Override
    public void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        String path = widgetPath(intent);
        if (!creatingBridge && bridge != null && path != null) {
            bridge.getWebView().loadUrl(bridge.getLocalUrl() + path);
        }
    }

    private String widgetPath(Intent intent) {
        if (intent == null) return null;
        if (TodoWidgetProvider.OPEN_TODAY.equals(intent.getAction())) return "/today";
        if (ActivityTodoWidgetProvider.OPEN_REDEEM_CODES.equals(intent.getAction())) return "/today#today-redeem-codes";
        if (ActivityTodoWidgetProvider.OPEN_LOGIN.equals(intent.getAction())) return "/login";
        if (ActivityTodoWidgetProvider.OPEN_BETA.equals(intent.getAction())) return "/beta";
        if (ActivityTodoWidgetProvider.OPEN_ACTIVITY.equals(intent.getAction())) return activityTodoPath(intent);
        if (!CalendarWidgetProvider.OPEN_CALENDAR.equals(intent.getAction())) return null;
        String game = intent.getStringExtra(CalendarWidgetProvider.EXTRA_GAME);
        return new Uri.Builder().path("/calendar")
            .appendQueryParameter("game", "如鸢".equals(game) ? "如鸢" : "代号鸢")
            .build().toString();
    }

    private static String activityTodoPath(Intent intent) {
        Uri.Builder path = new Uri.Builder().path("/calendar");
        String task = intent.getStringExtra(ActivityTodoWidgetProvider.TASK);
        if ("todo".equals(task) || "all".equals(task)) path.appendQueryParameter("scope", "mine").appendQueryParameter("task", task);
        String game = intent.getStringExtra(ActivityTodoWidgetProvider.GAME);
        if ("如鸢".equals(game) || "代号鸢".equals(game)) path.appendQueryParameter("game", game);
        String event = intent.getStringExtra(ActivityTodoWidgetProvider.EVENT);
        if (event != null && !event.isEmpty() && event.length() <= 256) {
            String date = Instant.now().atZone(ZoneId.of("Asia/Shanghai")).toLocalDate().toString();
            String start = intent.getStringExtra(ActivityTodoWidgetProvider.START);
            if (start != null && start.matches("[0-9]{4}-[0-9]{2}-[0-9]{2}")) {
                try {
                    String valid = LocalDate.parse(start).toString();
                    if (valid.compareTo(date) > 0) date = valid;
                } catch (java.time.DateTimeException ignored) {
                    // Use today if the optional start date cannot be read.
                }
            }
            path.appendQueryParameter("view", "month").appendQueryParameter("date", date).appendQueryParameter("event", event);
        }
        return path.build().toString();
    }

    @SuppressWarnings("deprecation")
    private CapConfig widgetSafeConfig(String startPath) {
        try (BufferedReader reader = new BufferedReader(new InputStreamReader(
            getAssets().open("capacitor.config.json"), StandardCharsets.UTF_8))) {
            StringBuilder source = new StringBuilder();
            String line;
            while ((line = reader.readLine()) != null) source.append(line);
            JSONObject options = new JSONObject(source.toString());
            JSONObject android = options.optJSONObject("android");
            if (android == null) {
                android = new JSONObject();
                options.put("android", android);
            }
            // Capacitor otherwise logs the complete plugin arguments in debug builds.
            android.put("loggingBehavior", "none");
            if (!android.has("webContentsDebuggingEnabled")) {
                android.put("webContentsDebuggingEnabled", (getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0);
            }
            if (startPath != null) {
                JSONObject server = options.optJSONObject("server");
                if (server == null) {
                    server = new JSONObject();
                    options.put("server", server);
                }
                server.put("appStartPath", startPath);
            }
            return new CapConfig(getAssets(), options);
        } catch (IOException | JSONException e) {
            return new CapConfig.Builder(this).setLoggingEnabled(false).setStartPath(startPath).create();
        }
    }
}
