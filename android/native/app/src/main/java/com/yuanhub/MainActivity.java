package com.yuanhub;

import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.net.Uri;
import android.os.Bundle;
import com.getcapacitor.BridgeActivity;
import com.getcapacitor.CapConfig;
import com.yuanhub.widget.CalendarWidgetProvider;
import com.yuanhub.widget.TodoWidgetProvider;
import com.yuanhub.widget.YuanHubWidgetPlugin;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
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
        if (!CalendarWidgetProvider.OPEN_CALENDAR.equals(intent.getAction())) return null;
        String game = intent.getStringExtra(CalendarWidgetProvider.EXTRA_GAME);
        return new Uri.Builder().path("/calendar")
            .appendQueryParameter("game", "如鸢".equals(game) ? "如鸢" : "代号鸢")
            .build().toString();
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
