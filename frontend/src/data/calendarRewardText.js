// 奖励文本格式（维护者粘贴用，也是编辑器唯一的输入形式）：
//   ## 分组标题        以 ## 开头新建分组，标题可带条件，如「## 星级奖励 · 180 星」
//   〔类型〕名称 ×数量  每行一项；类型可省略；数量写在 × 后，可带单位（×4 话）
// 第一个分组之前的奖励归入「奖励」分组。全角/半角括号与 x、X、* 均接受。
const ITEM = /^(?:[〔【\[［(（]\s*([^〕】\]］)）]+?)\s*[〕】\]］)）])?\s*(.*?)(?:\s*[×xX*＊]\s*(\d+(?:\s*\S+)?))?$/

export const LIMITS = {
  maxGroups: 30,
  maxItems: 200,
  maxGroupTitle: 30,
  maxType: 12,
  maxName: 40,
  maxText: 65536,
}

export function parseRewardText(text) {
  if (text.length > LIMITS.maxText) {
    return { groups: [], errors: [{ line: 1, message: `奖励文本超过 ${LIMITS.maxText} 字` }] }
  }
  const groups = []
  const errors = []
  let current = null
  let itemTotal = 0

  text.split('\n').forEach((raw, index) => {
    const line = raw.trim()
    if (!line) return

    if (line.startsWith('#')) {
      const title = line.replace(/^#+\s*/, '').trim()
      if (!title) {
        errors.push({ line: index + 1, message: '分组标题为空' })
        return
      }
      if (title.length > LIMITS.maxGroupTitle) {
        errors.push({ line: index + 1, message: `分组标题超过 ${LIMITS.maxGroupTitle} 字` })
        return
      }
      current = { title, items: [] }
      groups.push(current)
      return
    }

    const match = line.match(ITEM)
    const type = match?.[1]?.trim() || ''
    const name = match?.[2]?.trim() || ''
    const amount = match?.[3]?.replace(/\s+/g, ' ').trim() || ''

    if (!name) {
      errors.push({ line: index + 1, message: '奖励名称为空' })
      return
    }
    if (type.length > LIMITS.maxType) {
      errors.push({ line: index + 1, message: `奖励类型超过 ${LIMITS.maxType} 字` })
      return
    }
    if (name.length > LIMITS.maxName) {
      errors.push({ line: index + 1, message: `奖励名称超过 ${LIMITS.maxName} 字` })
      return
    }

    if (!current) {
      current = { title: '奖励', items: [] }
      groups.push(current)
    }
    current.items.push({ type, name, amount })
    itemTotal += 1
  })

  const nonEmptyGroups = groups.filter(group => group.items.length > 0)
  if (nonEmptyGroups.length > LIMITS.maxGroups) {
    errors.push({ line: 1, message: `分组数超过上限（最多 ${LIMITS.maxGroups} 组）` })
  }
  if (itemTotal > LIMITS.maxItems) {
    errors.push({ line: 1, message: `奖励总数超过上限（最多 ${LIMITS.maxItems} 项）` })
  }

  return { groups: nonEmptyGroups, errors }
}

export function splitGroupTitle(title) {
  const idx = title.indexOf('·')
  if (idx === -1) return { main: title, condition: '' }
  const main = title.slice(0, idx).trim()
  const condition = title.slice(idx + 1).trim()
  if (!main || !condition) return { main: title, condition: '' }
  return { main, condition }
}

export const itemLabel = item => (item.amount ? `${item.name} ×${item.amount}` : item.name)
export const itemDisplayText = item => {
  const prefix = item.type ? `〔${item.type}〕` : ''
  return `${prefix}${itemLabel(item)}`
}
export const countItems = groups => groups.reduce((sum, group) => sum + group.items.length, 0)
