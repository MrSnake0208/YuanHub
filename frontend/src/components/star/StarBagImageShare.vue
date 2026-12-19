<template>
  <section class="box-image-share" aria-labelledby="star-image-heading" :aria-busy="loading || busy">
    <h3 id="star-image-heading">生成星石背包图片</h3>
    <p v-if="loading" role="status">正在读取当前背包…</p>
    <p v-if="sourceError" role="alert">{{ sourceError }} <button type="button" class="btn ghost" @click="load">重试</button></p>
    <template v-if="source">
      <div class="image-filters">
        <div class="image-filter">
          <span>导出范围</span>
          <SoftSelect v-model="scope" :options="scopeOptions" :disabled="busy" aria-label="导出范围" />
        </div>
        <div class="image-filter">
          <span>视图</span>
          <SoftSelect v-model="view" :options="viewOptions" :disabled="busy" aria-label="视图" />
        </div>
        <div class="image-filter">
          <span>排序</span>
          <SoftSelect :model-value="grouped ? 'name' : sort" :options="STAR_SHARE_SORTS" :disabled="busy || grouped"
            :title="grouped ? '分组视图固定使用名称排序' : undefined" aria-label="排序" @update:model-value="sort = $event" />
        </div>
      </div>
      <p v-if="!entries.length" role="status">当前范围没有星石。</p>
      <p v-else>{{ display === 'table' ? '表格版式' : '图片版式' }} · 共 {{ entries.length }} 颗 · {{ pages.length }} 张分段图（9:16）</p>
      <div class="image-actions">
        <button type="button" class="btn primary" :disabled="busy || !entries.length" @click="generate(false)">生成分段图</button>
        <button type="button" class="btn ghost" :disabled="busy || !entries.length" @click="generate(true)">生成完整长图</button>
      </div>
    </template>
    <p v-if="feedback" role="status" aria-live="polite">{{ feedback }}</p>
    <p v-if="error" class="image-error" role="alert">{{ error }}</p>
    <template v-if="images.length">
      <div class="image-preview-toolbar">
        <div v-if="images.length > 1" class="image-pager" role="group" aria-label="分段图页码">
          <button type="button" class="btn ghost image-page-step" aria-label="上一张" :disabled="preview === 0" @click="preview--">
            <ChevronLeft :size="17" aria-hidden="true" />
          </button>
          <SoftSelect :model-value="preview" :options="pageOptions" :aria-label="'预览第 ' + (preview + 1) + ' 张，共 ' + images.length + ' 张'"
            @update:model-value="preview = Number($event)" />
          <button type="button" class="btn ghost image-page-step" aria-label="下一张" :disabled="preview === images.length - 1" @click="preview++">
            <ChevronRight :size="17" aria-hidden="true" />
          </button>
        </div>
        <a class="btn primary image-download" :href="images[preview].url" :download="images[preview].filename">保存第 {{ preview + 1 }} 张</a>
      </div>
      <img class="image-preview" :src="images[preview].url" :alt="'星石背包图片第 ' + (preview + 1) + ' 张'" />
    </template>
    <Teleport to="body">
      <div v-if="sheet" class="image-staging" aria-hidden="true" inert>
        <article ref="sheetElement" class="image-sheet" :class="{ 'is-segmented': sheet.segmented }" :style="sheetStyle">
          <header class="image-sheet-header">
            <div><h2>星石背包</h2><span class="image-brand">YuanHub</span></div>
            <div class="image-pagination"><b>{{ sheet.index }} / {{ sheet.total }}</b><span>本页 {{ sheet.count }} 颗</span></div>
          </header>
          <table v-if="sheet.rows" class="image-table">
            <thead><tr><th>星石</th><th>大类</th><th>品质</th><th>{{ sheet.grouped ? '数量' : '当前等级' }}</th></tr></thead>
            <tbody>
              <tr v-for="row in sheet.rows" :key="row.key">
                <th scope="row">{{ row.name }}</th>
                <td>{{ row.kind === 'main' ? '主星' : '辅星' }}</td>
                <td>
                  <span v-if="!sheet.grouped">{{ STAR_QUALITY_LABELS[row.quality] || '—' }}</span>
                  <span v-else class="image-table-qualities">
                    <span v-for="{ quality, count } in row.qualities" :key="quality">{{ STAR_QUALITY_LABELS[quality] }} ×{{ count }}</span>
                  </span>
                </td>
                <td>{{ sheet.grouped ? row.count + ' 颗' : 'Lv.' + row.level }}</td>
              </tr>
            </tbody>
          </table>
          <div v-else class="image-sections" :class="{ 'is-grouped': sheet.grouped }">
            <section v-for="section in sheet.sections" :key="section.key">
              <h3 v-if="section.title" :style="{ '--image-leading-rule': dividerInset(section.rows[0]) }">
                {{ section.title }} <span v-if="sheet.grouped">×{{ section.count }}</span>
              </h3>
              <ul>
                <li v-for="stone in section.rows" :key="stone.key">
                  <div class="image-disc">
                    <img v-if="starDiscPath(stone.kind, stone.quality)" :src="starDiscPath(stone.kind, stone.quality)" alt=""
                      :width="STAR_IMAGE_GEOMETRY.disc" :height="STAR_IMAGE_GEOMETRY.disc" />
                    <b>Lv.{{ stone.level }}</b>
                  </div>
                  <span v-if="!sheet.grouped" class="image-stone-name">{{ stone.name }}</span>
                </li>
              </ul>
            </section>
          </div>
        </article>
      </div>
    </Teleport>
  </section>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { ChevronLeft, ChevronRight } from '@lucide/vue'
