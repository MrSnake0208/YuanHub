<template>
  <section id="battle-preview" class="battle-export" aria-label="生成的图片" :aria-busy="busy">
    <!-- 不做实时预览：弹窗直接展示生成好的 PNG，所见即保存的文件；保存操作固定在底栏。 -->
    <div class="battle-export-scroll">
      <div v-if="!images.length" class="battle-export-empty">
        <LoaderCircle v-if="busy" class="battle-export-spin" :size="28" aria-hidden="true" />
        <ImageOff v-else :size="28" aria-hidden="true" />
        <p>{{ busy ? '正在生成图片…' : error ? '图片未生成' : '已取消生成' }}</p>
      </div>
      <figure v-for="(image, index) in images" :key="image.url" class="battle-image-result">
        <figcaption v-if="images.length > 1 || busy"><span>{{ image.label }}</span><a :href="image.url" :download="image.filename">保存第 {{ index + 1 }} 张</a></figcaption>
        <button class="battle-image-preview" type="button" aria-haspopup="dialog" :aria-label="`放大查看：${image.label}`" @click="openPreview(index, $event.currentTarget)">
          <img :src="image.url" :alt="image.label" :style="{ '--image-ratio': image.ratio }" />
        </button>
      </figure>
    </div>
    <footer class="battle-export-footer">
      <p v-if="error" role="alert" class="battle-error">{{ error }}</p>
      <p v-else-if="busy" class="battle-hint" role="status">正在生成第 {{ images.length + 1 }} 张…</p>
      <p v-else-if="images.length" class="battle-hint" role="status">PNG · {{ images[0].width }}px，共 {{ images.length }} 张。点击图片放大查看，手机也可长按保存。</p>
      <p v-else class="battle-hint">点击生成图片后在此保存。</p>
      <div v-if="kind === 'actions'" class="battle-export-option" role="group" aria-label="操作图样式">
        <span>样式</span>
        <div class="battle-export-variant">
          <button v-for="option in VARIANTS" :key="option.value" type="button" :aria-pressed="variant === option.value" :title="option.hint" @click="variant = option.value">{{ option.label }}</button>
        </div>
      </div>
      <div v-if="kind === 'actions' && hasRemarks" class="battle-export-option" role="group" aria-label="回合备注位置">
        <span>回合备注</span>
        <div class="battle-export-variant">
          <button v-for="option in REMARK_POSITIONS" :key="option.value" type="button" :aria-pressed="remarkPosition === option.value" :title="option.hint" @click="remarkPosition = option.value">{{ option.label }}</button>
        </div>
      </div>
      <div class="battle-export-actions">
        <button v-if="busy" type="button" @click="reset">取消生成</button>
        <a v-if="images.length === 1 && !busy" class="battle-primary battle-export-save" :href="images[0].url" :download="images[0].filename"><Download :size="17" aria-hidden="true" />保存图片</a>
        <button v-else-if="images.length > 1 && !busy" class="battle-primary battle-export-save" type="button" @click="saveAll"><Download :size="17" aria-hidden="true" />保存全部 {{ images.length }} 张</button>
        <button v-else class="battle-primary battle-export-save" type="button" :disabled="busy" @click="generate"><Download :size="17" aria-hidden="true" />{{ busy ? '正在生成…' : error ? '重新生成' : '生成图片' }}</button>
      </div>
    </footer>
    <!-- 导出弹窗已经锁定页面滚动，由它统一恢复。 -->
    <ImageLightbox v-model:index="previewIndex" :images="previewImages" :lock-scroll="false" />
    <Teleport to="body"><div v-if="sheetData" class="battle-image-staging" aria-hidden="true" inert><BattleImageSheet ref="sheet" v-bind="sheetData" /></div></Teleport>
  </section>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { Download, ImageOff, LoaderCircle } from '@lucide/vue'
