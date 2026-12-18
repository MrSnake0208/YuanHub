<template>
  <div>
    <IslandSidebar />
    <main id="main-content" class="adm-main adm-catalog adm-main-workspace item-admin" :class="{ 'adm-show-detail': draft }">
      <div class="adm-wrap">
        <AdminPageHeader title="道具目录">
          <template #actions>
            <button class="adm-icon" type="button" aria-label="刷新目录" :disabled="loading || busy || !!draft" @click="load">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <button ref="newButton" class="adm-btn adm-btn-primary" type="button" aria-label="新增道具" :disabled="loading || !categories.length || busy" @click="edit(null)">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新增道具</span>
            </button>
          </template>
        </AdminPageHeader>
        <div class="adm-toolbar">
          <label class="adm-search"><Search :size="16" aria-hidden="true" /><input v-model.trim="search" type="search" placeholder="搜索名称、旧名、分类或 ID" aria-label="搜索道具" @input="returnedId = ''" /></label>
          <span class="adm-count" aria-live="polite">显示 <b>{{ loading || error ? '—' : filteredRows.length }}</b> / 共 {{ loading || error ? '—' : rows.length }}</span>
        </div>
        <div class="adm-split">
          <section class="adm-pane adm-pane-list" aria-label="道具列表">
            <div ref="listPanel" class="adm-pane-body" tabindex="-1">
              <template v-if="loading && !rows.length">
                <p class="adm-sr-only" role="status">正在读取道具目录</p>
                <ul class="adm-catalog-list" aria-hidden="true">
                  <li v-for="n in 8" :key="n" class="adm-catalog-row item-admin-row">
                    <i class="skeleton-fill item-admin-icon" /><span class="adm-catalog-skeleton"><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /></span>
                  </li>
                </ul>
              </template>
              <div v-else-if="error && !rows.length" class="adm-empty">
                <strong role="alert">{{ error }}</strong>
                <button class="adm-btn adm-btn-sm" type="button" @click="load">重试</button>
              </div>
              <div v-else-if="!filteredRows.length" class="adm-empty">
                <strong>{{ search ? '没有匹配的道具' : '暂无道具' }}</strong>
                <button v-if="search" class="adm-btn adm-btn-sm" type="button" @click="search = ''; returnedId = ''">清除搜索</button>
              </div>
              <ul v-else class="adm-catalog-list">
                <li v-for="row in filteredRows" :key="row.id">
                  <button class="adm-catalog-row item-admin-row adm-return-target" type="button" :data-item-id="row.id" :aria-pressed="draft?.original?.id === row.id" :disabled="busy || loading" @click="edit(row)">
                    <span class="item-admin-icon">
                      <img :key="`${row.icon_link}-${row.icon_url}`" :src="itemIconUrl(row.id, row.icon_url ?? null, row.icon_link ?? null)" alt="" width="36" height="36" loading="lazy" @error="hideFailedItemIcon($event, row.icon_url ?? null)" />
                    </span>
                    <span class="item-admin-copy">
                      <strong class="adm-trunc" :title="row.name">{{ row.name }}</strong>
                      <span class="adm-catalog-meta adm-trunc">{{ row.category }} · {{ row.id }}</span>
                    </span>
                  </button>
                </li>
              </ul>
            </div>
          </section>

          <form v-if="draft" class="adm-pane adm-pane-detail adm-detail-fill" aria-labelledby="item-editor-title" @submit.prevent="save">
            <header class="adm-pane-head">
              <h2 id="item-editor-title" ref="editorTitle" tabindex="-1">{{ draft.original ? '编辑道具' : '新增道具' }}</h2>
            </header>
            <div class="adm-pane-body item-editor-body" @focusin="keepMobileFieldVisible">
              <label class="item-editor-field">道具 ID
                <input v-model.trim="draft.id" required maxlength="64" pattern="[a-z0-9_]+" :readonly="!!draft.original" :disabled="busy" autocomplete="off" spellcheck="false" />
                <small>{{ draft.original ? '创建后不可修改' : '仅限小写字母、数字和下划线，保存后不可修改' }}</small>
              </label>
              <label class="item-editor-field">名称
                <input v-model.trim="draft.name" required maxlength="80" :disabled="busy" />
              </label>
              <div class="item-editor-field">
                <span>分类</span>
                <SoftSelect v-model="draft.category" aria-label="分类" :options="categories" :disabled="busy" />
              </div>
              <div class="item-editor-field">
                <CatalogImageLinkField v-model="draft.iconLink" label="图片链接" :disabled="busy" />
              </div>
              <div class="item-editor-field">
                <span>上传文件</span>
                <div class="item-editor-upload">
                  <span class="item-admin-icon">
                    <img v-if="previewUrl || draft.original" :key="previewUrl || draft.original?.icon_url" :src="previewUrl || itemIconUrl(draft.id, draft.original?.icon_url ?? null, null)" alt="" width="48" height="48" @error="hideFailedItemIcon" />
                  </span>
                  <div>
                    <input ref="fileInput" type="file" accept="image/png,image/webp" hidden @change="chooseIcon" />
                    <button class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="fileInput.click()">{{ previewUrl || draft.original?.icon_url ? '替换图标' : '选择图标' }}</button>
                    <button v-if="previewUrl" class="adm-btn adm-btn-sm adm-btn-quiet" type="button" :disabled="busy" @click="setIcon(null)">撤销选择</button>
                    <small>透明 PNG 或 WebP · 100 × 100 px · 不超过 200 KB</small>
                  </div>
                </div>
              </div>
              <p v-if="draft.original?.aliases?.length" class="adm-pane-sub">旧名：{{ draft.original.aliases.join('、') }}</p>
            </div>
            <footer class="item-editor-actions">
              <p class="item-editor-message" role="alert">{{ writeError }}</p>
              <div class="adm-pane-foot">
                <button class="adm-btn adm-btn-quiet" type="button" :disabled="busy" @click="closeEditor(draft.original?.id)">返回列表</button>
                <button class="adm-btn adm-btn-primary" type="submit" :disabled="busy || !dirty" :aria-busy="busy">
                  <LoaderCircle v-if="busy" class="adm-btn-spinner adm-spin" :size="16" aria-hidden="true" /><span :class="{ 'adm-btn-saving-label': busy }">保存道具</span>
                </button>
              </div>
            </footer>
          </form>
          <section v-else class="adm-pane adm-pane-detail" aria-label="道具编辑">
            <div class="adm-empty"><strong>选择一条道具，或新增道具</strong></div>
          </section>
        </div>
        <p v-if="notice" class="adm-notice" role="status">{{ notice }}</p>
      </div>
    </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { onBeforeRouteLeave, useRouter } from 'vue-router'
