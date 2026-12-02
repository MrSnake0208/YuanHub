package com.yuanhub.widget;

import android.app.PendingIntent;
import android.content.Context;
import android.os.Build;
import android.util.TypedValue;
import android.view.View;
import android.widget.RemoteViews;
import com.yuanhub.R;
import java.time.Instant;
import java.time.format.DateTimeFormatter;

final class TodoWidgetViews {
    enum State { SIGN_IN, SYNC, EXPIRED, NO_PLAN, UNCREATED, FORBIDDEN }

    private static final DateTimeFormatter SHORT_DATE = DateTimeFormatter.ofPattern("M/d");
    private static final DateTimeFormatter DATE = DateTimeFormatter.ofPattern("M月d日");
    private static final DateTimeFormatter TIME = DateTimeFormatter.ofPattern("HH:mm").withZone(TodoWidgetWorker.BEIJING);
    private final Context context;
    private final TodoWidgetData data;
    private final State state;
    private final PendingIntent openToday;
    private final int widgetId;
    private final String revision;
    private final String feedback;

    TodoWidgetViews(Context context, TodoWidgetData data, State state, PendingIntent openToday, int widgetId,
        String revision, String feedback) {
        this.context = context;
        this.data = data;
        this.state = state;
        this.openToday = openToday;
        this.widgetId = widgetId;
        this.revision = revision;
        this.feedback = feedback;
    }

    RemoteViews render(float width, float height) {
        boolean compact = width < 250;
        boolean tall = !compact && height >= 175 && height >= width * 0.66f;
        boolean expired = state == State.EXPIRED;
        if (!expired && data == null) return state(state, compact, height);
        if (!expired && data.plan.isEmpty()) return state(State.NO_PLAN, compact, height);
        if (!expired && data.tasks.isEmpty()) return state(State.UNCREATED, compact, height);
        if (!expired && data.tasks.size() == data.completed && !data.retainRows && feedback.isEmpty()) return complete(compact, width);

        int layout = compact ? R.layout.todo_widget_compact : tall ? R.layout.todo_widget_tall : R.layout.todo_widget;
        RemoteViews views = views(layout);
        if (compact) {
            visible(views, R.id.widget_game, !expired);
            visible(views, R.id.widget_title, !expired);
            visible(views, R.id.todo_compact_expired_title, expired && width >= 140);
            visible(views, R.id.widget_expired_badge, expired);
            WidgetActions.loginButton(context, views, expired, width - 20, openToday);
        } else if (expired) {
            badge(views, context.getText(R.string.widget_session_expired), R.drawable.calendar_widget_urgent, R.color.widget_urgent_badge_text);
        }
        String bannerText = feedback;
        if (bannerText.isEmpty() && !expired && !compact && data != null && wideRowLimit(tall, height - 32) == wideRowLimit(tall, height)
            && data.tasks.stream().anyMatch(task -> task.saving)) bannerText = WidgetWriteState.SAVING;
        WidgetActions.banner(context, views, bannerText, expired, compact, data == null ? 0 : data.updated,
            System.currentTimeMillis(), openToday);
        boolean showTasks = data != null && !data.tasks.isEmpty();
        if (compact && expired && !showTasks) {
            views.setViewVisibility(R.id.todo_summary_card, View.INVISIBLE);
        } else {
            visible(views, compact || tall ? R.id.todo_summary_card : R.id.todo_main, showTasks);
        }
        views.removeAllViews(R.id.todo_rows);
        if (!showTasks) return views;
        if (!compact && !expired) {
            String date = (tall ? DATE : SHORT_DATE).format(data.date);
            views.setTextViewText(R.id.widget_meta, date + (tall ? " · " : " ") + updateTime());
            background(views, R.id.widget_meta, 0);
            color(views, R.id.widget_meta, R.color.widget_subtle);
            views.setViewPadding(R.id.widget_meta, 0, 0, 0, 0);
        }

        int remaining = data.tasks.size() - data.completed;
        views.setTextViewText(R.id.todo_remaining, context.getString(
            compact ? R.string.todo_widget_remaining_compact :
                tall ? R.string.todo_widget_remaining_tall : R.string.todo_widget_remaining_count, remaining));
        int staminaLabel = compact && width < 150 ? R.string.todo_widget_stamina_short : R.string.todo_widget_stamina;
        views.setTextViewText(R.id.todo_stamina, context.getString(staminaLabel, data.remainingStamina));
        if (!compact) {
            views.setTextViewText(R.id.todo_plan, data.plan);
            if (tall) {
                visible(views, R.id.todo_remaining, width >= 295);
                views.setTextViewText(R.id.todo_ratio, ratio());
            } else {
                visible(views, R.id.todo_plan, height >= 145);
                visible(views, R.id.todo_remaining, height >= 132);
            }
        }
        if (!tall) {
            views.setTextViewText(R.id.todo_completed, Integer.toString(data.completed));
            views.setTextViewText(R.id.todo_total, "/" + data.tasks.size());
        }
        visible(views, R.id.todo_progress, !expired);
        visible(views, R.id.todo_muted_progress, expired);
        views.setProgressBar(expired ? R.id.todo_muted_progress : R.id.todo_progress, data.tasks.size(), data.completed, false);

        boolean banner = expired || !bannerText.isEmpty();
        background(views, R.id.todo_summary_card, expired ? R.drawable.calendar_widget_card : R.drawable.calendar_widget_hero);
        int subdued = compact ? R.color.widget_subtle : R.color.widget_muted;
        color(views, R.id.todo_stamina, expired ? subdued : R.color.widget_urgent);
        if (!tall) color(views, R.id.todo_completed, expired ? subdued : R.color.widget_title);
        if (compact) color(views, R.id.todo_remaining, expired ? subdued : R.color.widget_muted);
        int limit = compact ? (height >= (banner ? 158 : 135) ? 1 : 0) : wideRowLimit(tall, height - (banner ? 32 : 0));
        for (int i = 0; i < Math.min(limit, data.tasks.size()); i++) {
            views.addView(R.id.todo_rows, row(data.tasks.get(i), compact, expired, i));
        }
        return views;
    }

