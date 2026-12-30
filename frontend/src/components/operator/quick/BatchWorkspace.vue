<template>
  <section class="batch-workspace" :class="{ 'is-saving': saving }" aria-label="批量建档工作区">
    <!-- 双区批量设定栏：上排设星阶/练度，下排快选与写入待保存，避免折断 -->
    <div class="brush-panel">
      <!-- 手机默认展开，选完后可手动收起 -->
      <div class="brush-summary">
        <span>
          <span class="step-no">1</span>
          <b v-if="targetStar === null">还没选星级</b>
          <template v-else>按 <b>{{ targetStarLabel }}</b> · Lv{{ targetLevel }} / 修{{ targetElite }} 录入</template>
        </span>
        <button
          type="button"
          class="brush-summary-btn"
          :aria-expanded="brushOpen"
          :disabled="saving"
          @click="brushOpen = !brushOpen"
        >{{ brushOpen ? '收起' : '修改' }}</button>
      </div>
      <div class="brush-zone-values" :class="{ open: brushOpen }">
        <!-- 操作顺序直接写在控件上：① 选星阶练度 → ② 勾选密探 -->
        <p class="brush-step"><span class="step-no">1</span>先选星阶和练度</p>
        <div class="brush-group">
          <span class="brush-label">套用星阶</span>
          <div class="star-pills" role="radiogroup" aria-label="批量目标星阶">
            <button
              v-for="s in STAR_CHOICES"
              :key="s.value"
              type="button"
              class="star-pill"
              :class="{ on: targetStar === s.value }"
              :aria-pressed="targetStar === s.value"
              :disabled="saving"
              @click="targetStar = s.value"
            >
              {{ s.label }}
            </button>
          </div>
        </div>

        <div class="brush-group brush-growth-row">
          <span class="brush-label">套用练度</span>
          <div class="growth-inputs">
            <label class="num-field">
              <span>等级</span>
              <input
                v-model.number="targetLevel"
                type="number"
                inputmode="numeric"
                min="0"
                :max="OPERATOR_LEVEL_MAX"
                :disabled="saving"
                @focus="$event.target.select()"
                @change="normalizeGrowth"
              />
            </label>
            <label class="num-field">
              <span>修为</span>
              <input
                v-model.number="targetElite"
                type="number"
                inputmode="numeric"
                min="0"
                :max="maxElite"
                :disabled="saving"
                @focus="$event.target.select()"
                @change="normalizeGrowth"
              />
              <small>≤{{ maxElite }}</small>
            </label>
          </div>
          <div class="preset-row">
            <button
              v-for="p in GROWTH_PRESETS"
              :key="p.short"
              type="button"
              class="preset-chip"
              :class="{ on: targetLevel === p.level && targetElite === p.elite }"
              :disabled="saving"
              @click="applyPreset(p)"
            >
              {{ p.short }}
            </button>
          </div>
        </div>
      </div>

      <!-- 已有密探练度处理策略：仅在选中含已有密探时显式展示 -->
      <div v-if="selectedOwnedCount > 0" class="brush-owned-policy">
        <span class="policy-text">已选含 {{ selectedOwnedCount }} 位已有密探：</span>
        <div class="policy-seg" role="group" aria-label="已有密探练度处理方式">
          <button
            type="button"
            :class="{ on: overwriteOwnedGrowth }"
            :disabled="saving"
            @click="overwriteOwnedGrowth = true"
          >
            统一改为上述练度
          </button>
          <button
            type="button"
            :class="{ on: !overwriteOwnedGrowth }"
            :disabled="saving"
            @click="overwriteOwnedGrowth = false"
          >
            保留各自原有练度
          </button>
        </div>
      </div>

      <!-- 规则不兼容提示：绝不静默丢弃 -->
      <div v-if="incompatibleSelectedCount > 0" class="brush-warning" role="alert">
        <TriangleAlert :size="14" aria-hidden="true" />
        <span>
          已选中含 {{ incompatibleSelectedCount }} 位不支持「{{ targetStarLabel }}」的密探（隐密最高 4 星、SP 无觉醒），加入待保存时将自动跳过。
        </span>
      </div>

      <div class="brush-zone-actions" :class="{ open: brushOpen }">
        <div class="select-shortcuts">
          <span class="brush-step"><span class="step-no">2</span>再勾选你拥有的密探</span>
          <button
            type="button"
            class="shortcut-btn"
            :disabled="saving || targetStar >= 5 || blueSelectableIds.length === 0"
            :title="targetStar >= 5 ? '隐密（蓝卡）最高 4 星，不可套用 5 星或觉醒' : '勾选当前列表全部隐密密探'"
            @click="selectIds(blueSelectableIds)"
          >
            蓝卡全选
          </button>
          <button
            type="button"
            class="shortcut-btn"
            :disabled="saving || purpleSelectableIds.length === 0"
            @click="selectIds(purpleSelectableIds)"
          >
            紫卡全选
          </button>
          <button
            type="button"
            class="shortcut-btn"
            :disabled="saving || allSelectableIds.length === 0"
            @click="selectIds(allSelectableIds)"
          >
            全选当前
          </button>
          <button
            type="button"
            class="shortcut-btn ghost"
            :disabled="saving || selectedIds.length === 0"
            @click="clearSelection"
          >
            清空勾选
          </button>
        </div>

        <div class="stamp-cluster">
          <span class="selected-counter">已勾 <b>{{ selectedIds.length }}</b> 位</span>
          <button
            type="button"
            class="stamp-btn"
            :disabled="saving || !stampCount"
            @click="stampSelection"
          >
            <Plus :size="15" aria-hidden="true" />
            <span>{{ stampCount === null ? '先选星级' : `加入待保存 (${stampCount})` }}</span>
          </button>
        </div>
      </div>
    </div>

    <!-- 高密度密探勾选网格（点选不重排，状态原位标识） -->
    <div class="batch-grid-wrap">
      <div v-if="operators.length === 0" class="empty-grid">
        没有符合当前筛选条件的密探
      </div>
      <ul v-else class="batch-grid" aria-label="可批量勾选的密探列表">
        <li v-for="op in operators" :key="op.id" class="batch-grid-cell">
          <label
            class="op-tile"
            :class="{
              checked: selectedSet.has(op.id),
              staged: isStaged(op.id),
              blocked: Boolean(limitReason(op)),
            }"
            :title="limitReason(op) || op.name"
          >
            <input
              type="checkbox"
              class="op-tile-check"
              :checked="selectedSet.has(op.id)"
              :disabled="saving || Boolean(limitReason(op))"
              :aria-label="`选择${op.name}`"
              @change="toggleSelect(op.id)"
            />
            <!-- 横版小卡：头像带品质色边，右侧名字 + 一行状态；只在勾选时出现勾标 -->
            <span class="op-tile-avatar" :class="`ring-${rarityBadgeClass(op)}`" :title="rarityText(op)">
              <OperatorImage batch :operator-id="op.id" v-if="(op.avatarSrc || getOperator(op.id)?.avatarLink) && !brokenAvatars[op.id]" :src="op.avatarSrc" alt="" @error="brokenAvatars[op.id] = true" />
              <span v-else class="op-tile-monogram">{{ monogram(op) }}</span>
            </span>
            <span class="op-tile-text">
              <span class="op-tile-name">{{ op.name }}</span>
              <span v-if="limitReason(op)" class="op-tile-status blocked">{{ isSpOperator(op) ? 'SP 无觉醒' : '最高 4星' }}</span>
              <span v-else-if="isStaged(op.id)" class="op-tile-status staged">待存 {{ shortSummary(props.stagedMap[op.id]) }}</span>
              <span v-else-if="isSavedOwned(op.id)" class="op-tile-status owned">{{ shortSummary(props.savedMap[op.id]) }}</span>
              <span v-else class="op-tile-status unowned">未建档</span>
            </span>
            <span v-if="selectedSet.has(op.id)" class="tile-check-badge" aria-hidden="true"><Check :size="11" :stroke-width="3.5" /></span>
          </label>
        </li>
      </ul>
    </div>
  </section>
