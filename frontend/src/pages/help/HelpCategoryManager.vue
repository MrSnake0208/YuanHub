<template>
  <Teleport to="body">
    <div v-if="open" class="adm-mask help-category-mask">
      <section ref="panel" class="adm-dialog help-category-dialog" role="dialog" aria-modal="true" aria-labelledby="help-category-title" tabindex="-1">
        <header class="adm-dialog-head">
          <h2 id="help-category-title">分类管理</h2>
          <button ref="closeButton" class="adm-icon adm-icon-lg adm-btn-quiet touch-target" type="button" aria-label="关闭分类管理" :disabled="busy" @click="close">
            <X :size="18" aria-hidden="true" />
          </button>
        </header>
        <div class="adm-dialog-body">
          <form class="help-cat-create-row adm-field" @submit.prevent="create">
            <input v-model="name" aria-label="新分类名称" maxlength="24" placeholder="输入新分类名称" :disabled="busy" />
            <button class="adm-btn adm-btn-primary" type="submit" :disabled="busy || !!editing || !name.trim()">
              <Plus :size="14" aria-hidden="true" />新建
            </button>
          </form>
          <p v-if="error" class="adm-alert help-category-alert" role="alert">{{ error }}</p>
          <ul class="help-cat-list">
            <li v-for="(category, index) in categories" :key="category.id" class="help-cat-item">
              <span class="help-cat-order" aria-hidden="true">{{ index + 1 }}</span>
              <form v-if="editing === category.id" class="help-cat-item-main adm-field" @submit.prevent="rename(category)">
                <input :id="'help-rename-' + category.id" v-model="editName" aria-label="分类名称" maxlength="24" :disabled="busy" />
                <div class="help-cat-inline-actions">
                  <button class="adm-btn adm-btn-primary" type="submit" :disabled="busy || !editName.trim()">保存</button>
                  <button class="adm-btn" type="button" :disabled="busy" @click="cancelRename">取消</button>
                </div>
              </form>
              <div v-else class="help-cat-item-main">
                <strong class="help-cat-name">{{ category.name }}</strong><span class="help-cat-count">{{ counts[category.id] || 0 }} 篇</span>
              </div>
              <div v-if="category.id !== 'uncategorized' && editing !== category.id" class="help-cat-item-ops">
                <button :id="'help-category-edit-' + category.id" class="adm-icon help-category-icon touch-target" type="button"
                  :aria-label="'重命名' + category.name" :disabled="busy || !!editing" @click="startRename(category)"><Pencil :size="14" /></button>
                <button class="adm-icon help-category-icon touch-target" type="button" :aria-label="'上移' + category.name" :disabled="busy || !!editing || index === 0"
                  @click="operate(() => moveHelpCategory(actor, category.id, -1))"><ChevronUp :size="15" /></button>
                <button class="adm-icon help-category-icon touch-target" type="button" :aria-label="'下移' + category.name"
                  :disabled="busy || !!editing || index >= categories.length - 2" @click="operate(() => moveHelpCategory(actor, category.id, 1))"><ChevronDown :size="15" /></button>
                <button class="adm-icon help-category-icon help-cat-delete touch-target" type="button" :aria-label="'删除分类' + category.name"
                  :disabled="busy || !!editing" @click="remove(category)"><Trash2 :size="14" /></button>
              </div>
            </li>
          </ul>
          <p class="help-cat-foot-note">分类顺序也用于帮助中心目录。删除分类会将其中的文章移到「未分类」。</p>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, nextTick, ref, toRef, watch } from 'vue'
import { ChevronDown, ChevronUp, Pencil, Plus, Trash2, X } from '@lucide/vue'
import { createHelpCategory, deleteHelpCategory, moveHelpCategory, renameHelpCategory } from '@/api/helpArticles.js'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { dialog } from '@/utils/dialog.js'

const props = defineProps({ open: Boolean, actor: String, categories: Array, entries: Array })
const emit = defineEmits(['close', 'changed'])
const panel = ref(null)
const closeButton = ref(null)
const name = ref('')
const editing = ref(null)
const editName = ref('')
const busy = ref(false)
const error = ref('')
const counts = computed(() => {
  const result = Object.create(null)
  for (const entry of props.entries) {
    if (entry.status === 'DELETED') continue
    const key = entry.category_id || 'uncategorized'
    result[key] = (result[key] || 0) + 1
  }
  return result
})

