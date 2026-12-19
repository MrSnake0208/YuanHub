<template>
  <details ref="history" class="account-event-history">
    <summary :aria-label="historyLabel" :title="historyLabel">
      <History :size="18" aria-hidden="true" />
      <span class="account-event-count" aria-hidden="true">{{ accountEvents.history.length }}</span>
    </summary>
    <ul>
      <li v-for="entry in accountEvents.history" :key="entry.id">
        <b>{{ entry.title }}</b>
        <small v-if="entry.detail">{{ entry.detail }}</small>
        <a v-if="entry.reviewHref" :href="entry.reviewHref">查看并复核</a>
        <small v-if="entry.entries?.length">{{ entry.entries.map(item => item.display).join(' · ') }}</small>
      </li>
    </ul>
  </details>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { History } from '@lucide/vue'
import { modalFocusState } from '../composables/useModalFocus.js'
import { accountEvents } from '../store/accountEvents.js'

const history = ref(null)
const historyLabel = computed(() => `最近事件（${accountEvents.history.length}）`)

function closeHistoryOutside(event) {
  if (history.value?.open && !history.value.contains(event.target)) history.value.open = false
}

function closeHistoryOnEscape(event) {
  if (event.key !== 'Escape' || event.defaultPrevented || modalFocusState.active || !history.value?.open) return
  history.value.open = false
  if (history.value.contains(document.activeElement) || document.activeElement === document.body) {
    history.value.querySelector('summary')?.focus({ preventScroll: true })
  }
}

onMounted(() => {
  document.addEventListener('pointerdown', closeHistoryOutside, true)
  document.addEventListener('keydown', closeHistoryOnEscape)
})
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', closeHistoryOutside, true)
  document.removeEventListener('keydown', closeHistoryOnEscape)
})
</script>

<style scoped>
.account-event-history summary, .account-event-history ul { border: 1px solid var(--line); background: var(--surface); }
.account-event-history summary { position: relative; display: grid; width: var(--control-h-sm); height: var(--control-h-sm); padding: 0; place-items: center; list-style: none; border-radius: 50%; cursor: pointer; }
.account-event-history summary::-webkit-details-marker { display: none; }
.account-event-history summary:hover, .account-event-history[open] summary { background: var(--cream); }
.account-event-history summary:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
.account-event-count { position: absolute; top: -4px; right: -4px; min-width: 16px; padding: 0 3px; border: 1px solid var(--line); border-radius: 999px; background: var(--cream); font-size: 10px; font-weight: 800; line-height: 14px; text-align: center; }
.account-event-history ul { width: min(320px, calc(100vw - 40px)); max-height: 34dvh; overflow: auto; overscroll-behavior: contain; margin: 0; padding: 0 12px 12px 28px; border-radius: 12px; overflow-wrap: anywhere; }
.account-event-history li { margin-top: 8px; }
.account-event-history small { display: block; color: var(--ink-60); }
.account-event-history a { color: var(--theme-info-text, var(--brand-blue)); text-decoration: underline; font-weight: 800; }
.account-event-history a:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
@media not all and (max-width: 767px) {
  .account-event-history ul { position: absolute; right: 0; bottom: calc(100% + 8px); }
}
@media (max-width: 767px) {
  .account-event-history ul { position: absolute; right: 0; bottom: calc(100% + 8px); max-height: min(34dvh, calc(var(--account-event-space) - var(--account-event-toast-height) - var(--control-h-sm) - 8px)); }
}
</style>
