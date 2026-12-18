<template>
  <Teleport to="body">
    <div class="modal-mask rel-mask" :style="viewportStyle" v-on="backdropClose">
      <form
        ref="panel"
        class="rel-sheet"
        :class="{ 'is-short': shortViewport }"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        :aria-busy="saving"
        tabindex="-1"
        @submit.prevent="$emit('save')"
        @focusin="revealFocusedControl"
      >
        <header class="rel-sheet-head">
          <div class="rel-sheet-identity">
            <div class="rel-mini-avatar" :class="'rarity-r' + (operator.rarity || 3)">
              <OperatorImage :operator-id="operator.id" :src="avatarUrl(operator.avatar)">
                <span class="rel-mini-ph">{{ operator.name.slice(0, 1) }}</span>
              </OperatorImage>
            </div>
            <div class="rel-sheet-title-wrap">
              <div class="rel-sheet-title-row">
                <h2 :id="titleId" class="rel-sheet-title">{{ operator.name }}</h2>
                <span v-if="trustRule" class="rel-spec-pill">{{ milestones.length }} 档 · 上限 {{ formatNum(trustRule.max) }}</span>
              </div>
              <p v-if="sharedName" class="rel-shared-note">
                <Link2 :size="13" aria-hidden="true" />
                与 {{ sharedName }} 共享信赖，汇总只计一次
              </p>
            </div>
          </div>
          <button ref="closeButton" type="button" class="rel-icon-close" aria-label="关闭编辑" :disabled="saving" @click="close">
            <X :size="18" aria-hidden="true" />
          </button>
        </header>

        <div ref="bodyEl" class="rel-sheet-body">
          <!-- 冲突核对区 -->
          <div v-if="conflict" class="rel-conflict-box" role="alert">
            <div class="rel-conflict-head">
              <CircleAlert :size="16" aria-hidden="true" />
              <strong role="alert">共享信赖记录冲突，请核对后统一</strong>
            </div>
            <div class="rel-conflict-sources">
              <button
                v-for="src in conflictSources"
                :key="src.id"
                type="button"
                class="rel-source-chip"
                :class="{ active: draftTrust === String(src.value) }"
                :aria-pressed="draftTrust === String(src.value)"
                :disabled="saving"
                @click="setTrust(String(src.value))"
              >
                <span>采用 {{ src.name }}</span>
                <b>{{ formatNum(src.value) }}</b>
              </button>
            </div>
            <label class="rel-conflict-check">
              <input type="checkbox" :checked="resolveTrust" :disabled="saving" @change="$emit('resolve', $event.target.checked)" />
              <span>已核对，按当前所选值统一本组共享信赖（选「未记录」将清除本组信赖）</span>
            </label>
          </div>

          <!-- 非节点历史值提示 -->
          <p v-if="offNode" class="rel-inline-notice">
            <Info :size="14" aria-hidden="true" />
            <span>当前记录 <b>{{ formatNum(Number(baselineTrust)) }}</b> 不在标准奖励节点上；不主动点选时保留原值。</span>
          </p>

          <!-- 当前状态 + 步进微调 + 快捷复位 -->
          <div class="rel-control-bar">
            <div class="rel-value-summary">
              <span class="rel-value-label">当前信赖</span>
              <div class="rel-value-pair">
                <strong class="rel-val-num" :class="{ muted: baselineTrust === '' && !conflict }">
                  {{ conflict ? '待核对' : baselineTrust === '' ? '未记录' : formatNum(Number(baselineTrust)) }}
                </strong>
                <template v-if="trustChanged">
                  <ChevronRight :size="15" class="rel-val-arrow" aria-hidden="true" />
                  <strong class="rel-val-num is-next">
                    {{ draftTrust === '' ? '未记录' : draftNumTrust == null ? draftTrust : formatNum(draftNumTrust) }}
                  </strong>
                </template>
              </div>
            </div>

            <div class="rel-quick-actions">
              <div v-if="milestones.length" class="rel-step-group" role="group" aria-label="按档位微调">
                <button
                  type="button"
                  class="rel-step-btn"
                  :disabled="saving || lowerStop == null"
                  aria-label="降一档"
                  @click="setTrust(String(lowerStop))"
                >
                  <Minus :size="14" aria-hidden="true" />
                </button>
                <button
                  type="button"
                  class="rel-step-btn"
                  :disabled="saving || upperStop == null"
                  aria-label="升一档"
                  @click="setTrust(String(upperStop))"
                >
                  <Plus :size="14" aria-hidden="true" />
                </button>
              </div>

              <button
                type="button"
                class="rel-quick-pill"
                :disabled="saving"
                :aria-pressed="draftTrust === ''"
                @click="setTrust('')"
              >
                未记录
              </button>
              <button
                type="button"
                class="rel-quick-pill"
                :disabled="saving"
                :aria-pressed="draftTrust === '0'"
                @click="setTrust('0')"
              >
                0
              </button>
              <button
                type="button"
                class="rel-quick-pill"
                :disabled="saving"
                v-if="trustRule"
                :aria-pressed="draftTrust === String(trustRule.max)"
                @click="setTrust(String(trustRule.max))"
              >
                满档
              </button>
            </div>
          </div>

          <label v-if="!milestones.length" class="rel-manual-trust">
            信赖值
            <input class="rel-rumor-input" :value="draftTrust" inputmode="numeric" :disabled="saving" placeholder="未记录"
              @input="setTrust($event.target.value)" />
            <small>奖励节点资料待补，可先记录游戏内数值。</small>
          </label>

          <!-- 40 档区间快捷跳转 -->
          <div v-if="tierGroups.length > 1" class="rel-jump-row" role="navigation" aria-label="信赖区间跳转">
            <button
              v-for="group in tierGroups"
              :key="group.key"
              type="button"
              class="rel-jump-btn"
              :class="{ active: activeGroupKey === group.key }"
              @click="scrollToGroup(group.key)"
            >
              {{ group.shortLabel }}
            </button>
          </div>

          <!-- 紧凑节点矩阵 -->
          <div v-if="milestones.length" class="rel-matrix-legend">
            <span>点选已达到的最高节点<template v-if="commonScrolls"> · 每档均含兵书残卷 × {{ commonScrolls }}</template></span>
            <span class="rel-legend-keys">
              <i class="dot-coin"></i>白金币
              <i class="dot-yinfu-yi"></i>阴符·异
              <i class="dot-yinfu"></i>阴符
            </span>
          </div>

          <fieldset v-if="milestones.length" class="rel-tier-sections" :disabled="saving">
            <legend class="rel-sr-only">选择信赖节点</legend>
            <section
              v-for="group in tierGroups"
              :key="group.key"
              :ref="el => setGroupRef(group.key, el)"
              class="rel-tier-section"
              :aria-label="group.title"
            >
              <header v-if="tierGroups.length > 1" class="rel-section-head">
                <span>{{ group.title }}</span>
                <small>{{ group.stepHint }}</small>
              </header>
              <div class="rel-tier-grid">
                <label v-for="{ node, extraLabel, extraKind } in group.cells" :key="node.at" class="rel-tier-cell"
                  :class="{ 'is-selected': draftNumTrust === node.at, 'is-reached': draftNumTrust > node.at }">
                  <input class="rel-cell-input" type="radio" :name="titleId + '-node'" :value="node.at"
                    :checked="draftNumTrust === node.at" :aria-label="formatNum(node.at) + ' · ' + rewardText(node.rewards)"
                    @change="setTrust(String(node.at))" />
                  <span class="rel-cell-at">{{ node.at }}</span>
                  <span class="rel-cell-reward" :class="extraKind">{{ extraLabel }}</span>
                </label>
              </div>
            </section>
          </fieldset>

          <!-- 本密探剩余未领奖励实时预览 -->
          <div class="rel-preview-strip">
            <template v-if="draftProgress.status === 'ready'">
              <div v-if="remainingSummary.length" class="rel-preview-items">
                <span class="rel-preview-label">该密探剩余未领</span>
                <span
                  v-for="item in remainingSummary"
                  :key="item.item_key"
                  class="rel-preview-tag"
                  :class="'kind-' + item.item_key.replace('item:', '')"
                >
                  {{ item.name }} ×{{ formatNum(item.quantity) }}
                </span>
              </div>
              <div v-else class="rel-preview-done">
                <CircleCheck :size="15" aria-hidden="true" />
                <span>已达到全部已收录信赖档位，该密探无剩余未领奖励</span>
              </div>
            </template>
            <div v-else class="rel-preview-muted">
              {{ draftTrust === '' ? '未记录信赖值，保存后本密探暂不计入未领奖励汇总' : nextMilestoneText }}
            </div>
          </div>

          <!-- 内联传闻数量（不再拆出空白大 Tab） -->
          <section class="rel-rumors-inline" aria-label="传闻数量">
            <div class="rel-rumors-meta">
              <div class="rel-rumors-title-row">
                <BookOpen :size="15" aria-hidden="true" />
                <h3>传闻数量</h3>
                <span class="rel-rumors-badge">{{ rumorRule ? '上限 ' + formatNum(rumorRule.max) : '资料待补' }}</span>
              </div>
              <p class="rel-rumors-desc"><template v-if="!rumorRule">奖励与总数待核准，暂不计入汇总。 </template>留空为未记录，0 表示明确为零。</p>
            </div>
            <div class="rel-rumors-control">
              <div class="rel-rumor-stepper">
                <button
                  type="button"
                  class="rel-step-btn"
                  aria-label="传闻数量减一"
                  :disabled="saving || !rumorCount"
                  @click="stepRumor(-1)"
                >
                  <Minus :size="14" aria-hidden="true" />
                </button>
                <input
                  :value="draftRumors"
                  :disabled="saving"
                  @input="$emit('rumors', $event.target.value)"
                  type="text"
                  inputmode="numeric"
                  class="rel-rumor-input"
                  aria-label="传闻数量"
                  placeholder="未记录"
                />
                <button
                  type="button"
                  class="rel-step-btn"
                  aria-label="传闻数量加一"
                  :disabled="saving || !canIncreaseRumors"
                  @click="stepRumor(1)"
                >
                  <Plus :size="14" aria-hidden="true" />
                </button>
              </div>
              <button
                v-if="draftRumors !== ''"
                type="button"
                class="rel-clear-link"
                :disabled="saving"
                @click="$emit('rumors', '')"
              >
                清空
              </button>
            </div>
          </section>

          <p v-if="error" ref="errorEl" class="rel-form-error" role="alert" tabindex="-1">{{ error }}</p>

          <!-- 规则与依据折叠 -->
          <details v-if="trustRule || rumorRule" class="rel-rule-source">
            <summary>
              <span>奖励档位与核对依据<template v-if="(trustRule || rumorRule).verified_on">（{{ (trustRule || rumorRule).verified_on }}）</template></span>
              <ChevronDown :size="14" aria-hidden="true" />
            </summary>
            <p v-if="trustRule">{{ trustRule.complete ? '已核准完整规则' : '资料待补，暂不计入收益' }} · {{ trustRule.source }}</p>
            <p>选择节点仅记录进度。奖励差距不含突破材料要求。传闻录入不会自动增加信赖值。</p>
            <template v-if="rumorRule">
              <p>传闻 · {{ rumorRule.verified_on }} · {{ rumorRule.source }}</p>
              <ul><li v-for="node in rumorRule.milestones" :key="node.at">{{ node.at }} · {{ rewardText(node.rewards) }}</li></ul>
            </template>
          </details>
        </div>

        <footer class="rel-sheet-foot">
          <div class="rel-foot-next" aria-live="polite">
            <span class="rel-foot-next-text">{{ nextMilestoneText }}</span>
            <button v-if="!ready && !saving" type="button" class="rel-clear-link" @click="$emit('reload')">重新读取并核对</button>
          </div>
          <div class="rel-foot-actions">
            <button type="button" class="rel-btn-ghost" :disabled="saving" @click="close">取消</button>
            <button type="submit" class="rel-btn-primary" :disabled="!canSave">{{ saving ? '保存中…' : '保存进度' }}</button>
          </div>
        </footer>
      </form>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, nextTick, onScopeDispose, ref, useId, watch } from 'vue'
