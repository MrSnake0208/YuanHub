<template>
  <Teleport to="body">
    <div class="rp-mask" v-on="backdropClose">
      <section ref="panel" class="rp" role="dialog" aria-modal="true" aria-label="传闻送的 10 片" tabindex="-1">
        <header class="rp-head">
          <div>
            <h3>传闻送的 10 片，领过谁的？</h3>
            <p>每位满 12 条传闻送一次，选上的会扣掉</p>
          </div>
          <button type="button" class="rp-close touch-target" :disabled="busy" aria-label="关闭" @click="close"><X :size="18" /></button>
        </header>
        <p v-if="error" role="alert" class="sh-edit-error">{{ error }}</p>
        <div class="rp-body sh-num" tabindex="0" role="region" aria-label="密探列表">
          <template v-for="group in groups" :key="group.title">
            <div v-if="group.rows.length" class="rp-group">
              <h4>{{ group.title }}<i>{{ group.rows.length }} 位</i></h4>
              <button type="button" class="sh-btn-text touch-target" :disabled="busy" @click="toggleAll(group)">{{ all(group) ? '全不选' : '全选' }}</button>
            </div>
            <div class="rp-grid">
              <button v-for="row in group.rows" :key="row.id" type="button" class="rp-item" :aria-pressed="picked.has(row.id)" :disabled="busy" @click="toggle(row.id)">
                <AgentIcon :row="row" />
                <span><strong>{{ row.name }}</strong><small>{{ row.info.duplicates == null ? '共' : '捡到' }} {{ row.count }} 片</small></span>
                <Check v-if="picked.has(row.id)" :size="15" aria-hidden="true" />
              </button>
            </div>
          </template>
          <p v-if="few" class="rp-few">另外 {{ few }} 位还没捡到 10 片，不用选</p>
        </div>
        <footer class="rp-foot">
          <span class="sh-num" aria-live="polite">{{ picked.size ? '选了 ' + picked.size + ' 位' : '一位都没选' }}</span>
          <button type="button" class="sh-btn-ghost touch-target" :disabled="busy" @click="close">取消</button>
          <button type="button" class="sh-btn-primary touch-target" :disabled="busy" @click="submit">{{ busy ? '保存中…' : picked.size ? '保存' : '都没领过' }}</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, nextTick, reactive, ref, shallowRef } from 'vue'
import { Check, X } from '@lucide/vue'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import AgentIcon from './HeartScheduleIcon.vue'
import { RUMOR, rumorCount } from '../../data/inventory/duplicateEstimate.js'
import { dialog } from '../../utils/dialog.js'
import { AGENT_MAP } from './inventoryLedger.js'

const props = defineProps({ batch: Object, save: Function })
const emit = defineEmits(['close'])
const panel = ref(null)
const busy = ref(false)
const error = ref('')
const snapshot = shallowRef(props.batch)
const rows = computed(() => Object.entries(snapshot.value.items).flatMap(([id, info]) => {
  const count = rumorCount(info)
  if (count == null) return []
  const agent = AGENT_MAP[id] || { id, name: id }
  return { id, agent, name: agent.name, info, count }
}))
const usable = computed(() => rows.value.filter(row => row.info.rumor || row.count >= RUMOR).sort((a, b) => a.count - b.count))
const few = computed(() => rows.value.length - usable.value.length)
const groups = computed(() => [
  { title: '捡得还少，影响大', rows: usable.value.filter(row => row.count < 60) },
  { title: '捡得多，影响小', rows: usable.value.filter(row => row.count >= 60) }
])
// 只覆盖玩家动过的选项，冲突重读时其余行跟随最新记录。
const edits = reactive(new Map())
const picked = computed(() => new Set(usable.value.filter(row => edits.get(row.id) ?? row.info.rumor).map(row => row.id)))
const dirty = computed(() => usable.value.some(row => picked.value.has(row.id) !== row.info.rumor))
const toggle = id => edits.set(id, !picked.value.has(id))
const all = group => group.rows.every(row => picked.value.has(row.id))
function toggleAll(group) {
  const add = !all(group)
  for (const row of group.rows) edits.set(row.id, add)
}
async function close() {
  if (busy.value) return
  if (dirty.value && !await dialog.confirm({ title: '放弃未保存的修改？', message: '这次填写的内容会丢失。', confirmText: '放弃修改', cancelText: '继续编辑' })) return
  emit('close')
}
async function submit() {
  if (busy.value) return
  busy.value = true
  error.value = ''
  // 全量替换时保留待核对、未在弹窗中列出的领取记录。
  const ids = Object.entries(snapshot.value.items)
    .filter(([id, info]) => picked.value.has(id) || (info.rumor && rumorCount(info) == null))
    .map(([id]) => id)
  try {
    await props.save({ action: 'rumor_batch', ids, expected_revision: snapshot.value.revision })
    emit('close')
  } catch (e) {
    if (e?.status === 409) {
      await nextTick()
      if (snapshot.value === props.batch) {
        error.value = '记录变了，没读到最新盘点，请重试。'
      } else {
        snapshot.value = props.batch
        error.value = '记录变了，请重新核对。'
      }
    } else error.value = '这次没保存，请重试。'
  } finally {
    busy.value = false
  }
}
const backdropClose = useBackdropClose(close, { busy })
useBodyScrollLock(true)
useModalFocus(() => true, panel, { initialFocus: () => panel.value, onEscape: close, preventScroll: true, shouldRestoreFocus: () => false })
</script>