import SoftSelect from '../ui/SoftSelect.vue'
import { starDiscLeftInset, starDiscPath, STAR_QUALITY_LABELS } from '../../data/starDiscs.js'
import { STAR_SHARE_SORTS } from '../../domain/starShare.js'
import { STAR_IMAGE_GEOMETRY, starBagImagePages } from '../../domain/starBagImage.js'
import { BOX_IMAGE_LAYOUT_WIDTH, renderShareImage } from '../../utils/operatorBoxImage.js'

const props = defineProps({ readInventory: { type: Function, required: true } })
const sheetStyle = {
  width: BOX_IMAGE_LAYOUT_WIDTH + 'px',
  ...Object.fromEntries(Object.entries(STAR_IMAGE_GEOMETRY).map(([name, value]) =>
    ['--image-' + name, name === 'columns' ? value : value + 'px'])),
}
const { columns, columnGap, inlinePadding, disc } = STAR_IMAGE_GEOMETRY
const columnWidth = (BOX_IMAGE_LAYOUT_WIDTH - 2 * inlinePadding - (columns - 1) * columnGap) / columns
const discWidth = Math.min(columnWidth, disc)

function dividerInset(stone) {
  return ((columnWidth - discWidth) / 2 + discWidth * starDiscLeftInset(stone)) + 'px'
}

const qualityValues = Object.fromEntries(Object.entries(STAR_QUALITY_LABELS).map(([value, label]) => [label, value]))
const source = shallowRef(null), scope = ref('all'), loading = ref(false), busy = ref(false)
const view = ref('detail'), sort = ref('catalog')
const viewOptions = [{ value: 'detail', label: '星石明细' }, { value: 'grouped', label: '分组视图' }]
const allOption = { value: 'all', label: '全部星石' }
const filteredOption = { value: 'filtered', label: '当前筛选' }
const sourceError = ref(''), feedback = ref(''), error = ref('')
const images = shallowRef([]), sheet = shallowRef(null), sheetElement = ref(null), preview = ref(0)
let alive = true

const all = computed(() => (source.value?.inventory ?? []).map(stone => ({
  key: stone.starInstanceId, kind: stone.kind === '主星' ? 'main' : 'support',
  name: stone.name, quality: qualityValues[stone.quality], level: stone.level,
})))
const filtered = computed(() => {
  if (!source.value?.filtered) return null
  const byId = new Map(all.value.map(stone => [stone.key, stone]))
  return source.value.filtered.ids.map(id => byId.get(id)).filter(Boolean)
})
const entries = computed(() => scope.value === 'filtered' ? filtered.value ?? [] : all.value)
const display = computed(() => source.value?.display === 'table' ? 'table' : 'images')
const grouped = computed(() => view.value === 'grouped')
const scopeOptions = computed(() => filtered.value ? [filteredOption, allOption] : [allOption])
const pageOptions = computed(() => images.value.map((_, index) => ({
  value: index, label: '第 ' + (index + 1) + ' / ' + images.value.length + ' 张',
})))
const layout = computed(() => ({ display: display.value, grouped: grouped.value, sort: sort.value }))
const pages = computed(() => starBagImagePages(entries.value, layout.value))

async function load() {
  loading.value = true
  sourceError.value = ''
  try {
    const snapshot = await props.readInventory()
    if (!alive) return
    source.value = snapshot
    scope.value = snapshot.filtered ? 'filtered' : 'all'
  } catch (err) {
    if (alive) sourceError.value = err?.message || '暂时无法读取背包。'
  } finally {
    if (alive) loading.value = false
  }
}
function clearImages() {
  images.value.forEach(image => URL.revokeObjectURL(image.url))
  images.value = []
  preview.value = 0
  error.value = feedback.value = ''
}
watch([scope, view, sort], clearImages)
onMounted(load)
onBeforeUnmount(() => { alive = false; clearImages() })

async function generate(full) {
  if (busy.value || !entries.value.length) return
  clearImages()
  busy.value = true
  try {
    const options = layout.value
    const output = full ? starBagImagePages(entries.value, { ...options, full }) : pages.value
    const total = output.length
    for (const [index, page] of output.entries()) {
      sheet.value = { ...page, grouped: options.grouped, segmented: !full, index: index + 1, total }
      feedback.value = '正在生成第 ' + (index + 1) + ' / ' + total + ' 张图片…'
      await nextTick()
      if (!alive) return
      const blob = await renderShareImage(sheetElement.value)
      if (!alive) return
      const filename = 'YuanHub-星石背包-' + (full ? '完整长图' : (index + 1) + '-' + total) + '.png'
      images.value = [...images.value, { url: URL.createObjectURL(blob), filename }]
    }
    feedback.value = '已生成 ' + images.value.length + ' 张图片。'
  } catch (err) {
    if (!alive) return
    feedback.value = images.value.length ? '已生成的图片仍可保存。' : ''
    error.value = err?.message || '图片生成失败，请重试。'
  } finally {
    if (alive) { busy.value = false; sheet.value = null }
  }
}
</script>

