import { FEATURE_KEYS, isFeatureEnabled } from '../config/features.js'
import { CalendarDays, BookOpen, BookUser, FilePenLine, KeyRound, Layers3, Link2, Logs, ShieldCheck, Ticket } from '@lucide/vue'
import {
  ADMIN_PERMISSIONS,
  canManageAnyFeedback,
  hasAnyAdminCapability,
  hasPermission
} from './authPermissions.js'

export const ADMIN_TOOL_GROUPS = Object.freeze([
  { key: 'feedback', label: '反馈工作区' },
  { key: 'content', label: '内容维护' },
  { key: 'platform', label: '平台设置' }
])

const ADMIN_TOOLS = Object.freeze([
  {
    key: 'ledger-catalog', to: '/admin/ledger', label: '广陵账房管理',
    description: '维护公共礼包、累充活动与默认参考汇率', group: 'content', icon: BookOpen,
    isVisible: access => hasPermission(access, ADMIN_PERMISSIONS.LEDGER_CATALOG_WRITE)
  },
  {
    key: 'beta-manage', to: '/admin/beta', label: '内测管理',
    description: '查看预留与候补、暂停新增及扩大体验容量', group: 'platform', icon: ShieldCheck,
    isVisible: access => hasPermission(access, ADMIN_PERMISSIONS.BETA_MANAGE)
  },
  {
    key: 'feedback-manage',
    to: '/feedback/manage',
    label: '待处理反馈',
    description: '查看、回复和处理授权板块的反馈工单',
    group: 'feedback',
    icon: ShieldCheck,
    isVisible: canManageAnyFeedback
  },
  {
    key: 'maayuan-diagnostics',
    to: '/maayuan-diagnostics',
    label: 'MaaYuan 诊断',
    description: '查看诊断问题、事件和图片证据',
    group: 'feedback',
    icon: Logs,
    isVisible: canManageAnyFeedback
  },
  {
    key: 'feedback-access',
    to: '/feedback/admin',
    label: '反馈授权',
    description: '配置反馈通知接收人和工单处理范围',
    group: 'feedback',
    icon: Link2,
    isVisible: function (access) {
      return hasPermission(access, ADMIN_PERMISSIONS.FEEDBACK_ACCESS_MANAGE)
    }
  },
  {
    key: 'operator-catalog',
    to: '/operator/admin',
    label: '公共密探图鉴',
    description: '维护全站公共密探字典和导入校验数据',
    group: 'content',
    icon: BookUser,
    isVisible: function (access) {
      return hasPermission(access, ADMIN_PERMISSIONS.OPERATOR_CATALOG_WRITE)
    }
  },
  {
    key: 'item-catalog', to: '/inventory/admin', label: '道具目录',
    description: '新增道具，调整名称、分类和图标', group: 'content', icon: Layers3,
    isVisible: access => hasPermission(access, ADMIN_PERMISSIONS.OPERATOR_CATALOG_WRITE)
  },
  {
    key: 'activity-calendar', to: '/calendar/admin', label: '活动日历管理',
    description: '维护公共活动日程、日期与启用状态', group: 'content', icon: CalendarDays,
    isVisible: access => isFeatureEnabled(FEATURE_KEYS.ACTIVITY_CALENDAR) && hasPermission(access, ADMIN_PERMISSIONS.ACTIVITY_CALENDAR_WRITE)
  },
  {
    key: 'redeem-codes', to: '/redeem-codes/admin', label: '兑换码管理',
    description: '录入兑换码、设置有效期与启用状态', group: 'content', icon: Ticket,
    isVisible: access => isFeatureEnabled(FEATURE_KEYS.REDEEM_CODES) && hasPermission(access, ADMIN_PERMISSIONS.ACTIVITY_CALENDAR_WRITE)
  },
  {
    key: 'achievement-catalog', to: '/achievement/admin', label: '成就目录管理',
    description: '导入或编辑成就，发布后玩家可记录完成状态', group: 'content', icon: BookOpen,
    isVisible: access => hasPermission(access, ADMIN_PERMISSIONS.ARCHIVE_ACCESS) && hasPermission(access, ADMIN_PERMISSIONS.ACHIEVEMENT_CATALOG_WRITE)
  },
  {
    key: 'bond-catalog', to: '/bonds/admin', label: '羁绊目录管理',
    description: '维护成员、行动与天气，预览并发布公共羁绊目录', group: 'content', icon: Link2,
    isVisible: access => hasPermission(access, ADMIN_PERMISSIONS.ARCHIVE_ACCESS) && hasPermission(access, ADMIN_PERMISSIONS.BOND_CATALOG_WRITE)
  },
  {
    key: 'recruitment-catalog', to: '/recruitment/admin', label: '招募卡池管理',
    description: '维护公共卡池、UP 名单和占位密探对应关系', group: 'content', icon: Layers3,
    isVisible: access => hasPermission(access, ADMIN_PERMISSIONS.RECRUITMENT_CATALOG_WRITE)
  },
  {
    key: 'level-catalog',
    to: '/level/admin',
    label: '关卡管理',
    description: '维护全站公共关卡、分类和开放状态',
    group: 'content',
    icon: BookOpen,
    isVisible: function (access) {
      return hasPermission(access, ADMIN_PERMISSIONS.LEVEL_CATALOG_WRITE)
    }
  },
  {
    key: 'changelog',
    to: '/admin/changelog',
    label: '更新日志',
    description: '编写、审核和发布站点更新日志',
    group: 'content',
    icon: FilePenLine,
    isVisible: function (access) {
      return hasPermission(access, ADMIN_PERMISSIONS.CHANGELOG_WRITE) || hasPermission(access, ADMIN_PERMISSIONS.CHANGELOG_REVIEW)
    }
  },
  {
    key: 'help-center', to: '/admin/help', label: '帮助中心',
    description: '编辑、预览和发布常见问题', group: 'content', icon: BookOpen,
    isVisible: access => hasPermission(access, ADMIN_PERMISSIONS.HELP_CENTER_WRITE)
  },
  {
    key: 'admin-roles',
    to: '/admin/roles',
    label: '角色管理',
    description: '管理平台管理员和超级管理员角色绑定',
    group: 'platform',
    icon: KeyRound,
    isVisible: function (access) {
      return hasPermission(access, ADMIN_PERMISSIONS.ROLE_MANAGE)
    }
  },
  {
    key: 'admin-audit',
    to: '/admin/audit',
    label: '审计记录',
    description: '查看角色和反馈授权的变更记录',
    group: 'platform',
    icon: Logs,
    isVisible: function (access) {
      return hasPermission(access, ADMIN_PERMISSIONS.AUDIT_READ)
    }
  }
])

export function isManagementRoute(path) {
  const normalizedPath = path?.replace(/\/+$/, '')
  return normalizedPath === '/manage' || ADMIN_TOOLS.some(tool => tool.to === normalizedPath || normalizedPath?.startsWith(tool.to + '/'))
}

export function getVisibleAdminTools(access) {
  return ADMIN_TOOLS.filter(function (tool) { return tool.isVisible(access) })
}

export function getVisibleAdminToolGroups(access) {
  const visible = getVisibleAdminTools(access)
  return ADMIN_TOOL_GROUPS.map(function (group) {
    return {
      key: group.key,
      label: group.label,
      tools: visible.filter(function (tool) { return tool.group === group.key })
    }
  }).filter(function (group) { return group.tools.length > 0 })
}

export function hasManagementCapability(access) {
  return hasAnyAdminCapability(access)
}