import { LoaderCircle, Plus, RefreshCw, Search } from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import SoftSelect from '@/components/ui/SoftSelect.vue'
import CatalogImageLinkField from '@/components/CatalogImageLinkField.vue'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { listAdminItems, saveAdminItem } from '@/api/itemCatalogAdmin.js'
import { hideFailedItemIcon, itemIconUrl } from '@/store/itemCatalog.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'

const router = useRouter()
const { isPhone } = useViewportTier()
const rows = ref([])
const categories = ref([])
const search = ref('')
const draft = ref(null)
const returnedId = ref('')
const loading = ref(true)
const busy = ref(false)
const error = ref('')
const writeError = ref('')
const notice = ref('')
const listPanel = ref(null)
const newButton = ref(null)
const editorTitle = ref(null)
const fileInput = ref(null)
const file = ref(null)
const previewUrl = ref('')
let listScroll = 0
let pageScroll = 0

const filteredRows = computed(() => {
  const query = search.value.toLowerCase()
  return rows.value.filter(row => row.id === returnedId.value ||
    [row.name, row.id, row.category, ...row.aliases].join(' ').toLowerCase().includes(query))
})
const dirty = computed(() => {
  if (!draft.value) return false
  const { id, name, category, iconLink, original } = draft.value
  return !!file.value || iconLink !== (original?.icon_link || '') || (original ? name !== original.name || category !== original.category : !!(id || name || category !== '未分类'))
})

async function load() {
  loading.value = true
  error.value = ''
  notice.value = ''
  try {
    const data = await listAdminItems()
    if (!Array.isArray(data?.items) || !Array.isArray(data?.categories)) throw new Error('道具管理响应格式无效')
    rows.value = data.items
    categories.value = data.categories
  } catch (err) {
    if (err.status === 403) void forbid()
    else if (rows.value.length) notice.value = '刷新失败，仍显示上一次读取的目录。'
    else error.value = '道具目录未能加载，请重试。'
  } finally {
    loading.value = false
  }
}

function forbid() {
  return router.replace({ path: '/forbidden', query: { from: '/inventory/admin' } })
}

onBeforeRouteLeave(() => !busy.value)
const confirmDiscard = useUnsavedChanges(dirty, '道具资料')
const canLeaveEditor = () => !busy.value && confirmDiscard()

async function edit(row) {
  if (row && draft.value?.original?.id === row.id) return
  if (!await canLeaveEditor()) return
  if (!draft.value) {
    listScroll = listPanel.value.scrollTop
    pageScroll = window.scrollY
  }
  returnedId.value = ''
  setIcon(null)
  notice.value = ''
  writeError.value = ''
  draft.value = { id: row?.id || '', name: row?.name || '', category: row?.category || '未分类', iconLink: row?.icon_link || '', original: row }
  await nextTick()
  editorTitle.value?.focus({ preventScroll: true })
  if (isPhone.value) window.scrollTo({ top: 0, behavior: 'instant' })
}