<style scoped>
.box-image-share { padding: 18px 24px; }
.box-image-share h3 { margin: 0; font: 800 16px/1.4 var(--font-s); }
.box-image-share p { margin: 8px 0 12px; color: var(--ink-60); font-size: 13px; }
.box-image-share .image-error { color: var(--theme-danger-text, var(--rouge)); }
.image-filters { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; margin-block: 12px; }
.image-filter { display: grid; min-width: 0; gap: 4px; font: 700 13px/1.4 var(--font-b); }
.box-image-share :deep(.soft-select-trigger), .box-image-share :deep(.soft-select-option) { font-size: 14px; }
.image-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-block: 12px; }
.image-preview-toolbar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; margin-block: 12px; }
.image-pager { display: grid; grid-template-columns: 36px minmax(0, 124px) 36px; align-items: center; gap: 6px; }
.image-pager .image-page-step { display: grid; width: 36px; min-width: 0; height: 38px; padding: 0; place-items: center; }
.image-pager :deep(.soft-select-trigger) { min-height: 38px; }
.image-download { display: inline-flex; white-space: nowrap; }
.image-preview { display: block; width: min(100%, 540px); height: auto; margin: 10px auto 0; border-radius: 8px; }
.image-staging { position: fixed; top: 0; left: -100000px; pointer-events: none; }
.image-sheet { box-sizing: border-box; padding: var(--image-padding) var(--image-inlinePadding); background: #f9f4e7; color: #493b2c; }
.image-sheet.is-segmented { min-height: var(--image-height); }
.image-sheet-header { box-sizing: border-box; display: flex; justify-content: space-between; height: var(--image-header); margin-bottom: var(--image-headerGap); border-bottom: 2px solid #dccdb1; }
.image-sheet h2 { margin: 0 0 7px; font: 600 68px/1.1 var(--font-s); }
.image-brand, .image-pagination span { color: #74634f; font: 700 27px/1.1 var(--font-d); }
.image-pagination { text-align: right; }
.image-pagination b { display: block; margin: 3px 0 12px; font: 800 41px/1.1 var(--font-d); }
.image-sections section + section { margin-top: var(--image-sectionGap); }
.image-sections h3 { display: flex; align-items: center; height: var(--image-heading); margin: 0; font: 900 32px/1 var(--font-s); }
.image-sections > section:first-child > h3 { box-sizing: content-box; padding-top: var(--image-firstHeadingGap); }
.image-sections h3 span { margin-left: 12px; color: #74634f; font: 700 28px/1 var(--font-d); }
.image-sections h3::before, .image-sections h3::after { content: ''; border-top: 2px solid #dccdb1; }
.image-sections h3::before { flex: 0 0 var(--image-leading-rule); margin-right: 6px; }
.image-sections h3::after { flex: 1; margin-left: 12px; }
.image-sections ul { display: grid; grid-template-columns: repeat(var(--image-columns), minmax(0, 1fr)); grid-auto-rows: var(--image-detailRow); gap: var(--image-rowGap) var(--image-columnGap); margin: 0; padding: 0; list-style: none; }
.image-sections.is-grouped ul { grid-auto-rows: var(--image-groupRow); padding-bottom: calc(var(--image-disc) - var(--image-groupRow)); }
.image-sections li { min-width: 0; text-align: center; }
.image-disc { position: relative; width: min(100%, var(--image-disc)); aspect-ratio: 1; margin: 0 auto; }
.image-disc img { display: block; width: 100%; height: auto; }
.image-disc b { position: absolute; top: 7px; right: 2px; padding: 4px 8px; border: 2px solid #e4d5b8; border-radius: 10px; background: #fff9ee; font: 700 28px/1.05 var(--font-d); }
.image-stone-name { position: relative; display: block; margin-top: -9px; font: 700 29px/1.1 var(--font-b); }
.image-table { width: 100%; border-collapse: separate; border-spacing: 0; table-layout: fixed; font: 700 30px/1.1 var(--font-b); }
.image-table th, .image-table td { box-sizing: border-box; padding: 0 14px; border-bottom: 2px solid #dccdb1; text-align: left; }
.image-table thead th { height: var(--image-tableHeader); background: #f0e5cd; }
.image-table th:nth-child(1) { width: 20%; }
.image-table th:nth-child(2) { width: 14%; }
.image-table th:last-child { width: 17%; }
.image-table td:last-child, .image-table th:last-child { text-align: right; }
.image-table tbody tr { height: var(--image-tableRow); }
.image-table-qualities { display: flex; gap: 12px; font-size: 25px; white-space: nowrap; }
@media (max-width: 767px) {
  .box-image-share { padding: 16px; }
  .image-filters { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
</style>