    private int wideRowLimit(boolean tall, float height) {
        float slot = (context.getResources().getDimension(R.dimen.todo_widget_row_height)
            + context.getResources().getDimension(R.dimen.todo_widget_row_gap))
            / context.getResources().getDisplayMetrics().density;
        // The two-column list offsets its first top margin. The tall layout also needs the banner.
        float available = height - (tall ? 100 : 43);
        return Math.min(tall ? 5 : 3, Math.max(0, (int) (available / slot)));
    }

    private RemoteViews row(TodoWidgetData.Task task, boolean compact, boolean expired, int position) {
        RemoteViews views = new RemoteViews(context.getPackageName(),
            compact ? R.layout.todo_widget_row_compact : R.layout.todo_widget_row);
        String title = task.name + " · " + task.stage + (task.reserve ? " · 储备" : "");
        boolean done = task.done();
        views.setTextViewText(R.id.todo_name, done ? WidgetActions.strikethrough(compact ? task.name : title) : compact ? task.name : title);
        if (done) {
            background(views, R.id.todo_row, R.drawable.todo_widget_done_row);
            background(views, R.id.todo_bar, R.drawable.todo_widget_done_bar);
            color(views, R.id.todo_name, R.color.widget_muted);
        } else if (task.reserve) {
            background(views, R.id.todo_bar, R.drawable.todo_widget_reserve_bar);
        }
        if (expired) {
            background(views, R.id.todo_row, R.drawable.calendar_widget_card);
            background(views, R.id.todo_bar, R.drawable.widget_muted_bar);
            color(views, R.id.todo_name, R.color.widget_muted);
        }
        if (compact) {
            if (expired) {
                color(views, R.id.todo_name, R.color.widget_subtle);
                color(views, R.id.todo_count, R.color.widget_subtle);
                visible(views, R.id.widget_control_lock, true);
            }
            views.setTextViewText(R.id.todo_count, context.getString(R.string.todo_widget_next, task.remaining));
            return views;
        }

        views.setOnClickPendingIntent(R.id.todo_row, openToday);
        views.setTextViewText(R.id.todo_count, "已完成 " + task.completed + "/" + task.count
            + (done ? "" : " · " + (task.remaining * task.cost) + "体"));
        if (expired || revision.isEmpty() || task.id.isEmpty() || data.version == 0) {
            if (expired || !done) WidgetActions.lock(views);
            else showDone(views);
            views.setOnClickPendingIntent(R.id.widget_control, openToday);
            views.setContentDescription(R.id.widget_control, expired ? "登录已失效，打开 App" : "打开 App");
        } else if (done && !task.saving) {
            showDone(views);
            views.setContentDescription(R.id.todo_row, title + "，已完成");
        } else {
            views.setTextViewText(R.id.widget_control_text, task.saving ? "…" : "+1");
            background(views, R.id.widget_control_text, task.saving ? R.drawable.calendar_widget_card : R.drawable.calendar_widget_seal);
            color(views, R.id.widget_control_text, task.saving ? R.color.widget_muted : R.color.widget_seal_text);
            if (!done) {
                views.setOnClickPendingIntent(R.id.widget_control, WidgetWriteReceiver.button(context,
                    WidgetWriteState.Kind.TODAY, widgetId, position, task.reserve ? "reserve" : "", task.id, revision));
            }
            views.setContentDescription(R.id.widget_control, title + (task.saving ? "，保存中" : "，计次加一"));
        }
        return views;
    }

