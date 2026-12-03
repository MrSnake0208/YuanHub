package com.yuanhub.widget;

import static com.yuanhub.widget.WidgetActions.background;
import static com.yuanhub.widget.WidgetActions.show;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.util.DisplayMetrics;
import android.util.TypedValue;
import android.widget.RemoteViews;
import com.yuanhub.R;
import java.time.Instant;
import java.time.format.DateTimeFormatter;

final class ActivityTodoWidgetViews {
    enum State { READY, SIGN_IN, EXPIRED, FORBIDDEN, NO_ACCOUNT }

    private static final int ROW_SLOT_DP = 48;
    private static final int FOOTER_SPACE_DP = 18;
    private static final DateTimeFormatter REDEEM_DATE = DateTimeFormatter.ofPattern("M/d").withZone(TodoWidgetWorker.BEIJING);

    private final Context context;
    private final int widgetId;
    private final ActivityTodoWidgetData data;
    private final State state;
    private final String revision;
    private final String feedback;
    private final long now;
    private final String demoSaving;
    private final boolean showRedeem;

    ActivityTodoWidgetViews(Context context, int widgetId, ActivityTodoWidgetData data, State state,
        String revision, String feedback, long now, String demoSaving, boolean allowRedeem) {
        this.context = context;
        this.widgetId = widgetId;
        this.data = data;
        this.state = state;
        this.revision = revision;
        this.feedback = feedback;
        this.now = now;
        this.demoSaving = demoSaving;
        showRedeem = allowRedeem && data != null && data.redeemCount > 0;
    }

    RemoteViews render(float width, float height) {
        boolean compact = width < 250;
        boolean expired = state == State.EXPIRED;
        boolean tall = !compact && height >= 225 && height >= width * 0.62f;
        PendingIntent open = open();
        RemoteViews views = layout(R.layout.activity_todo_widget);
        views.setOnClickPendingIntent(android.R.id.background, open);
        boolean showGame = state != State.SIGN_IN && state != State.FORBIDDEN && (!expired || !compact);
        show(views, R.id.widget_game, showGame);
        if (showGame) {
            String game = data == null ? "" : data.game;
            views.setTextViewText(R.id.widget_game, compact || game.isEmpty() ? "鸢" : game);
        }
        show(views, R.id.widget_title, !expired || width >= 156);
        show(views, R.id.widget_expired_badge, expired);
        show(views, R.id.widget_meta, false);
        views.setTextViewText(R.id.widget_summary, "");
        String bannerText = feedback;
        if (bannerText.isEmpty() && !expired && !compact && data != null
            && height >= (tall ? 292 : 226) && data.tasks.stream().anyMatch(this::saving)) {
            bannerText = WidgetWriteState.SAVING;
        }
        WidgetActions.banner(context, views, bannerText, expired, compact, data == null ? 0 : data.updated, now, open);
        show(views, R.id.activity_todo_footer_space, compact && expired);
        WidgetActions.loginButton(context, views, compact && expired, width - 24, open);
        views.removeAllViews(R.id.activity_todo_content);

        int rowSpace = (int) height - 50 - (expired || !bannerText.isEmpty() ? 32 : 0);
        if (compact && showRedeem) bindCompactRedeem(views, width);
        if (data == null || data.tasks.isEmpty() || !expired && data.remaining == 0 && (!data.retainRows || compact)) {
            boolean redeemRow = !compact && showRedeem && rowSpace >= 69 + ROW_SLOT_DP;
            views.addView(R.id.activity_todo_content, empty(views, compact, height, open, !redeemRow || rowSpace >= 100 + ROW_SLOT_DP));
            if (redeemRow) views.addView(R.id.activity_todo_content, redeemRow());
        } else if (compact) {
            views.addView(R.id.activity_todo_content, summary(expired, height, true));
        } else {
            if (width >= 305 && !expired) {
                views.setTextViewText(R.id.widget_summary, "· " + data.remaining + " 项未完成");
                views.setTextViewText(R.id.widget_meta, "更新于 " + WidgetActions.TIME.format(Instant.ofEpochMilli(data.updated)));
                background(views, R.id.widget_meta, 0);
                color(views, R.id.widget_meta, R.color.widget_subtle);
                show(views, R.id.widget_meta, true);
            } else if (!expired) {
                views.setTextViewText(R.id.widget_summary, "· " + data.remaining + " 项未完成");
            }
            int redeemSlots = showRedeem ? 1 : 0;
            int limit = Math.min(tall ? 4 : 3, Math.max(0, rowSpace / ROW_SLOT_DP));
            if (tall && data.tasks.size() + redeemSlots > limit && rowSpace - limit * ROW_SLOT_DP < FOOTER_SPACE_DP && limit > 1) limit--;
            if (limit == 0) {
                views.addView(R.id.activity_todo_content, summary(expired, height, false));
                return views;
            }
            int shown = Math.min(limit - redeemSlots, data.tasks.size());
            for (int i = 0; i < shown; i++) {
                views.addView(R.id.activity_todo_content, row(data.tasks.get(i), i, expired, open));
            }
            if (showRedeem) views.addView(R.id.activity_todo_content, redeemRow());
            int footerSpace = rowSpace - (shown + redeemSlots) * ROW_SLOT_DP;
            if (tall && data.tasks.size() > shown && footerSpace >= FOOTER_SPACE_DP) {
                RemoteViews footer = layout(R.layout.activity_todo_widget_footer);
                footer.setTextViewText(R.id.activity_todo_more, "另有 " + (data.tasks.size() - shown) + " 项");
                views.addView(R.id.activity_todo_content, footer);
            } else if (data.unavailable > 0 && footerSpace >= FOOTER_SPACE_DP) {
                RemoteViews footer = layout(R.layout.activity_todo_widget_footer);
                footer.setTextViewText(R.id.activity_todo_more, data.unavailable + " 项订阅不可用");
                views.addView(R.id.activity_todo_content, footer);
            }
        }
        return views;
    }