import { BookOpen, ChevronDown, ChevronRight, CircleAlert, CircleCheck, Info, Link2, Minus, Plus, X } from '@lucide/vue'
import OperatorImage from '@/components/operator/OperatorImage.vue'
import { avatarUrl } from '../../api/request.js'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useModalViewport } from '../../composables/useModalViewport.js'
import { relationshipProgress, relationshipRewardTotals } from '../../utils/operatorRelationships.js'

const props = defineProps({
  operator: { type: Object, required: true },
  draft: { type: Object, required: true },
  baseline: { type: Object, required: true },
  trustRule: Object,
  rumorRule: Object,
  saving: Boolean,
  ready: Boolean,
  dirty: Boolean,
  error: String,
  sharedName: String,
  conflict: Boolean,
  conflictSources: { type: Array, default: () => [] },
  resolveTrust: Boolean,
})
const emit = defineEmits(['trust', 'rumors', 'resolve', 'save', 'close', 'reload'])
const titleId = useId()
const panel = ref(null), bodyEl = ref(null), closeButton = ref(null), errorEl = ref(null)
const visible = ref(true)
const groupEls = new Map()
const formatNum = number => number.toLocaleString('zh-CN')
const rewardText = rewards => rewards.map(item => item.name + '×' + item.quantity).join('、') || '无物品奖励'
const parseDraftNumber = value => /^\d+$/.test(value) && Number.isSafeInteger(Number(value)) ? Number(value) : null
const draftTrust = computed(() => props.draft.trust)
const draftRumors = computed(() => props.draft.rumors)
const baselineTrust = computed(() => props.baseline.trust)
const trustChanged = computed(() => draftTrust.value !== baselineTrust.value || (props.conflict && props.resolveTrust))
const canSave = computed(() => props.ready && !props.saving && props.dirty && (!props.conflict || !trustChanged.value || props.resolveTrust))
const draftNumTrust = computed(() => parseDraftNumber(draftTrust.value))
const rumorCount = computed(() => parseDraftNumber(draftRumors.value))
const canIncreaseRumors = computed(() => draftRumors.value === '' ||
  (rumorCount.value != null && rumorCount.value < (props.rumorRule?.max ?? Number.MAX_SAFE_INTEGER)))

