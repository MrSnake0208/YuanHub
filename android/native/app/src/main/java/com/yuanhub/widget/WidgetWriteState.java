package com.yuanhub.widget;

import android.content.SharedPreferences;
import java.util.Iterator;
import java.util.UUID;
import org.json.JSONException;
import org.json.JSONObject;

final class WidgetWriteState {
    static final String SAVING = "保存中…";
    static final String CONFLICT = "已在其他设备更新，已刷新到最新";

    enum Kind {
        TODAY(TodoWidgetWorker.CACHE, TodoWidgetWorker.STATUS, "记次"),
        ACTIVITY("activity_todo_cache", "activity_todo_status", "勾选");

        final String cache;
        final String status;
        final String revision;
        final String fence;
        final String pending;
        final String banner;
        final String failure;

        Kind(String cache, String status, String action) {
            this.cache = cache;
            this.status = status;
            revision = cache + "_revision";
            fence = cache + "_fence";
            pending = cache + "_pending";
            banner = cache + "_banner";
            failure = "网络不可用，刚才的" + action + "没有保存";
        }
    }

    static final class Scope {
        final String account;
        final String context;
        final String base;

        private Scope(String account, String context, String base) {
            this.account = account;
            this.context = context;
            this.base = base;
        }

        static Scope read(SharedPreferences prefs) {
            String account = prefs.getString(TodoWidgetWorker.ACCOUNT, "");
            String context = prefs.getString(TodoWidgetWorker.CONTEXT, "");
            CalendarWidgetStore.Session session = CalendarWidgetStore.session(prefs);
            return account.isEmpty() || context.isEmpty() || session == null
                ? null : new Scope(account, context, session.apiBase);
        }

        CalendarWidgetStore.Session session(SharedPreferences prefs) {
            // The account context changes on account switch, sign-out, or replacement login.
            return context.equals(prefs.getString(TodoWidgetWorker.CONTEXT, ""))
                ? CalendarWidgetStore.session(prefs) : null;
        }
    }

    static JSONObject json(SharedPreferences prefs, String key) {
        try {
            return new JSONObject(prefs.getString(key, "{}"));
        } catch (JSONException ignored) {
            return new JSONObject();
        }
    }

    static int pending(JSONObject pending, String group, String entry) {
        int count = 0;
        Iterator<String> keys = pending.keys();
        while (keys.hasNext()) {
            JSONObject operation = pending.optJSONObject(keys.next());
            if (operation != null && group.equals(operation.optString("group"))
                && entry.equals(operation.optString("entry"))) count++;
        }
        return count;
    }

    static void invalidate(SharedPreferences.Editor editor, Kind kind) {
        editor.remove(kind.pending).remove(kind.revision).putString(kind.fence, UUID.randomUUID().toString());
    }

    static void clearAccount(SharedPreferences.Editor editor) {
        for (Kind kind : Kind.values()) {
            invalidate(editor, kind);
            editor.remove(kind.cache).remove(kind.status).remove(kind.banner);
        }
    }

    static String beginRead(SharedPreferences prefs, Kind kind) {
        return json(prefs, kind.pending).length() == 0 ? prefs.getString(kind.fence, "") : null;
    }

    static boolean saveRead(SharedPreferences prefs, Scope scope, Kind kind, String fence,
        JSONObject snapshot, int status, String banner, boolean clearCache) {
        synchronized (CalendarWidgetStore.LOCK) {
            if (scope.session(prefs) == null || !fence.equals(prefs.getString(kind.fence, ""))) return false;
            SharedPreferences.Editor editor = prefs.edit();
            if (status != 401) editor.putInt(kind.status, status);
            if (snapshot != null && status == 200) {
                editor.putString(kind.cache, snapshot.toString())
                    .putString(kind.revision, UUID.randomUUID().toString())
                    .putString(kind.fence, UUID.randomUUID().toString())
                    .putString(kind.banner, banner);
            } else if (clearCache) {
                editor.remove(kind.cache).remove(kind.banner);
                invalidate(editor, kind);
            } else if (!banner.isEmpty()) {
                editor.putString(kind.banner, "待办已在其他设备更新，请打开 App 查看");
            }
            editor.apply();
            return true;
        }
    }

    private WidgetWriteState() {}
}