    private boolean redeemUrgent() {
        return data.redeemDeadline != Long.MAX_VALUE && data.redeemDeadline - now <= 3 * ActivityTodoWidgetData.DAY;
    }

    private PendingIntent openRedeem() {
        Intent intent = ActivityTodoWidgetProvider.openIntent(context, null, false)
            .setAction(ActivityTodoWidgetProvider.OPEN_REDEEM_CODES);
        return ActivityTodoWidgetProvider.open(context, intent, widgetId);
    }

    private void bindCompactRedeem(RemoteViews views, float width) {
        String count = "码 " + data.redeemCount;
        DisplayMetrics metrics = context.getResources().getDisplayMetrics();
        Paint text = new Paint();
        text.setTypeface(Typeface.DEFAULT_BOLD);
        text.setTextSize(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 15, metrics));
        float title = text.measureText(context.getString(R.string.activity_todo_widget_title));
        text.setTextSize(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 11, metrics));
        float seal = text.measureText("鸢");
        text.setTypeface(Typeface.DEFAULT);
        // Leave room for the header insets, seal padding and the gaps between items.
        if (title + seal + text.measureText(count) > (width - 46) * metrics.density) return;
        views.setTextViewText(R.id.widget_meta, count);
        views.setContentDescription(R.id.widget_meta, data.redeemCount + " 个待兑换，打开 App 查看兑换码");
        color(views, R.id.widget_meta, redeemUrgent() ? R.color.widget_urgent : R.color.widget_subtle);
        views.setOnClickPendingIntent(R.id.widget_meta, openRedeem());
        show(views, R.id.widget_meta, true);
    }

    private RemoteViews redeemRow() {
        RemoteViews views = layout(R.layout.activity_todo_widget_redeem);
        views.setTextViewText(R.id.activity_todo_redeem_count, "兑换码 · " + data.redeemCount + " 个待兑换");
        boolean urgent = redeemUrgent();
        show(views, R.id.activity_todo_redeem_deadline, urgent);
        if (urgent) {
            String date = REDEEM_DATE.format(Instant.ofEpochMilli(data.redeemDeadline));
            views.setTextViewText(R.id.activity_todo_redeem_deadline, "最早 " + date + " 截止");
        }
        views.setOnClickPendingIntent(R.id.activity_todo_redeem_row, openRedeem());
        return views;
    }

    private PendingIntent open() {
        Intent intent = ActivityTodoWidgetProvider.openIntent(context, null, data != null && data.subscribed > 0);
        if (state == State.EXPIRED || state == State.SIGN_IN) intent.setAction(ActivityTodoWidgetProvider.OPEN_LOGIN);
        else if (state == State.FORBIDDEN) intent.setAction(ActivityTodoWidgetProvider.OPEN_BETA);
        else if (data != null && data.subscribed > 0 && data.remaining == 0) intent.putExtra(ActivityTodoWidgetProvider.TASK, "all");
        return ActivityTodoWidgetProvider.open(context, intent, widgetId);
    }

    private RemoteViews summary(boolean expired, float height, boolean compact) {
        RemoteViews views = layout(R.layout.activity_todo_widget_summary);
        views.setTextViewText(R.id.activity_todo_remaining, Integer.toString(data.remaining));
        ActivityTodoWidgetData.Task task = data.nearest;
        boolean detail = task != null && (!expired || height >= 141);
        boolean deadline = detail && task.event.deadline != Long.MAX_VALUE && (!expired || height >= 157);
        show(views, R.id.activity_todo_near_label, deadline);
        show(views, R.id.activity_todo_name, detail);
        show(views, R.id.activity_todo_deadline, deadline);
        if (detail) {
            views.setTextViewText(R.id.activity_todo_name, task.title);
            if (deadline) views.setTextViewText(R.id.activity_todo_deadline, deadline(task.event));
        }
        int subdued = compact ? R.color.widget_subtle : R.color.widget_muted;
        color(views, R.id.activity_todo_deadline, expired ? subdued
            : detail && urgent(task.event) ? R.color.widget_urgent : R.color.widget_upcoming_text);
        if (expired) {
            color(views, R.id.activity_todo_name, subdued);
            color(views, R.id.activity_todo_remaining, subdued);
            color(views, R.id.activity_todo_remaining_label, subdued);
            color(views, R.id.activity_todo_near_label, subdued);
            if (compact && height < 156) {
                views.setTextViewTextSize(R.id.activity_todo_remaining, TypedValue.COMPLEX_UNIT_SP, 20);
            }
        }
        return views;
    }

    private RemoteViews row(ActivityTodoWidgetData.Task task, int position, boolean expired, PendingIntent root) {
        RemoteViews views = layout(R.layout.activity_todo_widget_row);
        boolean saving = saving(task);
        views.setTextViewText(R.id.activity_todo_name, task.done ? WidgetActions.strikethrough(task.title) : task.title);
        views.setTextViewText(R.id.activity_todo_event, task.event.title);
        boolean urgent = urgent(task.event);
        boolean due = task.event.deadline != Long.MAX_VALUE;
        int badge = R.id.activity_todo_deadline;
        show(views, badge, saving || task.done || due);
        if (saving) {
            background(views, R.id.widget_control_text, R.drawable.widget_control_locked);
            views.setTextViewText(badge, WidgetWriteState.SAVING);
            color(views, badge, R.color.widget_muted);
        } else if (task.done && !expired) {
            background(views, R.id.activity_todo_row, R.drawable.todo_widget_done_row);
            background(views, R.id.widget_control_text, R.drawable.widget_check_done);
            color(views, R.id.activity_todo_name, R.color.todo_done_text);
            color(views, badge, R.color.widget_muted);
            views.setTextViewText(R.id.widget_control_text, "✓");
            views.setTextViewText(badge, "已完成");
        } else if (due) {
            background(views, badge, urgent && !expired ? R.drawable.calendar_widget_urgent : R.drawable.calendar_widget_upcoming);
            color(views, badge, urgent && !expired ? R.color.widget_urgent_badge_text
                : expired ? R.color.widget_muted : R.color.widget_upcoming_text);
            views.setTextViewText(badge, deadline(task.event));
        }
        PendingIntent open = expired ? root : ActivityTodoWidgetProvider.open(context,
            ActivityTodoWidgetProvider.openIntent(context, task.event, true), widgetId);
        views.setOnClickPendingIntent(R.id.activity_todo_row, open);
        if (expired || revision.isEmpty()) {
            WidgetActions.lock(views);
            if (expired) color(views, R.id.activity_todo_name, R.color.widget_muted);
            views.setOnClickPendingIntent(R.id.widget_control, open);
        } else {
            views.setOnClickPendingIntent(R.id.widget_control, WidgetWriteReceiver.button(context,
                WidgetWriteState.Kind.ACTIVITY, widgetId, position, task.event.id, task.id, revision));
        }
        views.setContentDescription(R.id.widget_control, expired ? "登录已失效，打开 App" : revision.isEmpty() ? "打开 App"
            : (task.done ? "取消完成 " : "完成 ") + task.title + (saving ? "，保存中" : ""));
        if (expired && !due) show(views, badge, false);
        return views;
    }

    private boolean saving(ActivityTodoWidgetData.Task task) {
        return task.saving || task.key().equals(demoSaving);
    }

    private RemoteViews empty(RemoteViews header, boolean compact, float height, PendingIntent open, boolean roomForHint) {
        RemoteViews views = layout(R.layout.activity_todo_widget_empty);
        String title, description = "", cta = "";
        PendingIntent action = open;
        if (state == State.EXPIRED) {
            title = "暂时没有待办可显示";
        } else if (state == State.SIGN_IN) {
            title = "登录 YuanHub 后显示活动待办";
            cta = "打开 App 登录";
        } else if (state == State.FORBIDDEN) {
            title = "活动日历仍在内测";
            description = "获得内测资格后可在桌面查看";
            cta = "了解内测";
        } else if (state == State.NO_ACCOUNT) {
            title = "请先选择游戏账号";
            cta = "打开 App";
        } else if (data == null) {
            title = "打开 App 后更新";
            cta = "打开 App";
        } else if (data.subscribed == 0) {
            title = "还没有订阅活动";
            description = "在活动日历订阅关注的活动，这里会列出待办";
            cta = compact ? "去订阅" : "去订阅活动";
        } else if (!data.tasks.isEmpty()) {
            title = "清单已全部勾选 ✓";
            ActivityTodoWidgetData.Task first = data.tasks.get(0);
            if (first.event.deadline != Long.MAX_VALUE) {
                description = "最近截止　" + first.event.title + " · " + deadline(first.event);
            }
            if (!compact) {
                header.setTextViewText(R.id.widget_meta, "全部完成");
                background(header, R.id.widget_meta, R.drawable.todo_widget_done_badge);
                color(header, R.id.widget_meta, R.color.todo_done_text);
                show(header, R.id.widget_meta, true);
            }
        } else if (data.firstEmpty != null) {
            title = compact || !roomForHint ? "还没有待办清单" : "已订阅 " + data.subscribed + " 个活动，还没有待办清单";
            if (data.unavailable > 0) description = data.unavailable + " 项订阅活动不可用";
            cta = "去添加待办";
            action = ActivityTodoWidgetProvider.open(context,
                ActivityTodoWidgetProvider.openIntent(context, data.firstEmpty, true), widgetId);
        } else if (data.unavailable > 0) {
            title = data.unavailable + " 项订阅活动不可用";
            cta = "去日历查看";
        } else {
            title = data.totalPending == 0 ? "活动均已标记本期完成" : "暂无待办";
            cta = "去日历查看";
        }
        views.setTextViewText(R.id.activity_todo_message, title);
        views.setTextViewText(R.id.activity_todo_hint, description);
        views.setTextViewText(R.id.activity_todo_cta, cta);
        show(views, R.id.activity_todo_hint, roomForHint && !description.isEmpty() && (!compact || height >= 150 && cta.isEmpty()));
        show(views, R.id.activity_todo_cta, !cta.isEmpty());
        if (!cta.isEmpty()) views.setOnClickPendingIntent(R.id.activity_todo_cta, action);
        return views;
    }

    private boolean urgent(ActivityTodoWidgetData.Event event) {
        return event.deadline != Long.MAX_VALUE && event.deadline - now < ActivityTodoWidgetData.DAY;
    }

    private String deadline(ActivityTodoWidgetData.Event event) {
        long left = event.deadline - now;
        if (left <= 0) return "已截止";
        if (urgent(event)) return "剩 " + ((left + 3_599_999) / 3_600_000) + " 小时";
        return "剩 " + ((left + ActivityTodoWidgetData.DAY - 1) / ActivityTodoWidgetData.DAY) + " 天";
    }

    private RemoteViews layout(int id) {
        return new RemoteViews(context.getPackageName(), id);
    }

    private void color(RemoteViews views, int id, int resource) {
        WidgetActions.color(context, views, id, resource);
    }
}
