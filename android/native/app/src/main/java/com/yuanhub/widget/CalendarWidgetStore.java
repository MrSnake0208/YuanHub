package com.yuanhub.widget;

import android.content.Context;
import android.content.SharedPreferences;
import java.util.UUID;
import org.json.JSONArray;

final class CalendarWidgetStore {
    static final String DAIHAO = "代号鸢";
    static final String RUYUAN = "如鸢";
    static final String DEMO = "debug-demo";
    static final String DEMO_TWO = "debug-demo-two";
    static final String DEMO_THREE = "debug-demo-three";
    static final int UNAUTHORIZED = 401;
    static final int FORBIDDEN = 403;
    static final int NETWORK_ERROR = -1;
    static final Object LOCK = new Object();

    static final class Session {
        final String accessToken;
        final String apiBase;
        final String revision;
        final long expiresAt;

        Session(SharedPreferences prefs) {
            accessToken = prefs.getString("access_token", "");
            apiBase = prefs.getString("api_base", "");
            revision = prefs.getString("revision", "");
            expiresAt = prefs.getLong("expires_at", 0);
        }
    }

    static SharedPreferences data(Context context) {
        return context.getSharedPreferences("calendar_widget_data", Context.MODE_PRIVATE);
    }

    static int demoPoolCount(String selected) {
        if (DEMO_THREE.equals(selected)) return 3;
        if (DEMO_TWO.equals(selected)) return 2;
        return DEMO.equals(selected) ? 1 : 0;
    }

    static SharedPreferences options(Context context) {
        return context.getSharedPreferences("calendar_widget_options", Context.MODE_PRIVATE);
    }

    static Session session(SharedPreferences prefs) {
        return prefs.contains("access_token") ? new Session(prefs) : null;
    }

    static boolean setSession(Context context, String token, String userId, String apiBase, long expiresAt) {
        synchronized (LOCK) {
            SharedPreferences prefs = data(context);
            SharedPreferences.Editor editor = prefs.edit();
            if (!userId.equals(prefs.getString("user_id", "")) || !apiBase.equals(prefs.getString("api_base", ""))) {
                editor.clear();
            } else if (token.equals(prefs.getString("access_token", ""))) {
                return true;
            }
            if (prefs.getInt("access_status", 0) == UNAUTHORIZED) editor.remove("access_status");
            return editor.putString("access_token", token)
                .putString("user_id", userId)
                .putString("api_base", apiBase)
                .putLong("expires_at", expiresAt)
                .putString("revision", UUID.randomUUID().toString())
                .commit();
        }
    }

    static boolean clearSession(Context context) {
        synchronized (LOCK) {
            return data(context).edit().clear().commit();
        }
    }

    static void saveResult(SharedPreferences prefs, String game, int status, JSONArray items) {
        SharedPreferences.Editor editor = prefs.edit();
        if (status == UNAUTHORIZED || status == FORBIDDEN) {
            editor.putInt("access_status", status);
        } else if (items != null) {
            editor.remove("access_status")
                .putString("items_" + game, items.toString())
                .putLong("updated_" + game, System.currentTimeMillis())
                .remove("status_" + game);
        } else {
            editor.putInt("status_" + game, status);
        }
        editor.apply();
    }

    private CalendarWidgetStore() {}
}