    private void showDone(RemoteViews views) {
        background(views, R.id.widget_control_text, R.drawable.todo_widget_done_badge);
        color(views, R.id.widget_control_text, R.color.todo_done_text);
        views.setTextViewText(R.id.widget_control_text, "✓");
    }

    private RemoteViews state(State state, boolean compact, float height) {
        RemoteViews views = views(compact ? R.layout.calendar_widget_state_compact : R.layout.todo_widget_preview);
        int title = R.string.widget_open_to_update;
        int tag = R.string.widget_sync_tag;
        int cta = R.string.todo_widget_sync;
        CharSequence description = context.getText(R.string.todo_widget_sync_desc);
        boolean warm = false;
        boolean lock = false;
        switch (state) {
            case SIGN_IN:
                lock = true;
                warm = true;
                title = R.string.todo_widget_sign_in;
                tag = R.string.widget_sign_in_tag;
                cta = R.string.todo_widget_login;
                description = context.getText(R.string.todo_widget_sign_in_desc);
                break;
            case NO_PLAN:
                warm = true;
                title = R.string.todo_widget_no_plan;
                tag = R.string.todo_widget_no_plan_tag;
                cta = R.string.todo_widget_plan;
                description = context.getText(R.string.todo_widget_no_plan_desc);
                break;
            case UNCREATED:
                warm = true;
                title = R.string.todo_widget_uncreated;
                tag = R.string.todo_widget_uncreated_tag;
                cta = R.string.todo_widget_create;
                description = context.getString(R.string.todo_widget_uncreated_desc, data.plan);
                break;
            case EXPIRED:
                description = context.getText(R.string.todo_widget_expired_desc);
                break;
            case FORBIDDEN:
                lock = true;
                warm = true;
                title = R.string.widget_beta_required;
                tag = R.string.widget_beta_tag;
                cta = R.string.widget_open_app;
                description = context.getText(R.string.widget_beta_desc);
                break;
            default:
                break;
        }
        if (compact) {
            views.setTextViewText(R.id.widget_meta, context.getText(R.string.todo_widget_title));
            color(views, R.id.widget_meta, R.color.widget_title);
        } else {
            badge(views, context.getText(tag), warm ? R.drawable.calendar_widget_pool : R.drawable.calendar_widget_upcoming,
                warm ? R.color.widget_pool_text : R.color.widget_upcoming_text);
        }
        int icon = lock ? R.drawable.calendar_widget_icon_lock
            : warm ? R.drawable.todo_widget_icon_calendar : R.drawable.calendar_widget_icon_sync;
        views.setImageViewResource(R.id.widget_state_icon, icon);
        background(views, R.id.widget_state_icon, warm ? R.drawable.calendar_widget_emblem_lock : R.drawable.calendar_widget_emblem_sync);
        visible(views, R.id.widget_state_icon, !compact || height >= 150);
        views.setTextViewText(R.id.widget_state_title, context.getText(title));
        views.setTextViewText(R.id.widget_state_desc, description);
        visible(views, R.id.widget_state_desc, !compact && height >= 125);
        views.setTextViewText(R.id.widget_state_cta, context.getText(cta));
        background(views, R.id.widget_state_cta, warm ? R.drawable.calendar_widget_cta_tea : R.drawable.calendar_widget_cta_sync);
        return views;
    }

