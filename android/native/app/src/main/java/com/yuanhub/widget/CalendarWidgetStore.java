package com.yuanhub.widget;

import android.content.Context;
import android.content.SharedPreferences;
import android.util.Base64;
import java.nio.charset.StandardCharsets;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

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
        final String refreshToken;
        final String userId;
        final String sessionId;
        final String apiBase;
        final String revision;
        final long refreshIssued;
        final long accessIssued;
        final long accessExpiresAt;
        // Display lifetime: renewable sessions require sign-in only after the server rejects refresh.
        final long expiresAt;

        Session(SharedPreferences prefs) {
            accessToken = prefs.getString("access_token", "");
            refreshToken = prefs.getString("refresh_token", "");
            userId = prefs.getString("user_id", "");
            sessionId = prefs.getString("session_id", "");
            apiBase = prefs.getString("api_base", "");
            revision = prefs.getString("revision", "");
            refreshIssued = prefs.getLong("refresh_issued", 0);
            accessIssued = prefs.getLong("access_issued", 0);
            accessExpiresAt = prefs.getLong("expires_at", 0);
            expiresAt = refreshToken.isEmpty() ? accessExpiresAt : Long.MAX_VALUE;
        }

        boolean matches(String user, String base, String id) {
            return userId.equals(user) && apiBase.equals(base) && sessionId.equals(id);
        }

        boolean newerThan(Tokens tokens) {
            return refreshIssued > tokens.refreshIssued
                || refreshIssued == tokens.refreshIssued && accessIssued > tokens.accessIssued;
        }
    }

    static final class Tokens {
        final String access;
        final String refresh;
        final String sessionId;
        final long refreshIssued;
        final long accessIssued;
        final long expiresAt;

        Tokens(String access, String refresh, String user) throws JSONException {
            this.access = access;
            this.refresh = refresh;
            JSONObject a = claims(access), r = claims(refresh);
            refreshIssued = r.getLong("iat");
            accessIssued = a.getLong("iat");
            expiresAt = a.getLong("exp");
            String id = r.optString("jti", "");
            if (user.isEmpty() || !user.equals(a.getString("sub")) || !user.equals(r.getString("sub"))
                || !"auth".equals(a.getString("typ")) || !"refresh".equals(r.getString("typ"))
                || !id.equals(a.optString("jti", "")) || expiresAt <= 0
                || a.has("refresh_iat") && a.getLong("refresh_iat") != refreshIssued) {
                throw new IllegalArgumentException();
            }
            sessionId = id.isEmpty() ? "legacy-refresh:" + user + ":" + refreshIssued : id;
        }

        private static JSONObject claims(String token) throws JSONException {
            String[] parts = token.split("\\.", -1);
            if (parts.length != 3) throw new IllegalArgumentException();
            return new JSONObject(new String(Base64.decode(parts[1], Base64.URL_SAFE), StandardCharsets.UTF_8));
        }

        SharedPreferences.Editor write(SharedPreferences.Editor editor) {
            return editor.putString("access_token", access).putString("refresh_token", refresh)
                .putString("session_id", sessionId).putLong("access_issued", accessIssued)
                .putLong("refresh_issued", refreshIssued).putLong("expires_at", expiresAt);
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

    // Pre-upgrade revisions were UUIDs. Keep the string key so in-flight workers compare safely.
    static String nextRevision(SharedPreferences prefs) {
        try {
            return Long.toString(Long.parseLong(prefs.getString("revision", "0")) + 1);
        } catch (NumberFormatException ignored) {
            return "1";
        }
    }

    static boolean rejected(SharedPreferences prefs, String user, String base, String id) {
        return id.equals(prefs.getString("rejected_session", null))
            && user.equals(prefs.getString("user_id", null)) && base.equals(prefs.getString("api_base", null));
    }

    static boolean setSession(SharedPreferences prefs, Tokens tokens, String user, String base, String account) {
        synchronized (LOCK) {
            if (rejected(prefs, user, base, tokens.sessionId)) return false;
            Session old = session(prefs);
            boolean same = old != null && old.matches(user, base, tokens.sessionId);
            boolean upgrade = old != null && old.matches(user, base, "") && old.refreshToken.isEmpty();
            SharedPreferences.Editor editor = prefs.edit();
            boolean replace = !same && !upgrade;
            if (replace) editor.clear();
            boolean renewed = !same || !old.newerThan(tokens)
                && (!old.accessToken.equals(tokens.access) || !old.refreshToken.equals(tokens.refresh));
            if (renewed) {
                tokens.write(editor).putString("user_id", user).putString("api_base", base)
                    .putString("revision", nextRevision(prefs));
                if (prefs.getInt("access_status", 0) == UNAUTHORIZED) editor.remove("access_status");
            }
            TodoWidgetWorker.setAccount(prefs, editor, account, replace, renewed);
            return editor.commit();
        }
    }

    static boolean clearSession(Context context) {
        synchronized (LOCK) {
            SharedPreferences prefs = data(context);
            return prefs.edit().clear().putString("revision", nextRevision(prefs)).commit();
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