const milestones = computed(() => props.trustRule?.milestones || [])
const offNode = computed(() => {
  const value = parseDraftNumber(baselineTrust.value)
  return value > 0 && milestones.value.length > 0 && !milestones.value.some(node => node.at === value)
})
const commonScrolls = computed(() =>
  milestones.value.length && milestones.value.every(node =>
    node.rewards.some(reward => reward.item_key === 'item:bingshucanjuan' && reward.quantity === 5)) ? 5 : 0
)
const extraKinds = {
  'item:baijinbi': 'is-coin',
  'item:yinfu_yi': 'is-yinfu-yi',
  'item:yinfu': 'is-yinfu',
}
function milestoneCell(node) {
  const extra = node.rewards.find(reward => reward.item_key !== 'item:bingshucanjuan')
  const scroll = node.rewards.find(reward => reward.item_key === 'item:bingshucanjuan')
  return {
    node,
    extraKind: extraKinds[extra?.item_key] || 'is-scroll',
    extraLabel: extra?.item_key === 'item:baijinbi' ? '白金 ' + extra.quantity : extra?.name || (scroll ? '残卷 ' + scroll.quantity : '无物品奖励'),
  }
}
const tierGroups = computed(() => {
  const cells = milestones.value.map(milestoneCell)
  if (cells.length !== 40) return [{ key: 'all', title: '全部 ' + cells.length + ' 档', cells }]
  return [
    { key: 'g1', title: '前期 · 100 – 1,000', shortLabel: '100–1000', stepHint: '每 100 一档 · 10 档', cells: cells.slice(0, 10) },
    { key: 'g2', title: '中期 · 1,200 – 5,000', shortLabel: '1200–5000', stepHint: '每 200 一档 · 20 档', cells: cells.slice(10, 30) },
    { key: 'g3', title: '后期 · 5,500 – 10,000', shortLabel: '5500–10000', stepHint: '每 500 一档 · 10 档', cells: cells.slice(30) },
  ]
})
const activeGroupKey = computed(() => tierGroups.value.find(group => group.cells.at(-1)?.node.at >= (draftNumTrust.value ?? 0))?.key)
const lowerStop = computed(() => draftNumTrust.value == null ? null :
  [0, ...milestones.value.map(node => node.at)].findLast(stop => stop < draftNumTrust.value))
