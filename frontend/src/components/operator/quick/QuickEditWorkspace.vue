<template>
  <section class="quick-workspace" :class="{ 'is-saving': saving }" aria-label="逐行编辑列表">
    <div v-if="operators.length === 0" class="empty-rows">
      没有符合当前筛选条件的密探
    </div>

    <div v-else class="op-table">
      <!-- 宽容器列头：给星阶、等级、修为定锚，行内不再重复写字段名 -->
      <div class="op-head" aria-hidden="true">
        <span class="h-id">密探</span>
        <span class="h-star">星阶</span>
        <span class="h-lv">等级</span>
        <span class="h-el">修为</span>
      </div>
      <ul class="op-rows" aria-label="密探逐行编辑列表">
        <!-- 紧凑行：≥680px 容器单行约 64px；更窄时两行（身份+等级修为 / 星阶） -->
        <li
          v-for="op in operators"
          :key="op.id"
          :id="`quick-row-${op.id}`"
          class="op-row"
          :class="{
            dirty: isDirty(op.id),
            highlighted: highlightedId === op.id,
            unowned: !effectiveRecord(op.id).owned,
          }"
        >
          <div class="row-identity">
            <span v-if="(op.avatarSrc || getOperator(op.id)?.avatarLink) && !brokenAvatars[op.id]" class="row-avatar">
              <OperatorImage :operator-id="op.id" :src="op.avatarSrc" :alt="op.name" loading="lazy" @error="brokenAvatars[op.id] = true" />
            </span>
            <span v-else class="row-monogram">{{ monogram(op) }}</span>
            <div class="row-name-block">
              <div class="row-name-line">
                <strong class="row-name">{{ op.name }}</strong>
                <span class="rarity-pill" :class="rarityBadgeClass(op)">{{ rarityText(op) }}</span>
                <Link2
                  v-if="linkedName(op.id)"
                  :size="13"
                  class="sp-link"
                  :title="`与 ${linkedName(op.id)} 同步等级与修为`"
                  :aria-label="`与 ${linkedName(op.id)} 同步等级与修为`"
                />
              </div>
              <span v-if="isDirty(op.id)" class="row-sub was">
                <span class="row-sub-text">{{ isSavedOwned(op.id) ? `原档 ${savedSummary(op)}` : '新建档' }}</span>
                <button
                  type="button"
                  class="sub-undo"
                  :disabled="saving"
                  :aria-label="`撤销${op.name}的修改`"
                  @click="$emit('revert', op.id)"
                >撤销</button>
              </span>
              <span v-else class="row-sub">
                <span class="sub-rarity">{{ rarityText(op) }} · </span>{{ op.prof }}<template v-if="formatSubProfText(op)"> · {{ formatSubProfText(op) }}</template>
              </span>
            </div>
          </div>

          <div class="row-star-group" role="radiogroup" :aria-label="`${op.name}星阶`">
            <button
              type="button"
              role="radio"
              class="row-star-btn unowned-btn"
              :class="{ on: !effectiveRecord(op.id).owned, diff: starChanged(op.id) && !effectiveRecord(op.id).owned }"
              :aria-checked="!effectiveRecord(op.id).owned"
              :disabled="saving"
              title="未拥有"
              @click="setStar(op, 0)"
            >未</button>
            <button
              v-for="s in STAR_CHOICES"
              :key="s.value"
              type="button"
              role="radio"
              class="row-star-btn"
              :class="{
                on: effectiveRecord(op.id).owned && effectiveRecord(op.id).star === s.value,
                diff: starChanged(op.id) && effectiveRecord(op.id).star === s.value,
                wide: s.value === 6,
              }"
              :aria-checked="effectiveRecord(op.id).owned && effectiveRecord(op.id).star === s.value"
              :disabled="saving || s.value > maxStarForOperator(op)"
              :title="s.value > maxStarForOperator(op) ? starLimitReason(op, s.value) : s.label"
              @click="setStar(op, s.value)"
            ><span>{{ s.value === 6 ? '觉醒' : s.value }}</span><span v-if="s.value !== 6" class="star-unit">★</span></button>
          </div>

          <!-- 未建档：同尺寸占位文字；点星阶后原位换成输入框，行高不变 -->
          <div v-if="!effectiveRecord(op.id).owned" class="row-growth-empty" aria-label="未拥有，点星阶建档">—</div>
          <template v-else>
            <label class="row-num-field lv" :class="{ diff: fieldChanged(op.id, 'level') }">
              <span class="field-label">Lv</span>
              <input
                type="number"
                inputmode="numeric"
                min="1"
                :max="OPERATOR_LEVEL_MAX"
                :value="effectiveRecord(op.id).level"
                :disabled="saving"
                :aria-label="`${op.name} 等级`"
                @focus="onLevelFocus(op, $event)"
                @blur="presetFor = ''"
                @change="onLevelChange(op, $event.target.value, $event.target)"
              />
            </label>
            <label class="row-num-field el" :class="{ diff: fieldChanged(op.id, 'elite') }">
              <span class="field-label">修</span>
              <input
                type="number"
                inputmode="numeric"
                min="1"
                :max="maxEliteOf(op.id)"
                :value="effectiveRecord(op.id).elite"
                :disabled="saving"
                :aria-label="`${op.name} 修为，最高 ${maxEliteOf(op.id)}`"
                @focus="$event.target.select()"
                @change="onEliteChange(op, $event.target.value, $event.target)"
              />
              <small>/{{ maxEliteOf(op.id) }}</small>
              <!-- 聚焦等级时浮出常用练度：挂在修为框上、右缘对齐，不占位 -->
              <span v-if="presetFor === op.id" class="preset-pop" role="group" aria-label="常用练度">
                <button
                  v-for="p in ROW_PRESETS"
                  :key="p.short"
                  type="button"
                  :class="{ on: effectiveRecord(op.id).level === p.level && effectiveRecord(op.id).elite === p.elite }"
                  @mousedown.prevent
                  @click="applyRowPreset(op, p)"
                >{{ p.short }}</button>
              </span>
            </label>
          </template>

          <div class="row-act">
            <button
              v-if="isDirty(op.id)"
              type="button"
              class="row-undo-btn"
              :disabled="saving"
              :aria-label="`撤销${op.name}的修改`"
              title="撤销这一行"
              @click="$emit('revert', op.id)"
            >
              <RotateCcw :size="15" aria-hidden="true" />
            </button>
          </div>
        </li>
      </ul>
    </div>
  </section>
