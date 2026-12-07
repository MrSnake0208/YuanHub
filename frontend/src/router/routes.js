import { FEATURE_KEYS } from '../config/features.js'
import { ADMIN_PERMISSIONS } from '../utils/authPermissions.js'

// {
//     path: '/',  访问路径
//     text: '作业广场',  导航展示的文本
//     name: 'plaza',  路由名称
//     display: true,   是否展示在导航栏
//     module: 'plaza',  在导航栏中所属的模块
//     icon: "grid", 导航栏上的图标
//     component: INDEX  //引入对应的页面①
//     component: () => import('/src/pages/tools/cart.vue') //引入对应的页面② 这种引入在不访问对应路径时，不会加载js
// },

export const routes = [
    {
        path: '/tools/battle-panel', name: 'battle-panel', text: '入战面板计算器', display: true, module: 'tools', icon: 'calculator',
        component: () => import('/src/pages/tools/battle-panel.vue'),
        meta: { title: '入战面板计算器 — YuanHub', requiresAuth: true, requiresBeta: true, requiredPermission: 'operator_panel:use', feature: FEATURE_KEYS.BATTLE_PANEL, featureFallback: '/tools/battle-images' }
    },
    {
        path: '/tools/battle-images', name: 'battle-images', text: '配队与操作图', display: true, module: 'tools', icon: 'images',
        component: () => import('/src/pages/tools/battle-images.vue'),
        meta: { title: '配队与操作图 — YuanHub', feature: FEATURE_KEYS.BATTLE_IMAGES, requiresBeta: true }
    },
    {
        path: '/developers', name: 'developers', text: '开发者中心', display: false, module: 'developers', icon: 'book-open',
        component: () => import('/src/pages/developers/index.vue'),
        meta: { title: '开发者中心 — YuanHub' }
    },
    {
        path: '/developers/use-cases/operator-read', name: 'developers-operator-read', display: false, module: 'developers',
        component: () => import('/src/pages/developers/use-case.vue'),
        meta: { title: '读取我的密探 — YuanHub' }
    },
    ...['guide', 'api', 'protocols', 'changelog', 'gaps'].map(section => ({
        path: `/developers/${section}`, name: `developers-${section}`, display: false, module: 'developers',
        component: () => import('/src/pages/developers/reference.vue'), props: { documentId: section },
        meta: { title: '开发者文档 — YuanHub' }
    })),
    {
        path: '/developers/api/:slug', name: 'developers-api-detail', display: false, module: 'developers',
        component: () => import('/src/pages/developers/reference.vue'), props: route => ({ documentId: `api-${route.params.slug}` }),
        meta: { title: 'API 参考 — YuanHub' }
    },
    {
        path: '/developers/protocols/:slug', name: 'developers-protocol-detail', display: false, module: 'developers',
        component: () => import('/src/pages/developers/reference.vue'), props: route => ({ documentId: route.params.slug }),
        meta: { title: '数据交换协议 — YuanHub' }
    },
    {
        path: '/developers/:pathMatch(.*)*', name: 'developers-not-found', display: false, module: 'developers',
        component: () => import('/src/pages/developers/reference.vue'), props: { documentId: 'missing' },
        meta: { title: '文档不存在 — YuanHub' }
    },
    {
        path: '/beta', name: 'beta', text: '参与内测', display: false, module: 'user', icon: 'ticket',
        component: () => import('/src/pages/beta/index.vue'),
        meta: { title: '参与内测 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/admin/beta', name: 'beta-admin', text: '内测管理', display: false, module: 'admin', icon: 'shield',
        component: () => import('/src/pages/admin/beta.vue'),
        meta: { title: '内测管理 — YuanHub', requiresAuth: true, requiredPermission: 'beta:manage' }
    },
    {
        path: '/',
        alias: '/today',
        text: '今日一览',
        name: 'today',
        display: true,
        module: 'today',
        icon: 'house',
        component: () => import('/src/pages/today/index.vue'),
        meta: {
            requiresBeta: true,
            title: '今日一览 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/bonds/admin', name: 'bonds-admin', text: '羁绊目录管理', display: false, module: 'tools', icon: 'link',
        component: () => import('/src/pages/bonds/admin.vue'),
        meta: { requiresAuth: true, requiredPermission: 'bond_catalog:write', requiredAnyPermission: ['archive:access'], title: '羁绊目录管理 — YuanHub' }
    },
    {
        path: '/bonds', name: 'bonds', text: '羁绊图鉴', display: true, module: 'tools', icon: 'link',
        component: () => import('/src/pages/bonds/index.vue'),
        meta: { requiresAuth: true, requiresBeta: true, feature: FEATURE_KEYS.BOND_ARCHIVE, featureFallback: '/', title: '羁绊图鉴 — YuanHub' }
    },
    {
        path: '/achievement/suggestions', name: 'achievement-suggestions', text: '成就资料投稿', display: false, module: 'tools', icon: 'book-check',
        component: () => import('/src/pages/achievement/suggestions.vue'),
        meta: { requiresAuth: true, feature: FEATURE_KEYS.ACHIEVEMENT_ARCHIVE, featureFallback: '/', title: '成就资料投稿 — YuanHub' }
    },
    {
        path: '/achievement/admin/suggestions', name: 'achievement-suggestion-review', text: '审核成就投稿', display: false, module: 'tools', icon: 'book-check',
        component: () => import('/src/pages/achievement/suggestions.vue'), props: { review: true },
        meta: { requiresAuth: true, requiredPermission: 'achievement_catalog:write', requiredAnyPermission: ['archive:access'], title: '审核成就投稿 — YuanHub' }
    },
    {
        path: '/achievement/admin', name: 'achievement-admin', text: '成就目录管理', display: false, module: 'tools', icon: 'book-check',
        component: () => import('/src/pages/achievement/admin.vue'),
        meta: { requiresAuth: true, requiredPermission: 'achievement_catalog:write', requiredAnyPermission: ['archive:access'], title: '成就目录管理 — YuanHub' }
    },
    {
        path: '/achievement', name: 'achievement', text: '成就档案', display: true, module: 'tools', icon: 'book-check',
        component: () => import('/src/pages/achievement/index.vue'),
        meta: { requiresAuth: true, feature: FEATURE_KEYS.ACHIEVEMENT_ARCHIVE, featureFallback: '/', title: '成就档案 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/calendar', name: 'calendar', text: '活动日历', display: true, module: 'tools', icon: 'calendar-days',
        component: () => import('/src/pages/calendar/index.vue'),
        meta: { requiresAuth: true, requiresBeta: true, feature: FEATURE_KEYS.ACTIVITY_CALENDAR, featureFallback: '/', title: '活动日历 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/calendar/rewards/:eventId', name: 'calendar-rewards', text: '编辑奖励清单', display: false, module: 'tools', icon: 'gift',
        component: () => import('/src/pages/calendar/rewards.vue'),
        meta: { requiresAuth: true, requiresBeta: true, requiredPermission: ADMIN_PERMISSIONS.ACTIVITY_REWARD_WRITE, feature: FEATURE_KEYS.ACTIVITY_CALENDAR, featureFallback: '/', title: '编辑奖励清单 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/calendar/suggestions/new', name: 'calendar-suggestion-new', text: '建议补充活动', display: false, module: 'tools', icon: 'calendar-plus',
        component: () => import('/src/pages/calendar/suggestion-new.vue'),
        meta: { requiresAuth: true, requiresBeta: true, feature: FEATURE_KEYS.ACTIVITY_CALENDAR, featureFallback: '/', title: '建议补充活动 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/calendar/suggestions', name: 'calendar-suggestions', text: '我的活动建议', display: false, module: 'tools', icon: 'calendar-days',
        component: () => import('/src/pages/calendar/suggestions.vue'),
        meta: { requiresAuth: true, requiresBeta: true, feature: FEATURE_KEYS.ACTIVITY_CALENDAR, featureFallback: '/', title: '我的活动建议 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/admin/ledger', name: 'ledger-admin', text: '广陵账房管理', display: false, module: 'admin', icon: 'book-open',
        component: () => import('/src/pages/ledger/admin.vue'),
        meta: { requiresAuth: true, requiredPermission: 'ledger_catalog:write', title: '广陵账房管理 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/calendar/admin', name: 'calendar-admin', text: '活动日历管理', display: false, module: 'admin', icon: 'calendar-days',
        component: () => import('/src/pages/calendar/admin.vue'),
        meta: { requiresAuth: true, requiredPermission: 'activity_calendar:write', feature: FEATURE_KEYS.ACTIVITY_CALENDAR, featureFallback: '/', title: '活动日历管理 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/redeem-codes/admin', name: 'redeem-code-admin', text: '兑换码管理', display: false, module: 'admin', icon: 'ticket',
        component: () => import('/src/pages/redeem/admin.vue'),
        meta: { requiresAuth: true, requiredPermission: 'activity_calendar:write', feature: FEATURE_KEYS.REDEEM_CODES, featureFallback: '/', title: '兑换码管理 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/works',
        text: '作业广场',
        name: 'works',
        display: true,
        module: 'work',
        icon: 'layout-grid',
        component: () => import('/src/pages/work/index.vue'),
        meta: {
            title: '作业广场 — 鸢鸢相抱 · YuanHub',
            feature: FEATURE_KEYS.WORK_SYSTEM,
            featureFallback: '/'
        }
    },
    {
        path: '/work/new',
        text: '新建作业',
        name: 'work-new',
        display: false,
        module: 'work',
        icon: 'file-plus',
        component: () => import('/src/pages/work/editor.vue'),
        meta: {
            title: '新建作业 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            feature: FEATURE_KEYS.WORK_SYSTEM,
            featureFallback: '/'
        }
    },
    {
        path: '/work/:id',
        text: '通关作业',
        name: 'detail',
        display: false,
        module: 'work',
        icon: 'file-text',
        component: () => import('/src/pages/work/detail.vue'),
        props: true,
        meta: {
            title: '通关作业 — 鸢鸢相抱 · YuanHub',
            feature: FEATURE_KEYS.WORK_SYSTEM,
            featureFallback: '/'
        }
    },
    {
        path: '/work/:id/edit',
        text: '编辑作业',
        name: 'work-edit',
        display: false,
        module: 'work',
        icon: 'file-pen-line',
        component: () => import('/src/pages/work/editor.vue'),
        props: true,
        meta: {
            title: '编辑作业 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            feature: FEATURE_KEYS.WORK_SYSTEM,
            featureFallback: '/'
        }
    },
    {
        path: '/cart',
        text: '广陵账房 · 礼包计算器',
        name: 'cart',
        display: true,
        module: 'tools',
        icon: 'shopping-cart',
        component: () => import('/src/pages/tools/cart.vue'),
        meta: {
            title: '广陵账房 · 礼包计算器 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/stronghold',
        text: '据点速查',
        name: 'stronghold',
        display: true,
        module: 'tools',
        icon: 'map',
        component: () => import('/src/pages/tools/stronghold.vue'),
        meta: {
            title: '据点速查 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/taishan',
        text: '泰山府镇守',
        name: 'taishan',
        display: true,
        module: 'tools',
        icon: 'castle',
        component: () => import('/src/pages/tools/taishan.vue'),
        meta: {
            requiresBeta: true,
            requiresAuth: true,
            title: '泰山府镇守 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/inventory',
        text: '库存',
        name: 'inventory',
        display: true,
        module: 'tools',
        icon: 'package-open',
        component: () => import('/src/pages/inventory/index.vue'),
        meta: {
            requiresBeta: true,
            requiresAuth: true,
            title: '库存 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/operator',
        text: '密探',
        name: 'operator',
        display: true,
        module: 'tools',
        icon: 'users',
        component: () => import('/src/pages/operator/index.vue'),
        meta: {
            requiresBeta: true,
            requiresAuth: true,
            title: '密探名册 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/recruitment',
        text: '招募档案',
        name: 'recruitment',
        display: true,
        module: 'tools',
        icon: 'scroll-text',
        component: () => import('/src/pages/recruitment/index.vue'),
        meta: {
            feature: FEATURE_KEYS.RECRUITMENT_ARCHIVE,
            requiresAuth: true,
            requiresBeta: true,
            featureFallback: '/',
            title: '招募档案 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/operator/share/:token?',
        text: '密探 BOX 分享',
        name: 'operator-share',
        display: false,
        module: 'tools',
        icon: 'share-2',
        component: () => import('/src/pages/operator/share.vue'),
        meta: {
            title: '密探 BOX 分享 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/star/share/:token?',
        text: '星石背包分享',
        name: 'star-share',
        display: false,
        module: 'tools',
        icon: 'share-2',
        component: () => import('/src/pages/star/share.vue'),
        meta: { title: '星石背包分享 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/star',
        text: '我的星石',
        name: 'star',
        display: true,
        module: 'tools',
        icon: 'gem',
        component: () => import('/src/pages/star/index.vue'),
        meta: {
            requiresBeta: true,
            requiresAuth: true,
            title: '星石 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/operator/quick',
        text: '快捷录入',
        name: 'operator-quick',
        display: false,
        module: 'tools',
        icon: 'zap',
        component: () => import('/src/pages/operator/quick.vue'),
        meta: {
            requiresBeta: true,
            requiresAuth: true,
            title: '快捷录入 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/operator/admin',
        text: '密探图鉴管理',
        name: 'operator-admin',
        display: false,
        module: 'tools',
        icon: 'shield',
        component: () => import('/src/pages/operator/admin.vue'),
        meta: {
            title: '密探图鉴管理 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiredPermission: 'operator_catalog:write'
        }
    },
    {
        path: '/inventory/admin',
        text: '道具目录',
        name: 'item-catalog-admin',
        display: false,
        module: 'admin',
        icon: 'shield',
        component: () => import('/src/pages/inventory/admin.vue'),
        meta: {
            title: '道具目录 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiredPermission: 'operator_catalog:write'
        }
    },
    {
        path: '/recruitment/admin',
        text: '招募卡池管理',
        name: 'recruitment-admin',
        display: false,
        module: 'tools',
        icon: 'shield',
        component: () => import('/src/pages/recruitment/admin.vue'),
        meta: {
            title: '招募卡池管理 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiredPermission: 'recruitment_catalog:write'
        }
    },
    { path: '/admin/recruitment-access', redirect: '/manage', display: false },
    {
        path: '/level/admin',
        text: '关卡管理',
        name: 'level-admin',
        display: false,
        module: 'tools',
        icon: 'book-open',
        component: () => import('/src/pages/level/admin.vue'),
        meta: {
            title: '关卡管理 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiredPermission: 'level_catalog:write'
        }
    },
    {
        path: '/demo',
        text: '养成规划演示',
        name: 'demo-growth-planner',
        display: false,
        module: 'demo',
        icon: 'target',
        component: () => import('/src/pages/demo/index.vue'),
        meta: {
            title: '养成规划演示 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/promo',
        text: 'YuanHub 宣传页',
        name: 'promo',
        display: false,
        module: 'promo',
        icon: 'share-2',
        component: () => import('/src/pages/promo/index.vue'),
        meta: {
            title: 'YuanHub 宣传页 — 鸢鸢相抱'
        }
    },
    {
        path: '/install',
        text: '添加到桌面',
        name: 'install',
        display: false,
        module: 'help',
        icon: 'download',
        component: () => import('/src/pages/install/index.vue'),
        meta: {
            title: '添加到桌面 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/login',
        text: '登录',
        name: 'login',
        display: false,
        module: 'user',
        icon: 'log-in',
        component: () => import('/src/pages/user/login.vue'),
        meta: {
            title: '登录 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/register',
        text: '注册',
        name: 'register',
        display: false,
        module: 'user',
        icon: 'user-plus',
        component: () => import('/src/pages/user/register.vue'),
        meta: {
            title: '注册 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/forgot',
        text: '找回密码',
        name: 'forgot',
        display: false,
        module: 'user',
        icon: 'key-round',
        component: () => import('/src/pages/user/forgot.vue'),
        meta: {
            title: '找回密码 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/forbidden',
        text: '无权限',
        name: 'forbidden',
        display: false,
        module: 'user',
        icon: 'shield-alert',
        component: () => import('/src/pages/user/forbidden.vue'),
        meta: {
            title: '无权限 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true
        }
    },
    {
        path: '/user/profile',
        text: '账号与连接码',
        name: 'profile',
        display: false,
        module: 'user',
        icon: 'user',
        component: () => import('/src/pages/user/profile.vue'),
        meta: {
            title: '账号与连接码 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true
        }
    },
    {
        path: '/manage',
        text: '管理工作台',
        name: 'manage',
        display: false,
        module: 'admin',
        icon: 'layout-dashboard',
        component: () => import('/src/pages/admin/index.vue'),
        meta: {
            title: '管理工作台 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiresManagement: true
        }
    },
    {
        path: '/feedback',
        text: '反馈中心',
        name: 'feedback-center',
        display: false,
        module: 'user',
        icon: 'flag',
        component: () => import('/src/pages/feedback/index.vue'),
        meta: {
            title: '反馈中心 · 我的反馈 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true
        }
    },
    {
        path: '/feedback/plaza',
        display: false,
        redirect: { path: '/feedback', query: {}, replace: true }
    },
    {
        path: '/roadmap',
        text: '发展规划',
        name: 'roadmap',
        display: false,
        module: 'user',
        icon: 'map',
        component: () => import('/src/pages/roadmap/index.vue'),
        meta: { title: '发展规划 — 鸢鸢相抱 · YuanHub' }
    },
    {
        path: '/co-creation/admin',
        text: '开发目标管理',
        name: 'development-goal-admin',
        display: false,
        module: 'admin',
        redirect: '/manage'
    },
    {
        path: '/co-creation',
        text: '大饼中心',
        name: 'co-creation',
        display: false,
        module: 'user',
        icon: 'users-round',
        redirect: { path: '/changelog', query: {}, replace: true }
    },
    {
        path: '/feedback/manage',
        text: '待处理反馈',
        name: 'feedback-manage',
        display: false,
        module: 'user',
        icon: 'inbox',
        component: () => import('/src/pages/feedback/manage.vue'),
        meta: {
            title: '反馈中心 · 反馈工作台 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiresFeedbackManage: true
        }
    },
    {
        path: '/maayuan-diagnostics',
        text: 'MaaYuan 诊断',
        name: 'maayuan-diagnostics',
        display: false,
        module: 'user',
        icon: 'inbox',
        component: () => import('/src/pages/maayuan-diagnostics/index.vue'),
        meta: {
            title: 'MaaYuan 诊断 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiresFeedbackManage: true
        }
    },
    {
        path: '/feedback/admin',
        text: '反馈权限管理',
        name: 'feedback-access-admin',
        display: false,
        module: 'user',
        icon: 'shield',
        component: () => import('/src/pages/feedback/admin.vue'),
        meta: {
            title: '反馈中心 · 权限配置 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiredPermission: 'admin:feedback_access:manage'
        }
    },
    {
        path: '/admin/roles',
        text: '管理员角色',
        name: 'admin-roles',
        display: false,
        module: 'user',
        icon: 'users-round',
        component: () => import('/src/pages/admin/roles.vue'),
        meta: {
            title: '管理员角色 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiredPermission: 'admin:role:manage'
        }
    },
    {
        path: '/admin/audit',
        text: '管理员审计',
        name: 'admin-audit',
        display: false,
        module: 'user',
        icon: 'scroll-text',
        component: () => import('/src/pages/admin/audit.vue'),
        meta: {
            title: '管理员审计 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiredPermission: 'admin:audit:read'
        }
    },
    {
        path: '/changelog',
        text: '更新日志',
        name: 'changelog',
        display: true,
        module: 'site',
        icon: 'scroll-text',
        component: () => import('/src/pages/changelog/index.vue'),
        meta: {
            title: '更新日志 — 鸢鸢相抱 · YuanHub'
        }
    },
    {
        path: '/admin/changelog',
        text: '更新日志管理',
        name: 'admin-changelog',
        display: false,
        module: 'admin',
        icon: 'file-pen-line',
        component: () => import('/src/pages/changelog/admin.vue'),
        meta: {
            title: '更新日志管理 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true,
            requiredAnyPermission: ['changelog:write', 'changelog:review']
        }
    },
    {
        path: '/help', name: 'help', text: '帮助中心', display: false, module: 'site',
        component: () => import('/src/pages/help/index.vue'),
        meta: { title: '帮助中心 — YuanHub' }
    },
    {
        path: '/help/:id', name: 'help-article', display: false, module: 'site',
        component: () => import('/src/pages/help/article.vue'),
        meta: { title: '帮助文章 — YuanHub' }
    },
    {
        path: '/admin/help', name: 'admin-help', text: '帮助中心管理', display: false, module: 'admin',
        component: () => import('/src/pages/help/admin.vue'),
        meta: { title: '帮助中心管理 — YuanHub', requiresAuth: true, requiredPermission: 'help_center:write' }
    },
    {
        path: '/notifications',
        text: '通知中心',
        name: 'notifications',
        display: false,
        module: 'user',
        icon: 'bell',
        component: () => import('/src/pages/notifications/index.vue'),
        meta: {
            title: '通知中心 — 鸢鸢相抱 · YuanHub',
            requiresAuth: true
        }
    },
    {
        path: '/:pathMatch(.*)*', name: 'not-found', text: '页面未找到', display: false, module: 'site', icon: 'circle-help',
        component: () => import('/src/pages/site/not-found.vue'),
        meta: { title: '页面未找到 — 鸢鸢相抱 · YuanHub' }
    }
]
