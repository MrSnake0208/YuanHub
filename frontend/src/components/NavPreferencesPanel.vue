<template>
  <Teleport to="body">
    <div class="modal-mask is-raised" v-on="backdropClose">
      <section ref="panel" class="modal nav-preferences" role="dialog" aria-modal="true" aria-labelledby="nav-preferences-title"
        aria-describedby="nav-preferences-note" tabindex="-1" :aria-busy="state.loading || state.saving">
        <header class="nav-preferences-heading">
          <h2 id="nav-preferences-title">自定义导航</h2>
          <button type="button" class="nav-preferences-close touch-target" aria-label="关闭导航设置" :disabled="cannotClose" @click="close">
            <X :size="20" aria-hidden="true" />
          </button>
        </header>
        <p id="nav-preferences-note">勾选{{ TODAY_LAYOUT_LABELS[selected] }}要显示的侧边栏入口，两套设置分别保存。</p>
        <div class="nav-preferences-modes" role="group" aria-label="编辑哪一端的导航设置">
          <button v-for="(label, mode) in TODAY_LAYOUT_LABELS" :key="mode" type="button" :aria-pressed="selected === mode"
            :disabled="confirming" @click="selected = mode">{{ label }}<small v-if="dirty(mode)"> · 未保存</small></button>
        </div>
        <div class="nav-preferences-scroll">
          <p v-if="state.loading" role="status">正在读取导航设置…</p>
          <div v-else-if="state.error" class="nav-preferences-error" role="alert">
            <p>{{ state.error }}</p>
            <button type="button" :disabled="confirming" @click="preferences.load(selected)">重试读取</button>
          </div>
          <template v-else-if="draft">
            <fieldset v-for="group in groups" :key="group.id" :disabled="controlsDisabled">
              <legend>{{ group.label }}</legend>
              <label v-for="item in group.items" :key="item.id" class="nav-preferences-option">
                <component :is="item.icon" :size="19" aria-hidden="true" />
                <span>{{ item.label }}</span>
                <input type="checkbox" :checked="!draft.hidden.includes(item.id)" @change="setShown(item.id, $event.target.checked)" />
              </label>
            </fieldset>
          </template>
        </div>
        <footer class="nav-preferences-footer">
          <div v-if="draft?.saveError" class="nav-preferences-error" role="alert">
            <p>{{ draft.saveError }}</p>
            <button type="button" :disabled="state.loading || state.saving || confirming" @click="reloadLatest">读取最新设置</button>
          </div>
          <p v-else-if="draft?.notice" role="status">{{ draft.notice }}</p>
          <p v-else-if="state.saving" role="status">正在保存并同步设置…</p>
          <div class="nav-preferences-actions">
            <button type="button" :disabled="controlsDisabled || !draft?.hidden.length" @click="updateDraft([])">恢复默认</button>
            <button type="button" class="nav-preferences-save" :disabled="controlsDisabled || !dirty(selected)" @click="save">
              {{ state.saving ? '保存中…' : draft?.saveError && !draft.conflict ? '重试保存' : '保存设置' }}
            </button>
          </div>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, inject, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { matchedRouteKey, onBeforeRouteLeave } from 'vue-router'
import { X } from '@lucide/vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { sameNavItems } from '@/composables/useNavPreferences.js'
import { TODAY_LAYOUT_LABELS } from '@/composables/useTodayPreferences.js'
import { dialog } from '@/utils/dialog.js'

const props = defineProps({ preferences: { type: Object, required: true }, groups: { type: Array, required: true } })
const emit = defineEmits(['close'])
const { owner, layoutMode, states, load } = props.preferences
const user = owner.value
const modes = Object.keys(TODAY_LAYOUT_LABELS)
const selected = ref(layoutMode.value), panel = ref(null), confirming = ref(false)
const drafts = reactive({})
const state = computed(() => states[selected.value])
const draft = computed(() => drafts[selected.value])
const dirty = mode => !!drafts[mode] && !sameNavItems(drafts[mode].hidden, drafts[mode].baseline)
const cannotClose = computed(() => confirming.value || modes.some(mode => states[mode].saving))
const controlsDisabled = computed(() => !state.value.snapshot || state.value.loading || state.value.saving || !!state.value.error ||
  confirming.value || !!draft.value?.conflict)
let mounted = true
const isCurrent = () => mounted && user === owner.value

function adopt(mode, snapshot) {
  drafts[mode] = { hidden: [...snapshot.hidden_items], baseline: snapshot.hidden_items, version: snapshot.version, saveError: '', conflict: false, notice: '' }
}

for (const mode of modes) {
  watch(() => states[mode].snapshot, snapshot => {
    if (snapshot && isCurrent() && !dirty(mode) && !drafts[mode]?.conflict) adopt(mode, snapshot)
  }, { immediate: true })
}
watch(selected, mode => { void load(mode, { ifStale: true }) }, { immediate: true })
onBeforeUnmount(() => { mounted = false })

useModalFocus(() => true, panel, {
  initialFocus: () => panel.value?.querySelector('[aria-pressed="true"]'),
  onEscape: close,
  preventRestoreScroll: true
})
useBodyScrollLock(() => true)
if (inject(matchedRouteKey, null)) onBeforeRouteLeave(close)
const backdropClose = useBackdropClose(close, { busy: () => cannotClose.value })

