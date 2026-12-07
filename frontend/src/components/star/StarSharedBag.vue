<template>
  <div id="product-root" ref="sharedBagRoot" class="is-bag-view">
    <div class="product-shell yuanstar-embedded-shell">
      <div id="page-content" class="review-page is-bag-view" aria-label="只读背包整理">
        <div class="review-workspace-card">
          <section class="bag-workspace bag-grid-workspace shared-bag-workspace" aria-label="当前背包工作区">
            <form v-if="renderer" ref="filterForm" class="bag-filters bag-grid-filters" aria-label="筛选与视图"
              @change="onFilterChange" @input="onFilterInput" @click="onSearchClick"
              @submit.prevent="applySearch" v-html="filterFields"></form>
            <section class="bag-summary" aria-label="背包数量与经验星曜摘要">
              <dl class="bag-counts">
                <div><dt>背包数量</dt><dd class="bag-stock-input shared-bag-value">{{ share.bag ? (share.bag.current_count ?? '—') : share.inventory.length }}</dd></div>
                <div><dt>背包容量</dt><dd class="bag-stock-input shared-bag-value">{{ share.bag?.capacity ?? '—' }}</dd></div>
              </dl>
              <div class="bag-experience">
                <header><h3>经验星曜</h3></header>
                <div class="bag-experience-counts">
                  <span v-for="[key, label] in experienceColors" :key="key" class="growth-resource-quantity">
                    <span class="growth-experience-label" :class="'experience-' + label">{{ label }}</span>
                    <span>×</span><span class="bag-stock-input shared-bag-value">{{ share.experience?.[key] ?? '—' }}</span>
                  </span>
                </div>
              </div>
            </section>
            <article v-if="renderer" class="bag-inventory bag-grid-inventory" :data-active-kind="activeKind">
              <header>
                <h2>当前背包 <span>{{ countLabel }}</span></h2>
                <div v-if="viewMode === 'detail'" class="bag-inventory-actions">
                  <button type="button" class="button button-secondary bag-group-toggle" :aria-label="toggleLabel" :disabled="!groups.length"
                    aria-controls="public-star-regions" @click="toggleAll">
                    <component :is="expanded ? ChevronUp : ChevronDown" :size="14" aria-hidden="true" /><span>{{ toggleLabel }}</span>
                  </button>
                </div>
                <div v-else-if="viewMode === 'summary'" class="bag-inventory-actions"></div>
                <div class="bag-category-tabs" role="tablist" aria-label="星石类别">
                  <button v-for="[key, label] in renderer.BAG_CATEGORIES" :id="'bag-tab-' + key" :key="key" role="tab" type="button"
                    :aria-selected="key === activeKind" :tabindex="key === activeKind ? 0 : -1" :aria-controls="'bag-region-' + key"
                    @click="activeKind = key" @keydown="onCategoryKey($event, key)">{{ label }}</button>
                </div>
              </header>
              <div id="public-star-regions" ref="regions" class="bag-star-regions" :data-bag-view="viewMode" @click="onGroupClick" v-html="markup"></div>
            </article>
            <p v-else-if="loading" class="shared-bag-status" role="status">正在准备背包图片视图…</p>
            <div v-else-if="loadFailed" class="shared-bag-status" role="alert">
              <p>背包图片视图暂时无法加载。</p>
              <button type="button" class="button button-secondary" @click="loadRenderer">重试</button>
            </div>
            <div v-else class="shared-bag-fallback"><StarShareInventoryGrid :inventory="share.inventory" /></div>
          </section>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { ChevronDown, ChevronUp } from '@lucide/vue'
import StarShareInventoryGrid from './StarShareInventoryGrid.vue'
import { sharedStarRows } from '../../domain/starShare.js'
import { STAR_QUALITY_LABELS, starDiscPath } from '../../data/starDiscs.js'
import { loadEmbedModule } from '../../pages/star/embedResources.js'
import { observeBagNameGroups } from '../../pages/star/bagNameGroups.js'
import { useViewportTier } from '../../composables/useViewportTier.js'

