<template>
  <div class="redeem-admin">
    <IslandSidebar />
    <main id="main-content">
      <header class="page-header page-header--mobile-context">
        <div class="wrap">
          <router-link class="page-header-back" to="/manage"><ArrowLeft :size="16" aria-hidden="true" />返回管理工作台</router-link>
          <h1 class="page-header-title">兑换码管理</h1>
        </div>
      </header>
      <div class="wrap redeem-admin-content">
        <p v-if="!permitted" role="alert">需要活动日历维护权限。</p>
        <template v-else>
          <div class="redeem-admin-toolbar" aria-label="兑换码筛选与操作">
            <div class="redeem-admin-actions">
              <label>游戏 <select v-model="gameFilter"><option value="">全部游戏</option><option v-for="game in ACCOUNT_GAMES" :key="game">{{ game }}</option></select></label>
              <label>状态 <select v-model="statusFilter"><option value="">全部状态</option><option v-for="(label, value) in statuses" :key="value" :value="value">{{ label }}</option></select></label>
              <button type="button" :disabled="!!operation" @click="load">刷新</button>
            </div>
            <div class="redeem-admin-actions">
              <button type="button" :disabled="!!operation" @click="openEditor('batch', null, $event.currentTarget)">批量粘贴</button>
              <button type="button" class="redeem-admin-primary" :disabled="!!operation" @click="openEditor('create', null, $event.currentTarget)">新增兑换码</button>
            </div>
          </div>
          <p v-if="listError" class="action-feedback" role="alert">{{ listError }}</p>
          <p v-if="listNotice" class="action-feedback" role="status">{{ listNotice }}</p>

          <section v-if="mode" class="redeem-admin-panel" aria-labelledby="redeem-editor-title">
            <h2 id="redeem-editor-title" ref="editorHeading" tabindex="-1">{{ editorTitle }}</h2>
            <form @submit.prevent="submitEditor">
              <fieldset :disabled="!!operation" class="redeem-admin-fields">
                <template v-if="mode === 'edit'">
                  <p class="redeem-admin-identity">{{ form.game }} · <code>{{ form.code }}</code></p>
                </template>
                <label v-else>游戏
                  <select v-model="form.game" required @change="form.event_id = ''; eventSearch = ''"><option v-for="game in ACCOUNT_GAMES" :key="game">{{ game }}</option></select>
                </label>
                <label v-if="mode === 'create'">兑换码
                  <input v-model.trim="form.code" required maxlength="120" spellcheck="false" autocapitalize="off">
                </label>
                <label v-if="mode === 'batch'" class="redeem-admin-wide">粘贴兑换码
                  <textarea v-model="form.batchText" required rows="5" maxlength="225000" spellcheck="false" aria-describedby="redeem-batch-format"></textarea>
                  <span id="redeem-batch-format">每行填写「兑换码 奖励说明」，也可以只填兑换码。每批最多 200 行。</span>
                </label>
                <label v-else class="redeem-admin-wide">奖励说明
                  <textarea v-model="form.rewards" rows="2" maxlength="1000"></textarea>
                </label>
                <label>开始时间（北京时间）
                  <input v-model="form.start_at" type="datetime-local" step="1">
                </label>
                <label>过期时间（北京时间）
                  <input v-model="form.expire_at" type="datetime-local" step="1">
                </label>
                <label>来源备注
                  <input v-model="form.source_note" maxlength="1000">
                </label>
                <label>来源链接
                  <input v-model.trim="form.source_url" type="url" maxlength="2048">
                </label>
                <div class="redeem-admin-wide redeem-admin-activity">
                  <label>搜索活动标题<input v-model.trim="eventSearch" type="search" maxlength="120"></label>
                  <label>关联活动
                    <select v-model="form.event_id">
                      <option value="">不关联活动</option>
                      <option v-if="form.event_id && !activityOptions.some(entry => entry.item.id === form.event_id)" :value="form.event_id">
                        {{ activityCatalog?.loading ? '正在读取已关联活动…' : '已关联活动暂不可用' }}
                      </option>
                      <option v-for="entry in activityOptions" :key="entry.item.id" :value="entry.item.id">
                        {{ entry.item.title }} · {{ entry.item.start_date }}{{ entry.enabled ? '' : '（已停用）' }}
                      </option>
                    </select>
                  </label>
                  <p v-if="activityCatalog?.loading" class="redeem-admin-wide" role="status">正在读取活动…</p>
                  <div v-else-if="activityCatalog?.error" class="redeem-admin-wide redeem-admin-actions">
                    <span role="alert">活动读取失败</span><button type="button" @click="loadActivities(form.game)">重试</button>
                  </div>
                  <p v-else-if="eventSearch && !matchingActivities.length" class="redeem-admin-wide" role="status">没有匹配的活动</p>
                </div>
                <label v-if="mode !== 'edit'" class="redeem-admin-check"><input v-model="form.enabled" type="checkbox">启用</label>
              </fieldset>
              <p v-if="editorError" class="action-feedback" role="alert">{{ editorError }}</p>
              <section v-if="batchReport && batchReport.signature === signature" class="redeem-admin-preview" aria-labelledby="redeem-batch-title">
                <h3 id="redeem-batch-title" ref="batchHeading" tabindex="-1">{{ batchReport.committed ? '新增结果' : '批量预览' }}</h3>
                <p role="status">{{ batchSummary }}</p>
                <ol aria-label="批量处理明细">
                  <li v-for="row in batchReport.rows" :key="row.row" :value="row.row">
                    <strong>{{ batchStatuses[row.status] }}</strong> · <code>{{ row.code || '兑换码为空' }}</code>
                    <span v-if="row.rewards"> · {{ row.rewards }}</span>
                    <span v-if="row.message"> · {{ row.message }}</span>
                  </li>
                </ol>
              </section>
              <div class="redeem-admin-actions redeem-admin-footer">
                <template v-if="mode === 'batch'">
                  <button v-if="!currentPreview && !currentResult" type="submit" class="redeem-admin-primary" :disabled="!!operation">{{ operation === 'preview' ? '预览中…' : '预览兑换码' }}</button>
                  <button v-if="currentPreview" type="button" class="redeem-admin-primary" :disabled="!!operation || !batchReady" @click="commitBatch">{{ operation === 'commit' ? '新增中…' : '新增 ' + batchReady + ' 条' }}</button>
                </template>
                <button v-else type="submit" class="redeem-admin-primary" :disabled="!!operation">{{ operation === 'save' ? '保存中…' : '保存兑换码' }}</button>
                <button type="button" :disabled="!!operation" @click="closeEditor">{{ currentResult ? '关闭' : '取消' }}</button>
              </div>
            </form>
          </section>

          <section aria-labelledby="redeem-admin-list-title">
            <h2 id="redeem-admin-list-title" ref="listHeading" tabindex="-1">兑换码目录</h2>
            <p v-if="operation === 'load'" role="status">正在读取兑换码…</p>
            <p v-else-if="loaded && !filtered.length">没有符合筛选条件的兑换码。</p>
            <ul class="redeem-admin-list">
              <li v-for="entry in filtered" :key="entry.item.id" class="redeem-admin-panel redeem-admin-row">
                <div class="redeem-admin-row-content">
                  <div class="redeem-admin-row-title">
                    <code>{{ entry.item.code }}</code>
                    <span>{{ entry.item.game }}</span>
                    <span class="redeem-admin-status" :data-status="entry.status">{{ statuses[entry.status] }}</span>
                  </div>
                  <p v-if="entry.item.rewards">{{ entry.item.rewards }}</p>
                  <p v-if="entry.item.event_id">关联活动 · {{ activityTitle(entry.item) }}</p>
                  <div class="redeem-admin-dates">
                    <span v-if="entry.item.start_at">{{ timeLabel(entry.item.start_at) }} 开始</span>
                    <span>{{ entry.item.expire_at ? timeLabel(entry.item.expire_at) + ' 截止' : '过期时间未知' }}</span>
                  </div>
                </div>
                <div class="redeem-admin-actions">
                  <button type="button" :disabled="!!operation" :aria-label="'编辑 ' + entry.item.code"
                    @click="openEditor('edit', entry.item, $event.currentTarget)">编辑</button>
                  <button type="button" :disabled="!!operation || !!mode" :aria-label="(entry.item.enabled ? '停用 ' : '启用 ') + entry.item.code"
                    @click="toggleEnabled(entry.item)">{{ entry.item.enabled ? '停用' : '启用' }}</button>
                </div>
              </li>
            </ul>
          </section>
        </template>
      </div>
      <SiteFooter />
    </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { ArrowLeft } from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import SiteFooter from '@/components/SiteFooter.vue'
