<template>
  <div class="page-install">
    <IslandSidebar />
    <main id="main-content" class="install-main">
      <header class="page-header page-header--mobile-context">
        <div class="wrap install-wrap">
          <h1 class="page-header-title">添加到桌面</h1>
          <p class="page-header-description">像 App 一样从桌面一点就进，不用每次找网址。</p>
        </div>
      </header>

      <section class="wrap install-wrap install-body" aria-label="添加到桌面引导">
        <article class="install-card">
          <div class="install-primary">
            <template v-if="completed">
              <div class="completed-head" role="status">
                <span class="completed-icon"><CircleCheck :size="24" aria-hidden="true" /></span>
                <h2>{{ completed }}</h2>
              </div>
              <div class="completed-action">
                <router-link class="btn-solid" to="/">
                  继续使用 <ArrowRight :size="16" aria-hidden="true" />
                </router-link>
              </div>
            </template>

            <template v-else>
              <div class="device-head">
                <img class="mobile-app-mark" src="/pwa/icon-192.webp" alt="" />
                <div class="device-head-text">
                  <span class="device-badge">当前设备 · {{ guide.label }}</span>
                  <h2>{{ title }}</h2>
                </div>
              </div>

              <div v-if="oneTap || waiting || problem" class="action-slot">
                <div v-if="oneTap" class="action-primary-row">
                  <button class="btn-solid install-now" type="button" :disabled="pwaInstallState.requesting" @click="requestPwaInstall">
                    <Download :size="17" aria-hidden="true" />
                    {{ pwaInstallState.requesting ? '正在打开…' : '立即添加到桌面' }}
                  </button>
                </div>
                <p v-if="waiting" class="inline-status-line install-feedback" role="status">
                  <Clock3 :size="16" aria-hidden="true" />
                  正在等系统装好，装好后从桌面图标打开。
                </p>
                <div v-if="problem" class="inline-status-line is-danger install-feedback">
                  <span role="status">{{ problem }}</span>
                  <button type="button" class="inline-link touch-target" aria-haspopup="dialog" @click="openDialog('troubleshoot', $event)">
                    没成功？看看可能的原因
                  </button>
                </div>
              </div>

              <InstallSteps v-if="!oneTap && !waiting" :steps="guide.steps" />

              <footer class="card-links">
                <div class="card-links-left">
                  <button type="button" class="quiet-link touch-target" @click="recheck">
                    <RefreshCw :size="14" aria-hidden="true" /> <span aria-live="polite">{{ recheckLabel }}</span>
                  </button>
                  <span class="link-dot" aria-hidden="true">·</span>
                  <router-link class="quiet-link touch-target" to="/">继续用网页版</router-link>
                  <template v-if="oneTap">
                    <span class="link-dot" aria-hidden="true">·</span>
                    <button type="button" class="quiet-link touch-target" aria-haspopup="dialog" @click="openDialog('manual', $event)">手动添加</button>
                  </template>
                </div>
                <button type="button" class="quiet-link other-device-trigger touch-target" aria-haspopup="dialog" @click="openDialog('devices', $event)">
                  其他设备怎么装 <ChevronRight :size="15" aria-hidden="true" />
                </button>
              </footer>
            </template>
          </div>

          <div class="install-visual">
            <InstallPreviewArt :device="guide.device" :state="artState" :caption="artCaption" />
          </div>
        </article>
      </section>

      <SiteFooter>
        <template #big>放到桌面<br><span>需要时，一点就到</span></template>
        <template #fine><b>YuanHub</b> · 添加到桌面 · Android / iPhone / 电脑</template>
      </SiteFooter>
    </main>

    <Teleport to="body">
      <div v-if="activeDialog" class="modal-mask" @click.self="closeDialog">
        <div ref="dialogPanel" class="modal install-dialog" role="dialog" aria-modal="true" aria-labelledby="install-dialog-title" tabindex="-1">
          <header class="modal-head">
            <h3 id="install-dialog-title">{{ dialogTitles[activeDialog] }}</h3>
            <button ref="closeButton" type="button" class="touch-target" aria-label="关闭" @click="closeDialog">
              <X :size="20" aria-hidden="true" />
            </button>
          </header>
          <div class="install-dialog-body">
            <InstallSteps v-if="activeDialog === 'manual'" :steps="guide.steps" in-dialog />
            <div v-else-if="activeDialog === 'devices'" class="other-devices-list">
              <section v-for="item in otherDevices" :key="item.group" class="other-device-block" :class="{ 'is-current': item.group === guide.group }">
                <div class="other-device-head">
                  <component :is="item.group === 'desktop' ? Laptop : Smartphone" :size="16" aria-hidden="true" />
                  <h4>{{ item.name }}</h4>
                  <span v-if="item.group === guide.group" class="current-tag">当前设备</span>
                </div>
                <ol class="other-device-steps">
                  <li v-for="step in item.steps" :key="step">{{ step }}</li>
                </ol>
              </section>
            </div>
            <div v-else class="trouble-list">
              <section class="trouble-item">
                <span class="trouble-idx" aria-hidden="true">01</span>
                <div class="trouble-copy">
                  <h4>换用支持的浏览器</h4>
                  <p>安卓手机用 Chrome，iPhone / iPad 用 Safari。</p>
                </div>
              </section>
              <section class="trouble-item">
                <span class="trouble-idx" aria-hidden="true">02</span>
                <div class="trouble-copy">
                  <h4>检查安卓「桌面快捷方式」权限</h4>
                  <p>打开设置 → 应用 → 浏览器 → 权限，允许创建桌面快捷方式后重试。</p>
                </div>
              </section>
            </div>
          </div>
          <footer class="modal-foot install-dialog-foot">
            <button v-if="activeDialog === 'troubleshoot'" type="button" class="quiet-link touch-target" @click="recheckFromDialog">
              <RefreshCw :size="14" aria-hidden="true" /> 重新检测
            </button>
            <button type="button" class="dialog-close-btn" @click="closeDialog">知道了</button>
          </footer>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, ref } from 'vue'
