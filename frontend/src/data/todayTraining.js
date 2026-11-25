import { PLANNER_RULES } from './cultivationPlanner.js'
import { TRAINING_DAILY_LIMIT, TRAINING_GROUPS } from './operatorTraining.js'

const statuses = ['ready', 'no_schedule', 'no_day', 'invalid', 'needs_recalculation', 'unsupported', 'daily_limit']
const integer = (value, max) => Number.isSafeInteger(value) && value >= 0 && value <= max
function validItems(items, source = false) {
  return Array.isArray(items) && items.length <= 44 && new Set(items.map(item => item?.id)).size === items.length && items.every(item => {
    const group = TRAINING_GROUPS.find(group => group.id === item?.group_id)
    return group && integer(item.stage_level, group.stages.length) && item.stage_level > 0 && item.id === `${group.id}-${item.stage_level}` &&
      integer(item.count, 6) && integer(item.completed_count, 6) && item.cost_per === 20 &&
      (source ? item.count > 0 && item.completed_count === 0 : item.count > 0 || item.completed_count > 0)
  }) && (!source || TRAINING_GROUPS.every(group => items.filter(item => item.group_id === group.id).reduce((sum, item) => sum + item.count, 0) <= 6))
}

export function decodeDailyTraining(value, account, plan, date) {
  const reserveTasks = value && Object.hasOwn(value, 'reserve_tasks') ? value.reserve_tasks : []
  const scheduleAdopted = value && Object.hasOwn(value, 'schedule_adopted') ? value.schedule_adopted : value?.version > 0
  if (!value || value.account_id !== account || value.plan_id !== plan || value.date !== date ||
      !integer(value.version, Number.MAX_SAFE_INTEGER) || typeof value.needs_update !== 'boolean' ||
      !statuses.includes(value.source?.status) || !integer(value.source?.revision, Number.MAX_SAFE_INTEGER) ||
      !validItems(value.source?.items, true) || !validItems(value.tasks) || !validItems(reserveTasks) ||
      typeof scheduleAdopted !== 'boolean' || (!scheduleAdopted && (value.tasks.length || value.needs_update)) ||
      (!value.version && (scheduleAdopted || reserveTasks.length)) ||
      TRAINING_GROUPS.some(group => groupAttempts([...value.tasks, ...reserveTasks], group.id) > TRAINING_DAILY_LIMIT)) {
    throw new Error('历练待办的账号、日期或格式不匹配，请重新读取。')
  }
  return { ...value, reserve_tasks: reserveTasks, schedule_adopted: scheduleAdopted }
}

const groupAttempts = (items, group) => items.filter(item => item.group_id === group)
  .reduce((sum, item) => sum + Math.max(item.count, item.completed_count), 0)

export function sameTrainingTargets(planned, saved) {
  const targets = saved.filter(item => item.count > 0)
  return planned.length === targets.length && planned.every(item => targets.some(target => target.id === item.id && target.count === item.count))
}

export function recommendReserveTraining(plan, source, tasks, reserveTasks, missing) {
  const sourceCounts = new Map(source.map(item => [item.id, item.count]))
  const completed = new Map(reserveTasks.map(item => [item.id, item.completed_count]))
  const groups = [...plan.groups].sort((a, b) => b.days - a.days)
  const capacity = new Map(groups.map(({ id }) => {
    const projected = groupAttempts(source, id) + tasks.filter(task => task.group_id === id)
      .reduce((sum, task) => sum + Math.max(0, task.completed_count - (sourceCounts.get(task.id) || 0)), 0)
    const history = reserveTasks.filter(task => task.group_id === id).reduce((sum, task) => sum + task.completed_count, 0)
    return [id, Math.max(0, TRAINING_DAILY_LIMIT - Math.max(projected, groupAttempts(tasks, id)) - history)]
  }))
  const items = new Map()
  // Cover distinct material gaps first, then fill any remaining daily runs with those same stages.
  for (const fill of [false, true]) {
    for (const group of groups) {
      for (const stage of group.stages) {
        if (!missing) return [...items.values()]
        const id = `${group.id}-${stage.level}`
        const previous = items.get(id)?.count || 0
        const free = Math.max(0, (completed.get(id) || 0) - previous)
        const available = capacity.get(group.id)
        const count = Math.min(missing, available + free, fill ? missing : stage.runs - previous)
        if (count <= 0) continue
        items.set(id, { id, group_id: group.id, stage_level: stage.level, count: previous + count,
          cost_per: PLANNER_RULES.trialStamina, completed_count: 0 })
        capacity.set(group.id, available - Math.max(0, count - free))
        missing -= count
      }
    }
  }
  return [...items.values()]
}

export function trainingTaskView(item) {
  const group = TRAINING_GROUPS.find(group => group.id === item.group_id)
  const remaining = Math.max(0, item.count - item.completed_count)
  return { ...item, name: group.name + '历练', stage: group.id === 'experience' ? group.stages[item.stage_level - 1].name.replace(/历练$/, '') : item.stage_level + ' 层',
    remaining, done: remaining === 0, displayCount: remaining || item.completed_count }
}

export const dailyTrainingStatus = {
  daily_limit: '新方案加上已完成或储备补足次数超过同类历练每日 6 次，请调整待办或规划。',
  no_schedule: '尚未保存体力日程，去养成页生成并保存。',
  no_day: '已保存日程中没有今天的安排。',
  invalid: '今日方案暂不可执行，请先在养成页修正。',
  needs_recalculation: '日程有待重算的修改，请先在养成页更新。',
  unsupported: '日程版本暂不支持，请更新页面或重新保存日程。'
}
