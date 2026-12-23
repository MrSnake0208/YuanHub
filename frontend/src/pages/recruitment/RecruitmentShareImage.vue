<template>
  <div class="share-mask" v-on="backdropClose">
    <section ref="panel" class="share-panel" tabindex="-1" role="dialog" aria-modal="true" aria-labelledby="share-title">
      <header class="share-head">
        <div>
          <h2 id="share-title">分享图片</h2>
          <p>{{ title }}<span v-if="snapshot"> · {{ archive ? report.all.golds : snapshot.rows.length }} 条绝密记录</span></p>
        </div>
        <button type="button" ref="closeButton" class="share-close touch-target" aria-label="关闭" @click="close"><X :size="20" aria-hidden="true" /></button>
      </header>

      <div class="share-options">
        <div v-if="!archive" class="record-view-switch" role="group" aria-label="图片样式">
          <button type="button" :class="{ 'is-selected': view === 'progress' }" :aria-pressed="view === 'progress'" @click="changeView('progress')">进度条</button>
          <button type="button" :class="{ 'is-selected': view === 'agents' }" :aria-pressed="view === 'agents'" @click="changeView('agents')">密探</button>
        </div>
        <div v-else-if="showYears" class="record-view-switch share-years" role="group" aria-label="分享范围">
          <button v-for="item in ['', ...snapshot.years]" :key="item" type="button" :class="{ 'is-selected': year === item }"
            :aria-pressed="year === item" @click="changeYear(item)">{{ item || '全部' }}</button>
        </div>
        <span v-if="phase === 'done'" class="share-meta">1 张长图 · {{ imageWidth }} 宽 PNG</span>
      </div>
      <div :key="phase" class="share-body">
        <div v-if="phase === 'reading' || phase === 'generating'" class="share-status" role="status">
          <strong>{{ phase === 'reading' ? '读取记录…' : '正在生成图片…' }}</strong>
          <span class="share-rail" aria-hidden="true"><b :style="{ width: phase === 'reading' ? '25%' : '70%' }"></b></span>
          <p v-if="snapshot">已读完{{ archive ? '全部' : '本池' }}记录，图片明细只展示绝密密探。</p>
          <button type="button" class="btn ghost share-inline-btn" @click="close">取消</button>
        </div>
        <div v-else-if="phase === 'error'" class="share-status is-error" role="alert">
          <strong>{{ snapshot ? '图片没生成出来' : '记录没读完整' }}</strong>
          <p>{{ failure }}</p>
          <button v-if="!tooLong" type="button" class="btn primary share-inline-btn" @click="generate">重试</button>
        </div>
        <figure v-else class="share-preview">
          <img :src="previewUrl" :alt="title + '招募记录分享图'" @error="previewFailed" />
        </figure>
      </div>

      <footer v-if="!archive || phase === 'done'" class="share-foot">
        <template v-if="phase === 'done'">
          <p class="share-tip mobile-only">{{ shareFile ? '也可以长按图片保存到相册' : '长按图片保存到相册' }}</p>
          <div class="share-actions">
            <button v-if="shareFile" type="button" class="btn primary mobile-only" @click="share"><Share :size="16" aria-hidden="true" />分享 / 存图</button>
            <button type="button" class="btn mobile-only" :class="shareFile ? 'ghost' : 'primary'" @click="download"><Download :size="16" aria-hidden="true" />下载 PNG</button>
            <button type="button" class="btn primary desktop-only" @click="download"><Download :size="16" aria-hidden="true" />下载 PNG</button>
          </div>
        </template>
        <button v-if="!archive" type="button" class="share-fallback" @click="emit('screenshot')">需要手动截图？改用截图模式</button>
      </footer>
    </section>
  </div>
  <div v-if="phase === 'generating'" class="share-render" aria-hidden="true" inert>
    <RecruitmentShareImageSheet v-if="archive" ref="sheet" :key="year" :report="report" view="progress" :generated-at="snapshot.generatedAt" />
    <RecruitmentShareImageSheet v-else ref="sheet" :key="view" v-bind="snapshot" :view="view" :columns="columns" />
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { renderShareImage, useShareImage } from '@/utils/shareImage.js'
import { Download, Share, X } from '@lucide/vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import RecruitmentShareImageSheet from './RecruitmentShareImageSheet.vue'
import { checkShareSize, renderRecruitmentShare } from './recruitmentShareImage.js'
import { archiveTooLong, checkArchiveSize, recruitmentArchiveSnapshot, recruitmentShareRange } from './recruitmentShareAll.js'