const props = defineProps({ share: { type: Object, required: true } })
const experienceColors = [['orange', '橙'], ['purple', '紫'], ['white', '白']]
const qualityValues = Object.fromEntries(Object.entries(STAR_QUALITY_LABELS).map(([key, label]) => [label, key]))
const quality = ref('全部'), searchDraft = ref(''), search = ref(''), sort = ref('catalog'), activeKind = ref('main')
const viewMode = ref('detail'), filterForm = ref(null), sharedBagRoot = ref(null)
let nameGroups
const { isPhone } = useViewportTier()
const regions = ref(null), renderer = shallowRef(null), loading = ref(true), loadFailed = ref(false), collapsed = ref(new Set())
const inventory = computed(() => sharedStarRows(props.share.inventory).filter(row => Number.isInteger(row.level)).map(row => ({
  starInstanceId: row.key, kind: row.kind === 'main' ? '主星' : '辅星',
  name: row.name, quality: STAR_QUALITY_LABELS[row.quality] || '未知', level: row.level,
})))
const filterFields = computed(() => renderer.value?.renderBagGridFilterFields('', viewMode.value) ?? '')
const cards = computed(() => renderer.value?.selectSharedBagStars(inventory.value, quality.value, search.value, viewMode.value === 'summary' ? 'name' : sort.value) ?? [])
const summaryGroups = computed(() => viewMode.value === 'summary' ? renderer.value.summarizeBagGridStars(cards.value) : null)
const countLabel = computed(() => {
  const kind = isPhone.value ? renderer.value?.BAG_CATEGORIES.find(([key]) => key === activeKind.value)?.[1] : null
  const count = entries => kind ? entries.filter(entry => entry.kind === kind).length : entries.length
  const stones = count(cards.value)
  return summaryGroups.value ? `（${count(summaryGroups.value)} 组 · ${stones} 颗）` : `（${stones} 颗）`
})

watch([filterForm, filterFields], ([form], [previousForm], onCleanup) => {
  if (!form) return
  form.querySelector('#name-filter').value = searchDraft.value
  form.querySelector('#quality-filter').value = quality.value
  const sortSelect = form.querySelector('#sort-filter')
  if (sortSelect) sortSelect.value = sort.value
  onCleanup(renderer.value.bindSharedBagDropdowns(form))
  if (previousForm === form) form.querySelector('#bag-view-filter')?.nextElementSibling?.focus({ preventScroll: true })
}, { flush: 'post' })
watch(sort, value => {
  const select = filterForm.value?.querySelector('#sort-filter')
  if (select) {
    select.value = value
    renderer.value.syncSoftDropdownControl(select)
  }
}, { flush: 'post' })

function onFilterChange(event) {
  const { id, value } = event.target
  if (id === 'quality-filter') quality.value = value
  else if (id === 'bag-view-filter') viewMode.value = value
  else if (id === 'sort-filter') sort.value = value
}
function onFilterInput(event) {
  if (event.target.id === 'name-filter') searchDraft.value = event.target.value
}
function applySearch() { search.value = searchDraft.value }
function onSearchClick(event) {
  if (event.target.id === 'apply-filter') applySearch()
}
let unfilteredSort = 'catalog'
watch([quality, search], ([nextQuality, nextSearch], [previousQuality, previousSearch]) => {
  const active = nextQuality !== '全部' || nextSearch.trim() !== ''
  const wasActive = previousQuality !== '全部' || previousSearch.trim() !== ''
  if (active) {
    if (!wasActive) unfilteredSort = sort.value
    sort.value = 'name'
  } else if (wasActive) {
    sort.value = unfilteredSort
  }
})
const keyFor = star => renderer.value.bagGridDetailGroupKey(star, sort.value)
const groups = computed(() => viewMode.value === 'detail' ? renderer.value?.foldableBagGroups(cards.value, keyFor) ?? [] : [])
const expanded = computed(() => groups.value.length > 0 && groups.value.every(key => !collapsed.value.has(key)))
const toggleLabel = computed(() => expanded.value ? '全部折叠' : '全部展开')
const escape = value => String(value).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;')
const markup = computed(() => renderer.value?.renderBagGrid({
  stars: cards.value, detailGroupKey: keyFor, summaryGroups: summaryGroups.value, collapsed: collapsed.value,
  editingId: null, readOnly: true, escape,
  discUrl: (kind, quality) => starDiscPath(kind === '主星' ? 'main' : 'support', qualityValues[quality]),
}) ?? '')

