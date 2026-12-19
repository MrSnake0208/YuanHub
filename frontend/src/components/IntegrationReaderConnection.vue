<template>
  <details ref="panel" class="app-block reader-connection" @toggle="onToggle">
    <summary class="app-row dev-summary">
      <span class="app-icon" aria-hidden="true"><Bot :size="19" /></span>
      <span class="app-copy">
        <span class="app-title-line">
          <strong>{{ feedback ? '反馈 AI 只读接入' : 'MaaYuan 诊断 AI 接入' }}</strong>
          <span v-if="tokens.length" class="count-pill">{{ tokens.length }} 条</span>
        </span>
        <span class="app-desc">{{ allowed ? description : '查看或撤销已创建的令牌。' }}</span>
      </span>
      <span class="row-actions">
        <span class="fold-indicator" aria-hidden="true">
          <span class="fold-closed">展开</span><span class="fold-open">收起</span>
          <ChevronDown class="fold-chev" :size="16" />
        </span>
      </span>
    </summary>
    <div class="reader-content">
      <template v-if="allowed">
        <p>使用 yuanhub-feedback MCP 时，把令牌填入 <code>{{ configKey }}</code>。</p>
        <div class="actions">
          <button class="btn-outline btn-sm" type="button" :disabled="busy || !loaded || !!created" @click="createToken">创建只读令牌</button>
          <button class="btn-outline btn-sm" type="button" @click="copyInstructions">复制接入说明</button>
        </div>
        <textarea v-if="showInstructions" aria-label="AI 接入说明" readonly :value="instructions" rows="6" />
        <div v-if="created">
          <label>仅此次显示的令牌<input ref="secretInput" readonly autocomplete="off" spellcheck="false" :value="created.token" @focus="$event.target.select()" /></label>
          <div class="actions">
            <button class="btn-outline btn-sm" type="button" @click="copyToken">复制令牌</button>
            <button class="btn-outline btn-sm" type="button" @click="created = null">我已保存</button>
          </div>
        </div>
      </template>
      <p v-if="message" role="status">{{ message }}</p>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-if="!loaded && !busy"><button class="btn-outline btn-sm" type="button" @click="loadTokens">重新加载令牌</button></p>
      <p v-else-if="!loaded" role="status">正在加载令牌…</p>
      <ul v-if="tokens.length">
        <li v-for="token in tokens" :key="token.token_id">
          <span>{{ token.name }} · {{ new Date(token.created_at).toLocaleString() }} · 编号 {{ token.token_id.slice(-6) }}</span>
          <button class="btn-text-danger btn-stop" type="button" :disabled="busy" @click="revokeToken(token)">撤销</button>
        </li>
      </ul>
      <p v-else-if="loaded">暂无有效的{{ label }}只读令牌。</p>
    </div>
  </details>
</template>

<script setup>
import { copyText } from '../utils/copyText.js'
import { Bot, ChevronDown } from '@lucide/vue'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { API_BASE } from '../api/base.js'
import { request } from '../api/request.js'
import { instanceAllows, lastInstanceRefreshFailure, refreshInstanceFeatures } from '../config/instanceFeatures.js'
import { dialog } from '../utils/dialog.js'

const props = defineProps({
  userId: { type: String, required: true },
  scope: { type: String, required: true, validator: value => ['feedback:read', 'diagnostics:read'].includes(value) },
})
const path = '/user/integration-tokens'
const tokenOptions = { auth: true, expectedUserId: props.userId }
const feedback = props.scope === 'feedback:read'
const label = feedback ? '反馈' : 'MaaYuan 诊断'
const configKey = feedback ? 'integration_token' : 'diagnostics_token'
const description = feedback
  ? '授权 AI 读取你有权查看的玩家反馈、流转记录、附件及已有分析。'
  : '授权 AI 读取所有玩家上报的诊断问题、事件摘要及截图。'
const tokens = ref([])
const created = ref(null)
const secretInput = ref(null)
const loaded = ref(false)
const busy = ref(false)
const error = ref('')
const message = ref('')
const showInstructions = ref(false)
const panel = ref(null)
const allowed = computed(() => instanceAllows('externalAnalysis'))
let generation = 0
const base = new URL(API_BASE || '/', window.location.origin).href.replace(/\/$/, '')
const instructions = feedback ? `使用 yuanhub-feedback MCP 的 feedback_list（queue=ALL）查询可见工单，用 feedback_get 读取详情，按需读取流转记录或附件。
使用 HTTP 时，基路径为 ${base}/open-api/feedback。从密钥配置 integration_token 读取令牌，向该 API 发送 Authorization: Bearer <令牌>。
GET /queue?queue=ALL&page_size=3 读取队列，GET /{id} 读取工单。已有分析使用 GET /{id}/analysis。
示例：查看最近更新的三条反馈，总结玩家遇到的问题并列出工单 ID。` : `MaaYuan 诊断只读 API：${base}/open-api/maayuan-diagnostics
从客户端密钥配置读取令牌，仅向上述 API 发送 Authorization: Bearer <令牌>。JSON 结果在 data 字段中。
1. GET /issues?status=NEW&sort=count&page_size=3 按出现次数读取待处理问题。问题 ID 在 items[].issue.id。
2. GET /issues/{id} 读取详情与近期事件 events[]。
3. GET /events/{eventId} 读取事件摘要。需要截图时，从 images[] 选择有效图片，GET /events/{eventId}/media/{assetId} 读取二进制图片。
示例：列出出现次数最多的三个待处理问题，给出资源版本、最近事件 ID 和判断依据。`

