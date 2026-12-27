<template>
  <section id="operator-editor-stars" class="mod mod-stars" aria-labelledby="editor-heading-stars" tabindex="-1">
    <header class="star-mod-head">
      <h3 id="editor-heading-stars">星石<span>主 {{ filled(0) }}/3 · 辅 {{ filled(3) }}/3</span></h3>
      <span class="mod-sub-badge">点击槽位选择</span>
    </header>
    <div class="editor-star-groups">
      <section v-for="group in groups" :key="group.kind" class="editor-star-group" :aria-label="group.kind + '槽位'">
        <span class="slot-kind">{{ group.kind }}</span>
        <div class="slot-grid">
          <div v-for="{ star, index } in group.items" :key="star.label" class="st-slot"
            :class="{ 'is-empty': !star.name, 'is-conflict': hasConflict(star), active: target === index }" :data-q="star.name ? 'guide' : undefined">
            <button type="button" class="slot-hit" :aria-label="'选择' + star.label + '：' + (star.name || '空')" aria-haspopup="dialog" @click="selectSlot(index)">
              <template v-if="star.name"><b :title="star.name">{{ star.name }}</b><small>{{ star.level ? 'Lv' + star.level : '等级未知' }}</small></template>
              <span v-else class="slot-add"><Plus :size="15" aria-hidden="true" />{{ star.label }}</span>
            </button>
            <button v-if="star.name" type="button" class="slot-x" :aria-label="'卸下' + star.label" @click="update(index, 'name', '')"><X :size="13" aria-hidden="true" /></button>
          </div>
        </div>
      </section>
    </div>
    <p v-if="conflicts.length" role="status" class="editor-inline-warn"><CircleAlert :size="14" aria-hidden="true" />佩戴待核对：{{ conflicts.join('；') }}</p>
    <p v-if="error && !open" role="alert" class="editor-inline-warn">{{ error }}</p>
    <div v-if="unparsed.length" class="star-unparsed-box">
      <p>以下旧草稿内容无法按槽位识别，配队表与出图中仍会原样保留。</p>
      <ul><li v-for="(line, index) in unparsed" :key="index">{{ line }}</li></ul>
      <button type="button" class="link-btn danger-link" @click="clearUnparsed">清除这些内容</button>
    </div>
    <Teleport to="body">
      <div v-if="open" class="sheet-mask battle-star-sheet" :style="viewportStyle" v-on="backdropClose">
        <div ref="panel" class="sheet" role="dialog" aria-modal="true" aria-labelledby="battle-star-sheet-title" tabindex="-1">
          <span class="sheet-grip" aria-hidden="true"></span>
          <div class="sheet-slots" role="group" aria-label="快速切换星石槽位">
            <button v-for="(star, index) in slots" :key="star.label" type="button" class="sheet-slot"
              :class="{ active: index === target, conflict: hasConflict(star) }" :aria-pressed="index === target" @click="selectSlot(index)">
              <small>{{ star.label }}</small><b>{{ star.name || '空' }}</b>
            </button>
          </div>
          <div ref="body" class="sheet-body" @focusin="revealFocusedControl">
            <div class="picker-head">
              <div class="picker-title">
                <strong id="battle-star-sheet-title">配置 {{ active.label }}</strong>
                <span>不绑定星石背包，等级未知可留空，不影响账号数据</span>
              </div>
              <button type="button" class="text-btn strong" @click="close">完成</button>
            </div>
            <section class="sheet-level-box" aria-label="星石等级">
              <div class="sheet-level-head">
                <span class="sheet-sec-label">等级</span>
                <div class="sheet-level-controls">
                  <button type="button" class="unknown" :class="{ on: !active.level }" :aria-pressed="!active.level" @click="setLevel('')">未知</button>
                  <OperatorStepper :key="target" :model-value="active.level" :min="1" :max="60" allow-empty revert-invalid reject-overflow
                    label="星石等级" class="sheet-level-stepper" @update:model-value="setLevel"
                    @invalid-input="error = '星石等级请填写 1–60 的整数，未知可留空。原等级未改。'" />
                </div>
              </div>
              <div class="sheet-level-quick" role="group" aria-label="快捷等级">
                <button v-for="lv in [1, 10, 20, 30, 40, 50, 60]" :key="lv" type="button"
                  :class="{ on: Number(active.level) === lv, 'is-max': lv === 60 }" :aria-pressed="Number(active.level) === lv"
                  @click="setLevel(lv)">{{ lv === 60 ? '满 60' : lv }}</button>
              </div>
            </section>
            <p v-if="error" class="editor-inline-warn" role="alert">{{ error }}</p>
            <p v-if="hasConflict(active)" class="editor-inline-warn" role="status">{{ conflicts.find(issue => issue.startsWith(active.label)) }}</p>
            <p v-if="active.name && !names.includes(active.name)" class="editor-inline-warn" role="status">旧记录「{{ active.name }}」不在当前图鉴中，可卸下或重新选择。</p>
            <div class="sheet-filter-bar">
              <div class="usage" role="group" aria-label="星石用途筛选">
                <button v-for="tag in usages" :key="tag" type="button" :class="{ on: usage === tag }" :aria-pressed="usage === tag" @click="usage = tag">{{ tag }}</button>
              </div>
              <label class="pk-search">
                <Search :size="15" aria-hidden="true" />
                <input v-model.trim="query" class="field-unstyled" type="search" aria-label="搜索星石名称" placeholder="搜星石名（如 天府、解神）" />
              </label>
            </div>
            <div class="star-name-grid" role="group" aria-label="选择星石名称">
              <button v-for="{ name, desc, reason, status } in options" :key="name" type="button" class="star-name-btn"
                :class="{ selected: active.name === name, unavailable: reason }" :disabled="Boolean(reason)"
                :aria-pressed="active.name === name" :title="reason || desc" :aria-label="name + '，' + (reason || desc)" @click="update(target, 'name', name)">
                <strong>{{ name }}</strong><small>{{ status || desc }}</small>
              </button>
            </div>
            <p v-if="!options.length" class="sheet-tip" role="status">没有匹配的星石，请调整用途或搜索词。</p>
            <div class="sheet-bottom-row">
              <button v-if="active.name" type="button" class="text-btn danger-link" @click="update(target, 'name', '')">卸下当前槽位</button>
              <span v-else class="sheet-tip">点选星石立即填入当前槽位，可点上方槽位连续配置</span>
            </div>
          </div>
        </div>
      </div>
    </Teleport>
  </section>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { CircleAlert, Plus, Search, X } from '@lucide/vue'