</template>

<script setup>
import OperatorImage from '@/components/operator/OperatorImage.vue'
import { getOperator } from '@/store/operatorCatalog.js'
import { reactive, ref } from 'vue'
import { Link2, RotateCcw } from '@lucide/vue'
import {
  GROWTH_PRESETS,
  OPERATOR_LEVEL_MAX,
  STAR_CHOICES,
  clampGrowth,
  formatRecordSummary,
  formatSubProfText,
  getMaxEliteForLevel,
  maxStarForOperator,
  monogram,
  rarityBadgeClass,
  rarityText,
  starLimitReason,
} from './quickEntryUtils.js'

const ROW_PRESETS = GROWTH_PRESETS.map((p) => ({
  short: p.short,
  level: p.level,
  elite: p.elite,
}))

const props = defineProps({
  operators: { type: Array, default: () => [] },
  savedMap: { type: Object, default: () => ({}) },
  stagedMap: { type: Object, default: () => ({}) },
  catalogMap: { type: Object, default: () => ({}) },
  linkedMap: { type: Object, default: () => ({}) },
  saving: { type: Boolean, default: false },
  highlightedId: { type: String, default: '' },
})

const emit = defineEmits(['update-op', 'revert'])

const brokenAvatars = reactive({})
const presetFor = ref('')

function onLevelFocus(op, event) {
  event.target.select()
  presetFor.value = op.id
}

function savedRecord(id) {
  const rec = props.savedMap[id]
  return rec && rec.owned ? rec : { owned: false, star: 0, node: 0, level: 0, elite: 0 }
}

function isDirty(id) {
  return Object.prototype.hasOwnProperty.call(props.stagedMap, id)
}

function isSavedOwned(id) {
  const rec = props.savedMap[id]
  return Boolean(rec && rec.owned)
}

function savedSummary(op) {
  return formatRecordSummary(props.savedMap[op.id], op)
}

function effectiveRecord(id) {
  const rec = isDirty(id) ? props.stagedMap[id] : props.savedMap[id]
  if (!rec || !rec.owned) {
    return { owned: false, star: 0, node: 0, level: 0, elite: 0 }
  }
  return rec
}

function starChanged(id) {
  if (!isDirty(id)) return false
  const cur = effectiveRecord(id)
  const prev = savedRecord(id)
  if (!cur.owned && !prev.owned) return false
  return cur.owned !== prev.owned || Boolean(cur.stageUnknown) !== Boolean(prev.stageUnknown) || cur.star !== prev.star
}

