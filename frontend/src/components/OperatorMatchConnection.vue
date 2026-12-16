<template>
  <section class="app-block match-connection" :class="{ 'is-highlighted': highlighted }" aria-labelledby="match-title" :aria-busy="busy">
    <div class="app-row">
      <div class="app-icon is-match" aria-hidden="true"><img src="/icons/maa.webp" alt="" /></div>
      <div class="app-copy">
        <div class="app-title-line">
          <h3 id="match-title">MaaYuan 作业匹配</h3>
          <span class="brand-tag">推荐</span>
          <span v-if="connections.length" class="status-dot-tag">已连接</span>
          <span v-if="highlighted" class="new-badge">新连接</span>
        </div>
        <p class="app-desc">一个连接码覆盖本人全部游戏账号，只读</p>
      </div>
      <template v-if="connections.length">
        <div v-for="item in connections" :key="item.connection_id" class="row-actions match-row-actions">
          <a v-if="shareUrl && enabled" ref="visitLink" class="btn-outline btn-visit" :href="shareUrl" target="_blank" rel="noopener noreferrer">
            <ExternalLink :size="14" aria-hidden="true" />访问作业站
          </a>
          <button v-if="enabled" ref="copyButton" class="btn-outline btn-copy" :class="{ 'is-copied': copied }" type="button" :disabled="busy" @click="copy(item)">
            <component :is="copied ? Check : Copy" :size="14" aria-hidden="true" />{{ copied ? '已复制' : '复制连接码' }}
          </button>
          <button class="btn-text-danger btn-stop" type="button" :disabled="busy" @click="revoke(item)">停止连接</button>
        </div>
      </template>
      <div v-else class="row-actions">
        <span v-if="!enabled" class="connected-count">暂不可用</span>
        <button v-else-if="loaded" class="btn-primary btn-connect" type="button" aria-haspopup="dialog" :aria-expanded="open"
          :disabled="busy || !enabled || !userId" @click="openCreate">连接</button>
        <span v-else-if="busy" class="connected-count" role="status">正在读取连接…</span>
        <button v-else class="btn-outline" type="button" :disabled="!userId" @click="refresh">
          <RefreshCw :size="14" aria-hidden="true" />重新加载连接
        </button>
      </div>
    </div>

    <div v-if="!open && (error || secret)" class="sub-manual-secret">
      <div class="manual-secret-copy">
        <p v-if="error" class="manual-secret-warn" role="alert">{{ error }}</p>
        <template v-if="secret">
          <div class="manual-secret-row">
            <input aria-label="作业匹配连接码" class="manual-secret-input" :type="revealed ? 'text' : 'password'" :value="secret"
              readonly autocomplete="off" @focus="$event.target.select()" />
            <button class="btn-outline btn-sm" type="button" :aria-pressed="revealed" @click="revealed = !revealed">
              {{ revealed ? '隐藏' : '显示以手动复制' }}
            </button>
            <button class="btn-text-muted" type="button" @click="secret = ''; revealed = false; error = ''">关闭</button>
          </div>
          <p class="app-desc">在作业站的「密探匹配设置」中粘贴后选择账号。</p>
        </template>
      </div>
    </div>

    <ProfileConnectionDialog mode="match" :grants-ready="grantsReady" :open="open" :submitting="submitting" :result="result"
      :copied="copied" :error="error" @submit="create" @close="closeCreate" @copy="copyResult" />
  </section>
</template>