</template>

<script setup>
import OperatorImage from '@/components/operator/OperatorImage.vue'
import { getOperator } from '@/store/operatorCatalog.js'
import { computed, reactive, ref, watch } from 'vue'
import { Check, Plus, TriangleAlert } from '@lucide/vue'
import {
  GROWTH_PRESETS,
  OPERATOR_LEVEL_MAX,
  STAR_CHOICES,
  clampGrowth,
  getMaxEliteForLevel,
  isSpOperator,
  monogram,
  rarityBadgeClass,
  rarityText,
  starLimitReason,
} from './quickEntryUtils.js'

const props = defineProps({
  operators: { type: Array, default: () => [] },
  savedMap: { type: Object, default: () => ({}) },
  stagedMap: { type: Object, default: () => ({}) },
  catalogMap: { type: Object, default: () => ({}) },
  saving: { type: Boolean, default: false },
})

const emit = defineEmits(['stamp', 'selection-change'])

const targetStar = ref(null)
const targetLevel = ref(1)
const targetElite = ref(1)
const overwriteOwnedGrowth = ref(false)
const selectedIds = ref([])
const brokenAvatars = reactive({})
const brushOpen = ref(true)

const maxElite = computed(() => getMaxEliteForLevel(targetLevel.value))
const selectedSet = computed(() => new Set(selectedIds.value))