function updateDraft(hidden) {
  draft.value.hidden = hidden
  draft.value.notice = ''
}

function setShown(id, shown) {
  updateDraft(shown ? draft.value.hidden.filter(item => item !== id) : [...draft.value.hidden, id])
}

async function save() {
  const mode = selected.value, entry = draft.value
  if (controlsDisabled.value || !dirty(mode)) return
  entry.saveError = ''
  entry.notice = ''
  try {
    const snapshot = await props.preferences.save(mode, entry.version, entry.hidden)
    if (!snapshot || !isCurrent()) return
    adopt(mode, snapshot)
    drafts[mode].notice = '已保存，将同步到同账号的设备。'
  } catch (error) {
    if (!isCurrent()) return
    entry.conflict = error?.status === 409
    entry.saveError = entry.conflict ? '这套导航设置已更新，请读取最新设置后核对并重试。' : error?.message || '保存导航设置失败，请重试'
  }
}

async function close() {
  if (cannotClose.value) return false
  if (modes.some(dirty)) {
    confirming.value = true
    const discard = await dialog.confirm({ title: '尚有未保存设置', message: '关闭会放弃两套导航中尚未保存的修改。', confirmText: '放弃修改并关闭', cancelText: '继续编辑' })
    if (!isCurrent()) return false
    confirming.value = false
    if (!discard) return false
  }
  emit('close')
  return true
}

async function reloadLatest() {
  const mode = selected.value
  confirming.value = true
  const discard = await dialog.confirm({ title: '读取最新设置', message: '将用服务器设置替换这一套草稿。请核对后重新修改并保存。', confirmText: '读取并替换草稿', cancelText: '保留草稿' })
  if (!isCurrent()) return
  confirming.value = false
  if (!discard) return
  const snapshot = await load(mode)
  if (snapshot && isCurrent()) adopt(mode, snapshot)
}
</script>

<style scoped>
.nav-preferences {
  display: flex;
  flex-direction: column;
  gap: 12px;
  max-width: 420px;
  padding: 20px;
  overflow: hidden;
  color: var(--ink);
}
.nav-preferences-heading { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.nav-preferences h2 { margin: 0; font: 800 22px/1.5 var(--font-s); color: var(--theme-strong-text, var(--tea)); }
.nav-preferences p { margin: 0; font-size: 13px; line-height: 1.6; }
.nav-preferences button {
  min-height: var(--control-h);
  padding: 4px 8px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--cream);
  color: var(--theme-strong-text, var(--tea));
  font: inherit;
  font-size: 14px;
  cursor: pointer;
}
.nav-preferences button:disabled, .nav-preferences fieldset:disabled { opacity: .6; }
.nav-preferences button:disabled { cursor: default; }
.nav-preferences :is(button, input):focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.nav-preferences .nav-preferences-close {
  display: grid;
  place-items: center;
  flex: none;
  width: var(--control-h-lg);
  height: var(--control-h-lg);
  padding: 0;
  border: 0;
  background: transparent;
}
.nav-preferences-modes, .nav-preferences-actions { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
.nav-preferences-modes { gap: 4px; padding: 3px; border: 1px solid var(--line); border-radius: 8px; background: var(--cream); }
.nav-preferences-modes button { border: 0; background: transparent; }
.nav-preferences-modes button[aria-pressed="true"], .nav-preferences .nav-preferences-save { color: var(--on-strong); background: var(--tea); }
.nav-preferences .nav-preferences-save { min-height: var(--control-h-lg); }
.nav-preferences-scroll { min-height: 0; padding: 3px; overflow: auto; overscroll-behavior: contain; }
.nav-preferences fieldset { min-width: 0; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: 10px; }
.nav-preferences fieldset + fieldset { margin-top: 12px; }
.nav-preferences legend { margin-left: 8px; padding: 0 4px; color: var(--muted); font-size: 13px; }
.nav-preferences-option {
  display: grid;
  grid-template-columns: 20px minmax(0, 1fr) 20px;
  align-items: center;
  gap: 10px;
  min-height: var(--control-h-lg);
  padding: 8px 12px;
  font-size: 14px;
  cursor: pointer;
}
.nav-preferences-option + .nav-preferences-option { border-top: 1px solid var(--line); }
.nav-preferences-option svg { color: var(--theme-strong-text, var(--tea)); }
.nav-preferences-option input { width: 18px; height: 18px; margin: 0; accent-color: var(--tea); }
.nav-preferences-footer, .nav-preferences-error { display: grid; gap: 8px; }
.nav-preferences-error { justify-items: start; color: var(--theme-danger-text, var(--rouge)); }

@media (max-width: 767px) {
  .nav-preferences {
    max-width: none;
    max-height: min(80dvh, calc(100dvh - env(safe-area-inset-top) - 16px));
    padding: 14px max(16px, env(safe-area-inset-right)) max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }
  .nav-preferences-option { padding-block: 11px; }
}
@media (max-width: 767px) and (max-height: 480px) {
  .nav-preferences { max-height: calc(100dvh - env(safe-area-inset-top) - 8px); gap: 8px; }
}
@media (max-height: 480px) {
  .nav-preferences { overflow: auto; overscroll-behavior: contain; }
  .nav-preferences-scroll { flex: none; overflow: visible; }
}
</style>