<script setup>
import { copyText } from '../utils/copyText.js'
import { nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { Check, Copy, ExternalLink, RefreshCw } from '@lucide/vue'
import ProfileConnectionDialog from './ProfileConnectionDialog.vue'
import { createMatchConnection, getMatchSecret, listMatchConnections, revokeMatchConnection } from '../api/operatorMatch.js'
import { dialog } from '../utils/dialog.js'

import { toolEntries } from '../config/toolEntries.js'

const shareUrl = toolEntries.match
const copyButton = ref([])
const props = defineProps({ userId: String, enabled: Boolean, grantsReady: { type: Boolean, default: true } })
const emit = defineEmits(['feedback'])
const connections = ref([])
const loaded = ref(false)
const busy = ref(false)
const error = ref('')
const visitLink = ref([])
const open = ref(false)
const submitting = ref(false)
const result = ref(null)
const copied = ref(false)
const highlighted = ref(false)
let highlightTimer
let copyTimer
const secret = ref('')
const revealed = ref(false)
let alive = true
let ownerVersion = 0
onBeforeUnmount(() => {
  alive = false
  clearTimeout(highlightTimer)
  clearTimeout(copyTimer)
})

async function run(action) {
  if (busy.value || !props.userId) return
  const owner = props.userId
  const version = ownerVersion
  const current = () => alive && version === ownerVersion && owner === props.userId
  busy.value = true
  error.value = ''
  try { await action(current, owner) }
  catch (e) {
    if (current()) {
      error.value = e?.message || '操作失败，请重试'
      emit('feedback', error.value, true)
    }
  }
  finally { if (current()) busy.value = false }
}
const refresh = () => run(async (current, owner) => {
  const items = await listMatchConnections(owner)
  if (current()) { connections.value = items.slice(-1); loaded.value = true }
})
function openCreate(event) {
  if (!props.enabled || !loaded.value || connections.value.length || busy.value) return
  event.currentTarget.focus({ preventScroll: true })
  error.value = ''
  open.value = true
}
const create = () => {
  if (!open.value || result.value || submitting.value || !props.enabled || !props.grantsReady) return
  submitting.value = true
  const ownerId = props.userId
  const version = ownerVersion
  void run(async (current, owner) => {
    const created = await createMatchConnection(owner)
    if (!current()) return
    if (!props.enabled) return
    if (!created?.connection_id || typeof created.token !== 'string' || !created.token) {
      throw new Error('连接码响应无效，请重试')
    }
    result.value = created
    copied.value = false
    emit('feedback', '作业匹配连接码已创建')
  }).finally(() => {
    if (!alive || version !== ownerVersion || ownerId !== props.userId) return
    submitting.value = false
    if (!props.enabled) void refresh()
  })
}
async function closeCreate() {
  if (submitting.value) return
  open.value = false
  error.value = ''
  if (result.value) {
    connections.value = [{ connection_id: result.value.connection_id }]
    result.value = null
    highlighted.value = true
    clearTimeout(highlightTimer)
    highlightTimer = setTimeout(() => { highlighted.value = false }, 2600)
    void refresh()
    // Creation replaces the trigger; move focus to the new row after the modal restores its opener.
    await nextTick()
    await nextTick()
    ;(visitLink.value[0] || copyButton.value[0])?.focus({ preventScroll: true })
  }
}

async function copyResult(token) {
  const created = result.value
  try {
    await copyText(token)
    if (result.value !== created || !alive) return
    copied.value = true
    error.value = ''
    emit('feedback', '连接码已复制，请在作业站的「密探匹配设置」中粘贴')
  } catch {
    if (result.value !== created || !alive) return
    error.value = '复制失败，请手动选择连接码复制'
    emit('feedback', error.value, true)
  }
}
const copy = item => run(async (current, owner) => {
  secret.value = ''
  revealed.value = false
  if (!props.enabled) return
  const result = await getMatchSecret(owner, item.connection_id)
  if (!current() || !props.enabled) return
  try {
    await copyText(result.token)
    if (current()) {
      copied.value = true
      clearTimeout(copyTimer)
      copyTimer = setTimeout(() => { copied.value = false }, 2000)
      emit('feedback', '连接码已复制，请在作业站的「密探匹配设置」中粘贴并选择账号。')
    }
  } catch {
    if (current()) {
      secret.value = result.token
      error.value = '复制失败，请显示连接码后选中文本手动复制。'
      emit('feedback', error.value, true)
    }
  }
})
const revoke = item => run(async (current, owner) => {
  if (!await dialog.confirm({ title: '停止作业匹配连接', message: '这个连接码将立即失效，游戏账号与档案会保留。作业站已缓存的档案需在作业站清除。', type: 'danger', confirmText: '停止连接' }) || !current()) return
  await revokeMatchConnection(owner, item.connection_id)
  if (current()) {
    secret.value = ''
    connections.value = connections.value.filter(value => value.connection_id !== item.connection_id)
    copied.value = false
    emit('feedback', '作业匹配连接已停止。')
  }
})
watch(() => props.userId, () => {
  ownerVersion++
  connections.value = []
  open.value = false
  result.value = null
  submitting.value = false
  highlighted.value = false
  copied.value = false
  secret.value = ''
  revealed.value = false
  error.value = ''
  loaded.value = false
  busy.value = false
  refresh()
}, { immediate: true, flush: 'sync' })
watch(() => props.enabled, enabled => {
  if (enabled) return
  secret.value = ''
  revealed.value = false
  const created = result.value
  open.value = false
  result.value = null
  if (created) {
    connections.value = [{ connection_id: created.connection_id }]
    void refresh()
  }
}, { flush: 'sync' })
</script>
