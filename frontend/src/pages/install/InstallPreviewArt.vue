<template>
  <figure class="preview-art">
    <div class="art-stage" aria-hidden="true">
      <!-- 已安装 / 桌面版运行 -->
      <div v-if="isCompleted" class="art-done">
        <div class="art-home-grid">
          <span class="ghost-tile"></span>
          <span class="ghost-tile"></span>
          <div class="app-tile is-featured">
            <img src="/pwa/icon-192.webp" alt="" />
            <span class="done-seal"><CircleCheck :size="15" /></span>
          </div>
          <span class="ghost-tile"></span>
        </div>
        <span class="app-tile-label">YuanHub</span>
      </div>

      <!-- iPhone Safari -->
      <div v-else-if="device === 'ios-safari'" class="art-phone">
        <div class="phone-screen">
          <div class="mini-app-row">
            <img class="mini-app-icon" src="/pwa/icon-192.webp" alt="" />
            <div class="mini-app-meta">
              <strong>YuanHub</strong>
              <span>{{ host }}</span>
            </div>
          </div>
          <div class="mini-sheet-item is-focus">
            <SquarePlus :size="15" />
            <span>添加到主屏幕</span>
            <span class="step-dot">②</span>
          </div>
        </div>
        <div class="safari-bar">
          <span class="bar-stub"></span>
          <span class="safari-share is-highlight">
            <Share :size="14" />
            <em class="step-tag">①</em>
          </span>
          <span class="bar-stub"></span>
        </div>
      </div>

      <!-- iPhone 非 Safari -->
      <div v-else-if="device === 'ios-other'" class="art-phone">
        <div class="phone-screen">
          <div class="transfer-box">
            <div class="transfer-url">{{ host }}/install</div>
            <div class="transfer-arrow">
              <ArrowRight :size="14" />
            </div>
            <div class="safari-pill is-highlight">
              <Compass :size="15" />
              <span>Safari 打开</span>
            </div>
          </div>
          <div class="mini-sheet-item">
            <Share :size="14" />
            <span>分享 → 添加到主屏幕</span>
          </div>
        </div>
      </div>

      <!-- 安卓 Chrome（一键安装 / 请求中 / 等待中） -->
      <div v-else-if="device === 'android-chrome' && isPromptFlow" class="art-phone">
        <div class="phone-screen is-sheet-layout">
          <div class="phone-top-stub">
            <span class="url-pill">{{ host }}</span>
            <MoreVertical :size="14" class="muted-ic" />
          </div>
          <div class="android-prompt-card">
            <div class="mini-app-row">
              <img class="mini-app-icon" src="/pwa/icon-192.webp" alt="" />
              <div class="mini-app-meta">
                <strong>安装 YuanHub</strong>
                <span>添加到主屏幕</span>
              </div>
            </div>
            <div class="prompt-card-foot">
              <span class="fake-cancel">取消</span>
              <span class="fake-install">安装</span>
            </div>
          </div>
        </div>
      </div>

      <!-- 安卓手动菜单 / 安卓其他浏览器 -->
      <div v-else-if="device === 'android-chrome' || device === 'android-other'" class="art-phone">
        <div class="phone-screen">
          <div class="phone-top-stub">
            <span class="url-pill">{{ host }}</span>
            <span class="menu-trigger is-highlight">
              <MoreVertical :size="14" />
              <em class="step-tag">①</em>
            </span>
          </div>
          <div class="android-menu-pop">
            <div class="menu-row-ghost"></div>
            <div class="menu-row-focus">
              <Download :size="13" />
              <span>{{ device === 'android-chrome' ? '添加到主屏幕 / 安装应用' : '添加到桌面（或换 Chrome）' }}</span>
            </div>
            <div class="menu-row-ghost short"></div>
          </div>
        </div>
      </div>

      <!-- 电脑 Chrome·Edge / 其他浏览器 -->
      <div v-else class="art-desktop">
        <div class="desktop-bar">
          <span class="win-dots"><i></i><i></i><i></i></span>
          <span class="desktop-url">{{ host }}</span>
          <span
            v-if="device === 'desktop-chromium'"
            class="desktop-install-ic is-highlight"
          >
            <Download :size="13" />
          </span>
          <span v-else class="desktop-browser-hint">
            <Globe :size="13" />
            <span>Chrome / Edge</span>
          </span>
        </div>
        <div class="desktop-canvas">
          <div class="desktop-app-card">
            <img class="desktop-app-icon" src="/pwa/icon-192.webp" alt="" />
            <div class="mini-app-meta">
              <strong>YuanHub 桌面版</strong>
              <span>独立窗口 · 一点直达</span>
            </div>
          </div>
        </div>
      </div>
    </div>

    <figcaption v-if="caption" class="art-caption">{{ caption }}</figcaption>
  </figure>
