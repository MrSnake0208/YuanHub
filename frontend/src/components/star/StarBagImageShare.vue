<template>
  <section class="box-image-share" aria-labelledby="star-image-heading" :aria-busy="loading || busy">
    <h3 id="star-image-heading">生成星石背包图片</h3>
    <p v-if="loading" role="status">正在读取当前背包…</p>
    <p v-if="sourceError" role="alert">{{ sourceError }} <button type="button" class="btn ghost" @click="load">重试</button></p>
    <template v-if="source">
      <label class="image-scope">导出范围
        <select v-model="scope" :disabled="busy">
          <option v-if="filtered" value="filtered">当前筛选（{{ filtered.length }} 颗）</option>
          <option value="all">全部星石（{{ all.length }} 颗）</option>
        </select>
      </label>
      <p v-if="!entries.length" role="status">当前范围没有星石。</p>
      <p v-else>共 {{ entries.length }} 颗，预计生成 {{ pageCount }} 张分段图或 1 张完整长图。</p>
      <div class="image-actions">
        <button type="button" class="btn primary" :disabled="busy || !entries.length" @click="generate(false)">生成分段图</button>
        <button type="button" class="btn ghost" :disabled="busy || !entries.length" @click="generate(true)">生成完整长图</button>
      </div>
    </template>
    <p v-if="feedback" role="status" aria-live="polite">{{ feedback }}</p>
    <p v-if="error" class="image-error" role="alert">{{ error }}</p>
    <template v-if="images.length">
      <div class="image-actions" role="group" aria-label="图片预览">
        <button v-for="(image, index) in images" :key="image.url" type="button" class="btn ghost"
          :aria-pressed="index === preview" @click="preview = index">第 {{ index + 1 }} 张</button>
      </div>
      <a class="btn primary image-download" :href="images[preview].url" :download="images[preview].filename">保存第 {{ preview + 1 }} 张</a>
      <img class="image-preview" :src="images[preview].url" :alt="'星石背包图片第 ' + (preview + 1) + ' 张'" />
    </template>
    <Teleport to="body">
      <div v-if="sheet" class="image-staging" aria-hidden="true" inert>
        <article ref="sheetElement" class="image-sheet" :style="{ width: BOX_IMAGE_LAYOUT_WIDTH + 'px' }">
          <header><h2>星石背包</h2><p>YuanHub · {{ sheet.index }} / {{ sheet.total }} · {{ sheet.entries.length }} 颗</p></header>
          <section v-for="region in sheet.regions" :key="region.kind">
            <h3>{{ region.kind === 'main' ? '主星' : '辅星' }}</h3>
            <ul>
              <li v-for="stone in region.rows" :key="stone.key">
                <img :src="starDiscPath(stone.kind, stone.quality)" alt="" width="78" height="78" />
                <b>Lv.{{ stone.level }}</b><span>{{ stone.name }}</span>
              </li>
            </ul>
          </section>
        </article>
      </div>
    </Teleport>
  </section>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { starDiscPath, STAR_QUALITY_LABELS } from '../../data/starDiscs.js'
import { filterSharedStars } from '../../domain/starShare.js'
import { BOX_IMAGE_LAYOUT_WIDTH, renderShareImage } from '../../utils/operatorBoxImage.js'

const props = defineProps({ readInventory: { type: Function, required: true } })
const PAGE_SIZE = 80
const qualityValues = Object.fromEntries(Object.entries(STAR_QUALITY_LABELS).map(([value, label]) => [label, value]))
const source = shallowRef(null), scope = ref('all'), loading = ref(false), busy = ref(false)
const sourceError = ref(''), feedback = ref(''), error = ref('')
const images = shallowRef([]), sheet = shallowRef(null), sheetElement = ref(null), preview = ref(0)
let alive = true

const all = computed(() => filterSharedStars((source.value?.inventory ?? []).map(stone => ({
  key: stone.starInstanceId, kind: stone.kind === '主星' ? 'main' : 'support',
  name: stone.name, quality: qualityValues[stone.quality], level: stone.level,
}))))
const filtered = computed(() => {
  if (!source.value?.filtered) return null
  const byId = new Map(all.value.map(stone => [stone.key, stone]))
  return source.value.filtered.ids.map(id => byId.get(id)).filter(Boolean)
})
const entries = computed(() => scope.value === 'filtered' ? filtered.value ?? [] : all.value)
const pageCount = computed(() => Math.ceil(entries.value.length / PAGE_SIZE))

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
watch(scope, clearImages)
onMounted(load)
onBeforeUnmount(() => { alive = false; clearImages() })

async function generate(full) {
  if (busy.value || !entries.value.length) return
  clearImages()
  busy.value = true
  const stones = entries.value
  const size = full ? stones.length : PAGE_SIZE
  const total = Math.ceil(stones.length / size)
  try {
    for (let index = 0; index < total; index++) {
      const entries = stones.slice(index * size, (index + 1) * size)
      const regions = ['main', 'support'].map(kind => ({
        kind, rows: entries.filter(stone => stone.kind === kind),
      })).filter(region => region.rows.length)
      sheet.value = { entries, regions, index: index + 1, total }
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
.image-scope, .image-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-block: 12px; }
.image-scope select { border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); padding: 8px; font: inherit; }
.image-actions button[aria-pressed="true"] { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.image-download { display: inline-flex; }
.image-preview { display: block; width: 100%; height: auto; margin-top: 10px; border-radius: 8px; }
.image-staging { position: fixed; top: 0; left: -100000px; pointer-events: none; }
.image-sheet { box-sizing: border-box; padding: 28px; background: #f6f0e2; color: #493b2c; }
.image-sheet header { margin-bottom: 16px; padding-bottom: 12px; border-bottom: 1px solid #bbaa91; }
.image-sheet h2 { margin: 0; font: 900 28px var(--font-s); }
.image-sheet h3 { margin: 10px 0 6px; font: 900 18px var(--font-s); }
.image-sheet ul { display: grid; grid-template-columns: repeat(10, minmax(0, 1fr)); gap: 6px; margin: 0; padding: 0; list-style: none; }
.image-sheet li { position: relative; display: grid; justify-items: center; padding: 4px; text-align: center; }
.image-sheet li b { position: absolute; top: 3px; right: 3px; padding: 1px 4px; border-radius: 4px; background: #fff8ec; font: 700 13px var(--font-d); }
.image-sheet li span { font: 700 14px var(--font-b); }
@media (max-width: 767px) { .box-image-share { padding: 16px; } }
</style>
