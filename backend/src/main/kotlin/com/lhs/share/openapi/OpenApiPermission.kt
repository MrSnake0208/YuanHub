package com.lhs.share.openapi

/**
 * 第三方 API Token 权限枚举
 *
 * 数据库存唯一整数 code;公开 API 只使用稳定字符串 key。
 */
enum class OpenApiPermission(
    val code: Int,
    val key: String,
    val desc: String,
) {
    /**
     * 库存数据读取
     */
    INVENTORY_READ(code = 10001, key = "inventory:read", desc = "库存数据读取"),

    /**
     * 库存数据写入
     */
    INVENTORY_WRITE(code = 10002, key = "inventory:write", desc = "库存数据写入"),

    /**
     * 库存交换文档导出
     */
    INVENTORY_EXPORT(code = 10003, key = "inventory:export", desc = "库存数据导出"),
    OPERATOR_READ(code = 20001, key = "operator:read", desc = "密探数据读取"),
    OPERATOR_WRITE(code = 20002, key = "operator:write", desc = "密探数据写入"),
    OPERATOR_EXPORT(code = 20003, key = "operator:export", desc = "密探数据导出"),
    OPERATOR_SCAN_WRITE(code = 20004, key = "operator:scan:write", desc = "密探自动采集写入"),
    OPERATOR_DAILY_TASKS_WRITE(code = 20005, key = "operator:daily-tasks:write", desc = "今日历练完成记录"),
    OPERATOR_TRAINING_RUN_WRITE(code = 20006, key = "operator:training-run:write", desc = "按储备方案自动刷历练（管理员预览）"),
    OPERATOR_PANEL_READ(code = 20007, key = "operator:panel:read", desc = "密探面板计算"),

    ACHIEVEMENT_SYNC_WRITE(code = 60001, key = "achievement:sync:write", desc = "同步成就状态和进度"),

    // Retired codes 30001/30002 must never be reused.
    STAR_SYNC_WRITE(code = 30003, key = "star:sync:write", desc = "星石背包自动同步（完整及自定义范围）"),
    STAR_INVENTORY_READ(code = 30004, key = "star:inventory:read", desc = "星石背包读取"),
    STAR_INVENTORY_WRITE(code = 30005, key = "star:inventory:write", desc = "星石背包逐颗修改"),

    /**
     * 活动日历读取
     */
    CALENDAR_READ(code = 40001, key = "calendar:read", desc = "活动日历读取"),

    RECRUITMENT_READ(code = 50001, key = "recruitment:read", desc = "招募档案读取"),
    RECRUITMENT_WRITE(code = 50002, key = "recruitment:write", desc = "招募档案写入"),
    RECRUITMENT_SYNC_READ(code = 50003, key = "recruitment:sync:read", desc = "招募同步对照与读取"),
    RECRUITMENT_SYNC_WRITE(code = 50004, key = "recruitment:sync:write", desc = "招募同步写入"),
    ;

    companion object {
        /**
         * 按 key 反向查 code,未知 key 返回 null
         */
        fun codeByKey(key: String): Int? = entries.firstOrNull { it.key == key }?.code

        fun byKey(key: String): OpenApiPermission? = entries.firstOrNull { it.key == key }

        // 专用预设权限不能从通用连接的权限菜单中授予。
        fun listAll(): List<OpenApiPermissionDto> = entries
            .filterNot { it == RECRUITMENT_SYNC_READ || it == RECRUITMENT_SYNC_WRITE }
            .map { OpenApiPermissionDto(scope = it.key, description = it.desc) }
    }
}

data class OpenApiPermissionDto(
    val scope: String,
    val description: String,
)
