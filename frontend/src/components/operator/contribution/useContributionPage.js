import { computed, onScopeDispose, ref, shallowRef, toValue, watch } from 'vue'
import { getContribution, listContributionSubmissions } from '@/api/operatorContribution.js'
import { contributionIdentity, contributionWindow, setContributionWindow } from '@/store/operatorContribution.js'
import { operatorHuaji } from '@/utils/operatorHuaji.js'
import { operatorLevelBreakthroughStage } from '@/utils/operatorGrowthRules.js'
import { buildOperator, contributionImageKind, MAX_CONTRIBUTION_ODDITY } from './model.js'

export function useContributionPage({ visible, currentMap, recordGame }) {
  const overview = shallowRef(null)
  const receipts = shallowRef([])
  const hasMore = ref(false)
  const error = ref('')
  const historyBusy = ref(false)
  const historyError = ref('')
  let page = 0
  let generation = 0
  const operators = computed(() => (overview.value?.operators || []).map(op => {
    const { game, operator_id } = op.entry
    const entry = game === toValue(recordGame) ? toValue(currentMap)[operator_id] : null
    return buildOperator(op, cultivationOf(entry, op.rarity))
  }))

  async function refresh() {
    const user = contributionIdentity.value
    if (!user) return false
    const read = ++generation
    error.value = ''
    historyError.value = ''
    historyBusy.value = true
    const history = listContributionSubmissions().then(result => {
      if (read !== generation || user !== contributionIdentity.value) return
      page = 0
      receipts.value = result.items
      hasMore.value = result.has_more
    }).catch(failure => {
      if (read === generation && user === contributionIdentity.value) historyError.value = failure?.message || '投稿记录没读到'
    }).finally(() => {
      if (read === generation && user === contributionIdentity.value) historyBusy.value = false
    })
    try {
      const result = await getContribution()
      if (read !== generation || user !== contributionIdentity.value) return false
      setContributionWindow(result.window, user)
      overview.value = result
      return true
    } catch (failure) {
      if (read === generation && user === contributionIdentity.value) error.value = failure?.message || '读取失败'
      return false
    } finally {
      await history
    }
  }

  async function moreHistory() {
    const user = contributionIdentity.value
    if (!user || historyBusy.value || !hasMore.value) return
    const read = generation
    historyBusy.value = true
    historyError.value = ''
    try {
      const result = await listContributionSubmissions(page + 1)
      if (read !== generation || user !== contributionIdentity.value) return
      const existing = new Set(receipts.value.map(row => row.id))
      receipts.value = [...receipts.value, ...result.items.filter(row => !existing.has(row.id))]
      page++
      hasMore.value = result.has_more
    } catch (failure) {
      if (read === generation && user === contributionIdentity.value) historyError.value = failure?.message || '投稿记录没读到'
    } finally {
      if (read === generation && user === contributionIdentity.value) historyBusy.value = false
    }
  }

  function remember(receipt) {
    const withdrawn = receipt.status === 'withdrawn'
    const previous = receipts.value.find(row => row.status !== 'withdrawn' && row.game === receipt.game && row.operator_id === receipt.operator_id)
    receipts.value = withdrawn
      ? receipts.value.map(row => row.id === receipt.id ? receipt : row)
      : [receipt, ...receipts.value.filter(row => row.id !== receipt.id)]
    if (!overview.value || (!withdrawn && previous && Date.parse(previous.created_at) > Date.parse(receipt.created_at))) return
    const sources = withdrawn ? null : receipt.image_kinds.map((kind, index) => ({ kind: contributionImageKind(kind), submission_id: receipt.id, index }))
    overview.value = {
      ...overview.value,
      operators: overview.value.operators.map(op => op.entry.game === receipt.game && op.entry.operator_id === receipt.operator_id
        ? { ...op, reusable_images: sources ?? op.reusable_images.filter(source => source.submission_id !== receipt.id) }
        : op)
    }
  }

  watch(contributionIdentity, () => {
    generation++
    page = 0
    overview.value = null
    receipts.value = []
    hasMore.value = false
    historyBusy.value = false
    historyError.value = ''
    error.value = ''
  }, { flush: 'sync' })
  watch([contributionIdentity, () => toValue(visible)], ([user, active], [previousUser] = []) => {
    if (user && (active || (user !== previousUser && contributionWindow.value.phase === 'open'))) void refresh()
  }, { immediate: true })
  watch(() => contributionWindow.value.phase, phase => {
    if (phase === 'open' && !toValue(visible)) void refresh()
  })
  onScopeDispose(() => { generation++ })

  return { overview, operators, receipts, hasMore, historyBusy, historyError, error, refresh, moreHistory, remember }
}

function cultivationOf(entry, rarity) {
  if (!entry) return null
  const huaji = operatorHuaji({ ...entry, rarity: rarity ?? entry.rarity })
  if (!huaji.owned) return null
  const oddity = key => {
    const value = entry.oddityRecordedValues?.[key]?.current
    return Number.isInteger(value) && value >= 0 && value <= MAX_CONTRIBUTION_ODDITY ? value : null
  }
  return {
    level: entry.level > 0 ? entry.level : null,
    elite: entry.elite > 0 ? entry.elite : null,
    stage: huaji.stage || null,
    awakened: huaji.awakened ?? (huaji.stage != null && huaji.stage < 25 ? false : null),
    level_breakthrough_stage: operatorLevelBreakthroughStage(entry),
    oddity_attack: oddity('attack'),
    oddity_hp: oddity('hp')
  }
}
