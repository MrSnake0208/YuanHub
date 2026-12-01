package com.yuanhub.widget;

import android.app.PendingIntent;
import android.content.Context;
import android.graphics.Bitmap;
import android.os.Build;
import android.view.View;
import android.widget.RemoteViews;
import com.yuanhub.R;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

final class CalendarWidgetViews {
    private final Context context;
    private final String game;
    private final PendingIntent openCalendar;
    private final List<CalendarWidgetItem> items;
    private final int state;
    private final String meta;
    private final long now;
    private final Map<String, Bitmap> portraits = new HashMap<>();

    CalendarWidgetViews(Context context, String game, PendingIntent openCalendar, List<CalendarWidgetItem> items,
        int state, String meta, long now) {
        this.context = context;
        this.game = game;
        this.openCalendar = openCalendar;
        this.items = items;
        this.state = state;
        this.meta = meta;
        this.now = now;
    }

    RemoteViews render(int layout, float width, float height) {
        boolean compact = layout == R.layout.calendar_widget_compact;
        if (state != 0) layout = compact ? R.layout.calendar_widget_state_compact : R.layout.calendar_widget_state;
        RemoteViews views = new RemoteViews(context.getPackageName(), layout);
        views.setOnClickPendingIntent(android.R.id.background, openCalendar);
        views.setTextViewText(R.id.widget_game, game);
        if (state != 0) {
            bindState(views, compact);
            return views;
        }

        boolean tall = layout == R.layout.calendar_widget_tall;
        if (!compact) views.setTextViewText(R.id.widget_meta, meta);
        if (tall) {
            int upcoming = 0;
            for (CalendarWidgetItem item : items) if (item.upcoming) upcoming++;
            views.setTextViewText(R.id.widget_summary,
                context.getString(R.string.widget_summary, items.size() - upcoming, upcoming));
        }
        CalendarWidgetItem featured = CalendarWidgetItem.featured(items);
        bindHero(views, featured, compact, tall, width, height);

        views.removeAllViews(R.id.widget_items);
        int limit = tall ? tallRowLimit(height) : compact ? (height >= 140 ? 1 : 0) : 3;
        visible(views, R.id.widget_items, limit > 0 && items.size() > 1);
        if (limit == 0) return views;

        boolean shortRowTime = compact || width < 280;
        boolean showRowStatus = !tall && height >= 155;
        int added = 0;
        for (CalendarWidgetItem item : items) {
            if (item == featured) continue;
            views.addView(R.id.widget_items, row(item, compact, tall, shortRowTime, showRowStatus, added == 0));
            if (++added == limit) break;
        }
        return views;
    }

    private int tallRowLimit(float height) {
        float slot = context.getResources().getDimension(R.dimen.widget_tall_row_slot)
            / context.getResources().getDisplayMetrics().density;
        // The outer padding, header, banner, and gaps in calendar_widget_tall take 120dp.
        return Math.min(5, Math.max(1, (int) ((height - 120) / slot)));
    }