const upperStop = computed(() => milestones.value.find(node => node.at > (draftNumTrust.value ?? 0))?.at)
const draftProgress = computed(() => relationshipProgress(draftNumTrust.value, props.trustRule))
const rewardOrder = ['item:baijinbi', 'item:yinfu_yi', 'item:yinfu', 'item:bingshucanjuan']
const remainingSummary = computed(() => relationshipRewardTotals(draftProgress.value)
  .sort((a, b) => rewardOrder.indexOf(a.item_key) - rewardOrder.indexOf(b.item_key)))
const nextMilestoneText = computed(() => {
  if (draftTrust.value === '') return '未记录信赖，暂不估算下一档'
  if (draftNumTrust.value == null) return '请填写非负整数'
  const result = draftProgress.value
  if (result.status === 'missing') return '奖励资料待补，暂不估算'
  if (result.status === 'invalid') return '记录超过上限，请核对'
  return result.next ? '下一档 ' + formatNum(result.next.at) + ' · ' + rewardText(result.next.rewards) : '已满档 · 无后续信赖奖励'
})
const setTrust = value => emit('trust', value)
function stepRumor(delta) { emit('rumors', String((rumorCount.value ?? 0) + delta)) }
function setGroupRef(key, element) {
  if (element) groupEls.set(key, element)
  else groupEls.delete(key)
}
function scrollToGroup(key) {
  const target = groupEls.get(key)
  const scroller = shortViewport.value ? panel.value : bodyEl.value
  if (!target || !scroller) return
  const top = scroller.scrollTop + target.getBoundingClientRect().top - scroller.getBoundingClientRect().top - 8
  scroller.scrollTo({ top, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth' })
}

function close() { if (!props.saving) emit('close') }
useModalFocus(visible, panel, { preventScroll: true, initialFocus: () => closeButton.value, onEscape: close, preventRestoreScroll: true })
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(visible, bodyEl, panel)
const previousOverflow = document.body.style.overflow
document.body.style.overflow = 'hidden'
onScopeDispose(() => { document.body.style.overflow = previousOverflow })
watch(() => props.error, async message => {
  if (message) {
    await nextTick()
    errorEl.value?.focus({ preventScroll: true })
  }
})
const backdropClose = useBackdropClose(close, { busy: () => props.saving })
</script>
<style scoped src="./operatorRelationshipDialogShared.css"></style>
<style scoped src="./operatorRelationshipDialogMobile.css"></style>