function clearSecret() {
  generation++
  created.value = null
  showInstructions.value = false
  message.value = ''
}

watch(allowed, value => { if (!value) clearSecret() }, { flush: 'sync' })
// 入口可以继续显示，令牌明文仍需限时清除，刷新失败后也不展示迟到的密钥。
watch(lastInstanceRefreshFailure, clearSecret, { flush: 'sync' })
watch(created, (item, _, onCleanup) => {
  if (!item) return
  const timer = setTimeout(clearSecret, 5 * 60 * 1000)
  onCleanup(() => clearTimeout(timer))
})
onBeforeUnmount(clearSecret)

function canReveal(attempt) {
  return panel.value?.open && generation === attempt && instanceAllows('externalAnalysis')
}

function onToggle(event) {
  if (!event.target.open) return clearSecret()
  void refreshInstanceFeatures()
  if (!loaded.value && !busy.value) loadTokens()
}

async function loadTokens() {
  busy.value = true
  error.value = ''
  try {
    const items = await request(path, tokenOptions)
    tokens.value = items.filter(item => item.enabled && (!item.expires_at || Date.parse(item.expires_at) > Date.now()) &&
      item.scopes.length === 1 && item.scopes[0] === props.scope &&
      (feedback || (item.feedback_areas?.length === 1 && item.feedback_areas[0] === 'MAAYUAN')))
    loaded.value = true
  } catch (err) {
    error.value = err.message
  } finally {
    busy.value = false
  }
}

async function createToken() {
  const attempt = generation
  if (!canReveal(attempt) || busy.value || !loaded.value || created.value) return
  busy.value = true
  error.value = ''
  message.value = ''
  try {
    const body = { name: label + ' AI', scopes: [props.scope] }
    if (!feedback) body.feedback_areas = ['MAAYUAN']
    const { token, ...item } = await request(path, { ...tokenOptions, method: 'POST', body })
    tokens.value.unshift(item)
    if (canReveal(attempt)) created.value = { token_id: item.token_id, token }
    else message.value = '令牌已创建，但明文已隐藏。若未保存，请撤销该令牌。'
  } catch (err) {
    error.value = err.message
  } finally {
    busy.value = false
  }
}

async function revokeToken(item) {
  if (!await dialog.confirm({ title: '撤销' + label + '令牌', message: '尾号 ' + item.token_id.slice(-6) + ' 的令牌将在下次请求时失效。', type: 'danger', confirmText: '撤销令牌' })) return
  busy.value = true
  error.value = ''
  try {
    await request(path + '/' + encodeURIComponent(item.token_id), { ...tokenOptions, method: 'DELETE' })
    tokens.value = tokens.value.filter(token => token.token_id !== item.token_id)
    if (created.value?.token_id === item.token_id) created.value = null
    message.value = '令牌已撤销。'
  } catch (err) {
    error.value = err.message
  } finally {
    busy.value = false
  }
}

async function copyToken() {
  const attempt = generation
  const item = created.value
  const current = () => canReveal(attempt) && created.value === item
  if (!item || !current()) return
  try {
    await copyText(item.token, current)
    if (current()) message.value = '令牌已复制，请保存到客户端的密钥配置中。'
  } catch {
    if (!current()) return
    secretInput.value?.focus()
    secretInput.value?.select()
    message.value = '请手动复制选中的令牌。'
  }
}

async function copyInstructions() {
  const attempt = generation
  if (!canReveal(attempt)) return
  try {
    await copyText(instructions)
    if (canReveal(attempt)) message.value = '接入说明已复制，可粘贴给 AI。'
  } catch {
    if (!canReveal(attempt)) return
    showInstructions.value = true
    message.value = '请在接入说明文本框中手动复制。'
  }
}
</script>

<style scoped>
.reader-content { overflow-wrap: anywhere; }
.reader-content p { margin: 0 0 8px; }
.reader-content .actions { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 12px; }
.reader-content ul { list-style: none; padding: 0; margin: 0; }
.reader-content li { display: flex; align-items: center; justify-content: space-between; gap: 12px; border-top: 1px solid var(--line); padding: 8px 0; }
.reader-content li span { min-width: 0; }
.reader-content input, .reader-content textarea { display: block; width: 100%; margin: 6px 0 10px; padding: 8px; color: var(--ink); }
</style>
