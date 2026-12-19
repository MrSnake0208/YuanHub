<template>
  <div class="service-slow-layer">
    <span class="service-slow-live" role="status">{{ visible ? title : '' }}</span>
    <Transition name="service-slow">
      <section v-if="visible" class="service-slow-notice" :class="{ 'is-folded': folded }" :aria-label="title">
        <span class="service-slow-icon"><Clock :size="16" aria-hidden="true" /></span>
        <div class="service-slow-copy">
          <strong>{{ title }}</strong>
          <p v-show="!folded" id="service-slow-detail">
            <span class="service-slow-wide">部分功能加载或保存可能比平时慢。不着急的话，可以稍后再用；如果正在保存，请等页面提示结果，不要重复提交。</span>
            <span class="service-slow-phone">加载或保存可能比平时慢，不着急可稍后再用；正在保存时请等结果提示，勿重复提交。</span>
          </p>
        </div>
        <button type="button" class="service-slow-toggle touch-target" :aria-expanded="!folded" aria-controls="service-slow-detail" @click="folded = !folded">
          {{ folded ? '展开' : '收起' }}
          <ChevronUp v-if="folded" :size="13" aria-hidden="true" />
          <ChevronDown v-else :size="13" aria-hidden="true" />
        </button>
      </section>
    </Transition>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ChevronDown, ChevronUp, Clock } from '@lucide/vue'
import { modalFocusState } from '@/composables/useModalFocus.js'
import { createTimeoutSignal } from '@/utils/requestTimeout.js'

const title = '当前服务响应较慢'
const degraded = ref(false)
const folded = ref(false)
const visible = computed(() => degraded.value && !modalFocusState.active)
const maxAge = 60_000
const router = useRouter()
let removeHook
let lastCheckAt = -Infinity
let expiryTimer
let expiresAt = 0
let checking = false
let disposed = false

async function readStatus() {
  if (document.hidden || disposed) return
  if (Date.now() >= expiresAt) degraded.value = false
  if (checking || Date.now() - lastCheckAt < 30_000) return
  lastCheckAt = Date.now()
  checking = true
  const timeout = createTimeoutSignal(5000)
  try {
    const response = await fetch('/service-status.json', {
      cache: 'no-store', credentials: 'omit', signal: timeout.signal
    })
    if (!response.ok) throw new Error('Service status unavailable')
    const status = await response.json()
    if (disposed) return
    const serverTime = Date.parse(response.headers.get('Date'))
    const cacheAge = Number(response.headers.get('Age')) || 0
    const age = (Number.isFinite(serverTime) ? serverTime + cacheAge * 1000 : Date.now()) - status?.checkedAt
    clearTimeout(expiryTimer)
    const fresh = Number.isSafeInteger(status?.checkedAt) && age >= -5000 && age < maxAge
    degraded.value = fresh && status.status === 'degraded'
    if (fresh && status.status === 'normal') folded.value = false
    if (degraded.value) {
      const remaining = maxAge - Math.max(0, age)
      expiresAt = Date.now() + remaining
      expiryTimer = setTimeout(() => { degraded.value = false }, remaining)
    }
  } catch (_) {
    clearTimeout(expiryTimer)
    degraded.value = false
  } finally {
    timeout.cancel()
    checking = false
  }
}

onMounted(() => {
  if (!import.meta.env.PROD) return
  void readStatus()
  removeHook = router.afterEach((_to, _from, failure) => {
    if (!failure) void readStatus()
  })
})

onBeforeUnmount(() => {
  disposed = true
  removeHook?.()
  clearTimeout(expiryTimer)
})
</script>

<style>
.service-slow-layer {
  position: fixed;
  z-index: var(--z-banner);
  right: max(10px, env(safe-area-inset-right));
  bottom: calc(10px + env(safe-area-inset-bottom));
  left: max(10px, env(safe-area-inset-left));
  display: flex;
  justify-content: center;
  pointer-events: none;
}
.service-slow-live { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
.service-slow-notice {
  position: relative;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: start;
  gap: 10px;
  width: 100%;
  max-width: 564px;
  padding: 11px 12px 11px 15px;
  border: 1px solid color-mix(in srgb, var(--accent) 44%, var(--line));
  border-radius: 14px;
  background: color-mix(in srgb, var(--cream) 84%, var(--surface));
  box-shadow: 0 8px 24px rgba(var(--theme-shadow-rgb, 73, 59, 44), .16);
  pointer-events: auto;
}
.service-slow-notice:not(.is-folded)::before {
  position: absolute;
  inset: 10px auto 10px 5px;
  width: 3px;
  border-radius: 3px;
  background: var(--accent);
  content: '';
}
.service-slow-icon {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  border-radius: 8px;
  background: color-mix(in srgb, var(--yellow) 48%, var(--surface));
  color: var(--theme-accent-text, var(--accent-strong));
}
.service-slow-copy { color: var(--theme-strong-text, var(--tea)); font-size: var(--fs-secondary); line-height: 1.5; }
.service-slow-copy p { margin: 2px 0 0; color: var(--ink-60); }
.service-slow-phone { display: none; }
.service-slow-toggle {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  min-height: 26px;
  padding: 0 5px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
  font: 600 var(--fs-caption) var(--font-b);
  white-space: nowrap;
  cursor: pointer;
}
.service-slow-toggle:hover { background: var(--theme-wash-strong, var(--yellow)); color: var(--ink); }
.service-slow-toggle:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.service-slow-notice.is-folded { align-items: center; width: max-content; padding: 3px 7px 3px 5px; border-radius: 999px; gap: 6px; }
.service-slow-notice.is-folded .service-slow-icon { width: 24px; height: 24px; border-radius: 50%; }
.service-slow-enter-active, .service-slow-leave-active { transition: opacity .22s var(--ease), transform .24s var(--ease); }
.service-slow-enter-from, .service-slow-leave-to { opacity: 0; transform: translateY(8px); }
.service-slow-leave-active { pointer-events: none; }

body.mobile-nav-open .service-slow-layer,
body.has-planner-save-toast .service-slow-layer { display: none; }

@media (min-width: 1200px) {
  .service-slow-layer { left: 256px; right: 72px; bottom: calc(16px + env(safe-area-inset-bottom)); }
}
@media (max-width: 1199px) {
  .service-slow-layer:has(.is-folded) { justify-content: flex-start; }
  body:has(.back-to-top) .service-slow-layer { right: calc(60px + env(safe-area-inset-right)); }
}
@media (max-width: 767px) {
  .service-slow-notice { gap: 7px; padding: 9px 9px 9px 13px; }
  .service-slow-wide { display: none; }
  .service-slow-phone { display: inline; }
  body:has(.account-event-history) .service-slow-layer { right: calc(60px + env(safe-area-inset-right)); }
  body:has(.battle-tool .battle-mobile-dock) .service-slow-layer { bottom: calc(78px + env(safe-area-inset-bottom)); }
  body:has(.battle-tool.is-recording, .account-event-history[open], .account-event-toast, .feedback-notification-toast) .service-slow-layer { display: none; }
}
@media (prefers-reduced-motion: reduce) {
  .service-slow-enter-active, .service-slow-leave-active { transition: none; }
}
</style>