import { ArrowRight, ChevronRight, CircleCheck, Clock3, Download, Laptop, RefreshCw, Smartphone, X } from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import SiteFooter from '@/components/SiteFooter.vue'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import '@/styles/page-header.css'
import { getPwaInstallSteps, initPwaInstall, pwaInstallState, refreshPwaInstallStatus, requestPwaInstall } from '@/utils/pwaInstall.js'
import InstallPreviewArt from './InstallPreviewArt.vue'
import InstallSteps from './InstallSteps.vue'

const guide = getPwaInstallSteps()
const waiting = computed(() => pwaInstallState.phase === 'waiting-for-install')
const oneTap = computed(() => pwaInstallState.requesting || (!waiting.value && pwaInstallState.installable))
const completed = computed(() => {
  if (pwaInstallState.standalone) return '正在桌面版 YuanHub 中运行'
  return pwaInstallState.installed ? 'YuanHub 已添加到桌面' : ''
})
const problem = computed(() => {
  if (pwaInstallState.phase === 'dismissed') return '已取消本次添加。'
  return pwaInstallState.phase === 'failed' ? '未能唤起系统安装提示。' : ''
})
const title = computed(() => {
  if (waiting.value) return '正在把 YuanHub 添加到桌面'
  return oneTap.value ? (guide.promptTitle || '把 YuanHub 放到桌面') : guide.title
})
const artState = computed(() => {
  if (pwaInstallState.standalone) return 'standalone'
  if (pwaInstallState.installed) return 'installed'
  if (waiting.value) return 'waiting'
  return oneTap.value ? 'installable' : 'manual'
})
const artCaption = computed(() => {
  if (completed.value || (oneTap.value && !guide.promptTitle)) return ''
  return guide.caption || ''
})

const activeDialog = ref('')
const dialogPanel = ref(null)
const closeButton = ref(null)
const dialogTitles = { manual: '手动添加', devices: '其他设备怎么装', troubleshoot: '没装上？检查这两件事' }
const otherDevices = [
  {
    group: 'ios', name: 'iPhone / iPad',
    steps: [
      '用 Safari 打开本页',
      '点底部「分享」，选择「添加到主屏幕」',
      '点右上角「添加」（如显示「作为 Web App 打开」，保持开启）'
    ]
  },
  {
    group: 'android', name: '安卓手机',
    steps: [
      '用 Chrome 打开本页，点「立即添加到桌面」',
      '若没有按钮，点「⋮」→「添加到主屏幕」或「安装应用」',
      '在系统弹窗里点「安装」确认'
    ]
  },
  {
    group: 'desktop', name: '电脑（Windows / Mac）',
    steps: [
      '用 Chrome 或 Edge 打开本页',
      '点页面上的「立即添加到桌面」，或点地址栏右侧的安装图标',
      '在确认框里点「安装」'
    ]
  }
]

