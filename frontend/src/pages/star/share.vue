<template>
  <div class="page-star-share">
    <IslandSidebar />
    <main id="main-content" class="star-main share-main">
      <header class="page-header page-header--mobile-context page-header--keep-description"><div class="wrap">
        <router-link class="page-header-back" to="/star">← 星石背包</router-link>
        <h1 class="page-header-title">星石背包分享</h1>
        <p class="page-header-description">只读查看分享者云端已保存的当前背包，无需登录。</p>
        <p v-if="share" class="page-header-context">{{ share.game }} · 只读分享</p>
      </div></header>
      <section class="share-content"><div class="wrap">
        <form v-if="status === 'input'" class="share-entry" @submit.prevent="submit">
          <span class="section-kicker">公开查看</span><h2>输入星石分享码</h2>
          <p>可粘贴分享码或本站分享链接。如果页面已重新加载，请重新打开原链接。</p>
          <label for="star-share-token">星石分享码或分享链接</label>
          <div class="share-entry-row"><input id="star-share-token" v-model="input" autocomplete="off" :aria-invalid="!!inputError" :aria-describedby="inputError ? 'star-share-input-error' : undefined" placeholder="粘贴分享码或链接" /><button type="submit">查看星石背包</button></div>
          <p v-if="inputError" id="star-share-input-error" class="entry-error" role="alert">{{ inputError }}</p>
        </form>
        <div v-else-if="status === 'loading'" class="share-state" role="status" aria-live="polite"><h2>正在打开星石背包</h2><p>正在读取云端公开数据…</p></div>
        <div v-else-if="status === 'not-found'" class="share-state" role="alert">
          <h2>这条分享暂时无法查看。</h2>
          <div class="state-actions">
            <button type="button" @click="load">重试</button>
            <button type="button" @click="reset">重新输入</button>
          </div>
        </div>
        <div v-else-if="status === 'error'" class="share-state" role="alert">
          <h2>暂时无法加载</h2>
          <p>{{ loadError }}</p>
          <div class="state-actions">
            <button type="button" @click="load">重试</button>
            <button type="button" @click="reset">重新输入</button>
          </div>
        </div>
        <template v-else>
          <div class="share-toolbar"><p>云端状态保存于 <time :datetime="share.updated_at || undefined">{{ formatDate(share.updated_at) }}</time></p><div class="share-actions">
            <button type="button" :disabled="refreshing" @click="load">{{ refreshing ? '刷新中…' : '刷新数据' }}</button>
            <button type="button" @click="reset">重新输入</button>
          </div></div>
          <p v-if="refreshing" class="share-empty-note" role="status">正在读取最新云端背包…</p>
          <div v-if="share.has_state === false" class="share-state"><h2>暂无已保存的云端星石背包</h2><p>分享已开启，等待分享者保存云端数据。</p></div>
          <template v-else-if="share.has_state === true">
            <p v-if="!share.inventory.length" class="share-empty-note">背包已保存，暂无可展示的星石。</p>
            <StarSharedBag :share="share" />
          </template>
          <p v-else class="share-empty-note" role="alert">暂时查不到背包状态，请刷新。</p>
        </template>
      </div></section>
      <SiteFooter><template #big>星石背包<br /><span>只读分享</span></template><template #fine><b>YuanHub</b> · 数据仅供参考，请以游戏内实际背包为准</template></SiteFooter>
    </main>
  </div>
</template>
<script setup>
import '@/styles/page-header.css'
import { ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import IslandSidebar from '../../components/IslandSidebar.vue'
import SiteFooter from '../../components/SiteFooter.vue'
import StarSharedBag from '../../components/star/StarSharedBag.vue'
import { viewStarShare } from '../../api/shareView.js'
import { parseShareLink } from '../../utils/shareLink.js'
import { useShareEntry } from '../../composables/useShareEntry.js'
import { useShareViewer } from '../../composables/useShareViewer.js'

const { token, invalid, submit: open, reset } = useShareEntry('star', useRouter())
const input = ref(''), inputError = ref('')
const { status, share, load, refreshing, loadError } = useShareViewer('star', () => token.value, async (code, signal) => {
  const data = await viewStarShare(code, signal)
  if (data?.has_state === true && !Array.isArray(data.inventory)) throw new Error()
  return data
})
watch(invalid, value => { inputError.value = value ? '请输入本站分享码或链接。' : '' }, { immediate: true })
function submit() {
  const target = parseShareLink(input.value, 'star')
  if (!target) { inputError.value = '请输入本站分享码或链接。'; return }
  inputError.value = ''
  input.value = ''
  open(target)
}
function formatDate(value) {
  if (!value) return '未知'
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? '—' : new Intl.DateTimeFormat('zh-CN', { dateStyle: 'medium', timeStyle: 'short' }).format(date)
}
</script>
<style scoped>
.share-main { padding-bottom: 0 }.share-content { padding-top: 12px; padding-bottom: 24px }
.share-entry,.share-state { border: 1px solid var(--line); border-radius: 20px; background: var(--surface); padding: 28px; color: var(--ink) }
.share-state { text-align: center }
.share-entry h2,.share-state h2 { font: 900 24px var(--font-s) }.share-entry p,.share-state p { margin-top: 8px; color: var(--ink-60); font-size: 13px; line-height: 1.8 }
.section-kicker { display: block; margin-bottom: 8px; color: var(--theme-accent-text, var(--accent-strong)); font-size: 12px; font-weight: 800 }
.share-entry label { display: block; margin-top: 24px; color: var(--ink-60); font-size: 12px; font-weight: 800 }
.share-entry-row { display: flex; flex-wrap: wrap; gap: 10px; margin-top: 8px }
.share-entry input { flex: 1 1 440px; min-width: 0; min-height: 46px; padding: 10px 12px; color: var(--ink); font: 16px var(--font-b) }
button { min-height: var(--control-h); border: 1px solid var(--tea); border-radius: 999px; padding: 7px 16px; background: var(--tea); color: var(--on-strong); font: 700 13px var(--font-b); cursor: pointer }
button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px }
button:disabled { opacity: .6; cursor: wait }
.state-actions { display: flex; justify-content: center; flex-wrap: wrap; gap: 10px; margin-top: 16px }
.share-toolbar { display: grid; grid-template-columns: minmax(0,1fr) auto; align-items: center; gap: 10px; padding-bottom: 14px; margin-bottom: 16px; border-bottom: 1px solid var(--line) }
.share-actions { display: flex; gap: 8px; flex-wrap: wrap }
.share-actions button:last-child { background: var(--surface); color: var(--ink) }
@media(max-width:640px) { .share-toolbar { grid-template-columns: minmax(0,1fr) } }
.share-toolbar p,.share-empty-note { color: var(--ink-60); font-size: 13px; line-height: 1.7; overflow-wrap: anywhere }.share-empty-note { margin-bottom: 12px }
.share-entry .entry-error { color: var(--theme-danger-text, var(--rouge)) }
@media(max-width:640px) { .share-entry,.share-state { padding: 20px 16px }.share-entry-row { display: grid; grid-template-columns: minmax(0,1fr) }.share-content { padding-bottom: calc(16px + env(safe-area-inset-bottom)) } }
</style>
<style scoped src="./starBagHost.css"></style>
