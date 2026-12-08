// 保留区域与属性分组；各组只记录本站道具的展示顺序。
export const GAME_BAG_ITEM_IDS = Object.freeze([
  'chendengzhiying',
  'shizimiaozhiying',
  'zhuangjinboli',
  'chuqiquegu',
  'liutaobingshu',
  'bingshuquanjuan',
  'bingshucanjuan',
  'fujunhaitang',
  'panlonggu',
  'yinwendao',
  'yuguidun',
  'xijiaogong',
  'menghunlan',
  'zhentiangu',
  'qingtongdao',
  'caiwendun',
  'tietaigong',
  'zuigucao',
  'qingtingyan',
  'ziyunying',
  'yingqiongyao',
  'jincuodao',
  'diguanghe',
  'yuanyu',
  'jianjia',
  'beihuifengshan',
  'xianmenshan',
  'yushan',
  'jinsishan',
  'cuishan',
  'juanshan',
  'mulanzhuilu',
  'bawanglei',
  'lingshanquan',
  'baimozhijiu',
  'qingjiu',
  'zhuojiu',
  'xinghanjing',
  'shuijing',
  'baoshijing',
  'liujinjing',
  'liubojing',
  'tongjing',
  'jieyangping',
  'jiezheping',
  'jiezhuping',
  'gongguoge',
  'shanebu',
  'jinsuanchou',
  'gusuanchou',
  'huaiyinjinsuo',
  'yangmingjinsuo',
  'tianfengjinsuo',
  'huoyuanjinsuo',
  'shuixinjinsuo',
  'zaidijinsuo',
  'mazi',
  'jizhi',
  'sherou',
  'zhuyu',
  'tianjifuchuan',
  'fuchuan',
  'baijinbi'
])

export const FRONTEND_HIDDEN_ITEM_IDS = Object.freeze([])

export const BIRD_FOOD_ORDER_PRESETS = Object.freeze([
  { id: 'backpack', label: '背包顺序', itemIds: ['mazi', 'jizhi', 'sherou', 'zhuyu'] },
  { id: 'game', label: '游戏顺序', itemIds: ['sherou', 'mazi', 'zhuyu', 'jizhi'] }
])

const GAME_BAG_POSITION = new Map(GAME_BAG_ITEM_IDS.map(function (id, index) { return [id, index] }))
const STOCK_EDIT_LEADING_RESOURCE_IDS = ['tianjifuchuan', 'fuchuan', 'baijinbi']
const RESOURCE_SUBCATEGORIES = Object.freeze([
  { id: 'draw-resources', name: '抽卡资源', categories: ['招募道具', '货币'] },
  { id: 'bird-food-pack', name: '鸟食礼包', categories: ['鸟食'] },
  { id: 'divination-stone', name: '命盘&星石', categories: ['命盘材料', '星石材料'] },
  { id: 'agent-experience', name: '密探经验', categories: ['密探突破材料'], itemIds: ['liutaobingshu', 'bingshuquanjuan', 'bingshucanjuan'] }
])
const CULTIVATION_SUBGROUPS = Object.freeze([
  { id: 'fire-wind', name: '火&风', itemIds: ['beihuifengshan', 'xianmenshan', 'yushan', 'jinsishan', 'cuishan', 'juanshan'] },
  { id: 'earth-water', name: '地&水', itemIds: ['mulanzhuilu', 'bawanglei', 'lingshanquan', 'baimozhijiu', 'qingjiu', 'zhuojiu'] },
  { id: 'yin-yang', name: '阴&阳', itemIds: ['xinghanjing', 'shuijing', 'baoshijing', 'liujinjing', 'liubojing', 'tongjing'] }
])
const LEVEL_BREAKTHROUGH_SUBGROUPS = Object.freeze([
  { id: 'tier-1', name: '', itemIds: ['fujunhaitang', 'panlonggu', 'yinwendao', 'yuguidun', 'xijiaogong'] },
  { id: 'tier-2', name: '', itemIds: ['menghunlan', 'zhentiangu', 'qingtongdao', 'caiwendun', 'tietaigong', 'zuigucao'] },
  { id: 'tier-3', name: '', itemIds: ['qingtingyan', 'ziyunying', 'yingqiongyao', 'jincuodao', 'diguanghe', 'yuanyu', 'jianjia'] }
])
const AGENT_EXPERIENCE_IDS = new Set(RESOURCE_SUBCATEGORIES[3].itemIds)

export function sortItemsByGameOrder(entries) {
  return entries
    .map(function (entry, index) { return { entry: entry, sourceIndex: index } })
    .sort(function (a, b) {
      const aPosition = GAME_BAG_POSITION.has(a.entry.id) ? GAME_BAG_POSITION.get(a.entry.id) : Infinity
      const bPosition = GAME_BAG_POSITION.has(b.entry.id) ? GAME_BAG_POSITION.get(b.entry.id) : Infinity
      return aPosition - bPosition || a.sourceIndex - b.sourceIndex
    })
    .map(function (wrapped) { return wrapped.entry })
}

export function visibleInventoryItems(entries) {
  const hiddenIds = new Set(FRONTEND_HIDDEN_ITEM_IDS)
  return entries.filter(function (entry) { return !hiddenIds.has(entry.id) })
}

export function resourceEquivalents(counts) {
  return {
    fuchuanPity: (counts.fuchuan || 0) / 40,
    tianjiPity: (counts.tianjifuchuan || 0) / 40,
    baijinbiDraws: Math.floor((counts.baijinbi || 0) / 200),
    zhuyuWhiteCoin: (counts.zhuyu || 0) * 50
  }
}

