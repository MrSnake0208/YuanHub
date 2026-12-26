<template>
  <TaishanSheet v-slot="{ requestClose, setScrollBody }" labelledby="seat-pick-title" @close="emit('close')">
    <div ref="sheetRoot" class="tsf-seat-picker" :class="{ 'has-stars': field }">
      <div class="tsf-seat-pick-content" :inert="Boolean(inspecting)" @scroll="closePopover">
        <header class="tsf-sheet-head">
          <div>
            <h2 id="seat-pick-title">{{ title }}</h2>
            <p class="tsf-sheet-sub">{{ thresholds }}。{{ stageDone ? '撤回完成标记后可以换人。' : '点下面的人换过来。' }}</p>
          </div>
          <button class="tsf-icon-btn touch-target" type="button" aria-label="关闭" @click="requestClose()">
            <X :size="18" aria-hidden="true" />
          </button>
        </header>

        <div class="tsf-seat-current sa-current">
          <template v-if="seat.agent">
            <TaishanAvatar class="tsf-seat-current-av" :agent="seat.agent" :size="44" />
            <div class="tsf-seat-current-info">
              <span class="tsf-seat-current-name">
                <strong>{{ seat.agent.name }}</strong>
                <span class="tsf-seat-state" :class="{ 'is-pinned': seat.pinned, 'is-unmet': seat.unmet }">
                  {{ stageDone ? '已完成' : seat.pinned ? '已指定' : '自动排' }}
                </span>
              </span>
              <small>{{ seat.primaryStat }}</small>
            </div>
            <div v-if="!stageDone" class="sa-links">
              <button v-if="seat.pinned" type="button" class="sa-link touch-target" @click="emit('auto')">交给自动排</button>
              <button type="button" class="sa-link touch-target" @click="emit('edit-panel', seat.agent)">面板校准</button>
            </div>
            <div v-if="!stageDone" class="sa-actions">
              <button v-if="currentCanBattle" type="button" class="sa-act touch-target" @click="emit('keep', seat.agent)">
                <Shield :size="14" aria-hidden="true" />{{ keepLabel }}
              </button>
              <button type="button" class="sa-act touch-target" @click="emit('exclude', seat.agent)">
                <UserX :size="14" aria-hidden="true" />不放这里
              </button>
            </div>
          </template>

          <template v-else-if="suggestion?.agent">
            <TaishanAvatar class="tsf-seat-current-av is-suggest" :agent="suggestion.agent" :size="44" />
            <div class="tsf-seat-current-info">
              <span class="tsf-seat-current-name">
                <span class="sa-vacant-tag">空缺，建议培养</span>
                <strong>{{ suggestion.agent.name }}</strong>
              </span>
              <small class="sa-gap">{{ [suggestion.actionText, suggestion.gapDetail].filter(Boolean).join(' · ') }}</small>
            </div>
            <div class="sa-links"><button type="button" class="sa-link touch-target" @click="emit('advice')">全部建议</button></div>
            <div class="sa-actions">
              <button v-if="suggestion.kind === 'missing-panel'" type="button" class="sa-act touch-target" @click="emit('edit-panel', suggestion.agent)">填数值</button>
              <button type="button" class="sa-act touch-target" @click="emit('skip', suggestion.agent)">
                <RefreshCw :size="14" aria-hidden="true" />暂不培养，换一位
              </button>
            </div>
          </template>

          <template v-else>
            <span class="tsf-seat-current-av sa-empty-av" aria-hidden="true">空</span>
            <div class="tsf-seat-current-info">
              <span class="tsf-seat-current-name"><strong>没有其他人可以培养了</strong></span>
              <small class="sa-gap">{{ skippedHere.length ? `已跳过 ${skippedHere.map(a => a.name).join('、')}` : '需要招募符合条件的密探' }}</small>
            </div>
            <div class="sa-links"><button type="button" class="sa-link touch-target" @click="emit('advice')">全部建议</button></div>
            <div v-if="skippedHere.length" class="sa-actions">
              <button type="button" class="sa-act touch-target" @click="emit('restore-skip', skippedHere.map(a => a.id))">
                <Undo2 :size="14" aria-hidden="true" />恢复这几位
              </button>
            </div>
          </template>
        </div>

        <div v-if="field && starState === 'loading'" class="tsf-seat-star-line is-loading" role="status">
          <span class="tsf-star-line-label">正在测算星石方案</span>
          <span class="tsf-star-line-sk skeleton-fill" aria-hidden="true"></span>
        </div>
        <p v-else-if="field && starState === 'unavailable'" class="tsf-seat-star-line is-degraded" role="status">
          星石暂时算不了，先按现有面板显示。
        </p>
        <p v-else-if="field && starHint" class="tsf-seat-star-line" :class="`is-${starHint.tone}`">{{ starHint.text }}</p>

        <div v-if="!stageDone" class="tsf-sheet-toolbar">
          <div class="tsf-search">
            <Search :size="15" aria-hidden="true" />
            <input class="field-unstyled" ref="searchInput" v-model.trim="query" type="search" aria-label="搜索密探" placeholder="搜密探名" autocomplete="off">
            <button v-if="query" type="button" class="tsf-clear-btn touch-target" aria-label="清空搜索" @click="clearSearch">
              <X :size="14" aria-hidden="true" />
            </button>
          </div>
        </div>

        <div v-if="!stageDone" :ref="setScrollBody" class="tsf-sheet-body tsf-seat-pick-body" :class="{ 'has-snack': snack }" @scroll="closePopover">
          <section v-for="section in sections" :key="section.key" class="tsf-pick-section">
            <h3 class="tsf-pick-heading" :class="section.headingClass">
              <span class="tsf-pick-heading-label">
                <Sparkles v-if="section.key === 'stars' && starState === 'ready'" :size="13" :stroke-width="2.2" aria-hidden="true" />
                {{ section.title }}
              </span>
              <small>{{ section.items.length }} 位{{ section.key === 'stars' && starState === 'loading' ? ' · 计算中' : '' }}</small>
            </h3>
            <ul class="tsf-pick-grid">
              <li
                v-for="candidate in section.items"
                :key="candidate.agent.id"
                class="tsf-pick-card sa-row"
                :class="{
                  'is-picked': candidate.here, 'is-off': candidate.off, 'is-star-card': passesWithStars(candidate),
                  'is-inspecting': inspecting?.agent.id === candidate.agent.id,
                }"
              >
                <button
                  type="button"
                  class="sa-row-main"
                  :aria-current="candidate.here || undefined"
                  :disabled="candidate.here || candidate.off === 'keep'"
                  @click="emit('pick', candidate.agent)"
                >
                  <TaishanAvatar class="tsf-pick-av" :agent="candidate.agent" :size="38" lazy />
                  <span class="tsf-pick-info">
                    <span class="tsf-pick-name">
                      <strong>{{ candidate.agent.name }}</strong>
                      <span class="tsf-pick-lv">{{ candidate.stat }}</span>
                    </span>
                    <span class="tsf-pick-meta">
                      <span v-if="candidate.agent.prof.length" class="tsf-attr-tag" :class="{ 'is-final': candidate.canBattle }">
                        {{ candidate.agent.prof.join('/') }}
                      </span>
                      <span v-if="passesWithStars(candidate)" class="tsf-pick-swap-res">
                        <span class="v4-swap-badge">要换</span>→ {{ candidate.star.estimated ? '≈' : '' }}{{ formatNum(candidate.star.value) }}
                      </span>
                      <span v-else-if="candidate.deficits.length" class="tsf-pick-unmet">{{ deficitText(candidate.deficits) }}</span>
                      <span v-if="!passesWithStars(candidate) && unmetReason(candidate)" class="tsf-pick-reason">{{ unmetReason(candidate) }}</span>
                      <span
                        v-if="candidate.where"
                        class="tsf-pick-where"
                        :class="{ 'is-here': candidate.here, 'is-pinned': candidate.pinned }"
                      >{{ candidate.where }}</span>
                    </span>
                  </span>
                </button>
                <button
                  v-if="candidate.off || (candidate.canBattle && (!candidate.deficits.length || passesWithStars(candidate)))"
                  type="button"
                  class="sa-row-act touch-target"
                  :class="{ 'is-keep': !candidate.off }"
                  :aria-label="candidate.off ? `恢复${candidate.agent.name}（${candidate.where}）` : `${candidate.agent.name}${keepLabel}`"
                  @click="candidate.off ? emit('restore', candidate) : emit('keep', candidate.agent)"
                >{{ candidate.off ? '恢复' : keepLabel }}</button>
                <template v-if="passesWithStars(candidate) || (candidate.starEligible && starState === 'loading')">
                  <button
                    v-if="passesWithStars(candidate)"
                    type="button"
                    class="tsf-pick-stone-bar"
                    :aria-expanded="inspecting?.agent.id === candidate.agent.id"
                    :aria-label="`查看 ${candidate.agent.name} 需要更换的星石`"
                    @click="openPopover(candidate, $event)"
                  >
                    <span class="tsf-stone-count">换{{ candidate.star.changes }}颗</span>
                    <span class="tsf-stone-summary">{{ compactStonesText(candidate.star.stones) }}</span>
                    <ChevronRight :size="13" class="tsf-stone-chevron" aria-hidden="true" />
                  </button>
                  <div v-else class="tsf-pick-stone-bar is-placeholder" aria-hidden="true">
                    <span class="tsf-stone-sk-badge skeleton-fill"></span>
                    <span class="tsf-stone-sk-line skeleton-fill"></span>
                  </div>
                </template>
              </li>
            </ul>
          </section>
          <div v-if="!sections.length" class="tsf-empty-inline">
            <SearchX :size="20" aria-hidden="true" />
            <p>{{ query ? `没有找到符合「${query}」的密探` : '暂无可指定的密探' }}</p>
          </div>
        </div>
      </div>

      <div v-if="snack" class="sa-snack" role="status" :inert="Boolean(inspecting)">
        <span>{{ snack }}</span>
        <button type="button" class="touch-target" @click="emit('undo')">撤销</button>
      </div>

      <template v-if="inspecting">
        <div class="tsf-star-popover-scrim" aria-hidden="true" @click="closePopover" />
        <div
          ref="popoverEl"
          class="tsf-star-popover"
          role="dialog"
          aria-modal="true"
          :aria-label="`${inspecting.agent.name} 星石详情`"
          :style="popoverStyle"
          tabindex="-1"
        >
          <div class="tsf-pop-head">
            <span class="tsf-pop-title">
              <TaishanAvatar class="tsf-pop-av" :agent="inspecting.agent" :size="28" />
              <strong>{{ inspecting.agent.name }}</strong>
              <span class="v4-swap-badge">要换 {{ inspecting.star.changes }} 颗</span>
            </span>
            <button ref="popoverClose" type="button" class="tsf-pop-close touch-target" aria-label="关闭星石详情" @click="closePopover">
              <X :size="15" aria-hidden="true" />
            </button>
          </div>
          <div class="tsf-pop-body">
            <span class="tsf-pop-label">需要星石：</span>
            <ul class="tsf-pop-stones">
              <li v-for="(label, index) in inspecting.star.labels" :key="index" class="tsf-pop-stone-chip">{{ label }}</li>
            </ul>
            <p class="tsf-pop-result">
              <span>→ 预计{{ statLabel }} {{ formatNum(inspecting.star.value) }}（门槛 {{ formatNum(inspecting.star.threshold) }}）</span>
              <span v-if="inspecting.star.estimated" class="tsf-pop-est">按未突破估算</span>
            </p>
          </div>
          <div class="tsf-pop-foot">
            <small class="tsf-pop-current">现{{ statLabel }} {{ formatNum(inspecting.deficits[0].current) }}（差 {{ formatNum(inspecting.star.threshold - inspecting.deficits[0].current) }}）</small>
            <button type="button" class="tsf-mini-btn is-accent touch-target" :disabled="inspecting.here" @click="emit('pick', inspecting.agent)">
              {{ inspecting.here ? '已在这个位置' : '指定这位密探' }}
            </button>
          </div>
        </div>
      </template>
    </div>
  </TaishanSheet>