const targetStarLabel = computed(() => {
  return STAR_CHOICES.find((s) => s.value === targetStar.value)?.label || ''
})

function limitReason(op) {
  return targetStar.value === null ? '' : starLimitReason(op, targetStar.value)
}

function isSavedOwned(id) {
  const rec = props.savedMap[id]
  return Boolean(rec && rec.owned)
}

function isStaged(id) {
  return Object.prototype.hasOwnProperty.call(props.stagedMap, id)
}

function shortSummary(rec) {
  if (!rec || !rec.owned) return '未建档'
  if (rec.stageUnknown) return `待确认 Lv${rec.level}`
  if (!rec.star) return '未建档'
  const star = rec.star === 6 ? '觉醒' : `${rec.star}星`
  return `${star} Lv${rec.level}`
}

const allSelectableIds = computed(() =>
  props.operators.filter((op) => !limitReason(op)).map((op) => op.id)
)

const blueSelectableIds = computed(() =>
  props.operators.filter((op) => !isSpOperator(op) && Number(op.rarity) === 3 && !limitReason(op)).map((op) => op.id)
)

const purpleSelectableIds = computed(() =>
  props.operators.filter((op) => !isSpOperator(op) && Number(op.rarity) === 4 && !limitReason(op)).map((op) => op.id)
)

const applicableSelectedIds = computed(() => {
  return selectedIds.value.filter((id) => {
    const op = props.catalogMap[id]
    return !op || !limitReason(op)
  })
})

const incompatibleSelectedCount = computed(() => selectedIds.value.length - applicableSelectedIds.value.length)

const selectedOwnedCount = computed(() =>
  applicableSelectedIds.value.filter((id) => isSavedOwned(id)).length
)

const stampCount = computed(() => targetStar.value === null ? null : applicableSelectedIds.value.length)

watch([() => selectedIds.value.length, stampCount], ([total, applicable]) => {
  emit('selection-change', { total, applicable })
}, { immediate: true })

function normalizeGrowth() {
  const clamped = clampGrowth(targetLevel.value, targetElite.value)
  targetLevel.value = clamped.level
  targetElite.value = clamped.elite
}

function applyPreset(preset) {
  targetLevel.value = preset.level
  targetElite.value = preset.elite
}

function toggleSelect(id) {
  if (selectedSet.value.has(id)) {
    selectedIds.value = selectedIds.value.filter((item) => item !== id)
  } else {
    selectedIds.value = [...selectedIds.value, id]
  }
}

function selectIds(ids) {
  if (!ids.length) return
  selectedIds.value = Array.from(new Set([...selectedIds.value, ...ids]))
}

function clearSelection() {
  selectedIds.value = []
}

function stampSelection() {
  if (props.saving || !stampCount.value) return
  normalizeGrowth()
  emit('stamp', {
    ids: [...applicableSelectedIds.value],
    star: targetStar.value,
    level: targetLevel.value,
    elite: targetElite.value,
    overwriteOwnedGrowth: overwriteOwnedGrowth.value,
  })
  // 写入待保存清单后立即清空勾选，杜绝残留误覆盖
  selectedIds.value = []
}

defineExpose({ stampSelection, clearSelection })
</script>

<style scoped>
.batch-workspace {
  display: flex;
  flex-direction: column;
  gap: 14px;
  min-width: 0;
  transition: opacity 0.16s;
}

.batch-workspace.is-saving {
  opacity: 0.62;
  pointer-events: none;
}

.brush-panel {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 16px;
  overflow: hidden;
}

