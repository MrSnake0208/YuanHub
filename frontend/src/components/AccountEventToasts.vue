<template>
  <div class="account-event-stack" :style="{ '--account-event-toast-height': toastHeight + 'px' }">
    <details v-if="accountEvents.history.length" ref="history" class="account-event-history">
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
    <div ref="toasts" class="account-event-toasts" aria-live="polite" aria-atomic="false">
      <FeedbackNotificationToasts />
      <TransitionGroup name="account-toast">
        <div v-for="toast in accountEvents.toasts" :key="toast.id" class="account-event-toast" :class="['is-' + toast.tone, 'is-' + toast.kind, toast.kind === 'operator' && toast.action ? 'is-capsule' : '', toast.kind === 'operator' && toast.rarity ? 'rarity-r' + toast.rarity : '']" :role="toast.tone === 'warning' ? 'alert' : 'status'">
          <span class="toast-badge" aria-hidden="true">
            <img v-if="toast.kind === 'operator' && toast.action" class="toast-agent-icon xinzhi-icon" :src="xinzhiIconUrl(toast.operatorId)" :data-rarity="xinzhiRarity(toast.operatorId, toast.rarity)" alt="" @load="onXinzhiLoad" @error="fallbackXinzhiIcon($event) || ($event.currentTarget.hidden = true)" />
            <PackageOpen v-if="toast.kind === 'inventory'" :size="18" />
            <Star v-else-if="toast.kind !== 'operator' && toast.tone === 'success'" :size="18" />
            <CircleAlert v-else-if="toast.kind !== 'operator' || !toast.action" :size="18" />
          </span>
          <span class="toast-copy">
            <em v-if="toast.kind === 'operator' && toast.action" class="toast-kicker">{{ toast.action === 'recruited' ? 'AGENT UNLOCKED' : 'AGENT UPDATED' }}</em>
            <b>{{ toast.title }}</b>
            <small v-if="toast.detail && !(toast.kind === 'operator' && toast.action)">{{ toast.detail }}</small>
            <a v-if="toast.reviewHref" :href="toast.reviewHref">查看并复核</a>
            <span v-if="toast.kind === 'inventory' && toast.entries && toast.entries.length" class="inventory-entries">
              <span v-for="(entry, entryIndex) in toast.entries" :key="entry.id + '-' + entryIndex" class="inventory-entry" :class="entry.highlight">
                <span>{{ entry.name }}</span><b>{{ entry.display.replace(entry.name, '') }}</b>
              </span>
            </span>
          </span>
          <span v-if="toast.kind === 'operator' && toast.action" class="toast-stars" aria-hidden="true"><Star v-for="index in Math.max(1, Math.min(5, Number(toast.rarity) || 3))" :key="index" :size="12" /></span>
          <button type="button" aria-label="关闭通知" title="关闭" @click="dismissAccountEventToast(toast.id)"><X :size="15" aria-hidden="true" /></button>
        </div>
      </TransitionGroup>
    </div>
  </div>
  <aside v-if="previewEnabled" class="account-event-preview" aria-label="事件效果预览">
    <strong>效果预览</strong>
    <button type="button" @click="previewAccountEvent('operator-new')">密探点亮</button>
    <button type="button" @click="previewAccountEvent('operator-update')">密探更新</button>
    <button type="button" @click="previewAccountEvent('fazheng-new')">法正暗扫</button>
    <button type="button" @click="previewAccountEvent('shizimiao-sp-new')">史子眇SP符文</button>
    <button type="button" @click="previewAccountEvent('chendeng-sp-new')">陈登SP种子</button>
    <button type="button" @click="previewAccountEvent('review')">待复核</button>
    <button type="button" @click="previewAccountEvent('inventory')">据点情报</button>
    <button type="button" @click="previewAccountEvent('inventory-dispatch')">派遣</button>
    <button type="button" @click="previewAccountEvent('inventory-snapshot')">库存快照</button>
  </aside>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { xinzhiRarity } from '../utils/xinzhiRarity.js'