async function loadRenderer() {
  loading.value = true
  loadFailed.value = false
  try {
    const candidate = await loadEmbedModule()
    if (typeof candidate.renderBagGridFilterFields === 'function') renderer.value = candidate
  } catch {
    loadFailed.value = true
  } finally {
    loading.value = false
  }
}
onMounted(() => {
  nameGroups = observeBagNameGroups(sharedBagRoot.value)
  void loadRenderer()
})
onBeforeUnmount(() => nameGroups?.disconnect())
function regionElements() {
  return [...(regions.value?.querySelectorAll('[data-bag-kind]') ?? [])]
}
watch([markup, isPhone], async () => {
  const scroll = new Map(regions.value?.dataset.bagView === viewMode.value ? regionElements().map(el => [el.id, el.scrollTop]) : [])
  await nextTick()
  for (const el of regionElements()) {
    el.scrollTop = scroll.get(el.id) ?? 0
    if (isPhone.value) {
      el.setAttribute('role', 'tabpanel')
      el.setAttribute('aria-labelledby', 'bag-tab-' + el.dataset.bagKind)
    } else {
      el.removeAttribute('role')
      el.removeAttribute('aria-labelledby')
    }
  }
})
function toggleAll() {
  renderer.value.toggleBagGroups(groups.value, collapsed.value)
}
async function onGroupClick(event) {
  const button = event.target instanceof Element && event.target.closest('button[data-bag-toggle]')
  if (!button) return
  const key = button.dataset.bagToggle
  const regionId = button.closest('[data-bag-kind]').id
  if (collapsed.value.has(key)) collapsed.value.delete(key)
  else collapsed.value.add(key)
  await nextTick()
  const region = regionElements().find(el => el.id === regionId)
  const replacement = [...(region?.querySelectorAll('button[data-bag-toggle]') ?? [])].find(el => el.dataset.bagToggle === key)
  replacement?.focus({ preventScroll: true })
}
function onCategoryKey(event, key) {
  if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return
  event.preventDefault()
  const next = event.key === 'Home' ? 'main' : event.key === 'End' ? 'support' : key === 'main' ? 'support' : 'main'
  activeKind.value = next
  document.getElementById('bag-tab-' + next)?.focus({ preventScroll: true })
}
</script>

<style scoped>
.shared-bag-fallback, .shared-bag-status { grid-area: inventory; min-width: 0; }
.shared-bag-value { display: flex; align-items: center; }

@media (min-width: 768px) {
  #product-root .shared-bag-workspace:has(> .bag-grid-inventory) {
    block-size: calc(100vh - 32px);
    block-size: calc(100dvh - 32px);
    min-block-size: 440px;
    grid-template-rows: auto auto minmax(0, 1fr);
  }

  .shared-bag-workspace > .bag-grid-inventory {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-block-size: 0;
  }

  .shared-bag-workspace .bag-star-regions {
    grid-template-rows: minmax(0, 1fr);
    min-block-size: 0;
  }

  #public-star-regions :deep(.bag-star-region) {
    block-size: auto;
    min-block-size: 0;
  }
}

@media (min-width: 900px) {
  #product-root .shared-bag-workspace:has(> .bag-grid-inventory) {
    grid-template-rows: auto minmax(0, 1fr);
  }
}
</style>