import { listAdminActivityCalendar } from '@/api/activityCalendar.js'
import { createRedeemCode, createRedeemCodeBatch, listAdminRedeemCodes, previewRedeemCodeBatch, setRedeemCodeEnabled, updateRedeemCode } from '@/api/redeemCodes.js'
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'
import { SERVER_TIME_ZONE } from '@/data/activityCalendar.js'
import { ACCOUNT_GAMES, DEFAULT_ACCOUNT_GAME } from '@/store/activeAccount.js'
import { auth } from '@/store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '@/utils/authPermissions.js'
import { useUnsavedChanges } from '@/utils/useUnsavedChanges.js'
import '@/styles/page-header.css'

const identity = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : '')
const permitted = computed(() => !!identity.value && isFeatureEnabled(FEATURE_KEYS.REDEEM_CODES) &&
  hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.ACTIVITY_CALENDAR_WRITE))
const statuses = { available: '可用', upcoming: '未开始', expired: '已过期', disabled: '已停用' }
const batchStatuses = { ready: '待新增', created: '已新增', duplicate: '重复', invalid: '无效' }
const editorTitles = { create: '新增兑换码', edit: '编辑兑换码', batch: '批量粘贴兑换码' }
const gameFilter = ref(''), statusFilter = ref('')
const entries = ref([]), operation = ref(''), listError = ref(''), listNotice = ref(''), loaded = ref(false)
const mode = ref(''), form = ref(null), baseline = ref(''), editorError = ref('')
const editorHeading = ref(null), batchHeading = ref(null), listHeading = ref(null)
const batchReport = ref(null)
const activityCatalogs = ref({}), eventSearch = ref('')
const activityGame = computed(() => mode.value ? form.value?.game : '')
const activityCatalog = computed(() => activityCatalogs.value[activityGame.value])
const matchingActivities = computed(() => (activityCatalog.value?.items || []).filter(entry =>
  entry.item.title.toLowerCase().includes(eventSearch.value.toLowerCase())))