    private RemoteViews complete(boolean compact, float width) {
        RemoteViews views = views(R.layout.todo_widget_complete);
        badge(views, compact ? ratio() : context.getString(R.string.todo_widget_done_count, ratio()),
            R.drawable.todo_widget_done_badge, R.color.todo_done_text);
        visible(views, R.id.widget_meta, !compact || width >= 160);
        visible(views, R.id.todo_done_icon, !compact);
        if (compact) views.setTextViewTextSize(R.id.widget_state_title, TypedValue.COMPLEX_UNIT_SP, 12);
        views.setTextViewText(R.id.widget_state_desc, compact ? context.getString(R.string.todo_widget_complete_short, data.stamina)
            : context.getString(R.string.todo_widget_complete_meta, data.plan, data.tasks.size(), data.stamina));
        views.setTextViewText(R.id.todo_reset, compact ? context.getText(R.string.todo_widget_reset_short)
            : context.getString(R.string.todo_widget_reset, DATE.format(data.date)));
        visible(views, R.id.todo_update, !compact && width >= 285);
        views.setTextViewText(R.id.todo_update, "更新 " + updateTime());
        views.setProgressBar(R.id.todo_progress, 1, 1, false);
        return views;
    }

    private RemoteViews views(int layout) {
        RemoteViews views = new RemoteViews(context.getPackageName(), layout);
        views.setOnClickPendingIntent(android.R.id.background, openToday);
        boolean preview = data != null && !data.previewLabel.isEmpty();
        views.setTextViewText(R.id.widget_game, context.getText(preview ? R.string.widget_daihao : R.string.app_name));
        if (preview && layout != R.layout.todo_widget_compact && layout != R.layout.calendar_widget_state_compact) {
            views.setTextViewText(R.id.widget_summary, data.previewLabel);
        }
        return views;
    }

    private String ratio() {
        return data.completed + "/" + data.tasks.size();
    }

    private String updateTime() {
        return TIME.format(Instant.ofEpochMilli(data.updated));
    }

    private void badge(RemoteViews views, CharSequence text, int background, int color) {
        views.setTextViewText(R.id.widget_meta, text);
        background(views, R.id.widget_meta, background);
        color(views, R.id.widget_meta, color);
        int inset = dp(6);
        views.setViewPadding(R.id.widget_meta, inset, dp(2), inset, dp(2));
    }

    private int dp(int value) {
        return Math.round(value * context.getResources().getDisplayMetrics().density);
    }

    private void color(RemoteViews views, int id, int color) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) views.setColor(id, "setTextColor", color);
        else views.setTextColor(id, context.getColor(color));
    }

    private static void background(RemoteViews views, int id, int drawable) {
        views.setInt(id, "setBackgroundResource", drawable);
    }

    private static void visible(RemoteViews views, int id, boolean shown) {
        views.setViewVisibility(id, shown ? View.VISIBLE : View.GONE);
    }
}