</template>

<script setup>
import { computed } from 'vue'
import {
  ArrowRight,
  CircleCheck,
  Compass,
  Download,
  Globe,
  MoreVertical,
  Share,
  SquarePlus
} from '@lucide/vue'

const props = defineProps({
  device: { type: String, required: true },
  state: { type: String, required: true },
  caption: { type: String, default: '' }
})

const host = window.location.host
const isCompleted = computed(() => props.state === 'installed' || props.state === 'standalone')
const isPromptFlow = computed(() => ['installable', 'requesting', 'waiting'].includes(props.state))
</script>

<style scoped>
.preview-art {
  margin: 0;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 14px;
  padding: 22px;
  border-radius: 18px;
  background: var(--paper);
  border: 1px solid var(--line);
  min-width: 0;
}

.art-stage {
  flex: 1;
  display: grid;
  place-items: center;
  min-height: 214px;
}

.art-caption {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--ink-60);
  text-align: center;
}

/* 已安装状态 */
.art-done {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
}

.art-home-grid {
  display: grid;
  grid-template-columns: repeat(2, 58px);
  gap: 12px;
  padding: 16px;
  border-radius: 20px;
  background: var(--surface);
  border: 1px solid var(--line);
}

.ghost-tile {
  width: 58px;
  height: 58px;
  border-radius: 14px;
  background: var(--cream);
  border: 1px dashed var(--line);
}

.app-tile {
  position: relative;
  width: 58px;
  height: 58px;
  border-radius: 14px;
  border: 1px solid var(--line);
  background: var(--cream);
}

.app-tile img {
  width: 100%;
  height: 100%;
  border-radius: 13px;
  object-fit: cover;
  display: block;
}

.done-seal {
  position: absolute;
  right: -6px;
  bottom: -6px;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  background: var(--tea);
  color: var(--on-strong);
  border: 2px solid var(--surface);
}

.app-tile-label {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--ink);
  letter-spacing: .02em;
}

/* 手机线框示意 */
.art-phone {
  width: 100%;
  max-width: 236px;
  border-radius: 22px;
  background: var(--surface);
  border: 1.5px solid var(--line);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.phone-screen {
  padding: 16px 14px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-height: 158px;
  justify-content: center;
}

.phone-screen.is-sheet-layout {
  justify-content: space-between;
  padding-bottom: 12px;
}

.mini-app-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.mini-app-icon {
  width: 38px;
  height: 38px;
  border-radius: 10px;
  border: 1px solid var(--line);
  object-fit: cover;
  flex: none;
  background: var(--cream);
}

.mini-app-meta {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.mini-app-meta strong {
  font-size: 13px;
  font-weight: 800;
  color: var(--ink);
  line-height: 1.25;
}

.mini-app-meta span {
  font-size: 11px;
  color: var(--ink-60);
  line-height: 1.3;
}

.mini-sheet-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 10px;
  border-radius: 10px;
  background: var(--cream);
  border: 1px solid var(--line);
  font-size: 12px;
  font-weight: 700;
  color: var(--ink);
}

.mini-sheet-item.is-focus {
  border-color: var(--accent);
}

.step-dot {
  margin-left: auto;
  font-size: 11px;
  font-weight: 800;
  color: var(--theme-accent-text, var(--accent-strong));
}

/* Safari 底栏 */
.safari-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 18px;
  background: var(--cream);
  border-top: 1px solid var(--line);
}

