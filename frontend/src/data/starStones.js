// Canonical main/support names are generated from YuanStar data/star_catalog.json.
export { MAIN_STAR_OPTIONS, ASSIST_STAR_OPTIONS } from './starCatalog.js'
import wearRestrictions from '../../../backend/src/main/resources/star/wear-restrictions.json' with { type: 'json' }
import { canonicalSubProf, subProfList, tokens } from '../utils/operatorFilters.js'

export const ASSIST_STAR_DESCRIPTIONS = {
  红鸾: '受治疗加成+',
  阴煞: '地/水属性增伤+',
  天魁: '地属性增伤+',
  八座: '地/水属性抗性+',
  陀螺: '地属性抗性+',
  地劫: '技能免伤+',
  解神: '技能增伤+',
  禄存: '普攻免伤+',
  文曲: '普攻增伤+',
  天钺: '水属性增伤+',
  火星: '水属性抗性+',
  文昌: '治疗加成+',
  天巫: '火/风属性增伤+',
  左辅: '火属性增伤+',
  铃星: '火属性抗性+',
  恩光: '火/风属性抗性+',
  三台: '阴/阳属性增伤+',
  擎羊: '阳属性增伤+',
  天贵: '阴/阳属性抗性+',
  天姚: '阳属性抗性+',
  天马: '阴属性增伤+',
  天刑: '阴属性抗性+',
  右弼: '风属性增伤+',
  地空: '风属性抗性+'
}

// 部分星石只允许装备到指定职业或属性的密探。
export const STAR_STONE_RESTRICTIONS = Object.fromEntries(Object.entries(wearRestrictions).map(([name, rule]) => [
  name, rule.subProf ? { subProf: rule.subProf.map(canonicalSubProf) } : { prof: rule.prof }
]))

export function starWearRestrictionReason(starName, operator) {
  if (!Object.hasOwn(STAR_STONE_RESTRICTIONS, starName)) return ''
  const restriction = STAR_STONE_RESTRICTIONS[starName]
  const values = (restriction.subProf ? subProfList(operator) : tokens(operator?.prof)).filter(value => value !== '未知')
  const allowed = restriction.subProf || restriction.prof
  if (values.some(value => allowed.includes(value))) return ''
  const reason = wearRestrictions[starName].reason
  return values.length ? reason : `缺少${restriction.subProf ? '从属' : '属性'}资料，${reason}`
}

export function isStarStoneAllowedForOperator(starName, operator) {
  return !starWearRestrictionReason(starName, operator)
}
