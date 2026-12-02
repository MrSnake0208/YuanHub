package com.yuanhub.widget;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;

final class TodoWidgetDemo {
    static String[] modes() {
        return new String[] {"当前账号", "演示数据", "演示数据 · 全部完成", "演示数据 · 未生成", "演示数据 · 登录失效"};
    }

    static boolean expired(int mode) {
        return mode == 4;
    }

    static TodoWidgetData data(int mode, long now) {
        if (mode < 1 || mode >= modes().length) return null;
        List<TodoWidgetData.Task> tasks = mode == 3 ? Collections.emptyList() : Arrays.asList(
            new TodoWidgetData.Task("兵书残卷", "6-24", 3, mode == 2 ? 3 : 1, 20, false),
            new TodoWidgetData.Task("金币", "历练·二", 2, 2, 20, false),
            new TodoWidgetData.Task("修为果", "历练·三", 4, mode == 2 ? 4 : 0, 20, true),
            new TodoWidgetData.Task("白金币", "7-12", 1, mode == 2 ? 1 : 0, 20, false),
            new TodoWidgetData.Task("兵书全卷", "8-12", 1, 1, 20, false)
        );
        long updated = expired(mode) ? now - 86_400_000L : now;
        return new TodoWidgetData(TodoWidgetWorker.businessDay(updated), updated, "主力队养成", tasks, "· 演示 BOX");
    }
}