function openDialog(name, event) {
  event.currentTarget.focus({ preventScroll: true })
  activeDialog.value = name
}

function closeDialog() {
  activeDialog.value = ''
}

useModalFocus(() => Boolean(activeDialog.value), dialogPanel, {
  initialFocus: () => closeButton.value,
  onEscape: closeDialog,
  preventScroll: true,
  preventRestoreScroll: true,
  blocking: true
})
useBodyScrollLock(activeDialog)

const recheckLabel = ref('重新检测')
let recheckTimer

function recheck() {
  refreshPwaInstallStatus()
  recheckLabel.value = '已重新检测'
  clearTimeout(recheckTimer)
  recheckTimer = setTimeout(() => { recheckLabel.value = '重新检测' }, 1800)
}

function recheckFromDialog() {
  closeDialog()
  recheck()
}

onBeforeUnmount(() => clearTimeout(recheckTimer))
initPwaInstall()
refreshPwaInstallStatus()
</script>

<style scoped>
.install-main {
  min-height: 100vh;
  min-height: 100dvh;
  display: flex;
  flex-direction: column;
}

/* 页头与主卡共用站点边距及 980px 的内容宽度。 */
.install-wrap {
  width: 100%;
  width: 100%;
  max-width: calc(980px + 2 * var(--page-gutter));
  margin-inline: 0 auto;
}

.install-main > .page-header {
  flex: none;
}

.install-body {
  flex: 1;
  padding-top: 8px;
  padding-bottom: 24px;
}

/* 主卡片：纸本暖白表面 + 左右双栏（桌面/平板） */
.install-card {
  display: grid;
  align-items: stretch;
  border-radius: 22px;
  background: var(--surface);
  border: 1px solid var(--line);
}

.install-primary {
  min-width: 0;
  display: flex;
  flex-direction: column;
  justify-content: center;
}

.install-visual {
  min-width: 0;
  display: flex;
}

.install-visual > * {
  flex: 1;
}

/* 设备眉标与标题 */
.device-head {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}

.mobile-app-mark {
  display: none;
  width: 40px;
  height: 40px;
  border-radius: 11px;
  border: 1px solid var(--line);
  background: var(--cream);
  object-fit: cover;
  flex: none;
}

.device-head-text {
  min-width: 0;
}

.device-badge {
  display: inline-flex;
  align-items: center;
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--paper);
  border: 1px solid var(--line);
  font-size: var(--fs-caption);
  font-weight: 700;
  color: var(--ink-60);
  letter-spacing: .02em;
}

.device-head-text h2 {
  margin: 10px 0 0;
  font-family: var(--font-s);
  font-size: 26px;
  font-weight: 900;
  line-height: 1.3;
  letter-spacing: .02em;
  color: var(--ink);
  overflow-wrap: anywhere;
}

/* 主操作与原位状态区（永不自动展开推走下方内容） */
.action-slot {
  margin-top: 20px;
}

.action-primary-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px 16px;
}

.btn-solid {
  min-height: 46px;
  padding: 10px 22px;
  border: 1px solid var(--tea);
  border-radius: 14px;
  background: var(--tea);
  color: var(--on-strong);
  font-family: var(--font-b);
  font-size: 14px;
  font-weight: 800;
  line-height: 1.2;
  letter-spacing: .02em;
  text-decoration: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  cursor: pointer;
  transition: background-color .22s var(--ease), border-color .22s var(--ease), opacity .2s;
}

.btn-solid:hover:not(:disabled) {
  background: var(--accent);
  border-color: var(--accent);
}

.btn-solid:disabled {
  opacity: .6;
  cursor: wait;
}

.inline-status-line {
  margin: 0;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 10px;
  padding: 10px 14px;
  border-radius: 12px;
  background: var(--paper);
  border: 1px solid var(--line);
  font-size: 13.5px;
  line-height: 1.55;
  color: var(--ink);
}