<style scoped>
.rp-mask { position: fixed; z-index: var(--z-overlay-panel); inset: 0; display: grid; place-items: center; background: var(--theme-overlay, rgba(var(--theme-shadow-rgb, 73, 59, 44), .38)); }
.rp { outline: 0; display: flex; flex-direction: column; box-sizing: border-box; width: min(680px, calc(100vw - 32px)); height: min(660px, calc(100dvh - 64px)); border: 1px solid var(--line); border-radius: 14px; background: var(--surface); color: var(--ink); overflow: hidden; }
.rp-head { display: flex; justify-content: space-between; gap: 12px; padding: 14px 16px 12px; border-bottom: 1px solid var(--line); }
.rp-head h3 { margin: 0; font: 900 18px var(--font-s); }
.rp-head p { margin: 3px 0 0; color: var(--ink-60); font-size: 12.5px; }
.rp-close { display: grid; flex: none; place-items: center; width: 32px; height: 32px; min-height: 0; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); cursor: pointer; }
.rp-body { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; padding-bottom: 14px; }
.rp-group { position: sticky; top: 0; z-index: 1; display: flex; align-items: center; justify-content: space-between; padding: 12px 16px 8px; background: var(--surface); }
.rp-group h4 { margin: 0; font: 900 15px var(--font-s); }
.rp-group i { margin-left: 7px; color: var(--ink-60); font: 700 11.5px var(--font-b); }
.rp-grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; padding: 0 16px; }
.rp-item { position: relative; display: flex; align-items: center; gap: 8px; min-width: 0; min-height: 48px; padding: 5px 26px 5px 8px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); color: var(--ink); text-align: left; cursor: pointer; }
.rp-item > span:not(.sh-ava) { min-width: 0; }
.rp-item strong { display: block; overflow: hidden; font-size: 13.5px; text-overflow: ellipsis; white-space: nowrap; }
.rp-item small { color: var(--ink-60); font-size: 11.5px; white-space: nowrap; }
.rp-item > svg { position: absolute; top: 7px; right: 7px; color: var(--theme-accent-text, var(--accent-strong)); }
.rp-item[aria-pressed='true'] { border-color: var(--accent); background: var(--yellow); }
.rp-item[aria-pressed='true'] small { color: var(--ink); }
.rp-few { margin: 14px 16px 0; color: var(--ink-60); font-size: 12px; }
.rp-foot { display: flex; align-items: center; gap: 8px; padding: 10px 16px; border-top: 1px solid var(--line); font-size: 12.5px; }
.rp-foot span { flex: 1; color: var(--ink-60); }
.rp-foot button { height: 34px; }
@media (max-width: 767px) {
  .rp-mask { place-items: end stretch; }
  .rp { width: 100%; height: 92dvh; border-width: 1px 0 0; border-radius: 18px 18px 0 0; }
  .rp-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .rp-foot { padding-bottom: calc(10px + env(safe-area-inset-bottom)); }
}
</style>