async function restoreList(id) {
  draft.value = null
  setIcon(null)
  await nextTick()
  listPanel.value.scrollTop = listScroll
  if (isPhone.value) window.scrollTo({ top: pageScroll, behavior: 'instant' })
  const row = listPanel.value.querySelector(`[data-item-id="${id || ''}"]`)
  row?.scrollIntoView({ block: 'nearest', behavior: 'instant' })
  ;(row || newButton.value)?.focus({ preventScroll: true })
}

async function closeEditor(id) {
  if (!await canLeaveEditor()) return
  await restoreList(id)
}

function chooseIcon(event) {
  const chosen = event.target.files[0]
  event.target.value = ''
  if (!chosen) return
  if (chosen.size > 200 * 1024 || !['image/png', 'image/webp'].includes(chosen.type)) {
    writeError.value = '请选择不超过 200 KB 的透明 PNG 或 WebP。'
    return
  }
  writeError.value = ''
  setIcon(chosen)
}

function setIcon(value) {
  if (previewUrl.value) URL.revokeObjectURL(previewUrl.value)
  file.value = value
  previewUrl.value = value ? URL.createObjectURL(value) : ''
}

async function pngForUpload(image) {
  if (image?.type !== 'image/webp') return image
  const bitmap = await createImageBitmap(image)
  try {
    if (bitmap.width !== 100 || bitmap.height !== 100) return null
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 100
    const context = canvas.getContext('2d')
    context.drawImage(bitmap, 0, 0)
    if (!context.getImageData(0, 0, 100, 100).data.some((value, i) => i % 4 === 3 && value < 255)) return null
    return await new Promise(resolve => canvas.toBlob(resolve, 'image/png'))
  } finally {
    bitmap.close()
  }
}

function keepMobileFieldVisible(event) {
  const input = event.target
  if (isPhone.value && input.matches('input:not([type="file"])')) {
    input.scrollIntoView({ block: 'nearest' })
  }
}

async function save() {
  if (busy.value || !dirty.value) return
  busy.value = true
  writeError.value = ''
  const { id, name, category, iconLink, original } = draft.value
  let saved
  let forbidden = false
  try {
    const icon = await pngForUpload(file.value).catch(() => null)
    if (file.value && !icon) {
      writeError.value = '无法读取 WebP，请选择 100 × 100 px 的透明图标。'
      return
    }
    const item = { id, name, category, updated_at: original?.updated_at ?? null }
    if (iconLink !== (original?.icon_link || '')) item.icon_link = iconLink.trim()
    saved = await saveAdminItem(item, icon, !original)
    if (original) rows.value = rows.value.map(row => row.id === saved.id ? saved : row)
    else rows.value = [...rows.value, saved].sort((a, b) => a.id.localeCompare(b.id))
    returnedId.value = saved.id
    notice.value = `已保存「${saved.name}」`
  } catch (err) {
    if (err.status === 403) {
      draft.value = null
      forbidden = true
    } else {
      writeError.value = err.status >= 400 && err.status < 500 ? err.message : '道具未能保存，请重试。'
    }
  } finally {
    busy.value = false
  }
  if (forbidden) return forbid()
  if (saved) await restoreList(saved.id)
}

onBeforeUnmount(() => setIcon(null))
onMounted(load)
</script>

<style scoped>
.item-admin-row { grid-template-columns: 36px minmax(0, 1fr); align-items: center; gap: 10px; min-height: 60px; }
.item-admin-icon { display: grid; place-items: center; width: 36px; height: 36px; border-radius: 8px; background: var(--cream); }
.item-admin-icon img { object-fit: contain; }
.item-admin-copy { display: grid; min-width: 0; gap: 2px; }
.item-editor-body { display: grid; align-content: start; gap: 16px; padding: 16px; }
.item-editor-field { display: grid; max-width: 30rem; gap: 4px; font-weight: 600; }
.item-editor-field input { width: 100%; min-width: 0; }
.item-editor-field small { display: block; color: var(--ink-60); font: 400 var(--fs-secondary) var(--font-b); }
.item-editor-upload { display: flex; align-items: center; gap: 10px; }
.item-editor-upload .item-admin-icon { width: 48px; height: 48px; flex: none; }
.item-editor-actions { flex: none; background: var(--surface); }
.item-editor-message { min-height: 2.8em; margin: 0; padding-inline: 16px; color: var(--theme-danger-text, var(--rouge)); font-size: var(--fs-secondary); }
@media (max-width: 767px) {
  .item-admin .adm-pane-list .adm-pane-body { height: min(65dvh, 38rem); overflow: auto; }
  .item-editor-actions { position: sticky; bottom: 0; z-index: var(--z-sticky-low); }
}
</style>