import OperatorStepper from '@/components/operator/editor/OperatorStepper.vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { MAIN_STAR_OPTIONS, ASSIST_STAR_OPTIONS, ASSIST_STAR_DESCRIPTIONS, STAR_STONE_RESTRICTIONS } from '@/data/starStones.js'
import { starUsageTags } from '@/data/starUsageTags.js'
import { battleStarConflicts, battleStarFields, battleStarNameError, battleStarUnparsed, battleStarWithoutUnparsed, updateBattleStar } from '../../utils/battleEditor.js'
import { dialog } from '../../utils/dialog.js'
const props = defineProps({ modelValue: { type: String, default: '' }, slot: { type: Number, required: true }, agent: { type: Object, default: null } })
const emit = defineEmits(['update:modelValue'])
const slots = computed(() => battleStarFields(props.modelValue)), error = ref('')
const groups = computed(() => ['主星', '辅星'].map((kind, group) => ({ kind, items: slots.value.slice(group * 3, group * 3 + 3).map((star, offset) => ({ star, index: group * 3 + offset })) })))
const unparsed = computed(() => battleStarUnparsed(props.modelValue))
const conflicts = computed(() => battleStarConflicts(props.modelValue, props.agent))

const target = ref(-1), panel = ref(null), body = ref(null)
const open = computed(() => target.value >= 0)
const active = computed(() => slots.value[target.value])
const main = computed(() => target.value < 3)
const usage = ref('全部'), query = ref('')
const usages = computed(() => main.value ? ['全部', '攻击', '生命', '其它'] : ['全部', '增伤', '免伤', '治疗', '抗性'])
const names = computed(() => main.value ? MAIN_STAR_OPTIONS : ASSIST_STAR_OPTIONS)
const options = computed(() => names.value.flatMap(name => {
  const tags = starUsageTags(name)
  if (usage.value !== '全部' && !tags.includes(usage.value)) return []
  const jobs = STAR_STONE_RESTRICTIONS[name]?.subProf
  const desc = ASSIST_STAR_DESCRIPTIONS[name] || (jobs ? jobs.join('/') + '限定 · ' : '') + tags.join('/')
  if (query.value && !name.includes(query.value) && !desc.includes(query.value)) return []
  const reason = battleStarNameError(props.modelValue, target.value, name, props.agent)
  const status = reason && (slots.value.some((star, index) => index !== target.value && star.name === name) ? '已装' : '不适用')
  return [{ name, desc, reason, status }]
}))
const filled = start => slots.value.slice(start, start + 3).filter(star => star.name).length
const hasConflict = star => conflicts.value.some(issue => issue.startsWith(star.label))
const { viewportStyle, revealFocusedControl } = useModalViewport(open, body, body)
useModalFocus(open, panel, { initialFocus: () => panel.value?.querySelector('.sheet-slot.active'), onEscape: close, preventRestoreScroll: true })
const backdropClose = useBackdropClose(close)
function selectSlot(index) {
  if (!open.value || main.value !== (index < 3)) usage.value = '全部'
  query.value = error.value = ''
  target.value = index
  body.value?.scrollTo({ top: 0 })
}
function close() {
  target.value = -1
  error.value = ''
}
watch(() => props.slot, close)
function setLevel(value) {
  update(target.value, 'level', value)
}
async function clearUnparsed() {
  const value = props.modelValue
  if (!await dialog.confirm({ title: '清除无法识别的星石内容？', message: `将删除 ${unparsed.value.length} 行无法按槽位识别的内容，已识别的六个槽位保留。`, type: 'danger', confirmText: '清除内容' })) return
  // 确认期间内容已变化（如切换槽位或继续编辑）时不覆盖。
  if (props.modelValue !== value) return
  error.value = ''
  emit('update:modelValue', battleStarWithoutUnparsed(value))
}
function update(index, field, value) {
  error.value = ''
  if (String(value) === slots.value[index][field]) return
  try {
    const rule = field === 'name' ? battleStarNameError(props.modelValue, index, value, props.agent) : ''
    if (rule) throw new Error(rule + '原内容未改。')
    emit('update:modelValue', updateBattleStar(props.modelValue, index, field, value))
  }
  catch (reason) { error.value = reason.message }
}
</script>