const activityOptions = computed(() => {
  const selected = activityCatalog.value?.items.find(entry => entry.item.id === form.value?.event_id)
  return selected && !matchingActivities.value.includes(selected) ? [selected, ...matchingActivities.value] : matchingActivities.value
})
const editorTitle = computed(() => editorTitles[mode.value])
const filtered = computed(() => entries.value.filter(entry => (!gameFilter.value || entry.item.game === gameFilter.value) &&
  (!statusFilter.value || entry.status === statusFilter.value)))
const signature = computed(() => JSON.stringify(form.value))
const currentPreview = computed(() => batchReport.value?.signature === signature.value && !batchReport.value.committed)
const currentResult = computed(() => batchReport.value?.signature === signature.value && batchReport.value.committed)
const batchReady = computed(() => batchReport.value?.rows.filter(row => row.status === 'ready').length || 0)
const batchSummary = computed(() => {
  const rows = batchReport.value.rows
  const result = batchReport.value.committed ? '已新增 ' + rows.filter(row => row.status === 'created').length + ' 条' : '待新增 ' + batchReady.value + ' 条'
  return result + ' · 重复 ' + rows.filter(row => row.status === 'duplicate').length + ' 条 · 无效 ' +
    rows.filter(row => row.status === 'invalid').length + ' 条'
})
const dirty = computed(() => !!mode.value && signature.value !== baseline.value)
const confirmDiscard = useUnsavedChanges(dirty, '兑换码编辑')
const localTimeFormat = new Intl.DateTimeFormat('en-CA', {
  timeZone: SERVER_TIME_ZONE, year: 'numeric', month: '2-digit', day: '2-digit',
  hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23'
})
let trigger, generation = 0
const current = (user, ticket) => permitted.value && identity.value === user && generation === ticket

