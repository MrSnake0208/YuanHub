package com.yuanhub.widget;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProviderInfo;
import android.content.ComponentName;
import android.content.Intent;
import android.os.Bundle;
import androidx.appcompat.app.AlertDialog;
import androidx.appcompat.app.AppCompatActivity;
import com.yuanhub.R;

public class ActivityTodoWidgetConfigActivity extends AppCompatActivity {
    private int selection = 0;

    @Override
    public void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        int widgetId = getIntent().getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
        Intent result = new Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, widgetId);
        setResult(RESULT_CANCELED, result);
        AppWidgetManager manager = AppWidgetManager.getInstance(this);
        AppWidgetProviderInfo widget = manager.getAppWidgetInfo(widgetId);
        if (widget == null || !new ComponentName(this, ActivityTodoWidgetProvider.class).equals(widget.provider)) {
            finish();
            return;
        }

        String[] modes = ActivityTodoWidgetDemo.modes();
        if (savedInstanceState != null) selection = Math.min(savedInstanceState.getInt("selection"), modes.length - 1);
        AlertDialog dialog = new AlertDialog.Builder(this)
            .setTitle(R.string.activity_todo_widget_title)
            .setSingleChoiceItems(modes, selection, (ignored, position) -> selection = position)
            .setNegativeButton(android.R.string.cancel, (ignored, button) -> finish())
            .setPositiveButton(R.string.widget_add, (ignored, button) -> {
                ActivityTodoWidgetProvider.options(this).edit().putInt(Integer.toString(widgetId), selection).remove("demo_" + widgetId).apply();
                ActivityTodoWidgetProvider.render(this, manager, widgetId, manager.getAppWidgetOptions(widgetId));
                if (selection == 0) {
                    ActivityTodoWidgetWorker.schedule(this);
                    ActivityTodoWidgetWorker.enqueueNow(this);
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