    private void bindHero(RemoteViews views, CalendarWidgetItem item, boolean compact, boolean tall, float width, float height) {
        boolean urgent = item.urgent(now);
        int status = item.upcoming ? R.string.widget_upcoming : urgent ? R.string.widget_ending_soon : R.string.widget_ongoing;
        List<String> names = item.upNames();
        views.setTextViewText(R.id.widget_kind, context.getText(item.pool ? item.poolLabel() : R.string.widget_activity));
        views.setTextViewText(R.id.widget_hero_title, item.title);
        views.setTextViewText(R.id.widget_hero_status, tall && !names.isEmpty() && !item.upcoming
            ? context.getString(R.string.widget_up_status, context.getText(status)) : context.getText(status));
        boolean shortTime = !tall && (item.upcoming || width < (compact ? 145 : 300));
        views.setTextViewText(R.id.widget_hero_time, item.countdown(context, now, shortTime));
        if (compact) {
            visible(views, R.id.widget_hero_status, height >= 147);
        } else if (!tall) {
            boolean showBoost = !names.isEmpty() && !item.upcoming && height >= 145;
            visible(views, R.id.widget_hero_up, showBoost);
            views.setTextViewText(R.id.widget_hero_up,
                context.getText(width < 300 ? R.string.widget_up_boost_short : R.string.widget_up_boost));
            visible(views, R.id.widget_hero_status, height >= (showBoost ? 165 : 140));
        }

        int timeColor = item.upcoming ? R.color.widget_upcoming_text : urgent ? R.color.widget_urgent : R.color.widget_pool_text;
        color(views, R.id.widget_hero_status, tall && !item.upcoming ? R.color.widget_muted : timeColor);
        if (tall) {
            background(views, R.id.widget_hero_time, item.upcoming ? R.drawable.calendar_widget_upcoming
                : urgent ? R.drawable.calendar_widget_urgent : R.drawable.calendar_widget_pool);
            if (urgent) timeColor = R.color.widget_urgent_badge_text;
        }
        color(views, R.id.widget_hero_time, timeColor);

        visible(views, R.id.widget_hero_progress, urgent && item.hasProgress());
        visible(views, R.id.widget_hero_progress_normal, !urgent && item.hasProgress());
        if (item.hasProgress()) {
            views.setProgressBar(urgent ? R.id.widget_hero_progress : R.id.widget_hero_progress_normal,
                100, item.progress(now), false);
        }
        if (!compact) visible(views, R.id.widget_avatars, !names.isEmpty());
        bindAvatar(views, item, names, 0, R.id.widget_avatar_1, R.id.widget_initial_1, R.id.widget_portrait_1);
        if (!compact) bindAvatar(views, item, names, 1, R.id.widget_avatar_2, R.id.widget_initial_2, R.id.widget_portrait_2);
    }

    private void bindAvatar(RemoteViews views, CalendarWidgetItem item, List<String> names, int index,
        int circle, int initial, int portrait) {
        visible(views, circle, index < names.size());
        if (index >= names.size()) return;
        String name = names.get(index);
        String key = item.avatarFile(index);
        Bitmap avatar = portraits.computeIfAbsent(key, path -> CalendarWidgetAvatars.read(context, path));
        views.setContentDescription(circle, context.getString(R.string.widget_up_avatar, name));
        visible(views, initial, avatar == null);
        visible(views, portrait, avatar != null);
        if (avatar == null) {
            views.setTextViewText(initial, name.substring(0, name.offsetByCodePoints(0, 1)));
        } else {
            views.setImageViewBitmap(portrait, avatar);
        }
    }

    private RemoteViews row(CalendarWidgetItem item, boolean compact, boolean tall, boolean shortRowTime,
        boolean showRowStatus, boolean first) {
        int layout = compact ? R.layout.calendar_widget_row_compact : tall ? R.layout.calendar_widget_row_tall
            : first ? R.layout.calendar_widget_row_first : R.layout.calendar_widget_row;
        RemoteViews row = new RemoteViews(context.getPackageName(), layout);
        row.setTextViewText(R.id.widget_row_title, item.title);
        row.setTextViewText(R.id.widget_row_time, item.countdown(context, now, shortRowTime));
        background(row, R.id.widget_row_bar, item.upcoming ? R.drawable.calendar_widget_bar_upcoming : R.drawable.calendar_widget_bar_ongoing);
        color(row, R.id.widget_row_time, item.upcoming ? R.color.widget_upcoming_text : R.color.widget_muted);
        if (compact) return row;

        int kind = item.pool ? R.string.widget_pool : R.string.widget_activity;
        int detail = item.pool
            ? (item.upcoming ? R.string.widget_pool_upcoming : R.string.widget_pool_ongoing)
            : (item.upcoming ? R.string.widget_activity_upcoming : R.string.widget_activity_ongoing);
        visible(row, R.id.widget_row_status, showRowStatus);
        visible(row, R.id.widget_row_tag, tall);
        if (tall) {
            row.setTextViewText(R.id.widget_row_tag, context.getText(
                item.upcoming ? (item.pool ? R.string.widget_pool_upcoming : R.string.widget_activity_preview) : kind));
            background(row, R.id.widget_row_tag, item.upcoming ? R.drawable.calendar_widget_upcoming : R.drawable.calendar_widget_category);
            color(row, R.id.widget_row_tag, item.upcoming ? R.color.widget_upcoming_text : R.color.widget_muted);
            visible(row, R.id.widget_row_progress, item.hasProgress());
            if (item.hasProgress()) row.setProgressBar(R.id.widget_row_progress, 100, item.progress(now), false);
        } else {
            row.setTextViewText(R.id.widget_row_status, context.getText(detail));
            color(row, R.id.widget_row_status, item.upcoming ? R.color.widget_upcoming_text : R.color.widget_subtle);
        }
        background(row, R.id.widget_row_time, item.upcoming ? R.drawable.calendar_widget_upcoming : R.drawable.calendar_widget_ongoing);
        return row;
    }

