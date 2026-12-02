package com.yuanhub.widget;

import android.app.PendingIntent;
import android.content.Context;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.StrikethroughSpan;
import android.util.DisplayMetrics;
import android.util.TypedValue;
import android.view.View;
import android.widget.RemoteViews;
import com.yuanhub.R;
import java.time.Instant;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.util.HashMap;
import java.util.Map;

final class WidgetActions {
    static final DateTimeFormatter TIME = DateTimeFormatter.ofPattern("HH:mm").withZone(TodoWidgetWorker.BEIJING);
    private static final DateTimeFormatter DATE_TIME = DateTimeFormatter.ofPattern("M/d HH:mm");
    private static final Map<Integer, DemoSave> DEMO_SAVES = new HashMap<>();

    private static final class DemoSave {
        final String target;

        DemoSave(String target) {
            this.target = target;
        }
    }

    static String demoSaving(int widgetId) {
        DemoSave save = DEMO_SAVES.get(widgetId);
        return save == null ? "" : save.target;
    }

    static void showDemoSaving(int widgetId, String target, Runnable render) {
        DemoSave save = new DemoSave(target);
        DEMO_SAVES.put(widgetId, save);
        render.run();
        new Handler(Looper.getMainLooper()).postDelayed(() -> {
            synchronized (CalendarWidgetStore.LOCK) {
                if (DEMO_SAVES.remove(widgetId, save)) render.run();
            }
        }, 1800);
    }

    static void banner(Context context, RemoteViews views, String feedback, boolean expired, boolean compact,
        long updated, long now, PendingIntent open) {
        boolean visible = expired ? !compact : !feedback.isEmpty();
        show(views, R.id.widget_action_banner, visible);
        if (!visible) return;
        show(views, R.id.widget_banner_cta, expired);
        show(views, R.id.widget_banner_lock, expired);
        String message = feedback;
        if (expired) {
            String dataTime = updated > 0 ? "数据停在 " + lastUpdated(updated, now) : "";
            message = context.getString(R.string.widget_relogin) + (dataTime.isEmpty() ? "" : " · " + dataTime);
        }
        views.setOnClickPendingIntent(R.id.widget_action_banner, open);
        boolean danger = expired || feedback.startsWith("网络不可用");
        background(views, R.id.widget_action_banner, danger ? R.drawable.widget_warning_banner : R.drawable.calendar_widget_upcoming);
        color(context, views, R.id.widget_banner_text, danger ? R.color.widget_urgent : R.color.widget_upcoming_text);
        views.setTextViewText(R.id.widget_banner_text, message);
    }

    static void loginButton(Context context, RemoteViews views, boolean visible, float width, PendingIntent open) {
        show(views, R.id.widget_login_button, visible);
        if (!visible) return;
        DisplayMetrics metrics = context.getResources().getDisplayMetrics();
        Paint text = new Paint();
        text.setTypeface(Typeface.DEFAULT_BOLD);
        text.setTextSize(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 12, metrics));
        String label = context.getString(R.string.widget_relogin);
        // The lock, gap and two horizontal insets take 36dp.
        if (text.measureText(label) > (width - 36) * metrics.density) {
            label = context.getString(R.string.widget_relogin_short);
        }
        views.setTextViewText(R.id.widget_login_label, label);
        views.setOnClickPendingIntent(R.id.widget_login_button, open);
    }

    private static String lastUpdated(long updated, long now) {
        ZonedDateTime time = Instant.ofEpochMilli(updated).atZone(TodoWidgetWorker.BEIJING);
        ZonedDateTime current = Instant.ofEpochMilli(now).atZone(TodoWidgetWorker.BEIJING);
        if (time.toLocalDate().equals(current.toLocalDate())) return "今天 " + TIME.format(time);
        if (time.toLocalDate().equals(current.toLocalDate().minusDays(1))) return "昨天 " + TIME.format(time);
        return DATE_TIME.format(time);
    }

    static void lock(RemoteViews views) {
        background(views, R.id.widget_control_text, R.drawable.widget_control_locked);
        show(views, R.id.widget_control_lock, true);
    }

    static CharSequence strikethrough(String name) {
        SpannableString text = new SpannableString(name);
        text.setSpan(new StrikethroughSpan(), 0, text.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        return text;
    }

    static void color(Context context, RemoteViews views, int id, int color) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) views.setColor(id, "setTextColor", color);
        else views.setTextColor(id, context.getColor(color));
    }

    static void background(RemoteViews views, int id, int drawable) {
        views.setInt(id, "setBackgroundResource", drawable);
    }

    static void show(RemoteViews views, int id, boolean visible) {
        views.setViewVisibility(id, visible ? View.VISIBLE : View.GONE);
    }

    private WidgetActions() {}
}
