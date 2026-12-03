package com.yuanhub.widget;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProviderInfo;
import android.content.ComponentName;
import android.content.Intent;
import android.os.Bundle;
import androidx.appcompat.app.AlertDialog;
import androidx.appcompat.app.AppCompatActivity;
import com.yuanhub.BuildConfig;
import com.yuanhub.R;

public class CalendarWidgetConfigActivity extends AppCompatActivity {
    private int selection = 0;

    @Override
    public void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        int widgetId = getIntent().getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
        Intent result = new Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, widgetId);
        setResult(RESULT_CANCELED, result);
        AppWidgetManager manager = AppWidgetManager.getInstance(this);
        AppWidgetProviderInfo widget = manager.getAppWidgetInfo(widgetId);
        if (widget == null || !new ComponentName(this, CalendarWidgetProvider.class).equals(widget.provider)) {
            finish();
            return;
        }

        String[] choices = BuildConfig.DEBUG
            ? new String[] { CalendarWidgetStore.DAIHAO, CalendarWidgetStore.RUYUAN, getString(R.string.widget_demo),
                getString(R.string.widget_demo_two), getString(R.string.widget_demo_three) }
            : new String[] { CalendarWidgetStore.DAIHAO, CalendarWidgetStore.RUYUAN };
        if (savedInstanceState != null) selection = Math.min(savedInstanceState.getInt("selection"), choices.length - 1);
        AlertDialog dialog = new AlertDialog.Builder(this)
            .setTitle(R.string.widget_choose_game)
            .setSingleChoiceItems(choices, selection, (ignored, position) -> selection = position)
            .setNegativeButton(android.R.string.cancel, (ignored, button) -> finish())
            .setPositiveButton(R.string.widget_add, (ignored, button) -> {
                String selected = choices[selection];
                if (BuildConfig.DEBUG && selection >= 2) {
                    selected = switch (selection) {
                        case 3 -> CalendarWidgetStore.DEMO_TWO;
                        case 4 -> CalendarWidgetStore.DEMO_THREE;
                        default -> CalendarWidgetStore.DEMO;
                    };
                }
                CalendarWidgetStore.options(this).edit()
                    .putString(Integer.toString(widgetId), selected).apply();
                CalendarWidgetProvider.render(this, manager, widgetId, manager.getAppWidgetOptions(widgetId));
                if (CalendarWidgetStore.demoPoolCount(selected) == 0) {
                    CalendarWidgetWorker.schedule(this);
                    CalendarWidgetWorker.enqueueNow(this);
                }
                setResult(RESULT_OK, result);
                finish();
            })
            .setOnCancelListener(ignored -> finish())
            .create();
        dialog.setCanceledOnTouchOutside(false);
        dialog.show();
    }

    @Override
    protected void onSaveInstanceState(Bundle outState) {
        outState.putInt("selection", selection);
        super.onSaveInstanceState(outState);
    }
}