import ImageLightbox from '../ImageLightbox.vue'
import BattleImageSheet from './BattleImageSheet.vue'
import { battleFileName, battleImageError, battleImageGeometry, buildBattleImageModel } from '../../utils/battleImages.js'
import { renderBattleImage } from '../../utils/battleImageCapture.js'
import { preloadBattlePortraits } from '../../utils/battleImagePortraits.js'
const props = defineProps({ draft: { type: Object, required: true }, kind: { type: String, required: true }, catalog: { type: Array, default: () => [] } })
const emit = defineEmits(['busy'])
// 完整款：卡头与配队图一致；简化款：卡头只写名字，图更矮。切换后已生成的图片按新样式重新生成。
const VARIANTS = [{ value: 'full', label: '完整款', hint: '卡头与配队图一致：立绘与名字' }, { value: 'simple', label: '简化款', hint: '卡头只显示密探名字' }]
const REMARK_POSITIONS = [{ value: 'below', label: '备注在下', hint: '在所属动作行下方显示备注' }, { value: 'right', label: '备注在右', hint: '表格右侧单独一列显示备注' }]
const EXPORT_PREFS_KEY = 'yuanhub:battle-image-export-prefs'
const variant = ref('full')
const remarkPosition = ref('below')
try {
  const saved = JSON.parse(localStorage.getItem(EXPORT_PREFS_KEY))
  if (VARIANTS.some(option => option.value === saved?.variant)) variant.value = saved.variant
  if (REMARK_POSITIONS.some(option => option.value === saved?.remarkPosition)) remarkPosition.value = saved.remarkPosition
} catch { /* 沿用默认排版。 */ }
const hasRemarks = computed(() => props.draft.rounds.some(row => row.label?.trim() || row.remark.trim()))
const busy = ref(false), error = ref(''), images = shallowRef([]), sheetData = shallowRef(null), sheet = ref(null)
const previewIndex = ref(-1)
const previewImages = computed(() => images.value.map(image => ({ src: image.url, alt: image.label, caption: image.label })))

function openPreview(index, trigger) {
  trigger.focus({ preventScroll: true })
  previewIndex.value = index
}

watch(busy, value => emit('busy', value), { flush: 'sync' })
let generation = 0
let releasePortraits
function reset() {
  generation++
  releasePortraits?.()
  releasePortraits = null
  previewIndex.value = -1
  images.value.forEach(image => URL.revokeObjectURL(image.url))
  images.value = []; sheetData.value = null; busy.value = false; error.value = ''
}
watch([() => props.draft, () => props.kind], reset, { deep: true, flush: 'sync' })
watch([variant, remarkPosition], ([variant, remarkPosition]) => {
  try { localStorage.setItem(EXPORT_PREFS_KEY, JSON.stringify({ variant, remarkPosition })) }
  catch { /* 保留本次选择。 */ }
  if (busy.value || images.value.length || error.value) { reset(); generate() }
})
onBeforeUnmount(reset)

async function generate() {
  if (busy.value) return
  reset()
  error.value = battleImageError(props.draft, props.kind)
  if (error.value) return
  const seq = generation, kind = props.kind
  const imageVariant = variant.value, imageRemarkPosition = remarkPosition.value
  const model = buildBattleImageModel(props.draft, props.catalog, kind)
  const title = props.draft.title
  // 只裁掉末尾整组无内容的回合，拆开的回合保留全部行。
  const lastUsed = model.rows.findLast(row => row.slots.some(entries => entries.length) || row.label || row.remark.trim())
  const actionRows = lastUsed ? model.rows.filter(row => row.round <= lastUsed.round) : []
  // 操作图默认一张出完全部回合；只有超出单张像素上限时才对半拆分。
  const queue = kind === 'team' ? [[]] : [actionRows]
  const portraitUrls = new Map()
  let cleanupPortraits
  try {
    busy.value = true
    if (seq !== generation) return
    if (kind !== 'actions' || imageVariant !== 'simple') {
      const controller = new AbortController()
      cleanupPortraits = () => {
        controller.abort()
        for (const url of portraitUrls.values()) URL.revokeObjectURL(url)
        portraitUrls.clear()
      }
      releasePortraits = cleanupPortraits
      await preloadBattlePortraits(model.operators, props.catalog, portraitUrls, controller.signal)
    }
    while (queue.length && seq === generation) {
      const rows = queue.shift()
      sheetData.value = { model, kind, rows, variant: imageVariant, remarkPosition: imageRemarkPosition, partial: kind === 'actions' && rows.length !== actionRows.length, portraitUrls }
      await nextTick()
      if (seq !== generation) return
      let blob
      try { blob = await renderBattleImage(sheet.value.sheet) }
      catch (reason) {
        if (seq !== generation) return
        if (reason.code === 'IMAGE_TOO_TALL' && kind === 'actions') {
          const first = rows[0].round, last = rows.at(-1).round
          if (first < last) {
            const middle = rows.findIndex(row => row.round > Math.floor((first + last) / 2))
            queue.unshift(rows.slice(0, middle), rows.slice(middle))
            continue
          }
          if (rows.length > 1) throw new Error(`第 ${first} 回合内容过长，请减少该回合的动作或备注后重试。`)
        }
        throw reason
      }
      if (seq !== generation) return
      const { width: sheetWidth, scale } = battleImageGeometry(sheet.value.sheet)
      const width = Math.floor(sheetWidth * scale), ratio = sheetWidth / sheet.value.sheet.offsetHeight
      const label = kind === 'team' ? '上阵密探' : `操作记录 · 第${rows[0].round}—${rows.at(-1).round}回合`
      images.value = [...images.value, { url: URL.createObjectURL(blob), label, filename: battleFileName(title, label, 'png'), width, ratio }]
    }
  } catch (reason) {
    if (seq === generation) error.value = (reason.message || '图片生成失败，请重试。') + (images.value.length ? ' 已生成的图片仍可保存。' : '')
  } finally {
    cleanupPortraits?.()
    if (seq === generation) {
      releasePortraits = null
      sheetData.value = null
      busy.value = false
    }
  }
}
// 多张操作图依次触发下载；间隔避免浏览器合并或丢弃连续下载。
async function saveAll() {
  for (const [index, image] of images.value.entries()) {
    if (index) await new Promise(resolve => setTimeout(resolve, 300))
    const link = document.createElement('a')
    link.href = image.url; link.download = image.filename
    document.body.append(link); link.click(); link.remove()
  }
}
defineExpose({ generate })
</script>