</template>

<script setup>
import { computed, nextTick, onMounted, onScopeDispose, ref, shallowRef, watch } from 'vue'
import { ChevronRight, RefreshCw, Search, SearchX, Shield, Sparkles, Undo2, UserX, X } from '@lucide/vue'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { STAR_QUALITY_LABELS } from '../../data/starDiscs.js'
import { matchesOperatorSearch } from '../../utils/operatorFilters.js'
import { formatNum } from '../../utils/taishanPlanner.js'
import { manualPanel, statField } from '../../utils/taishanStars.js'
import TaishanAvatar from './TaishanAvatar.vue'
import TaishanSheet from './TaishanSheet.vue'

const props = defineProps({
  seat: { type: Object, required: true },
  title: { type: String, required: true },
  candidates: { type: Array, required: true },
  starHint: { type: Object, default: null },
  starState: { type: String, required: true },
  stageDone: Boolean,
  keepLabel: { type: String, required: true },
  currentCanBattle: Boolean,
  snack: String,
})
const emit = defineEmits(['close', 'pick', 'auto', 'keep', 'exclude', 'skip', 'restore', 'restore-skip', 'undo', 'edit-panel', 'advice'])
const suggestion = computed(() => props.seat.suggestion)
const skippedHere = computed(() => suggestion.value?.skippedAgents ?? [])
const query = ref('')
const searchInput = ref(null)
const field = computed(() => props.stageDone ? null : statField(props.seat.requirement))
const statLabel = computed(() => field.value === 'attack' ? '攻' : '血')
const thresholds = computed(() => {
  const { level, attack, hp } = props.seat.requirement
  return [level && `等级≥${level}`, attack && `攻击≥${formatNum(attack)}`, hp && `生命≥${formatNum(hp)}`]
    .filter(Boolean).join(' · ') || '无等级和数值门槛'
})
const passesWithStars = candidate => candidate.star?.status === 'pass'
const layout = shallowRef()
function groupCandidates() {
  const groups = { direct: [], stars: [], unmet: [], off: [] }
  const stat = field.value ?? 'level'
  const loading = props.starState === 'loading'
  const sorted = [...props.candidates].sort((a, b) =>
    Number(b.here) - Number(a.here) || Number(a.assigned) - Number(b.assigned) ||
    (b.agent[stat] ?? -1) - (a.agent[stat] ?? -1))
  for (const candidate of sorted) {
    if (candidate.off) groups.off.push(candidate)
    else if (!candidate.deficits.length) groups.direct.push(candidate)
    else if (loading ? candidate.starEligible : passesWithStars(candidate)) groups.stars.push(candidate)
    else groups.unmet.push(candidate)
  }
  if (!loading) groups.stars.sort((a, b) => Number(b.here) - Number(a.here) ||
    a.star.changes - b.star.changes || b.star.value - a.star.value)
  layout.value = Object.fromEntries(Object.entries(groups).map(([key, items]) => [key, items.map(item => item.agent.id)]))
}