<style scoped src="../operator/editor/operatorStarEditor.css"></style>
<style scoped>
.st-slot.is-conflict, .sheet-slot.conflict { border-color: var(--theme-danger-text, var(--rouge)); background: var(--theme-danger-wash, var(--paper)); }
.st-slot.is-conflict::before { background: var(--theme-danger-text, var(--rouge)); }
.sheet { width: min(700px, 92vw); height: min(78dvh, 620px); color: var(--ink); box-shadow: 0 20px 52px rgb(var(--theme-shadow-rgb, 73, 59, 44), .28); }
.sheet-slots { grid-template-columns: repeat(6, minmax(0, 1fr)); background: var(--paper); }
.sheet-slot { padding: 7px 4px; }
.sheet-body { gap: 12px; padding: 14px 16px; }
.picker-title span { color: var(--ink-60); }
.usage { flex-wrap: wrap; }
.pk-search:focus-within { border-color: var(--accent); }
.sheet-level-quick button::after, .unknown::after { position: absolute; inset: -4px -2px; content: ""; }
.danger-link { color: var(--theme-danger-text, var(--rouge)); }
.sheet-level-box { display: grid; gap: 8px; padding: 10px 12px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); }
.sheet-level-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
.sheet-sec-label { color: var(--ink-60); font: 700 var(--fs-secondary) var(--font-b); }
.sheet-level-controls { display: inline-flex; align-items: center; gap: 8px; }
.sheet-level-stepper { width: 122px; }
.sheet-level-quick { display: flex; gap: 5px; }
.unknown, .sheet-level-quick button {
  position: relative; flex: 1; min-width: 0; height: var(--control-h-sm); padding: 0; border: 1px solid var(--line); border-radius: 999px;
  background: var(--cream); color: var(--ink-60); font: 700 var(--fs-caption) var(--font-d); white-space: nowrap; cursor: pointer;
}
.unknown, .sheet-level-quick button.is-max { flex: none; padding: 0 10px; }
.unknown.on, .sheet-level-quick button.on { border-color: var(--yellow-deep); background: var(--yellow); color: var(--ink); }

.sheet-filter-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 10px; }
.star-name-grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
.star-name-btn {
  display: grid; gap: 2px; align-content: center; min-height: 48px; padding: 6px 8px;
  border: 1px solid var(--line); border-radius: 10px; background: var(--surface); color: var(--ink); text-align: left; cursor: pointer;
}
.star-name-btn:hover:not(:disabled) { border-color: var(--accent); }
.star-name-btn.selected { border-color: var(--yellow-deep); background: var(--yellow); box-shadow: inset 0 0 0 1px var(--yellow-deep); }
.star-name-btn.unavailable { border-style: dashed; background: var(--paper); color: var(--ink-35); cursor: not-allowed; }
.star-name-btn strong { font: 800 var(--fs-secondary) var(--font-b); }
.star-name-btn small { color: var(--ink-60); font-size: var(--fs-badge); overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.star-name-btn.unavailable small { color: var(--ink-35); }
.sheet-bottom-row { display: flex; align-items: center; justify-content: space-between; min-height: 28px; }
.sheet-tip { color: var(--ink-35); font-size: var(--fs-caption); }

.star-unparsed-box {
  display: grid; gap: 6px; padding: 10px 12px; border: 1px dashed var(--line); border-radius: 10px; background: var(--paper);
  font-size: var(--fs-caption); color: var(--ink-60);
}
.star-unparsed-box p, .star-unparsed-box ul { margin: 0; }
.star-unparsed-box ul { padding-left: 16px; }

@media (min-width: 768px) and (max-width: 1199px) {
  .mod-stars { grid-column: 1 / -1; }
  .editor-star-groups { grid-template-columns: minmax(0, 1fr); gap: 8px; }
  .editor-star-group { grid-template-columns: 36px minmax(0, 1fr); align-items: center; gap: 8px; }
  .slot-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); }
}
@media (max-width: 767px) {
  .sheet { width: 100%; height: min(84dvh, 720px); }
  .sheet-slots { grid-template-columns: repeat(3, minmax(0, 1fr)); padding: 4px 12px 10px; }
  .star-name-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
}
</style>