function fieldChanged(id, key) {
  if (!isDirty(id)) return false
  const cur = effectiveRecord(id)
  const prev = savedRecord(id)
  if (!cur.owned) return false
  return cur[key] !== prev[key]
}

function maxEliteOf(id) {
  const rec = effectiveRecord(id)
  return getMaxEliteForLevel(rec.level)
}

function linkedName(id) {
  const peers = props.linkedMap[id] || []
  const names = peers.map((peerId) => props.catalogMap[peerId]?.name).filter(Boolean)
  return names.join('、')
}

function findLinkedGrowth(id) {
  const peers = props.linkedMap[id] || []
  for (const peerId of peers) {
    const peerRec = props.stagedMap[peerId] || props.savedMap[peerId]
    if (peerRec && peerRec.owned) {
      return { level: peerRec.level, elite: peerRec.elite }
    }
  }
  return null
}

function setStar(op, nextStar) {
  const cur = effectiveRecord(op.id)
  const saved = props.savedMap[op.id]
  if (nextStar === 0) {
    emit('update-op', {
      id: op.id,
      next: { owned: false, star: 0, node: 0, level: 0, elite: 0 },
      growthChanged: false,
    })
    return
  }

  let nextLevel = cur.owned ? cur.level : 1
  let nextElite = cur.owned ? cur.elite : 1
  if (!cur.owned) {
    const linked = findLinkedGrowth(op.id)
    if (linked) {
      nextLevel = linked.level
      nextElite = linked.elite
    }
  }
  const keepNode = saved && saved.owned && saved.star === nextStar ? saved.node || 0 : 0
  const clamped = clampGrowth(Math.max(1, nextLevel), Math.max(1, nextElite))
  emit('update-op', {
    id: op.id,
    next: {
      owned: true,
      star: nextStar,
      node: keepNode,
      level: clamped.level,
      elite: clamped.elite,
    },
    growthChanged: !cur.owned,
  })
}

function onLevelChange(op, rawValue, inputEl) {
  const cur = effectiveRecord(op.id)
  if (!cur.owned) return
  if (String(rawValue).trim() === '') {
    if (inputEl) inputEl.value = String(cur.level)
    return
  }
  const parsed = Math.max(1, Math.min(OPERATOR_LEVEL_MAX, Math.trunc(Number(rawValue) || 1)))
  const clamped = clampGrowth(parsed, cur.elite)
  if (inputEl) inputEl.value = String(clamped.level)
  emit('update-op', {
    id: op.id,
    next: { ...cur, level: clamped.level, elite: clamped.elite },
    growthChanged: true,
  })
}

function onEliteChange(op, rawValue, inputEl) {
  const cur = effectiveRecord(op.id)
  if (!cur.owned) return
  if (String(rawValue).trim() === '') {
    if (inputEl) inputEl.value = String(cur.elite)
    return
  }
  const parsed = Math.max(1, Math.trunc(Number(rawValue) || 1))
  const clamped = clampGrowth(cur.level, parsed)
  if (inputEl) inputEl.value = String(clamped.elite)
  emit('update-op', {
    id: op.id,
    next: { ...cur, level: clamped.level, elite: clamped.elite },
    growthChanged: true,
  })
}

function applyRowPreset(op, preset) {
  const cur = effectiveRecord(op.id)
  if (!cur.owned) return
  emit('update-op', {
    id: op.id,
    next: { ...cur, level: preset.level, elite: preset.elite },
    growthChanged: true,
  })
}
</script>

<style scoped>
.quick-workspace {
  min-height: 440px;
  min-width: 0;
  container-type: inline-size;
  transition: opacity 0.16s;
}

.quick-workspace.is-saving {
  opacity: 0.62;
  pointer-events: none;
}

.empty-rows {
  padding: 56px 20px;
  text-align: center;
  background: var(--surface);
  border: 1px dashed var(--line);
  border-radius: 16px;
  color: var(--ink-60);
  font-size: 14px;
  font-weight: 700;
}

.op-table {
  border: 1px solid var(--line);
  border-radius: 16px;
  background: var(--surface);
}

.op-rows {
  list-style: none;
  margin: 0;
  padding: 0;
}

.op-row:last-child {
  border-radius: 0 0 16px 16px;
}