// 开弹层时固定顺序，只等首次星石测算结束再分一次组。
groupCandidates()
if (props.starState === 'loading') watch(() => props.starState, groupCandidates, { once: true })
const sections = computed(() => {
  const byId = new Map(props.candidates.map(candidate => [candidate.agent.id, candidate]))
  const loading = props.starState === 'loading'
  return [
    { key: 'direct', title: field.value ? '直接达标' : '满足条件' },
    { key: 'stars', title: loading ? '换星石测算中' : '换星石达标', headingClass: loading ? 'is-loading' : 'is-star' },
    { key: 'unmet', title: '未达标（仍可指定）' },
    { key: 'off', title: '你设过不用的人' },
  ].map(section => ({
    ...section,
    items: layout.value[section.key].map(id => byId.get(id)).filter(item => item && matchesOperatorSearch(item.agent, query.value)),
  })).filter(section => section.items.length)
})

function deficitText(deficits) {
  return [...new Set(deficits.map(({ field, current, target }) => {
    if (current == null) return field === 'level' ? '等级待补录' : '待核'
    const gap = formatNum(target - current)
    if (field === 'level') return `差 ${gap} 级`
    return `${field === 'attack' ? '攻' : '血'}差 ${gap}`
  }))].join(' · ')
}

function unmetReason(candidate) {
  const [gap] = candidate.deficits
  if (!field.value || candidate.deficits.length !== 1 || gap.field !== field.value || gap.current == null) return ''
  if (manualPanel(candidate.agent)) return '手填面板'
  return candidate.star?.status === 'not_found' ? '现有星石凑不够' : ''
}

