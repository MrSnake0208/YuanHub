package com.yuanhub.widget;

import android.content.Context;
import android.content.SharedPreferences;
import android.util.Base64;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import org.json.JSONException;
import org.json.JSONObject;

@CapacitorPlugin(name = "YuanHubWidget")
public class YuanHubWidgetPlugin extends Plugin {
    @PluginMethod
    public void setSession(PluginCall call) {
        String token = call.getString("accessToken", "");
        String userId = call.getString("userId", "");
        String accountId = call.getString("accountId", "");
        String base = call.getString("apiBase", "");
        long expiresAt;
        try {
            URI uri = URI.create(base);
            if (!"https".equalsIgnoreCase(uri.getScheme()) || uri.getHost() == null || uri.getUserInfo() != null
                || uri.getQuery() != null || uri.getFragment() != null) {
                throw new IllegalArgumentException();
            }
            String[] parts = token.split("\\.", -1);
            if (parts.length != 3) throw new IllegalArgumentException();
            JSONObject claims = new JSONObject(new String(Base64.decode(parts[1], Base64.URL_SAFE), StandardCharsets.UTF_8));
            // YuanHub access tokens carry a millisecond expiry. The API verifies the signature.
            expiresAt = claims.getLong("exp");
            if (expiresAt <= 0 || userId.isEmpty() || !userId.equals(claims.getString("sub")) || !"auth".equals(claims.getString("typ"))) {
                throw new IllegalArgumentException();
            }
        } catch (IllegalArgumentException | JSONException e) {
            call.reject("无效的小组件会话");
            return;
        }

        Context context = getContext();
        synchronized (CalendarWidgetStore.LOCK) {
            SharedPreferences prefs = CalendarWidgetStore.data(context);
            boolean renewed = !token.equals(prefs.getString("access_token", ""));
            if (!CalendarWidgetStore.setSession(context, token, userId, base.replaceAll("/+$", ""), expiresAt)
                || !TodoWidgetWorker.setAccount(prefs, accountId, renewed)) {
                call.reject("无法保存小组件会话");
                return;
            }
        }
        CalendarWidgetProvider.renderAll(context);
        CalendarWidgetWorker.enqueueNow(context);
        TodoWidgetProvider.renderAll(context);
        TodoWidgetWorker.enqueueNow(context);
        call.resolve();
    }

    @PluginMethod
    public void clearSession(PluginCall call) {
        Context context = getContext();
        boolean saved = CalendarWidgetStore.clearSession(context);
        CalendarWidgetProvider.renderAll(context);
        CalendarWidgetWorker.cancelRefresh(context);
        TodoWidgetProvider.renderAll(context);
        TodoWidgetWorker.cancelRefresh(context);
        if (saved) call.resolve();
        else call.reject("无法清除小组件会话");
    }

    @PluginMethod
    public void refreshTodo(PluginCall call) {
        TodoWidgetWorker.enqueueNow(getContext());
        call.resolve();
    }
}
