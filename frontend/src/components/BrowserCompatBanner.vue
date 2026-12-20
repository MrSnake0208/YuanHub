<template>
  <div
    v-if="showCompatBanner"
    v-browser-compat-body
    class="browser-compat-banner"
    role="status"
    aria-live="polite"
  >
    <div class="browser-compat-banner__inner">
      <span class="browser-compat-banner__icon" aria-hidden="true">
        <AlertTriangle :size="16" />
      </span>
      <p class="browser-compat-banner__text">
        <span class="browser-compat-banner__full">
          当前浏览器内核版本较低，部分功能或显示可能异常。建议更新浏览器，或使用最新版 Chrome、Edge 打开。
        </span>
        <span class="browser-compat-banner__short">
          当前浏览器内核偏旧，部分功能可能异常，建议换 Chrome、Edge 或系统浏览器打开。
        </span>
      </p>
      <div class="browser-compat-banner__actions">
        <button
          type="button"
          class="browser-compat-banner__primary"
          @click="copyUrl"
        >
          <Check v-if="copied" :size="14" aria-hidden="true" />
          <Copy v-else :size="14" aria-hidden="true" />
          <span>{{ copyLabel }}</span>
        </button>
        <button
          type="button"
          class="browser-compat-banner__dismiss touch-target"
          @click="dismissBanner"
        >
          知道了
        </button>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, ref } from 'vue'
import { AlertTriangle, Check, Copy } from '@lucide/vue'
import { dismissCompat, getBrowserCompatReport, isCompatDismissed } from '@/utils/browserCompat.js'
import { copyText } from '@/utils/copyText.js'

const report = getBrowserCompatReport()
const showCompatBanner = ref(report.level === 'degraded' && !isCompatDismissed(report.fingerprint))
const copied = ref(false)
const copyFailed = ref(false)
const copyLabel = computed(() => copied.value ? '已复制网址' : copyFailed.value ? '请手动复制' : '复制当前网址')
let timer
let observer

function dismissBanner() {
  dismissCompat(report.fingerprint)
  showCompatBanner.value = false
}

async function copyUrl() {
  try { copied.value = await copyText(location.href) } catch { copied.value = false }
  copyFailed.value = !copied.value
  clearTimeout(timer)
  timer = setTimeout(() => { copied.value = copyFailed.value = false }, 2000)
}
onBeforeUnmount(() => clearTimeout(timer))

const vBrowserCompatBody = {
  mounted(el) {
    document.body.classList.add('has-browser-compat')
    const measure = () => {
      if (el.offsetHeight) document.body.style.setProperty('--browser-compat-height', el.offsetHeight + 'px')
    }
    measure()
    if (typeof ResizeObserver !== 'undefined') {
      observer = new ResizeObserver(measure)
      observer.observe(el)
    } else {
      window.addEventListener('resize', measure)
      observer = new MutationObserver(measure)
      observer.observe(document.body, { attributes: true, attributeFilter: ['class'] })
      el.removeResizeListener = () => window.removeEventListener('resize', measure)
    }
  },
  unmounted(el) {
    observer?.disconnect()
    el.removeResizeListener?.()
    document.body.classList.remove('has-browser-compat')
    document.body.style.removeProperty('--browser-compat-height')
  }
}
</script>

<style scoped>
:global(body.has-version-update .browser-compat-banner),
:global(body.has-site-notice .browser-compat-banner) { display: none; }
.browser-compat-banner {
  position: relative;
  z-index: var(--z-banner, 70);
  background: var(--tea);
  color: var(--on-strong);
  border-bottom: 1px solid var(--theme-line, rgba(255, 248, 236, 0.18));
}

.browser-compat-banner__inner {
  display: flex;
  align-items: center;
  gap: 10px 14px;
  width: 100%;
  padding: 9px clamp(16px, 2.4vw, 48px);
}

.browser-compat-banner__icon {
  display: inline-flex;
  flex: none;
  color: var(--theme-accent-text, var(--yellow));
}

.browser-compat-banner__text {
  flex: 1 1 300px;
  min-width: 0;
  margin: 0;
  color: var(--on-strong);
  font: 600 13.5px/1.55 var(--font-b);
  overflow-wrap: anywhere;
}

.browser-compat-banner__short {
  display: none;
}

.browser-compat-banner__actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}

/* 主操作唯一：浅色蜜黄 / 深色暖金（固定最小宽度避免点击“已复制网址”时横幅抖动） */
.browser-compat-banner__primary {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-width: 126px;
  min-height: var(--control-h-sm);
  padding: 6px 14px;
  border: 0;
  border-radius: 999px;
  background: var(--theme-accent-text, var(--yellow));
  color: var(--on-pastel, #493B2C);
  font: 800 13px/1.2 var(--font-b);
  white-space: nowrap;
  cursor: pointer;
}

.browser-compat-banner__primary:hover {
  filter: brightness(0.95);
}

/* 次级操作：柔和描边按钮 */
.browser-compat-banner__dismiss {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: var(--control-h-sm);
  padding: 6px 12px;
  border: 1px solid var(--theme-line, rgba(255, 248, 236, 0.36));
  border-radius: 999px;
  background: transparent;
  color: var(--on-strong);
  font: 700 12.5px/1.2 var(--font-b);
  white-space: nowrap;
  cursor: pointer;
}

.browser-compat-banner__dismiss:hover {
  background: rgba(255, 248, 236, 0.12);
}

.browser-compat-banner__primary:focus-visible,
.browser-compat-banner__dismiss:focus-visible {
  outline: 2px solid var(--theme-focus, var(--yellow));
  outline-offset: 2px;
}

@media (prefers-reduced-motion: no-preference) {
  .browser-compat-banner__primary,
  .browser-compat-banner__dismiss {
    transition: background-color 0.2s var(--ease), transform 0.2s var(--ease);
  }
  .browser-compat-banner__primary:hover {
    transform: translateY(-1px);
  }
  .browser-compat-banner__primary:active {
    transform: none;
  }
}
</style>
<style scoped src="./browserCompatBannerDesktop.css"></style>
<style scoped src="./browserCompatBannerMobile.css"></style>
