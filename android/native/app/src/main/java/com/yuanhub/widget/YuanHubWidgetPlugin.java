package com.yuanhub.widget;

import android.content.Context;
import android.content.SharedPreferences;
import com.getcapacitor.JSObject;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;
import com.yuanhub.widget.CalendarWidgetStore.Session;
import com.yuanhub.widget.CalendarWidgetStore.Tokens;
import java.net.URI;
import org.json.JSONException;
import org.json.JSONObject;

@CapacitorPlugin(name = "YuanHubWidget")
public class YuanHubWidgetPlugin extends Plugin {
    private static String apiBase(PluginCall call) {
        String base = call.getString("apiBase", "");
        URI uri = URI.create(base);
        if (!"https".equalsIgnoreCase(uri.getScheme()) || uri.getHost() == null || uri.getUserInfo() != null
            || uri.getQuery() != null || uri.getFragment() != null) throw new IllegalArgumentException();
        return base.replaceAll("/+$", "");
    }

    private static Tokens tokens(PluginCall call, String user) throws JSONException {
        return new Tokens(call.getString("accessToken", ""), call.getString("refreshToken", ""), user);
    }

    @PluginMethod
    public void setSession(PluginCall call) {
        Context context = getContext();
        String user = call.getString("userId", "");
        try {
            if (!CalendarWidgetStore.setSession(CalendarWidgetStore.data(context), tokens(call, user), user,
                apiBase(call), call.getString("accountId", ""))) {
                call.reject("无法保存小组件会话");
                return;
            }
        } catch (IllegalArgumentException | JSONException e) {
            call.reject("无效的小组件会话");
            return;
        }
        CalendarWidgetProvider.renderAll(context);
        CalendarWidgetWorker.enqueueNow(context);
        TodoWidgetProvider.renderAll(context);
        if (TodoWidgetProvider.hasLiveWidgets(context)) TodoWidgetWorker.schedule(context);
        TodoWidgetWorker.enqueueNow(context);
        ActivityTodoWidgetProvider.renderAll(context);
        if (ActivityTodoWidgetProvider.hasLiveWidgets(context)) ActivityTodoWidgetWorker.schedule(context);
        ActivityTodoWidgetWorker.enqueueNow(context);
        call.resolve();
    }

    @PluginMethod
    public void getSession(PluginCall call) {
        readSession(call, false);
    }

    @PluginMethod
    public void refreshSession(PluginCall call) {
        readSession(call, true);
    }

    private void readSession(PluginCall call, boolean refresh) {
        Context context = getContext();
        String user = call.getString("userId", "");
        SharedPreferences prefs = CalendarWidgetStore.data(context);
        try {
            String base = apiBase(call);
            Tokens caller = tokens(call, user);
            synchronized (CalendarWidgetStore.LOCK) {
                Session current = CalendarWidgetStore.session(prefs);
                if (CalendarWidgetStore.rejected(prefs, user, base, caller.sessionId)) {
                    resolve(call, 401, null, null);
                } else if (current == null || !current.matches(user, base, caller.sessionId)) {
                    resolve(call, 204, null, null);
                } else if (!refresh || current.newerThan(caller)) {
                    resolve(call, 200, current, null);
                } else if (!current.refreshToken.equals(caller.refresh)) {
                    resolve(call, 409, null, null);
                } else {
                    WidgetSessionRefresh.refresh(context, current).whenComplete((result, error) -> {
                        if (error != null) resolve(call, -1, null, null);
                        else resolve(call, result.status, result.session, result.userInfo);
                    });
                }
            }
        } catch (IllegalArgumentException | JSONException e) {
            call.reject("无效的小组件会话");
        }
    }

    private static void resolve(PluginCall call, int status, Session session, JSONObject userInfo) {
        JSObject reply = new JSObject();
        reply.put("status", status);
        if (session != null) {
            reply.put("token", session.accessToken);
            reply.put("refresh_token", session.refreshToken);
            if (userInfo != null) reply.put("user_info", userInfo);
        }
        call.resolve(reply);
    }

    @PluginMethod
    public void clearSession(PluginCall call) {
        Context context = getContext();
        boolean saved;
        synchronized (CalendarWidgetStore.LOCK) {
            saved = CalendarWidgetStore.clearSession(context);
            CalendarWidgetWorker.cancelRefresh(context);
            TodoWidgetWorker.cancelAll(context);
            ActivityTodoWidgetWorker.cancelAll(context);
            androidx.work.WorkManager.getInstance(context).cancelUniqueWork(WidgetWriteWorker.QUEUE);
            CalendarWidgetProvider.renderAll(context);
            TodoWidgetProvider.renderAll(context);
            ActivityTodoWidgetProvider.renderAll(context);
        }
        if (saved) call.resolve();
        else call.reject("无法清除小组件会话");
    }

    @PluginMethod
    public void refreshTodo(PluginCall call) {
        TodoWidgetWorker.enqueueNow(getContext());
        call.resolve();
    }

    @PluginMethod
    public void refreshActivityTodo(PluginCall call) {
        ActivityTodoWidgetWorker.enqueueNow(getContext());
        call.resolve();
    }
}