.inline-status-line.is-danger {
  margin-top: 12px;
  background: var(--theme-danger-wash, color-mix(in srgb, var(--rouge) 8%, var(--surface)));
  border-color: var(--theme-danger-line, color-mix(in srgb, var(--rouge) 38%, var(--line)));
  color: var(--theme-danger-text, var(--rouge));
}

.inline-link {
  border: none;
  background: transparent;
  padding: 2px 0;
  font-family: var(--font-b);
  font-size: 13.5px;
  font-weight: 800;
  color: inherit;
  text-decoration: underline;
  text-underline-offset: 3px;
  cursor: pointer;
}

.inline-link:hover {
  color: var(--ink);
}

/* 当前设备 2–3 步短句 */
/* 底部文字链接行 */
.card-links {
  margin-top: 24px;
  padding-top: 16px;
  border-top: 1px dashed var(--line);
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 16px;
}

.card-links-left {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 10px;
}

.link-dot {
  color: var(--ink-35);
  font-size: 12px;
  user-select: none;
}

.quiet-link {
  border: none;
  background: transparent;
  padding: 4px 2px;
  font-family: var(--font-b);
  font-size: var(--fs-secondary);
  font-weight: 700;
  color: var(--ink-60);
  text-decoration: none;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
  transition: color .2s;
}

.quiet-link:hover {
  color: var(--ink);
}

.other-device-trigger {
  color: var(--theme-strong-text, var(--tea));
}

/* 已安装 / 桌面版运行态 */
.completed-head {
  display: flex;
  align-items: flex-start;
  gap: 14px;
}

.completed-icon {
  width: 44px;
  height: 44px;
  border-radius: 14px;
  background: var(--theme-success-bg, var(--paper));
  border: 1px solid var(--theme-success-line, var(--line));
  color: var(--theme-success-text, var(--tea));
  display: grid;
  place-items: center;
  flex: none;
}

.completed-head h2 {
  margin: 0;
  font-family: var(--font-s);
  font-size: 25px;
  font-weight: 900;
  line-height: 1.32;
  color: var(--ink);
}

.completed-action {
  margin-top: 24px;
}

/* 浮层内容 */
.other-devices-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.other-device-block {
  padding: 14px 16px;
  border-radius: 14px;
  background: var(--paper);
  border: 1px solid var(--line);
}

.other-device-block.is-current {
  background: var(--cream);
  border-color: var(--accent);
}

.other-device-head {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--theme-strong-text, var(--tea));
}

.other-device-head h4 {
  margin: 0;
  font-size: 14.5px;
  font-weight: 800;
  color: var(--ink);
}

.current-tag {
  margin-left: auto;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--yellow);
  color: var(--ink);
  font-size: var(--fs-badge);
  font-weight: 800;
}

.other-device-steps {
  margin: 10px 0 0;
  padding-left: 18px;
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 13.5px;
  line-height: 1.6;
  color: var(--ink-60);
}

.trouble-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.trouble-item {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 14px 16px;
  border-radius: 14px;
  background: var(--paper);
  border: 1px solid var(--line);
}

.trouble-idx {
  font-family: var(--font-d);
  font-size: 16px;
  font-weight: 900;
  line-height: 1.25;
  color: var(--theme-accent-text, var(--accent-strong));
  flex: none;
}

.trouble-copy h4 {
  margin: 0;
  font-size: 14.5px;
  font-weight: 800;
  color: var(--ink);
}

.trouble-copy p {
  margin: 5px 0 0;
  font-size: 13.5px;
  line-height: 1.65;
  color: var(--ink-60);
}

.dialog-close-btn {
  min-height: var(--control-h);
  padding: 6px 18px;
  border-radius: 10px;
  border: 1px solid var(--line);
  background: var(--paper);
  color: var(--ink);
  font-family: var(--font-b);
  font-size: 13px;
  font-weight: 800;
  cursor: pointer;
}

.dialog-close-btn:hover {
  border-color: var(--accent);
}

.install-dialog {
  overscroll-behavior: contain;
}

.install-dialog-body {
  padding: 18px 20px 20px;
}

.install-dialog-foot .quiet-link {
  margin-right: auto;
}

:is(.btn-solid, .quiet-link, .inline-link, .dialog-close-btn, .modal-head button):focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 3px;
}
</style>
<style scoped src="./installPageDesktop.css"></style>
<style scoped src="./installPageMobile.css"></style>
