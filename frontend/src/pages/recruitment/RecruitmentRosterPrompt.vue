<template>
  <Teleport to="body">
    <div class="modal-mask is-raised roster-mask">
      <section ref="panel" class="roster-panel" role="dialog" aria-modal="true" aria-labelledby="roster-prompt-title" tabindex="-1">
        <header>
          <h2 id="roster-prompt-title" tabindex="-1">{{ agents.length ? '这些密探还没在密探名册里' : added ? '密探名册已更新' : '所选密探已在名册中' }}</h2>
          <p v-if="agents.length">勾选的密探会以 Lv1、修为 1、1 星加入名册。已有的等级和修为会保留。</p>
        </header>
        <ul v-if="agents.length" class="roster-list">
          <li v-for="agent in agents" :key="agent.id">
            <label>
              <OperatorAvatar :avatar="agent.avatar" :name="agent.name" :rarity="Number(agent.rarity)" aria-hidden="true" />
              <span>{{ agent.name }}</span>
              <input v-model="selected" type="checkbox" :value="agent.id" :disabled="busy">
            </label>
          </li>
        </ul>
        <footer>
          <p v-if="failed" class="roster-error" role="alert">招募记录已保存，名册未更新。可重试列表中的密探。</p>
          <p v-if="added" role="status">已加入 {{ added }} 位密探。</p>
          <div class="roster-actions">
            <button type="button" :disabled="busy" @click="close">{{ agents.length ? '暂不加入' : '完成' }}</button>
            <button v-if="agents.length" type="button" class="primary" :disabled="busy || !writable || !selected.length" @click="$emit('confirm')">
              {{ busy ? '正在加入…' : failed ? '重试加入' : '加入名册' }}
            </button>
          </div>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { nextTick, ref, watch } from 'vue'
import OperatorAvatar from '../../components/operator/OperatorAvatar.vue'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'

const props = defineProps({ agents: Array, busy: Boolean, writable: Boolean, failed: Boolean, added: Number })
const selected = defineModel('selected', { type: Array, required: true })
const emit = defineEmits(['close', 'confirm'])
const panel = ref(null)
function close() { if (!props.busy) emit('close') }
useBodyScrollLock(true)
useModalFocus(ref(true), panel, {
  initialFocus: () => panel.value?.querySelector('h2'),
  onEscape: close,
  preventRestoreScroll: true
})
watch(() => props.busy, async busy => {
  if (busy) return
  await nextTick()
  panel.value?.querySelector('.primary:not(:disabled), button:not(:disabled)')?.focus({ preventScroll: true })
})
</script>

<style scoped>
.roster-panel {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
}
h2 { margin: 0; font: 700 20px/1.4 var(--font-s); }
p { margin: 6px 0 0; color: var(--ink-60); }
.roster-list {
  min-height: 0;
  margin: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  list-style: none;
}
.roster-list li + li { border-top: 1px solid var(--line); }
label { display: flex; align-items: center; gap: 10px; padding: 6px 3px; cursor: pointer; }
label span { flex: 1; overflow-wrap: anywhere; }
footer { border-top: 1px solid var(--line); }
.roster-error { color: var(--theme-danger-text, var(--rouge)); }
button {
  min-height: var(--control-h-lg);
  padding: 6px 14px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  cursor: pointer;
}
.primary { background: var(--tea); color: var(--on-strong); }
button:disabled { opacity: .5; cursor: not-allowed; }
:is(button, input):focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
</style>
<style scoped src="./recruitmentRosterPromptDesktop.css"></style>
<style scoped src="./recruitmentRosterPromptMobile.css"></style>
