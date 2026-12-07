<template>
  <div class="page-install">
    <IslandSidebar />
    <main id="main-content">
      <header class="hero install-hero">
        <div class="wrap">
          <div class="crumb"><span class="pill fill">YuanHub</span><span class="pill">添加到桌面</span></div>
          <h1>添加到桌面<span class="small">Install YuanHub</span></h1>
          <p class="hero-sub">添加 YuanHub 到桌面，或继续使用网页版。</p>
        </div>
      </header>
      <section class="wrap install-content">
        <article v-if="pwaInstallState.standalone || pwaInstallState.installed" class="guide-card">
          <div class="installed-banner" role="status">
            <CircleCheck :size="24" aria-hidden="true" />
            <div>
              <h2>{{ pwaInstallState.standalone ? '你现在正从桌面版 YuanHub 运行。' : '系统已确认 YuanHub 安装完成。' }}</h2>
              <p v-if="!pwaInstallState.standalone">当前仍在浏览器中，请从桌面图标打开 YuanHub。</p>
            </div>
          </div>
          <router-link class="install-secondary" to="/">继续使用 YuanHub</router-link>
        </article>

        <article v-else class="guide-card" aria-labelledby="install-direct-title">
          <h2 id="install-direct-title">把 YuanHub 放到桌面</h2>
          <p>{{ getPwaInstallGuidance() }}</p>
          <div class="install-feedback" role="status" aria-live="polite">
            <p v-if="pwaInstallState.requesting">正在打开系统安装提示…</p>
            <p v-else-if="pwaInstallState.phase === 'waiting-for-install'">正在等待系统完成安装。请从桌面图标打开 YuanHub。</p>
            <p v-else-if="pwaInstallState.phase === 'dismissed'">本次安装已取消，可以重试或继续使用网页版。</p>
            <p v-else-if="pwaInstallState.phase === 'failed'">系统安装调用失败，请查看下方安装故障排查。</p>
            <p v-else>支持安装的浏览器会提供安装按钮，也可以使用浏览器菜单。</p>
          </div>
          <div class="task-actions">
            <button v-if="pwaInstallState.installable || pwaInstallState.requesting" class="install-now" type="button" :disabled="pwaInstallState.requesting" @click="requestPwaInstall"><Download :size="17" aria-hidden="true" />{{ pwaInstallState.requesting ? '正在打开…' : '立即添加到桌面' }}</button>
            <button class="install-secondary" type="button" @click="refreshPwaInstallStatus">重新检测安装状态</button>
            <router-link class="install-secondary" to="/">直接使用网页版</router-link>
          </div>
        </article>
        <article class="guide-card">
          <h2>安装方法</h2>
          <p>Android：在 Chrome 菜单中选择“安装并创建快捷方式”或“添加到主屏幕”，再确认安装。</p>
          <p>iPhone / iPad：在 Safari 中打开本站，点击“分享” → “添加到主屏幕”；如显示“作为 Web App 打开”，保持开启。</p>
          <p>电脑：使用支持安装的浏览器，点击地址栏安装图标或浏览器菜单中的安装选项。</p>
          <p>安装需要你确认系统提示；网页无法读取或替你开启系统权限。仅创建快捷方式不代表已作为桌面应用运行。</p>
          <details class="shortcut-permission-help" :open="pwaInstallState.phase === 'failed'">
            <summary>安装故障排查</summary>
            <p>重新检测安装状态，或通过当前浏览器菜单重试。没有安装菜单时，Android 可换用 Chrome，iPhone / iPad 可换用 Safari。</p>
            <p>部分 Android 系统限制浏览器的“添加桌面快捷方式 / 创建桌面快捷方式”权限。可检查：系统设置 → 应用 / 应用管理 → 当前浏览器 → 权限 / 其他权限。不同品牌名称可能不同。</p>
          </details>
        </article>
      </section>
      <SiteFooter>
        <template #big>放到桌面<br><span>需要时，一点就到</span></template>
        <template #fine><b>YuanHub</b> · 添加到桌面<br>Android / iPhone / iPad</template>
      </SiteFooter>
    </main>
  </div>
</template>

<script setup>
import { CircleCheck, Download } from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import SiteFooter from '@/components/SiteFooter.vue'
import { getPwaInstallGuidance, initPwaInstall, pwaInstallState, refreshPwaInstallStatus, requestPwaInstall } from '@/utils/pwaInstall.js'

initPwaInstall()
refreshPwaInstallStatus()
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.guide-card { border: 1px solid var(--line); border-radius: 22px; background: var(--surface); }
.guide-card p { color: var(--ink-60); }
.install-now,.install-secondary { border: 1px solid var(--line); border-radius: 16px; background: var(--surface); color: var(--ink); cursor: pointer; text-decoration: none; }
.install-now { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.install-now:disabled { opacity: .55; cursor: wait; }
button:hover:not(:disabled),a:hover { border-color: var(--accent); }
button:focus-visible,a:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
.install-feedback { border: 1px solid var(--line); border-radius: 16px; background: var(--paper); }
.install-feedback p { color: var(--ink); }
.installed-banner > svg { color: var(--theme-accent-text, var(--accent-strong)); }
.shortcut-permission-help { border: 1px dashed var(--accent); border-radius: 16px; }
details.shortcut-permission-help summary { cursor: pointer; }
@media (max-width: 640px) {
  .guide-card { border-radius: 16px; }
}
</style>
<style scoped src="./installPageDesktop.css"></style>
<style scoped src="./installPageMobile.css"></style>
