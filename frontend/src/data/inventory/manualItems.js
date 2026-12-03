export const MANUAL_ITEM_CATALOG = Object.freeze([
  { id: 'chendengzhiying', name: '【陈登】之影', category: '手动养成道具' },
  { id: 'shizimiaozhiying', name: '【史子眇】之影', category: '手动养成道具' },
  { id: 'chuqiquegu', name: '触器·却谷', category: '手动养成道具' },
])

export const MANUAL_ITEM_IDS = new Set(MANUAL_ITEM_CATALOG.map(item => item.id))
