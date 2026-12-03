package com.yuanhub.widget;

final class TodoWidgetDemo {
    static String[] modes() {
        return new String[] {"当前账号"};
    }

    static boolean expired(int mode) {
        return false;
    }

    static TodoWidgetData data(int mode, long now) {
        return null;
    }
}
