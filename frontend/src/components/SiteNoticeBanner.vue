<template>
  <div
    v-if="notice" v-site-notice-body class="site-notice"
    :class="{ 'is-warning': notice.tone === 'warning' }" role="status" aria-live="polite"
  >
    <TriangleAlert v-if="notice.tone === 'warning'" :size="16" aria-hidden="true" />
    <Info v-else :size="16" aria-hidden="true" />
    <p class="site-notice__text">
      <span class="site-notice__full">{{ notice.text }}</span>
      <span class="site-notice__short">{{ notice.shortText }}</span>
    </p>
    <template v-if="notice.link">
      <a
        v-if="notice.link.external" class="site-notice__action" :href="notice.link.href"
        target="_blank" rel="noopener noreferrer"
      >{{ notice.link.label }}</a>
      <RouterLink v-else class="site-notice__action" :to="notice.link.href">{{ notice.link.label }}</RouterLink>
    </template>
    <button v-if="notice.dismissible" type="button" class="site-notice__action touch-target" @click="dismiss">
      收起
    </button>
  </div>
</template>

<script setup>
import { onBeforeUnmount, onMounted, shallowRef } from 'vue'
import { useRouter } from 'vue-router'
import { Info, TriangleAlert } from '@lucide/vue'
import { createTimeoutSignal } from '@/utils/requestTimeout.js'
import { parseSiteNotice } from '@/utils/siteNotice.js'

const router = useRouter()
const notice = shallowRef(null)
const storageKey = 'yuanhub:site-notice:dismissed'
let dismissedId
let cached = null
let checkedAt = -Infinity
let checking = false
let disposed = false
let boundaryTimer
let removeHook
let resizeObserver

try { dismissedId = localStorage.getItem(storageKey) } catch { /* 存储不可用时只在当前页面记忆。 */ }

function dismiss() {
  dismissedId = notice.value.id
  try { localStorage.setItem(storageKey, dismissedId) } catch { /* 保留内存中的收起状态。 */ }
  syncNotice()
}

// 只在当前公告的起止时间切换显示，不定时请求文件。
function syncNotice() {
  clearTimeout(boundaryTimer)
  const now = Date.now()
  if (!cached || now >= cached.end || (cached.dismissible && cached.id === dismissedId)) {
    notice.value = null
    return
  }
  const pending = now < cached.start
  notice.value = pending ? null : cached
  const boundary = pending ? cached.start : cached.end
  if (Number.isFinite(boundary)) {
    boundaryTimer = setTimeout(syncNotice, Math.min(boundary - now, 2147483647))
  }
}

async function checkNotice() {
  syncNotice()
  if (checking || Date.now() - checkedAt < 60000) return
  checking = true
  const timeout = createTimeoutSignal(5000)
  let next = null
  try {
    const response = await fetch('/site-notice.json', {
      cache: 'no-store', credentials: 'omit', signal: timeout.signal
    })
    if (response.ok) next = parseSiteNotice(await response.json())
  } catch {
    // 未配置、超时或内容无效时静默隐藏。
  } finally {
    timeout.cancel()
    checking = false
  }
  if (disposed) return
  checkedAt = Date.now()
  if (JSON.stringify(cached) !== JSON.stringify(next)) cached = next
  syncNotice()
}

onMounted(() => {
  void checkNotice()
  removeHook = router.afterEach((_to, _from, failure) => {
    if (!failure) void checkNotice()
  })
})

onBeforeUnmount(() => {
  disposed = true
  removeHook?.()
  clearTimeout(boundaryTimer)
})

const vSiteNoticeBody = {
  mounted(el) {
    document.body.classList.add('has-site-notice')
    // 桌面长文案换行时，固定侧栏按实际高度让位。
    if (typeof ResizeObserver === 'undefined') return
    resizeObserver = new ResizeObserver(() => {
      if (el.offsetHeight) document.body.style.setProperty('--site-notice-height', el.offsetHeight + 'px')
    })
    resizeObserver.observe(el)
  },
  unmounted() {
    resizeObserver?.disconnect()
    document.body.classList.remove('has-site-notice')
    document.body.style.removeProperty('--site-notice-height')
  }
}
</script>

<style scoped>
/* 刷新条自行维护 body 类，直接复用，避免再启动一套版本检查。 */
:global(body.has-version-update .site-notice) { display: none; }
.site-notice {
  display: flex;
  align-items: center;
  gap: 10px 16px;
  padding: 9px clamp(16px, 2.4vw, 48px);
  background: var(--tea);
  color: var(--on-strong);
  border-bottom: 1px solid var(--theme-line, var(--line));
}
.site-notice.is-warning {
  background: var(--theme-danger-bg, var(--rouge));
  color: var(--theme-danger-text, var(--on-strong));
}
.site-notice > svg { flex: none; }
.site-notice__text {
  flex: 1 1 320px;
  min-width: 0;
  margin: 0;
  color: inherit;
  font: 600 13.5px/1.6 var(--font-b);
  overflow-wrap: anywhere;
}
.site-notice__short { display: none; }
.site-notice__action {
  flex: none;
  max-width: 100%;
  padding: 8px 18px;
  border: 0;
  border-radius: 999px;
  background: var(--yellow);
  color: var(--ink);
  font: 800 13px/18px var(--font-b);
  text-decoration: none;
  overflow-wrap: anywhere;
  cursor: pointer;
}
.site-notice__action:hover { background: var(--yellow-deep); }
@media (prefers-reduced-motion: no-preference) {
  .site-notice__action { transition: background-color 0.25s var(--ease), transform 0.25s var(--ease); }
  .site-notice__action:hover { transform: translateY(-1px); }
  .site-notice__action:active { transform: none; }
}
</style>
<style scoped src="./siteNoticeBannerDesktop.css"></style>
<style scoped src="./siteNoticeBannerMobile.css"></style>