import { onXinzhiLoad, fallbackXinzhiIcon } from '../api/request.js'
import { xinzhiIconUrl } from '../store/operatorCatalog.js'
import { CircleAlert, History, PackageOpen, Star, X } from '@lucide/vue'
import FeedbackNotificationToasts from './FeedbackNotificationToasts.vue'
import { modalFocusState } from '../composables/useModalFocus.js'
import { accountEvents, dismissAccountEventToast, previewAccountEvent } from '../store/accountEvents.js'

const previewEnabled = import.meta.env.DEV && new URLSearchParams(location.search).get('event_preview') === '1'
const history = ref(null)
const historyLabel = computed(() => `最近事件（${accountEvents.history.length}）`)
const toasts = ref(null)
const toastHeight = ref(0)
let toastObserver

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
  // 手机端用通知区的实际高度避让，不共享通知的层级。
  const updateToastHeight = () => { toastHeight.value = toasts.value.offsetHeight }
  updateToastHeight()
  toastObserver = new ResizeObserver(updateToastHeight)
  toastObserver.observe(toasts.value, { box: 'border-box' })
  document.addEventListener('pointerdown', closeHistoryOutside, true)
  document.addEventListener('keydown', closeHistoryOnEscape)
})
onBeforeUnmount(() => {
  toastObserver.disconnect()
  document.removeEventListener('pointerdown', closeHistoryOutside, true)
  document.removeEventListener('keydown', closeHistoryOnEscape)
})
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.account-event-toasts { pointer-events: none }
.account-event-stack { display: contents; }
.account-event-history { color: var(--ink); font-size: 12px; pointer-events: auto; }
.account-event-history summary, .account-event-history ul { border: 1px solid var(--line); background: var(--surface); }
.account-event-history summary { position: relative; display: grid; width: var(--control-h-sm); height: var(--control-h-sm); padding: 0; place-items: center; list-style: none; border-radius: 50%; cursor: pointer; }
.account-event-history summary::-webkit-details-marker { display: none; }
.account-event-history summary:hover, .account-event-history[open] summary { background: var(--cream); }
.account-event-history summary:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px; }
.account-event-count { position: absolute; top: -4px; right: -4px; min-width: 16px; padding: 0 3px; border: 1px solid var(--line); border-radius: 999px; background: var(--cream); font-size: 10px; font-weight: 800; line-height: 14px; text-align: center; }
.account-event-history ul { width: min(320px, calc(100vw - 40px)); max-height: 34dvh; overflow: auto; overscroll-behavior: contain; margin: 0; padding: 0 12px 12px 28px; border-radius: 12px; overflow-wrap: anywhere; }
.account-event-history li { margin-top: 8px; }
.account-event-history small { display: block; color: var(--ink-60); }
.account-event-toast { border: 1.5px solid var(--toast-accent); border-radius: 18px 18px 6px 18px; background: var(--surface); color: var(--ink); box-shadow: 0 12px 28px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.18), inset 0 1px 0 rgba(var(--theme-shadow-rgb, 255, 255, 255), 0.9); pointer-events: auto }
.account-event-toast::after { border-right: 1.5px solid var(--yellow-deep); border-bottom: 1.5px solid var(--yellow-deep); border-radius: 0 0 4px; background: var(--surface); content: '' }
.toast-badge { border: 1px solid var(--toast-accent); border-radius: 50%; background: var(--yellow); color: var(--theme-accent-text, var(--accent-strong)); box-shadow: inset 0 0 0 3px var(--surface) }
.toast-agent-icon { border-radius: inherit; }
.toast-copy small { color: var(--ink-60) }
.toast-kicker { color: var(--toast-accent) }
.toast-stars { color: var(--toast-accent) }
.account-event-toast.is-capsule { border-radius: 999px; border-color: color-mix(in srgb, var(--toast-accent) 72%, var(--line)); box-shadow: 0 10px 28px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.2); }
.account-event-toast.is-capsule .toast-badge { border-radius: 50%; background: color-mix(in srgb, var(--toast-accent) 15%, var(--surface)); }
.account-event-toast.is-inventory { border: 1px solid var(--accent); border-radius: 22px; background: var(--surface); box-shadow: 0 8px 22px rgba(var(--theme-shadow-rgb, 86, 66, 38), 0.09) }
.account-event-toast.is-inventory .toast-badge { border-color: var(--accent); background: var(--cream); box-shadow: none; color: var(--theme-accent-text, var(--accent-strong)) }
.account-event-toast.is-inventory .toast-copy small { color: var(--ink-60) }
.inventory-entries { color: var(--theme-text, #615344) }
.inventory-entry { border-radius: 7px; background: var(--theme-wash-strong, rgba(240, 224, 174, .28)) }
.inventory-entry b { color: var(--theme-accent-text, #8e5e20) }
.inventory-entry.is-white-coin { background: var(--theme-wash-strong, rgba(239, 210, 142, .55)); color: var(--theme-accent-text, #8e5e20) }
.inventory-entry.is-zhuyu { background: var(--theme-success-wash, rgba(191, 220, 192, .62)); color: var(--theme-success-text, #466b4a) }
.inventory-entry.is-favorite-agent { background: var(--theme-danger-bg, rgba(240, 207, 200, .68)); color: var(--theme-danger-text, #8c4740) }
.account-toast-enter-active.is-inventory { animation: inventory-refined-in .36s cubic-bezier(.18,.82,.2,1) both }
.account-toast-enter-active.is-inventory .toast-badge { animation: inventory-icon-ring .58s ease-out .08s both }
.account-event-toast.is-warning { border-color: var(--toast-accent) }
.account-event-toast.is-warning::after { border-color: var(--theme-danger-line, rgba(166, 81, 74, .55)) }
.account-event-toast.is-warning .toast-badge { border-color: var(--toast-accent); background: var(--surface); color: var(--theme-danger-text, var(--rouge)) }
.account-event-toast a, .account-event-history a { color: var(--theme-info-text, var(--brand-blue)); text-decoration: underline }
.account-event-toast a:focus-visible, .account-event-history a:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 2px }
.account-event-toast button { border: 0; border-radius: 50%; background: transparent; color: var(--ink-60); cursor: pointer }
.account-event-toast button:hover { background: var(--theme-wash, rgba(73, 59, 44, .08)); color: var(--ink) }
.account-event-toast button:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 1px }
.account-toast-enter-active, .account-toast-leave-active { transition: opacity .2s ease, transform .2s var(--ease) }
.account-toast-enter-from, .account-toast-leave-to { opacity: 0 }
.account-toast-enter-active.is-capsule { animation: capsule-pop .62s cubic-bezier(.17,.9,.22,1) both; }
.account-toast-enter-active.is-capsule .toast-badge { animation: capsule-icon-pop .55s cubic-bezier(.17,.9,.22,1) .06s both; }
@keyframes capsule-pop { 0% { opacity: 0; transform: translateY(10px) scale(.82) } 55% { opacity: 1; transform: translateY(-2px) scale(1.045) } 100% { opacity: 1; transform: none } }
@keyframes capsule-icon-pop { 0% { transform: scale(.4) rotate(-12deg); filter: brightness(.7) } 65% { transform: scale(1.18) rotate(3deg); filter: brightness(1.35) } 100% { transform: scale(1); filter: none } }
@keyframes inventory-refined-in { 0% { opacity: 0; transform: translateY(-10px) scale(.98) } 65% { opacity: 1; transform: translateY(1px) scale(1.005) } 100% { opacity: 1; transform: none } }
@keyframes inventory-icon-ring { 0% { box-shadow: 0 0 0 0 rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.28) } 100% { box-shadow: 0 0 0 10px rgba(215, 137, 53, 0) } }
.account-event-preview { border: 1px solid var(--line); border-radius: 8px; background: var(--surface); box-shadow: 0 10px 28px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16) }
.account-event-preview strong { color: var(--ink-60) }
.account-event-preview button { border: 1px solid var(--line); border-radius: 6px; background: var(--cream); color: var(--ink); cursor: pointer }
.account-event-preview button:hover { border-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)) }
.account-event-preview button:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 1px }
@media (prefers-reduced-motion: reduce) {
  .account-toast-enter-active, .account-toast-leave-active, .account-toast-enter-active.is-capsule, .account-toast-enter-active.is-capsule .toast-badge, .account-toast-enter-active.is-inventory, .account-toast-enter-active.is-inventory .toast-badge { animation: none; transition: none }
}
</style>
<style scoped src="./accountEventToastsDesktop.css"></style>
<style scoped src="./accountEventToastsMobile.css"></style>