    private void bindState(RemoteViews views, boolean compact) {
        boolean lock = state == R.string.widget_beta_required || state == R.string.widget_sign_in;
        int tag;
        int description;
        if (state == R.string.widget_beta_required) {
            tag = R.string.widget_beta_tag;
            description = R.string.widget_beta_desc;
        } else if (state == R.string.widget_sign_in) {
            tag = R.string.widget_sign_in_tag;
            description = R.string.widget_sign_in_desc;
        } else if (state == R.string.widget_open_to_update) {
            tag = R.string.widget_sync_tag;
            description = R.string.widget_sync_desc;
        } else if (state == R.string.widget_unavailable) {
            tag = R.string.widget_error_tag;
            description = R.string.widget_error_desc;
        } else {
            tag = 0;
            description = R.string.widget_empty_desc;
        }

        visible(views, R.id.widget_meta, tag != 0 || (!compact && !meta.isEmpty()));
        views.setTextViewText(R.id.widget_meta, tag == 0 ? meta : context.getText(tag));
        if (tag != 0) {
            background(views, R.id.widget_meta, lock ? R.drawable.calendar_widget_pool : R.drawable.calendar_widget_upcoming);
            color(views, R.id.widget_meta, lock ? R.color.widget_pool_text : R.color.widget_upcoming_text);
            int inset = Math.round(6 * context.getResources().getDisplayMetrics().density);
            views.setViewPadding(R.id.widget_meta, inset, 0, inset, 0);
        }
        background(views, R.id.widget_state_icon, lock ? R.drawable.calendar_widget_emblem_lock : R.drawable.calendar_widget_emblem_sync);
        views.setImageViewResource(R.id.widget_state_icon, lock ? R.drawable.calendar_widget_icon_lock : R.drawable.calendar_widget_icon_sync);
        views.setTextViewText(R.id.widget_state_title, context.getText(state));
        views.setTextViewText(R.id.widget_state_desc, context.getText(description));
        visible(views, R.id.widget_state_desc, !compact);
        views.setTextViewText(R.id.widget_state_cta, context.getText(
            state == R.string.widget_open_to_update ? R.string.widget_sync_cta : R.string.widget_open_app));
        background(views, R.id.widget_state_cta, lock ? R.drawable.calendar_widget_cta_tea : R.drawable.calendar_widget_cta_sync);
    }

    private void color(RemoteViews views, int id, int color) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            views.setColor(id, "setTextColor", color);
        } else {
            views.setTextColor(id, context.getColor(color));
        }
    }

    private static void background(RemoteViews views, int id, int drawable) {
        views.setInt(id, "setBackgroundResource", drawable);
    }

    private static void visible(RemoteViews views, int id, boolean shown) {
        views.setViewVisibility(id, shown ? View.VISIBLE : View.GONE);
    }
}
