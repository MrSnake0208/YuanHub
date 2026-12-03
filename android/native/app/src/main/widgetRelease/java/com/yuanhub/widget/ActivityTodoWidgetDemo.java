package com.yuanhub.widget;

import org.json.JSONObject;

final class ActivityTodoWidgetDemo {
    static String[] modes() {
        return new String[] {"当前账号"};
    }

    static boolean expired(int mode) {
        return false;
    }

    static JSONObject data(int mode, long now) {
        return null;
    }
}