/* 单行：身份 | 星阶 | 等级 | 修为 | 撤销；列头与行共用同一套列宽 */
.op-head,
.op-row {
  display: grid;
  grid-template-columns: minmax(140px, 1fr) 282px 76px 96px 30px;
  grid-template-areas: "id star lv el act";
  column-gap: 10px;
}

.op-head {
  align-items: center;
  min-height: 34px;
  padding: 0 10px 0 14px;
  border-bottom: 1px solid var(--line);
  border-radius: 16px 16px 0 0;
  background: var(--paper);
  color: var(--ink-60);
  font-size: 12px;
  font-weight: 700;
}

.op-head .h-id { grid-area: id; }
.op-head .h-star { grid-area: star; padding-left: 4px; }
.op-head .h-lv { grid-area: lv; padding-left: 9px; }
.op-head .h-el { grid-area: el; padding-left: 9px; }

.op-row {
  position: relative;
  align-items: center;
  min-height: 64px;
  padding: 10px 10px 10px 14px;
  border-bottom: 1px solid var(--line);
  transition: background-color 0.16s;
}

.op-row:last-child {
  border-bottom: 0;
}

.op-row.dirty {
  background: var(--cream);
}

.op-row.dirty::before {
  content: '';
  position: absolute;
  top: 10px;
  bottom: 10px;
  left: 0;
  width: 3px;
  border-radius: 0 3px 3px 0;
  background: var(--accent);
}

.op-row.highlighted {
  box-shadow: inset 0 0 0 1px var(--accent);
}

.row-identity {
  grid-area: id;
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.row-avatar,
.row-monogram {
  width: 40px;
  height: 40px;
  border-radius: 10px;
  border: 1px solid var(--line);
  background: var(--paper);
  flex: none;
  overflow: hidden;
}

.row-avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.row-monogram {
  display: grid;
  place-items: center;
  font-family: var(--font-s);
  font-weight: 800;
  font-size: 16px;
  color: var(--ink-60);
}

.op-row.unowned .row-avatar {
  opacity: 0.72;
}

.row-name-block {
  display: grid;
  min-width: 0;
}

.row-name-line {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.row-name {
  overflow: hidden;
  font-size: 15px;
  font-weight: 800;
  color: var(--ink);
  white-space: nowrap;
  text-overflow: ellipsis;
}

.rarity-pill {
  flex: none;
  font-size: 11px;
  font-weight: 700;
  padding: 1px 6px;
  border-radius: 5px;
  line-height: 1.45;
}

.rarity-r3 {
  background: color-mix(in srgb, var(--theme-info-bg, var(--mist)) 42%, var(--surface));
  color: var(--theme-info-text, var(--brand-blue));
}

.rarity-r4 {
  background: color-mix(in srgb, var(--theme-purple-bg, var(--mist)) 32%, var(--surface));
  color: var(--theme-purple-text, var(--slate-deep));
}

.rarity-r5 {
  background: color-mix(in srgb, var(--yellow) 60%, var(--surface));
  color: var(--theme-accent-text, var(--accent-strong));
}

.rarity-movie {
  background: color-mix(in srgb, var(--theme-danger-bg, var(--yellow)) 34%, var(--surface));
  color: var(--theme-danger-text, var(--rouge));
}

.sp-link {
  flex: none;
  color: var(--theme-info-text, var(--brand-blue));
}

.row-sub {
  overflow: hidden;
  font-size: 12.5px;
  color: var(--ink-60);
  white-space: nowrap;
  text-overflow: ellipsis;
}

.sub-rarity {
  display: none;
}

.row-sub.was {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}

.row-sub-text {
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 窄容器才用：撤销跟在原档后面，不单独占列 */
.sub-undo {
  display: none;
  flex: none;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
}

/* 星阶 */
.row-star-group {
  grid-area: star;
  justify-self: start;
  display: inline-flex;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--paper);
}

.row-star-btn {
  min-width: 36px;
  height: 34px;
  padding: 0 6px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--ink-60);
  font-family: var(--font-d);
  font-size: 13px;
  font-weight: 700;
  cursor: pointer;
  transition: background-color 0.14s, color 0.14s;
}

.row-star-btn.wide {
  min-width: 44px;
  font-family: var(--font-b);
}

/* 宽容器有列头，星阶只写数字 */
.star-unit {
  display: none;
}

.row-star-btn:hover:not(:disabled):not(.on) {
  background: var(--cream);
  color: var(--ink);
}

.row-star-btn.on {
  background: var(--tea);
  color: var(--on-strong);
}

.row-star-btn.unowned-btn.on {
  background: var(--surface);
  color: var(--ink-60);
}

.row-star-btn.on.diff {
  background: var(--accent);
  color: var(--on-strong);
}

.row-star-btn:disabled:not(.on) {
  opacity: 0.28;
  cursor: not-allowed;
}

/* 等级 / 修为 */
.row-growth-empty {
  grid-column: lv / span 2;
  display: flex;
  align-items: center;
  justify-content: center;
  height: 36px;
  color: var(--ink-35);
  font-size: 13px;
}

.row-num-field {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 36px;
  padding: 0 8px;
  border-radius: 9px;
  border: 1px solid var(--line);
  background: var(--paper);
  font-size: 12px;
  color: var(--ink-60);
}

.row-num-field .field-label {
  display: none;
}

.row-num-field.lv {
  grid-area: lv;
}

.row-num-field.el {
  grid-area: el;
}

.row-num-field input {
  flex: 1 1 0;
  width: 0;
  min-width: 0;
  min-height: 0;
  height: 100%;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--ink);
  font-family: var(--font-d);
  font-weight: 800;
  font-size: 15px;
  text-align: right;
  box-shadow: none;
  -moz-appearance: textfield;
}

