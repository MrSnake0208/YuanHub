package com.yuanhub.widget;

import android.app.PendingIntent;
import android.content.Context;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.os.Build;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.StrikethroughSpan;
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

    TodoWidgetViews(Context context, TodoWidgetData data, State state, PendingIntent openToday) {
        this.context = context;
        this.data = data;
        this.state = state;
        this.openToday = openToday;
    }

    RemoteViews render(float width, float height) {
        boolean compact = width < 250;
        boolean tall = !compact && height >= 175 && height >= width * 0.66f;
        if (data == null) return state(state, compact, height);
        if (data.plan.isEmpty()) return state(State.NO_PLAN, compact, height);
        if (data.tasks.isEmpty()) return state(State.UNCREATED, compact, height);
        if (data.tasks.size() == data.completed) return complete(compact, width);

        int layout = compact ? R.layout.todo_widget_compact : tall ? R.layout.todo_widget_tall : R.layout.todo_widget;
        RemoteViews views = views(layout);
        if (!compact) {
            String date = (tall ? DATE : SHORT_DATE).format(data.date);
            views.setTextViewText(R.id.widget_meta, date + (tall ? " · " : " ") + updateTime());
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
        views.setProgressBar(R.id.todo_progress, data.tasks.size(), data.completed, false);

        int limit = compact ? (height >= 135 ? 1 : 0) : wideRowLimit(tall, height);
        views.removeAllViews(R.id.todo_rows);
        for (int i = 0; i < Math.min(limit, data.tasks.size()); i++) {
            views.addView(R.id.todo_rows, row(data.tasks.get(i), compact, tall, width));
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

    private RemoteViews row(TodoWidgetData.Task task, boolean compact, boolean tall, float width) {
        RemoteViews views = new RemoteViews(context.getPackageName(),
            compact ? R.layout.todo_widget_row_compact : R.layout.todo_widget_row);
        boolean done = task.done();
        views.setTextViewText(R.id.todo_name, done ? strikethrough(task.name) : task.name);
        if (done) {
            background(views, R.id.todo_row, R.drawable.todo_widget_done_row);
            background(views, R.id.todo_bar, R.drawable.todo_widget_done_bar);
            color(views, R.id.todo_name, R.color.widget_muted);
        } else if (task.reserve) {
            background(views, R.id.todo_bar, R.drawable.todo_widget_reserve_bar);
        }
        if (compact) {
            views.setTextViewText(R.id.todo_count, context.getString(R.string.todo_widget_next, task.remaining));
            return views;
        }

        String count = done ? context.getString(R.string.todo_widget_done)
            : task.completed > 0 ? (tall ? "已 " : "") + task.completed + "/" + task.count : "×" + task.count;
        String cost = (tall ? "−" : "") + (task.remaining * task.cost) + "体";
        String stage = done ? task.stage + " · ×" + task.completed : task.stage;
        views.setTextViewText(R.id.todo_count, count);
        views.setTextViewText(R.id.todo_cost, cost);
        visible(views, R.id.todo_cost, !done);
        if (!tall || done) {
            background(views, R.id.todo_count, done ? R.drawable.todo_widget_done_badge
                : task.reserve ? R.drawable.calendar_widget_upcoming : R.drawable.todo_widget_count);
            color(views, R.id.todo_count, done ? R.color.todo_done_text
                : task.reserve ? R.color.widget_upcoming_text : R.color.widget_pool_text);
        }

        float rowWidth = tall ? width - 20 : (width - 27) * 2 / 3.05f;
        float spare = rowWidth - 40 - textWidth(task.name, 12, true) - textWidth(count, 11, true)
            - (done ? 0 : textWidth(cost, 11, true) + 3);
        String reserve = context.getString(tall ? R.string.todo_widget_reserve_tall : R.string.todo_widget_reserve);
        float reserveWidth = textWidth(reserve, 11, true) + 12;
        boolean showReserve = task.reserve && !done && reserveWidth <= spare;
        if (showReserve) spare -= reserveWidth;
        boolean stageBadge = tall && !done;
        visible(views, R.id.todo_stage, (!task.reserve || tall) && textWidth(stage, 11, false) + (stageBadge ? 12 : 4) <= spare);
        views.setTextViewText(R.id.todo_stage, stage);
        if (stageBadge) {
            background(views, R.id.todo_stage, R.drawable.todo_widget_stage);
            int inset = dp(4);
            views.setViewPadding(R.id.todo_stage, inset, dp(1), inset, dp(1));
        }
        visible(views, R.id.todo_reserve, showReserve);
        views.setTextViewText(R.id.todo_reserve, reserve);
        return views;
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

    private float textWidth(String text, int size, boolean bold) {
        Paint paint = new Paint();
        paint.setTypeface(bold ? Typeface.DEFAULT_BOLD : Typeface.DEFAULT);
        paint.setTextSize(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, size, context.getResources().getDisplayMetrics()));
        return paint.measureText(text) / context.getResources().getDisplayMetrics().density;
    }

    private int dp(int value) {
        return Math.round(value * context.getResources().getDisplayMetrics().density);
    }

    private void color(RemoteViews views, int id, int color) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) views.setColor(id, "setTextColor", color);
        else views.setTextColor(id, context.getColor(color));
    }

    private static CharSequence strikethrough(String name) {
        SpannableString text = new SpannableString(name);
        text.setSpan(new StrikethroughSpan(), 0, text.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        return text;
    }

    private static void background(RemoteViews views, int id, int drawable) {
        views.setInt(id, "setBackgroundResource", drawable);
    }

    private static void visible(RemoteViews views, int id, boolean shown) {
        views.setViewVisibility(id, shown ? View.VISIBLE : View.GONE);
    }
}
