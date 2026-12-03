package com.yuanhub.widget;

import android.app.PendingIntent;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Typeface;
import android.os.Build;
import android.text.TextPaint;
import android.util.TypedValue;
import android.view.View;
import android.widget.RemoteViews;
import com.yuanhub.R;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

final class CalendarWidgetViews {
    static final int MAX_TALL_ROWS = 5;
    private static final int WIDE_POOL_LIMIT = 3;

    private final Context context;
    private final String game;
    private final PendingIntent openCalendar;
    private final List<CalendarWidgetItem> items;
    private final List<CalendarWidgetItem> pools;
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
        this.pools = CalendarWidgetItem.pools(items);
        this.state = state;
        this.meta = meta;
        this.now = now;
    }

    RemoteViews render(int layout, float width, float height) {
        boolean compact = layout == R.layout.calendar_widget_compact;
        boolean tall = layout == R.layout.calendar_widget_tall;
        boolean multipool = !compact && pools.size() > 1;
        if (state != 0) layout = compact ? R.layout.calendar_widget_state_compact : R.layout.calendar_widget_state;
        else if (multipool) layout = tall ? R.layout.calendar_widget_multipool_tall : R.layout.calendar_widget_multipool;
        RemoteViews views = new RemoteViews(context.getPackageName(), layout);
        views.setOnClickPendingIntent(android.R.id.background, openCalendar);
        views.setTextViewText(R.id.widget_game, game);
        if (state != 0) {
            bindState(views, compact);
            return views;
        }

        if (!compact) views.setTextViewText(R.id.widget_meta, meta);
        if (tall) {
            int upcoming = 0;
            for (CalendarWidgetItem item : items) if (item.upcoming) upcoming++;
            views.setTextViewText(R.id.widget_summary,
                context.getString(R.string.widget_summary, items.size() - upcoming, upcoming));
        }
        if (multipool) {
            if (tall) bindTallPools(views, width, height);
            else bindWidePools(views, width, height);
            return views;
        }

        CalendarWidgetItem featured = pools.isEmpty() ? items.get(0) : pools.get(0);
        bindHero(views, featured, compact, tall, width, height);

        views.removeAllViews(R.id.widget_items);
        if (compact && pools.size() > 1) {
            int active = 0;
            for (CalendarWidgetItem pool : pools) if (pool != featured && !pool.upcoming) active++;
            if (active > 0) {
                RemoteViews summary = new RemoteViews(context.getPackageName(), R.layout.calendar_widget_pool_summary);
                summary.setTextViewText(R.id.widget_pool_count, context.getString(R.string.widget_more_active_pools, active));
                views.addView(R.id.widget_items, summary);
                return views;
            }
        }
        int limit = tall ? tallRowLimit(height, false) : compact ? (height >= 140 ? 1 : 0) : 3;
        visible(views, R.id.widget_items, limit > 0 && items.size() > 1);
        if (limit == 0) return views;

        boolean shortRowTime = compact || width < 280;
        boolean showRowStatus = !tall && height >= 155;
        int added = 0;
        for (CalendarWidgetItem item : items) {
            if (item == featured) continue;
            int rowLayout = compact ? R.layout.calendar_widget_row_compact : tall ? R.layout.calendar_widget_row_tall
                : added == 0 ? R.layout.calendar_widget_row_first : R.layout.calendar_widget_row;
            views.addView(R.id.widget_items, row(item, rowLayout, compact, tall, shortRowTime, showRowStatus));
            if (++added == limit) break;
        }
        return views;
    }

    private int tallRowLimit(float height, boolean multipool) {
        int rowSlot = multipool ? R.dimen.calendar_multipool_tall_row_slot : R.dimen.widget_tall_row_slot;
        float slot = context.getResources().getDimension(rowSlot)
            / context.getResources().getDisplayMetrics().density;
        // Space already used by padding, header, banner, and gaps in the tall layouts.
        return Math.min(MAX_TALL_ROWS, Math.max(1, (int) ((height - (multipool ? 88 : 120)) / slot)));
    }

    private void bindWidePools(RemoteViews views, float width, float height) {
        views.removeAllViews(R.id.widget_pools);
        views.removeAllViews(R.id.widget_items);
        int count = Math.min(WIDE_POOL_LIMIT, pools.size());
        if (pools.size() > count) {
            views.setTextViewText(R.id.widget_summary, context.getString(R.string.widget_more_pools, pools.size() - count));
        }

        for (int i = 0; i < count; i++) {
            CalendarWidgetItem item = pools.get(i);
            boolean urgent = i == 0 && !item.upcoming;
            boolean mini = count == 2;
            String time = item.countdown(context, now, false);
            boolean stackTime = !mini && height >= 135 && !fitsPoolStrip(item, time, width);
            int layout = mini || stackTime ? R.layout.calendar_widget_pool_mini : R.layout.calendar_widget_pool_strip;
            RemoteViews card = new RemoteViews(context.getPackageName(), layout);
            bindPoolText(card, item, true, urgent, time);
            if (mini || stackTime) {
                bindAvatars(card, item, mini ? item.upNames() : Collections.emptyList());
                if (mini) {
                    bindPoolProgress(card, item, urgent ? R.id.widget_pool_progress_urgent : R.id.widget_pool_progress);
                }
            }
            views.addView(R.id.widget_pools, card);
        }

        int remaining = height >= 150 ? 3 : 2;
        for (CalendarWidgetItem item : items) {
            if (item.pool) continue;
            RemoteViews row = new RemoteViews(context.getPackageName(), R.layout.calendar_widget_activity_narrow);
            bindRowText(row, item, width < 290);
            bindRowTimeBackground(row, item);
            visible(row, R.id.widget_row_tag, width >= 300);
            color(row, R.id.widget_row_tag, item.upcoming ? R.color.widget_upcoming_text : R.color.widget_muted);
            views.addView(R.id.widget_items, row);
            if (--remaining == 0) break;
        }
    }

    private boolean fitsPoolStrip(CalendarWidgetItem item, String time, float width) {
        var metrics = context.getResources().getDisplayMetrics();
        TextPaint paint = new TextPaint();
        paint.setTypeface(Typeface.DEFAULT_BOLD);
        paint.setTextSize(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 11, metrics));
        float textWidth = paint.measureText(context.getString(item.poolLabel(true))) + paint.measureText(time);
        paint.setTextSize(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 12, metrics));
        textWidth += paint.measureText(item.title);
        // The left column gets 7/12 of the width. Exclude its card, badge and title insets.
        return textWidth <= ((width - 26) * 7 / 12 - 26) * metrics.density;
    }

    private void bindTallPools(RemoteViews views, float width, float height) {
        views.removeAllViews(R.id.widget_items);
        views.addView(R.id.widget_items, tallPool(pools.get(0), true));
        int remaining = tallRowLimit(height, true);
        int poolRows = Math.min(pools.size() - 1, remaining - (items.size() > pools.size() && remaining > 2 ? 1 : 0));
        for (int i = 1; i <= poolRows; i++) {
            views.addView(R.id.widget_items, tallPool(pools.get(i), false));
        }
        remaining -= poolRows;
        for (CalendarWidgetItem item : items) {
            if (item.pool || remaining == 0) continue;
            views.addView(R.id.widget_items, row(item, R.layout.calendar_widget_activity_tall,
                false, true, width < 280, false));
            remaining--;
        }
    }

    private RemoteViews tallPool(CalendarWidgetItem item, boolean banner) {
        RemoteViews row = new RemoteViews(context.getPackageName(),
            banner ? R.layout.calendar_widget_pool_banner : R.layout.calendar_widget_pool_tall_line);
        boolean urgent = banner && !item.upcoming;
        bindPoolText(row, item, !banner, urgent, item.countdown(context, now, false));
        List<String> names = item.upNames();
        bindAvatars(row, item, names);
        visible(row, R.id.widget_pool_preview_bar, item.upcoming && names.isEmpty());
        visible(row, R.id.widget_pool_preview, item.upcoming);
        if (banner) {
            background(row, R.id.widget_pool_card, 0);
            if (urgent) background(row, R.id.widget_pool_banner, R.drawable.calendar_widget_pool_urgent_card);
            background(row, R.id.widget_pool_time, item.upcoming ? R.drawable.calendar_widget_upcoming
                : urgent ? R.drawable.calendar_widget_urgent : R.drawable.calendar_widget_pool);
            if (urgent) color(row, R.id.widget_pool_time, R.color.widget_urgent_badge_text);
            row.setTextViewTextSize(R.id.widget_pool_name, TypedValue.COMPLEX_UNIT_SP, 14);
            bindPoolProgress(row, item, urgent ? R.id.widget_pool_banner_progress_urgent : R.id.widget_pool_banner_progress);
        } else {
            if (item.upcoming) background(row, R.id.widget_pool_time, R.drawable.calendar_widget_upcoming);
            bindPoolProgress(row, item, R.id.widget_pool_progress);
        }
        return row;
    }

    private void bindPoolText(RemoteViews views, CalendarWidgetItem item, boolean shortLabel, boolean urgent, String time) {
        views.setTextViewText(R.id.widget_kind, context.getText(item.poolLabel(shortLabel)));
        views.setTextViewText(R.id.widget_pool_name, item.title);
        views.setTextViewText(R.id.widget_pool_time, time);
        color(views, R.id.widget_pool_time, item.upcoming ? R.color.widget_upcoming_text
            : urgent ? R.color.widget_urgent : R.color.widget_pool_text);
        if (urgent || item.upcoming) background(views, R.id.widget_pool_card,
            urgent ? R.drawable.calendar_widget_pool_urgent_card : R.drawable.calendar_widget_card);
    }

    private void bindPoolProgress(RemoteViews views, CalendarWidgetItem item, int id) {
        if (!item.hasProgress()) return;
        visible(views, id, true);
        views.setProgressBar(id, 100, item.progress(now), false);
    }

    private void bindHero(RemoteViews views, CalendarWidgetItem item, boolean compact, boolean tall, float width, float height) {
        boolean urgent = item.urgent(now);
        int status = item.upcoming ? R.string.widget_upcoming : urgent ? R.string.widget_ending_soon : R.string.widget_ongoing;
        List<String> names = item.upNames();
        views.setTextViewText(R.id.widget_kind, context.getText(item.pool ? item.poolLabel(false) : R.string.widget_activity));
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
        bindAvatars(views, item, compact && pools.size() <= 1 && names.size() > 1 ? names.subList(0, 1) : names);
    }

    private void bindAvatars(RemoteViews views, CalendarWidgetItem item, List<String> names) {
        visible(views, R.id.widget_avatars, !names.isEmpty());
        bindAvatar(views, item, names, 0, R.id.widget_avatar_1, R.id.widget_initial_1, R.id.widget_portrait_1);
        bindAvatar(views, item, names, 1, R.id.widget_avatar_2, R.id.widget_initial_2, R.id.widget_portrait_2);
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

    private RemoteViews row(CalendarWidgetItem item, int layout, boolean compact, boolean tall,
        boolean shortRowTime, boolean showRowStatus) {
        RemoteViews row = new RemoteViews(context.getPackageName(), layout);
        bindRowText(row, item, shortRowTime);
        if (compact) return row;
        bindRowTimeBackground(row, item);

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
        return row;
    }

    private void bindRowText(RemoteViews row, CalendarWidgetItem item, boolean shortRowTime) {
        row.setTextViewText(R.id.widget_row_title, item.title);
        row.setTextViewText(R.id.widget_row_time, item.countdown(context, now, shortRowTime));
        background(row, R.id.widget_row_bar, item.upcoming ? R.drawable.calendar_widget_bar_upcoming : R.drawable.calendar_widget_bar_ongoing);
        color(row, R.id.widget_row_time, item.upcoming ? R.color.widget_upcoming_text : R.color.widget_muted);
    }

    private static void bindRowTimeBackground(RemoteViews row, CalendarWidgetItem item) {
        background(row, R.id.widget_row_time, item.upcoming ? R.drawable.calendar_widget_upcoming : R.drawable.calendar_widget_ongoing);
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