function activityTitle(item) {
  const catalog = activityCatalogs.value[item.game]
  return catalog?.items.find(entry => entry.item.id === item.event_id)?.item.title ||
    (catalog?.loading ? '正在读取…' : '暂不可用')
}

async function loadActivities(game, fresh = false) {
  const previous = activityCatalogs.value[game]
  if (!permitted.value || !game || previous?.loading || (previous?.ready && !previous.error && !fresh)) return
  const user = identity.value, ticket = generation
  const catalog = { items: previous?.items || [], loading: true, error: false, ready: !!previous?.ready }
  activityCatalogs.value[game] = catalog
  try {
    const result = await listAdminActivityCalendar({ game })
    if (current(user, ticket)) activityCatalogs.value[game] = { items: [...result.items].reverse(), loading: false, error: false, ready: true }
  } catch {
    if (current(user, ticket)) activityCatalogs.value[game] = { ...catalog, loading: false, error: true }
  }
}

function localTime(value) {
  if (!value) return ''
  const parts = Object.fromEntries(localTimeFormat.formatToParts(new Date(value)).map(({ type, value }) => [type, value]))
  return parts.year.padStart(4, '0') + '-' + parts.month + '-' + parts.day + 'T' + parts.hour + ':' + parts.minute + ':' + parts.second
}
const timeLabel = value => localTime(value).replace('T', ' ').slice(0, 16) + '（北京时间）'
function datePayload(key) {
  const value = form.value[key]
  const original = form.value.original?.[key]
  if (!value) return null
  if (original && new Date(value + '+08:00').getTime() === Math.floor(Date.parse(original) / 1000) * 1000) return original
  return new Date(value + '+08:00').toISOString()
}

async function load() {
  if (!permitted.value || operation.value) return
  const user = identity.value, ticket = generation
  operation.value = 'load'; listError.value = ''
  try {
    const result = await listAdminRedeemCodes(user)
    if (current(user, ticket)) {
      entries.value = result.items
      loaded.value = true
      const games = new Set(result.items.filter(entry => entry.item.event_id).map(entry => entry.item.game))
      if (activityGame.value) games.add(activityGame.value)
      for (const game of games) void loadActivities(game, true)
    }
  } catch (error) {
    if (current(user, ticket)) listError.value = error?.message || '兑换码目录读取失败，请刷新'
  } finally {
    if (current(user, ticket)) operation.value = ''
  }
}

async function openEditor(next, item, source) {
  const ticket = generation
  if (operation.value || !await confirmDiscard() || generation !== ticket) return
  form.value = {
    game: item?.game || gameFilter.value || DEFAULT_ACCOUNT_GAME,
    code: item?.code || '', rewards: item?.rewards || '', batchText: '',
    source_note: item?.source_note || '', source_url: item?.source_url || '',
    event_id: item?.event_id || '',
    start_at: localTime(item?.start_at), expire_at: localTime(item?.expire_at),
    enabled: item?.enabled ?? true, original: item
  }
  baseline.value = signature.value
  trigger = source; mode.value = next; editorError.value = ''; batchReport.value = null; listNotice.value = ''; eventSearch.value = ''
  await nextTick()
  editorHeading.value?.focus()
}

function resetEditor(restoreFocus = false) {
  const source = trigger
  mode.value = ''; form.value = null; trigger = null; batchReport.value = null; editorError.value = ''
  if (restoreFocus) void nextTick(() => (source?.isConnected ? source : listHeading.value)?.focus())
}

async function closeEditor() {
  const ticket = generation
  if (!operation.value && await confirmDiscard() && generation === ticket) resetEditor(true)
}