export function sortStockEditItems(entries, birdFoodOrder = 'backpack') {
  const preset = BIRD_FOOD_ORDER_PRESETS.find(function (order) { return order.id === birdFoodOrder }) || BIRD_FOOD_ORDER_PRESETS[0]
  const leadingIds = [...preset.itemIds, ...STOCK_EDIT_LEADING_RESOURCE_IDS]
  const leadingPosition = new Map(leadingIds.map(function (id, index) { return [id, index] }))
  return sortItemsByGameOrder(entries).sort(function (a, b) {
    const aPosition = leadingPosition.has(a.id) ? leadingPosition.get(a.id) : Infinity
    const bPosition = leadingPosition.has(b.id) ? leadingPosition.get(b.id) : Infinity
    return aPosition - bPosition
  })
}

export function groupItemsByCategory(entries, categoryOrder, categoryAliases) {
  const groups = new Map()
  entries.forEach(function (entry) {
    const sourceCategory = entry.category || '未分类'
    const category = (categoryAliases && categoryAliases[sourceCategory]) || sourceCategory
    if (!groups.has(category)) groups.set(category, [])
    groups.get(category).push(entry)
  })

  const order = new Map((categoryOrder || []).map(function (category, index) { return [category, index] }))
  return Array.from(groups, function ([name, categoryEntries], sourceIndex) {
    return { id: name, name: name, entries: categoryEntries, sourceIndex: sourceIndex }
  }).sort(function (a, b) {
    const aPosition = order.has(a.name) ? order.get(a.name) : Infinity
    const bPosition = order.has(b.name) ? order.get(b.name) : Infinity
    return aPosition - bPosition || a.sourceIndex - b.sourceIndex
  }).map(function (section) {
    return { id: section.id, name: section.name, entries: section.entries }
  })
}

export function buildItemCategorySections(entries) {
  entries = sortItemsByGameOrder(entries)
  const resourceSubsections = RESOURCE_SUBCATEGORIES.map(function (subcategory) {
    return {
      id: subcategory.id,
      name: subcategory.name,
      entries: entries.filter(entry => subcategory.categories.includes(entry.category) &&
        (!subcategory.itemIds || subcategory.itemIds.includes(entry.id)))
    }
  })
  const cultivationEntries = entries.filter(function (entry) { return entry.category === '修为进阶材料' })
  const cultivationSubgroups = CULTIVATION_SUBGROUPS.map(function (subgroup) {
    return {
      id: subgroup.id,
      name: subgroup.name,
      entries: cultivationEntries.filter(entry => subgroup.itemIds.includes(entry.id))
    }
  })
  const otherCultivation = cultivationEntries.filter(entry => !CULTIVATION_SUBGROUPS.some(group => group.itemIds.includes(entry.id)))
  if (otherCultivation.length) cultivationSubgroups.push({ id: 'other', name: '其他', entries: otherCultivation })
  const levelBreakthroughEntries = entries.filter(function (entry) {
    return entry.category === '密探突破材料' && !AGENT_EXPERIENCE_IDS.has(entry.id)
  })
  const levelBreakthroughSubgroups = LEVEL_BREAKTHROUGH_SUBGROUPS.map(function (subgroup) {
    return {
      id: subgroup.id,
      name: subgroup.name,
      entries: levelBreakthroughEntries.filter(entry => subgroup.itemIds.includes(entry.id))
    }
  })
  const groupedLevelIds = new Set(LEVEL_BREAKTHROUGH_SUBGROUPS.flatMap(function (subgroup) { return subgroup.itemIds }))
  levelBreakthroughSubgroups[levelBreakthroughSubgroups.length - 1].entries.push(
    ...levelBreakthroughEntries.filter(function (entry) { return !groupedLevelIds.has(entry.id) })
  )
  const developmentSubsections = [
    {
      id: 'cultivation',
      name: '修为进阶材料',
      entries: cultivationEntries,
      subgroups: cultivationSubgroups.filter(subgroup => subgroup.entries.length > 0)
    },
    {
      id: 'level-breakthrough',
      name: '等级突破材料',
      entries: levelBreakthroughEntries,
      subgroups: levelBreakthroughSubgroups.filter(function (subgroup) { return subgroup.entries.length > 0 })
    },
    {
      id: 'bond-breakthrough',
      name: '羁绊突破材料',
      entries: entries.filter(function (entry) { return entry.category === '养成材料' })
    },
    {
      id: 'awakening',
      name: '觉醒材料',
      entries: entries.filter(function (entry) { return entry.id === 'zhuangjinboli' && (!entry.category || entry.category === '未分类') })
    },
    {
      id: 'manual-development',
      name: '养成道具（手动记录）',
      entries: entries.filter(function (entry) { return entry.category === '手动养成道具' })
    }
  ]
  const groupedIds = new Set([...resourceSubsections, ...developmentSubsections].flatMap(section => section.entries.map(entry => entry.id)))
  resourceSubsections.push(...groupItemsByCategory(entries.filter(entry => !groupedIds.has(entry.id))))

  return [
    {
      id: 'resources',
      name: '资源道具',
      entries: resourceSubsections.flatMap(function (section) { return section.entries }),
      primaryEntries: [],
      subsectionLayout: 'shelves',
      subsections: resourceSubsections
    },
    {
      id: 'agent-development',
      name: '密探养成资源',
      entries: developmentSubsections.flatMap(function (section) { return section.entries }),
      primaryEntries: [],
      subsectionLayout: 'shelves',
      subsections: developmentSubsections
    }
  ]
}