function compactStonesText(stones) {
  return stones.map(({ name, quality, level }) => `${name} ${STAR_QUALITY_LABELS[quality] ?? quality}${level}`).join('、')
}

function clearSearch() {
  query.value = ''
  searchInput.value?.focus()
}

const sheetRoot = ref(null)
const popoverEl = ref(null)
const popoverClose = ref(null)
const inspectingId = ref(null)
const inspecting = computed(() => {
  if (!inspectingId.value || props.starState !== 'ready') return null
  return props.candidates.find(candidate => candidate.agent.id === inspectingId.value && passesWithStars(candidate)) ?? null
})
const popoverStyle = ref({})
let scrollingPanel

function closePopover() {
  inspectingId.value = null
  scrollingPanel?.removeEventListener('scroll', closePopover)
  scrollingPanel = null
}

useModalFocus(computed(() => Boolean(inspecting.value)), popoverEl, {
  blocking: true, initialFocus: () => popoverClose.value, onEscape: closePopover,
  preventScroll: true, preventRestoreScroll: true,
})

async function openPopover(candidate, event) {
  const anchor = event.currentTarget
  anchor.focus({ preventScroll: true })
  const root = sheetRoot.value
  scrollingPanel = root.closest('.tsf-sheet')
  scrollingPanel.addEventListener('scroll', closePopover)
  const id = candidate.agent.id
  inspectingId.value = id

  const pad = 14
  const rootRect = root.getBoundingClientRect()
  const panelRect = scrollingPanel.getBoundingClientRect()
  const firstTop = panelRect.top - rootRect.top + pad
  const lastBottom = panelRect.bottom - rootRect.top - pad
  const anchorRect = anchor.closest('.tsf-pick-card').getBoundingClientRect()
  const maxHeight = lastBottom - firstTop
  popoverStyle.value = { maxHeight: `${maxHeight}px`, left: `${pad}px`, top: `${firstTop}px` }
  await nextTick()
  if (!popoverEl.value || inspectingId.value !== id) return
  const { offsetWidth, offsetHeight: height } = popoverEl.value
  const left = Math.max(pad, Math.min(anchorRect.left - rootRect.left, rootRect.width - offsetWidth - pad))
  const below = anchorRect.bottom - rootRect.top + 6
  const above = anchorRect.top - rootRect.top - height - 6
  const top = below + height <= lastBottom ? below :
    above >= firstTop ? above : firstTop + (maxHeight - height) / 2
  Object.assign(popoverStyle.value, {
    left: `${Math.round(left)}px`, top: `${Math.round(top)}px`, maxHeight: `${lastBottom - top}px`,
  })
}

watch(() => props.snack, async () => {
  const active = document.activeElement
  if (!sheetRoot.value?.contains(active)) return
  await nextTick()
  if (!active.isConnected || active.disabled) {
    const root = sheetRoot.value
    const target = root?.querySelector('.sa-snack button') ?? root?.querySelector('.sa-actions button') ?? root?.querySelector('.tsf-icon-btn')
    target?.focus({ preventScroll: true })
  }
})
watch(query, closePopover)
watch(inspecting, candidate => {
  if (!candidate && inspectingId.value) closePopover()
})
onMounted(() => {
  window.addEventListener('resize', closePopover)
  window.visualViewport?.addEventListener('resize', closePopover)
})
onScopeDispose(() => {
  closePopover()
  window.removeEventListener('resize', closePopover)
  window.visualViewport?.removeEventListener('resize', closePopover)
})
</script>