.bar-stub {
  width: 24px;
  height: 6px;
  border-radius: 999px;
  background: var(--line);
}

.safari-share {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 28px;
  border-radius: 9px;
  color: var(--ink);
}

.is-highlight {
  background: var(--yellow);
  color: var(--ink);
  border: 1px solid var(--yellow-deep);
}

.step-tag {
  position: absolute;
  top: -7px;
  right: -8px;
  font-style: normal;
  font-size: 10px;
  font-weight: 900;
  line-height: 1;
  padding: 2px 4px;
  border-radius: 999px;
  background: var(--tea);
  color: var(--on-strong);
}

/* iPhone 非 Safari */
.transfer-box {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
}

.transfer-url {
  width: 100%;
  padding: 6px 10px;
  border-radius: 8px;
  background: var(--paper);
  border: 1px solid var(--line);
  font-size: 11px;
  font-family: var(--font-d);
  color: var(--ink-60);
  text-align: center;
}

.transfer-arrow {
  color: var(--ink-35);
  transform: rotate(90deg);
}

.safari-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 12px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 800;
}

/* 安卓示意 */
.phone-top-stub {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.url-pill {
  flex: 1;
  padding: 5px 10px;
  border-radius: 999px;
  background: var(--paper);
  border: 1px solid var(--line);
  font-size: 11px;
  font-family: var(--font-d);
  color: var(--ink-60);
}

.muted-ic {
  color: var(--ink-35);
}

.menu-trigger {
  position: relative;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  display: grid;
  place-items: center;
  flex: none;
}

.android-prompt-card {
  padding: 12px;
  border-radius: 14px;
  background: var(--cream);
  border: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.prompt-card-foot {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  gap: 10px;
  font-size: 11.5px;
  font-weight: 700;
}

.fake-cancel {
  color: var(--ink-60);
}

.fake-install {
  padding: 4px 12px;
  border-radius: 999px;
  background: var(--tea);
  color: var(--on-strong);
}

.android-menu-pop {
  align-self: flex-end;
  width: 92%;
  padding: 8px;
  border-radius: 12px;
  background: var(--cream);
  border: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  gap: 7px;
}

.menu-row-ghost {
  height: 7px;
  width: 68%;
  border-radius: 999px;
  background: var(--line);
}

.menu-row-ghost.short {
  width: 46%;
}

.menu-row-focus {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 7px 8px;
  border-radius: 8px;
  background: var(--yellow);
  color: var(--ink);
  font-size: 11.5px;
  font-weight: 800;
  line-height: 1.3;
}

/* 电脑示意 */
.art-desktop {
  width: 100%;
  max-width: 286px;
  border-radius: 16px;
  background: var(--surface);
  border: 1.5px solid var(--line);
  overflow: hidden;
}

.desktop-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 10px;
  background: var(--cream);
  border-bottom: 1px solid var(--line);
}

.win-dots {
  display: flex;
  gap: 4px;
}

.win-dots i {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--line);
}

.desktop-url {
  flex: 1;
  min-width: 0;
  padding: 4px 9px;
  border-radius: 7px;
  background: var(--surface);
  border: 1px solid var(--line);
  font-size: 11px;
  font-family: var(--font-d);
  color: var(--ink-60);
}

.desktop-url, .transfer-url, .url-pill, .mini-app-meta span {
  min-width: 0;
  overflow-wrap: anywhere;
}

.desktop-install-ic {
  width: 26px;
  height: 26px;
  border-radius: 7px;
  display: grid;
  place-items: center;
  flex: none;
}

.desktop-browser-hint {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 7px;
  border-radius: 7px;
  background: var(--paper);
  border: 1px solid var(--line);
  font-size: 10.5px;
  font-weight: 700;
  color: var(--ink-60);
  flex: none;
}

.desktop-canvas {
  padding: 22px 16px;
  display: grid;
  place-items: center;
}

.desktop-app-card {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border-radius: 14px;
  background: var(--cream);
  border: 1px solid var(--line);
}

.desktop-app-icon {
  width: 44px;
  height: 44px;
  border-radius: 12px;
  border: 1px solid var(--line);
  object-fit: cover;
  flex: none;
}
</style>