.brush-zone-values {
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.brush-group {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px 10px;
}

.brush-step {
  margin: 0;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 13.5px;
  font-weight: 800;
  color: var(--ink);
}

.step-no {
  flex: none;
  display: inline-grid;
  place-items: center;
  width: 18px;
  height: 18px;
  margin-right: 6px;
  border-radius: 50%;
  background: var(--tea);
  color: var(--on-strong);
  font-family: var(--font-d);
  font-size: 11px;
  font-weight: 800;
  vertical-align: 1px;
}

.brush-step .step-no {
  margin-right: 0;
}

.select-shortcuts .brush-step {
  margin-right: 4px;
}

.brush-label {
  flex: none;
  font-size: 12.5px;
  font-weight: 800;
  color: var(--ink-60);
  min-width: 54px;
}

.star-pills {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.star-pill {
  min-height: var(--control-h-sm);
  padding: 0 12px;
  border-radius: 9px;
  border: 1px solid var(--line);
  background: var(--paper);
  color: var(--ink-60);
  font-size: 13px;
  font-weight: 700;
  cursor: pointer;
  transition: background-color 0.16s, border-color 0.16s, color 0.16s;
}

.star-pill.on {
  background: var(--tea);
  border-color: var(--tea);
  color: var(--on-strong);
}

.growth-inputs {
  display: flex;
  align-items: center;
  gap: 8px;
}

.num-field {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: var(--control-h-sm);
  padding: 0 9px;
  border-radius: 9px;
  border: 1px solid var(--line);
  background: var(--cream);
  font-size: 12.5px;
  color: var(--ink-60);
}

.num-field input {
  width: 44px;
  min-height: 28px;
  padding: 0 2px;
  border: none;
  background: transparent;
  color: var(--ink);
  font-family: var(--font-d);
  font-weight: 800;
  font-size: 14px;
  text-align: center;
  box-shadow: none;
}

.num-field input:focus-visible {
  box-shadow: none;
  outline: none;
}

.num-field:focus-within {
  border-color: var(--theme-focus, var(--accent));
}

.num-field small {
  font-size: 11px;
  color: var(--ink-35);
  font-variant-numeric: tabular-nums;
}

.preset-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.preset-chip {
  min-height: var(--control-h-sm);
  padding: 0 10px;
  border-radius: 9px;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink-60);
  font-family: var(--font-d);
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
}

.preset-chip.on {
  background: var(--yellow);
  border-color: var(--yellow-deep);
  color: var(--ink);
}

.brush-owned-policy {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 8px 14px;
  background: var(--cream);
  border-top: 1px dashed var(--line);
  font-size: 12.5px;
  color: var(--ink-60);
}

.policy-seg {
  display: inline-flex;
  gap: 4px;
  padding: 2px;
  border-radius: 9px;
  background: var(--paper);
  border: 1px solid var(--line);
}

.policy-seg button {
  min-height: 26px;
  padding: 0 10px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--ink-60);
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
}

.policy-seg button.on {
  background: var(--surface);
  color: var(--ink);
}

.brush-warning {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 8px 14px;
  background: var(--theme-danger-wash, var(--paper));
  border-top: 1px solid var(--theme-danger-line, var(--line));
  color: var(--theme-danger-text, var(--rouge));
  font-size: 12px;
  font-weight: 600;
  line-height: 1.45;
}

.brush-warning svg {
  flex: none;
  margin-top: 2px;
}

.brush-zone-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px 12px;
  padding: 10px 14px;
  background: var(--paper);
  border-top: 1px solid var(--line);
}

.select-shortcuts {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}

.shortcut-btn {
  min-height: var(--control-h-sm);
  padding: 0 11px;
  border-radius: 9px;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
}

.shortcut-btn.ghost {
  background: transparent;
  color: var(--ink-60);
}

.shortcut-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.stamp-cluster {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-left: auto;
}

.selected-counter {
  font-size: 13px;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}

.selected-counter b {
  font-family: var(--font-d);
  color: var(--theme-accent-text, var(--accent-strong));
}

.stamp-btn {
  min-width: 12em;
  justify-content: center;
  white-space: nowrap;
  min-height: var(--control-h);
  padding: 0 14px;
  border: 1px solid var(--yellow-deep);
  border-radius: 10px;
  background: var(--yellow);
  color: var(--ink);
  font-size: 13px;
  font-weight: 800;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
}

.stamp-btn:hover:not(:disabled) {
  border-color: var(--accent);
}

.stamp-btn:disabled {
  opacity: 0.42;
  cursor: not-allowed;
}

/* ---- 密探勾选网格 ---- */
.batch-grid-wrap {
  min-height: 440px;
}

.empty-grid {
  padding: 56px 20px;
  text-align: center;
  background: var(--surface);
  border: 1px dashed var(--line);
  border-radius: 16px;
  color: var(--ink-60);
  font-size: 14px;
  font-weight: 700;
}