<style scoped>
.battle-image-staging { position: fixed; top: 0; left: -100000px; pointer-events: none; }
.battle-export { display: flex; flex-direction: column; flex: 1; min-width: 0; min-height: 0; }
.battle-export-scroll { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; padding: 20px; background: var(--cream); container-type: size; }
.battle-export-empty { display: grid; place-items: center; align-content: center; gap: 10px; min-height: 100%; color: var(--ink-60); font-size: 14px; }
.battle-export-empty p { margin: 0; }
.battle-export-spin { animation: battle-export-spin 1s linear infinite; }
@keyframes battle-export-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .battle-export-spin { animation: none; } }
.battle-image-result { margin: 0 auto 16px; max-width: 1080px; }
.battle-image-result:last-child { margin-bottom: 0; }
.battle-image-result figcaption { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 8px; font-size: 12px; color: var(--ink-60); }
.battle-image-result figcaption a { color: var(--theme-accent-text, var(--tea)); text-underline-offset: 4px; }
.battle-image-result .battle-image-preview { display: block; width: 100%; padding: 0; border: 0; background: none; cursor: zoom-in; }
/* 预览按可视高度完整显示，不低于最小宽度，长图可滚动；只影响预览，不影响导出文件。 */
.battle-image-result img { display: block; width: min(100%, max(520px, calc(100cqh * var(--image-ratio)))); max-width: 100%; height: auto; margin-inline: auto; box-shadow: 0 2px 8px rgba(73,59,44,.08); }
.battle-export-footer { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 12px 20px; border-top: 1px solid var(--line); background: var(--surface); }
.battle-export-footer > p { flex: 1; min-width: 0; margin: 0; }
.battle-export-actions { display: flex; flex-shrink: 0; gap: 10px; }
.battle-export-option { display: grid; gap: 3px; flex-shrink: 0; }
.battle-export-option > span { color: var(--ink-60); font-size: 12px; line-height: 1.2; }
.battle-export-variant { display: inline-flex; flex-shrink: 0; border: 1px solid var(--battle-border); border-radius: 6px; overflow: hidden; }
.battle-tool .battle-export-variant > button { border: 0; border-radius: 0; padding: 8px 12px; }
.battle-tool .battle-export-variant > button + button { border-left: 1px solid var(--battle-border); }
.battle-tool .battle-export-variant > button[aria-pressed=true] { background: var(--battle-selection); color: var(--battle-accent); font-weight: 600; }
.battle-export-save { display: inline-flex; align-items: center; justify-content: center; gap: 6px; min-width: 132px; min-height: 40px; padding: 9px 16px; border-radius: 6px; font-size: 14px; text-decoration: none; }
@media (max-width: 767px) {
  .battle-export-scroll { padding: 12px; }
  .battle-export-footer { flex-wrap: wrap; padding: 10px 16px max(10px, env(safe-area-inset-bottom)); }
  .battle-export-footer > p { flex-basis: 100%; }
  .battle-export-actions { flex: 1; }
  .battle-export-save { flex: 1; min-height: var(--control-h-lg); }
}
</style>