useBodyScrollLock(toRef(props, 'open'))
useModalFocus(toRef(props, 'open'), panel, {
  initialFocus: () => closeButton.value,
  onEscape: () => editing.value && !busy.value ? cancelRename() : close()
})
watch(() => props.open, () => {
  name.value = ''
  editing.value = null
  error.value = ''
})

async function close() {
  if (busy.value) return
  if ((name.value.trim() || (editing.value && editName.value !== props.categories.find(category => category.id === editing.value)?.name)) &&
    !await dialog.confirm({ title: '放弃分类修改？', message: '正在输入的分类名称尚未保存。', confirmText: '放弃修改' })) return
  emit('close')
}

async function operate(run, removed) {
  if (busy.value) return false
  busy.value = true
  error.value = ''
  const actor = props.actor
  try {
    const next = await run()
    if (props.actor !== actor || !props.open) return false
    emit('changed', next, removed)
    return true
  } catch (cause) {
    if (props.actor === actor) error.value = cause.message || '分类操作失败，可重试。'
    return false
  } finally {
    busy.value = false
  }
}

async function create() {
  if (name.value.trim() && await operate(() => createHelpCategory(props.actor, name.value.trim()))) name.value = ''
}

async function startRename(category) {
  editing.value = category.id
  editName.value = category.name
  await nextTick()
  document.getElementById('help-rename-' + category.id)?.focus()
}

async function cancelRename() {
  const id = editing.value
  editing.value = null
  await nextTick()
  document.getElementById('help-category-edit-' + id)?.focus()
}

async function rename(category) {
  if (editName.value.trim() && await operate(() => renameHelpCategory(props.actor, category.id, editName.value.trim()))) await cancelRename()
}

async function remove(category) {
  if (busy.value || !await dialog.confirm({
    title: '删除「' + category.name + '」分类？', message: '分类中的草稿和公开文章都会移到「未分类」。文章与历史仍可查看。',
    type: 'danger', confirmText: '删除分类'
  })) return
  if (await operate(() => deleteHelpCategory(props.actor, category.id), category.id)) closeButton.value?.focus()
}
</script>

<style scoped>
.help-category-mask { align-items: center; }
.help-category-dialog { width: min(100%, 570px); margin: 0; max-height: min(82dvh, 680px); }
.help-category-dialog .adm-dialog-head { align-items: center; }
.help-cat-create-row, form.help-cat-item-main { padding: 0; }
.help-cat-create-row { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 8px; }
.help-category-alert { margin-top: 10px; }
.help-cat-item .adm-btn { min-height: var(--control-h-sm); padding: 0 8px; font-size: 13px; }
.help-cat-list { margin: 14px 0 0; padding: 0; list-style: none; }
.help-cat-item { display: grid; grid-template-columns: 22px minmax(0, 1fr) auto; align-items: center; gap: 8px; min-height: 50px; padding: 8px 0; border-bottom: 1px solid var(--line); }
.help-cat-item-main { display: grid; gap: 4px; overflow-wrap: anywhere; }
.help-cat-item-ops, .help-cat-inline-actions { display: flex; gap: 4px; flex-wrap: wrap; }
.help-cat-order, .help-cat-count, .help-cat-foot-note { color: var(--ink-60); font-size: 13px; }
.help-cat-foot-note { margin-top: 10px; }
.help-category-icon { width: var(--control-h-sm); min-height: var(--control-h-sm); }
.help-cat-delete { color: var(--theme-danger-text, var(--rouge)); }
@media (max-width: 767px) {
  .help-category-mask { align-items: flex-end; padding: 0; }
  .help-category-dialog { width: 100%; border-radius: 12px 12px 0 0; }
  .help-category-dialog .adm-dialog-body { padding-bottom: calc(16px + env(safe-area-inset-bottom)); }
  .help-cat-item-ops .touch-target::after { inset-inline: 0; }
}
</style>