const props = defineProps({
  poolName: String, initialView: String, readSnapshot: Function,
  archive: Object, catalog: Array, agents: Array, readRecords: Function,
})
const emit = defineEmits(['close', 'screenshot', 'refresh'])
const panel = ref(null), closeButton = ref(null), sheet = ref(null)
const snapshot = shallowRef(null), view = ref(props.initialView), columns = ref(5)
const year = ref(''), tooLong = ref(false)
const showYears = computed(() => snapshot.value?.years.length > 1)
const report = computed(() => props.archive && snapshot.value ? recruitmentShareRange(snapshot.value, year.value) : null)
const title = computed(() => props.archive ? report.value?.title || '全部卡池' : props.poolName)
const phase = ref('reading'), failure = ref(''), imageWidth = ref(0)
const { previewUrl, shareFile, preview, releaseImage, share, download } = useShareImage(filename)
const close = () => emit('close')
const backdropClose = useBackdropClose(close)
useBodyScrollLock(() => !!props.archive)
useModalFocus(() => true, panel, {
  initialFocus: () => closeButton.value, onEscape: close, preventScroll: true, preventRestoreScroll: true,
})

let operation
function release() {
  operation?.abort()
  releaseImage()
}
function changeView(next) {
  if (view.value === next) return
  view.value = next
  if (phase.value !== 'reading') generate()
}
function changeYear(next) {
  if (year.value === next) return
  year.value = next
  generate()
}
async function generate() {
  release()
  operation = new AbortController()
  const { signal } = operation
  phase.value = 'reading'
  tooLong.value = false
  try {
    if (!snapshot.value) {
      const saved = props.archive ? await props.readRecords(null, signal) : await props.readSnapshot(signal)
      if (signal.aborted) return
      snapshot.value = props.archive ? recruitmentArchiveSnapshot(props.archive, props.catalog, props.agents, saved) : saved
    }
    if (props.archive) checkArchiveSize(report.value.pools)
    else checkShareSize(view.value, snapshot.value.rows.length)
    columns.value = 5
    phase.value = 'generating'
    await nextTick()
    if (signal.aborted) return
    const { blob, width } = props.archive
      ? await renderShareImage(sheet.value.$el, signal, { layoutWidth: 432, tooLong: archiveTooLong, fit() {} })
      : await renderRecruitmentShare(sheet.value.$el, view.value, columns, signal)
    if (signal.aborted) return
    imageWidth.value = width
    preview(blob)
    phase.value = 'done'
  } catch (error) {
    if (signal.aborted) return
    if (props.archive && error?.code === 'ARCHIVE_CHANGED') {
      close()
      emit('refresh')
      return
    }
    tooLong.value = !!props.archive && error?.message === archiveTooLong
    if (tooLong.value) {
      failure.value = !year.value && showYears.value ? archiveTooLong + '，选一个年份导出吧。' : archiveTooLong
    } else {
      const fallback = props.archive ? '请检查网络或释放设备内存后重试。' : '请检查网络或释放设备内存后重试，也可以改用手动截图。'
      failure.value = error?.name === 'Error' && error.message ? error.message : fallback
    }
    phase.value = 'error'
  }
}
function previewFailed() {
  if (phase.value !== 'done') return
  release()
  failure.value = props.archive ? '图片无法预览，请重试。' : '图片无法预览，请重试或改用手动截图。'
  phase.value = 'error'
}
function filename() {
  const scope = props.archive ? (year.value ? year.value + '年-' : '全部卡池-') : ''
  return 'YuanHub-招募记录-' + scope + snapshot.value.generatedAt + '.png'
}
onMounted(generate)
onBeforeUnmount(release)
</script>

<style scoped>
.record-view-switch { display: inline-flex; padding: 3px; border-radius: 999px; background: var(--cream); border: 1px solid var(--line); }
.record-view-switch button { min-height: 30px; padding: 0 12px; border: 0; border-radius: 999px; background: transparent; color: var(--ink); font: 700 12.5px var(--font-b); cursor: pointer; }
.record-view-switch button.is-selected { background: var(--tea); color: var(--on-strong); }
.share-years { min-width: 0; overflow-x: auto; white-space: nowrap; }
.share-years button { flex: none; }
.share-panel .share-years button:focus-visible { outline-offset: -2px; }
.share-years + .share-meta { flex: none; }