.batch-grid {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
  gap: 8px;
}

.batch-grid-cell {
  min-width: 0;
}

.op-tile {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  height: 100%;
  min-height: 58px;
  padding: 7px 10px 7px 8px;
  border-radius: 12px;
  background: var(--surface);
  border: 1px solid var(--line);
  cursor: pointer;
  transition: border-color 0.14s, background-color 0.14s;
}

.op-tile:hover:not(.blocked) {
  border-color: var(--yellow-deep);
}

.op-tile.staged:not(.checked) {
  background: var(--cream);
}

.op-tile.checked {
  border-color: var(--accent);
  background: var(--cream);
}

.op-tile.blocked {
  opacity: 0.5;
  cursor: not-allowed;
}

/* 原生复选框只保留给读屏和键盘 */
.op-tile-check {
  position: absolute;
  width: 1px;
  height: 1px;
  opacity: 0;
  pointer-events: none;
}

.op-tile:has(.op-tile-check:focus-visible) {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 2px;
}

.op-tile-avatar {
  flex: none;
  width: 42px;
  height: 42px;
  border-radius: 10px;
  border: 1.5px solid var(--line);
  background: var(--paper);
  overflow: hidden;
}

.op-tile-avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.ring-rarity-r3 {
  border-color: var(--theme-info-text, var(--brand-blue));
}

.ring-rarity-r4 {
  border-color: var(--theme-purple-text, var(--slate-deep));
}

.ring-rarity-r5 {
  border-color: var(--yellow-deep);
}

.ring-rarity-movie {
  border-color: var(--theme-danger-text, var(--rouge));
}

.op-tile-monogram {
  display: grid;
  place-items: center;
  width: 100%;
  height: 100%;
  font-family: var(--font-s);
  font-weight: 800;
  font-size: 15px;
  color: var(--ink-60);
}

.op-tile-text {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.tile-check-badge {
  position: absolute;
  top: -6px;
  right: -6px;
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--accent);
  color: var(--on-strong);
}

.op-tile-name {
  overflow: hidden;
  font-size: 14px;
  font-weight: 800;
  line-height: 1.35;
  color: var(--ink);
  white-space: nowrap;
  text-overflow: ellipsis;
}

.op-tile-status {
  overflow: hidden;
  font-size: 12px;
  font-weight: 700;
  line-height: 1.35;
  white-space: nowrap;
  text-overflow: ellipsis;
  font-variant-numeric: tabular-nums;
}

.op-tile-status.staged {
  color: var(--theme-accent-text, var(--accent-strong));
}

.op-tile-status.owned {
  color: var(--ink-60);
}

.op-tile-status.unowned {
  color: var(--ink-35);
  font-weight: 600;
}

.op-tile-status.blocked {
  color: var(--theme-danger-text, var(--rouge));
}

.brush-summary {
  display: none;
}

@media (max-width: 767px) {
  .brush-summary {
    display: flex;
    padding: 10px 12px;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 13.5px;
    color: var(--ink-60);
  }

  .brush-summary b {
    color: var(--ink);
  }

  /* 手机：① 在摘要行，② 在底栏上方，面板内不重复 */
  .brush-zone-values > .brush-step,
  .select-shortcuts .brush-step {
    display: none;
  }

  .brush-summary-btn {
    min-height: 34px;
    padding: 0 12px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--surface);
    color: var(--ink);
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
  }

  .brush-zone-values:not(.open) {
    display: none;
  }

  .brush-zone-values {
    padding: 10px 12px;
    gap: 8px;
  }

  .brush-label {
    width: 100%;
    min-width: 0;
  }

  .star-pills {
    width: 100%;
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 4px;
  }

  .star-pill {
    padding: 0 2px;
    font-size: 12px;
    text-align: center;
  }

  .growth-inputs {
    width: 100%;
    display: grid;
    grid-template-columns: 1fr 1fr;
  }

  .num-field input {
    width: 100%;
    flex: 1;
    font-size: 16px;
  }

  .preset-row {
    width: 100%;
  }

  .brush-zone-actions {
    padding: 10px 12px;
  }

  .stamp-cluster {
    display: none;
  }

  .batch-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .op-tile {
    gap: 8px;
    padding: 6px 8px 6px 6px;
  }

  .brush-zone-actions:not(.open) {
    display: none;
  }
}

@media (hover: none) {
  .star-pill:hover,
  .preset-chip:hover,
  .shortcut-btn:hover,
  .op-tile:hover {
    border-color: inherit;
  }
}
</style>