.row-num-field input::-webkit-inner-spin-button,
.row-num-field input::-webkit-outer-spin-button {
  -webkit-appearance: none;
  margin: 0;
}

.row-num-field input:focus-visible {
  box-shadow: none;
  outline: none;
}

.row-num-field:focus-within {
  border-color: var(--theme-focus, var(--accent));
}

.row-num-field.diff {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--yellow) 55%, var(--surface));
}

.row-num-field small {
  flex: none;
  font-size: 11px;
  color: var(--ink-35);
  font-variant-numeric: tabular-nums;
}

.preset-pop {
  position: absolute;
  z-index: var(--z-popover, 55);
  top: calc(100% + 4px);
  right: -1px;
  display: flex;
  gap: 4px;
  padding: 4px;
  border: 1px solid var(--accent);
  border-radius: 10px;
  background: var(--surface);
  box-shadow: 0 8px 18px rgba(var(--theme-shadow-rgb, 70, 50, 32), 0.14);
}

.preset-pop button {
  min-height: 28px;
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--paper);
  color: var(--ink);
  font-family: var(--font-d);
  font-size: 12px;
  font-weight: 700;
  white-space: nowrap;
  cursor: pointer;
}

.preset-pop button.on {
  background: var(--yellow);
  border-color: var(--yellow-deep);
}

.row-act {
  grid-area: act;
  display: grid;
  place-items: center;
}

.row-undo-btn {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--ink-60);
  cursor: pointer;
}

.row-undo-btn:hover:not(:disabled) {
  background: var(--surface);
  color: var(--ink);
}

/* 窄容器（平板侧栏旁、手机）：两行 */
@container (max-width: 679px) {
  .op-head {
    display: none;
  }

  .op-row:first-child {
    border-radius: 16px 16px 0 0;
  }

  .op-row {
    grid-template-columns: minmax(0, 1fr) 68px 84px;
    grid-template-areas:
      "id lv el"
      "star star star";
    row-gap: 10px;
    column-gap: 6px;
    padding: 12px;
  }

  .row-act {
    display: none;
  }

  .sub-undo {
    display: inline;
  }

  .row-num-field .field-label {
    display: inline;
  }

  .star-unit {
    display: inline;
    color: var(--ink-35);
    font-size: 11px;
  }

  .row-star-btn.on .star-unit {
    color: inherit;
  }

  .row-star-group {
    display: grid;
    justify-self: stretch;
    grid-template-columns: repeat(7, minmax(0, 1fr));
  }

  .row-name-line .rarity-pill {
    display: none;
  }

  .sub-rarity {
    display: inline;
  }

  .row-star-btn,
  .row-star-btn.wide {
    min-width: 0;
    height: 38px;
    padding: 0 2px;
  }

  .row-num-field {
    height: 38px;
    padding: 0 6px;
  }

  .row-growth-empty {
    height: 38px;
  }

  /* 手机向上弹出，不盖住本行星阶 */
  .preset-pop {
    top: auto;
    bottom: calc(100% + 6px);
  }
}

@media (hover: none) {
  .row-star-btn:hover:not(:disabled):not(.on) {
    background: transparent;
    color: var(--ink-60);
  }
}
</style>