.share-render { position: fixed; top: 0; left: -10000px; width: max-content; pointer-events: none; }
.share-preview img { display: block; width: 100%; height: auto; -webkit-touch-callout: default; }
.share-head > div { min-width: 0; overflow-wrap: anywhere; }
.share-close { flex: none; }
.share-panel button:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.share-mask { position: fixed; inset: 0; z-index: var(--z-overlay-raised); display: grid; place-items: center; grid-template-columns: minmax(0, 1fr); padding: 24px; background: var(--theme-overlay, rgba(40, 30, 20, .42)); }
.share-panel { --ink-55: var(--theme-muted, #695b4b); display: flex; flex-direction: column; width: min(640px, 100%); max-height: min(880px, calc(100vh - 48px)); max-height: min(880px, calc(100dvh - 48px)); overflow: hidden; border-radius: 18px; background: var(--surface); color: var(--ink); }
.share-head, .share-options, .share-foot { flex: none; }
.share-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; padding: 18px 20px 10px; }
.share-head h2 { margin: 0; font: 900 20px/1.3 var(--font-s); }
.share-head p { margin: 2px 0 0; font-size: 12.5px; color: var(--ink-55, #695b4b); }
.share-close { position: relative; display: grid; width: 36px; height: 36px; place-items: center; border: 0; border-radius: 10px; background: transparent; color: var(--ink); cursor: pointer; }
.share-options { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 0 20px 10px; }
.share-meta { font: 500 12px var(--font-d); color: var(--ink-55, #695b4b); }
.share-body { flex: 1 1 auto; min-height: 0; overflow: auto; padding: 0 20px; overscroll-behavior: contain; }
.share-preview { margin: 0 auto; width: 100%; max-width: 542px; border: 1px solid var(--line); }
.share-status { display: grid; justify-items: center; gap: 10px; min-height: 240px; align-content: center; padding: 40px 12px; text-align: center; }
.share-status strong { font: 800 15px var(--font-b); }
.share-status p { max-width: 26em; margin: 0; font-size: 12.5px; color: var(--ink-55, #695b4b); }
.share-status.is-error strong { color: var(--theme-danger-text, var(--rouge)); }
.share-rail { display: block; width: min(260px, 80%); height: 4px; border-radius: 2px; background: var(--cream); overflow: hidden; }
.share-rail b { display: block; height: 100%; background: var(--accent); }
.share-inline-btn { flex: none; min-width: 96px; padding: 9px 18px; }
.share-foot { display: grid; gap: 8px; padding: 12px 20px 16px; border-top: 1px solid var(--line); }
.share-tip { margin: 0; font-size: 12px; text-align: center; color: var(--ink-55, #695b4b); }
.share-actions { display: flex; gap: 10px; }
.share-actions .btn { padding: 11px 16px; }
.share-fallback { justify-self: center; padding: 4px 8px; border: 0; background: none; color: var(--ink-55, #695b4b); font: 500 12px var(--font-b); text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
.mobile-only { display: none; }

@media (max-width: 767px) {
  .mobile-only { display: revert; }
  .share-actions .mobile-only { display: flex; }
  .desktop-only { display: none; }
  /* 底部抽屉：上方露出卡池编辑器标题，保留层级。 */
  .share-mask { padding: 0; place-items: end stretch; }
  .share-panel { width: 100%; height: calc(100vh - 64px); height: calc(100dvh - 64px); max-height: none; border-radius: 18px 18px 0 0; }
  .share-head { padding: 14px 16px 8px; }
  .share-options { padding-inline: 16px; }
  .share-body { padding: 0 16px; }
  .share-foot { padding: 10px 16px; padding-bottom: max(12px, env(safe-area-inset-bottom)); }
  .share-actions .btn { flex: 1; }
  .share-close:hover, .share-close:active, .share-close:focus:not(:focus-visible) { background: transparent; }
}
@media (max-height: 480px) {
  .share-panel { overflow-y: auto; overscroll-behavior: contain; }
  .share-body { flex: none; }
}
</style>