function replaceEntry(entry) {
  const index = entries.value.findIndex(current => current.item.id === entry.item.id)
  if (index === -1) entries.value.unshift(entry)
  else entries.value[index] = entry
}

async function submitEditor() {
  if (operation.value) return
  const user = identity.value, ticket = generation
  editorError.value = ''
  try {
    const { game, code, rewards, enabled, original, batchText, source_note, source_url, event_id } = form.value
    const details = { source_note, source_url, start_at: datePayload('start_at'), expire_at: datePayload('expire_at') }
    if (mode.value !== 'edit' || event_id !== (original.event_id || '')) details.event_id = event_id || null
    if (mode.value === 'batch') {
      if (currentPreview.value || currentResult.value) return
      const items = batchText.split(/[\r\n\u2028\u2029]+/).map(line => line.trim()).filter(Boolean).map(line => {
        const separator = line.search(/\s/)
        if (separator === -1) return { code: line }
        return { code: line.slice(0, separator), rewards: line.slice(separator).trim() }
      })
      if (!items.length || items.length > 200) throw new Error('请填写 1 至 200 行兑换码')
      operation.value = 'preview'
      const payload = { ...details, game, enabled, items }
      const result = await previewRedeemCodeBatch(payload, user)
      if (!current(user, ticket)) return
      batchReport.value = { signature: signature.value, payload, rows: result.items, committed: false }
      await nextTick()
      batchHeading.value?.focus()
      return
    }
    operation.value = 'save'
    const entry = mode.value === 'edit'
      ? await updateRedeemCode(original.id, { ...details, expected_version: original.version, rewards }, user)
      : await createRedeemCode({ ...details, game, code, rewards, enabled }, user)
    if (!current(user, ticket)) return
    replaceEntry(entry)
    listNotice.value = '兑换码已保存'
    resetEditor(true)
  } catch (error) {
    if (current(user, ticket)) editorError.value = error?.message || '操作失败，请重试'
  } finally {
    if (current(user, ticket)) operation.value = ''
  }
}

async function commitBatch() {
  if (operation.value || !currentPreview.value || !batchReady.value) return
  const user = identity.value, ticket = generation, preview = batchReport.value
  operation.value = 'commit'; editorError.value = ''
  try {
    const result = await createRedeemCodeBatch(preview.payload, user)
    if (!current(user, ticket)) return
    batchReport.value = { ...preview, rows: result.items, committed: true }
    baseline.value = signature.value
    await nextTick()
    batchHeading.value?.focus()
  } catch (error) {
    if (current(user, ticket)) editorError.value = error?.message || '批量新增失败，请重试'
  } finally {
    if (current(user, ticket)) {
      operation.value = ''
      if (batchReport.value?.committed) void load()
    }
  }
}

async function toggleEnabled(item) {
  if (operation.value || mode.value) return
  const user = identity.value, ticket = generation
  operation.value = 'toggle'; listError.value = ''; listNotice.value = ''
  try {
    const entry = await setRedeemCodeEnabled(item.id, { enabled: !item.enabled, expected_version: item.version }, user)
    if (!current(user, ticket)) return
    replaceEntry(entry)
    listNotice.value = entry.item.enabled ? '兑换码已启用' : '兑换码已停用'
    if (!filtered.value.some(row => row.item.id === item.id)) {
      await nextTick()
      listHeading.value?.focus()
    }
  } catch (error) {
    if (current(user, ticket)) listError.value = error?.message || '兑换码状态更新失败，请重试'
  } finally {
    if (current(user, ticket)) operation.value = ''
  }
}

watch([identity, permitted], () => {
  generation++
  resetEditor()
  activityCatalogs.value = {}
  entries.value = []; operation.value = ''; listError.value = ''; listNotice.value = ''; loaded.value = false
  void load()
}, { immediate: true, flush: 'sync' })
watch(activityGame, game => { if (game) void loadActivities(game) })
onBeforeUnmount(() => { generation++ })
</script>

<style scoped src="./redeemAdmin.css"></style>
