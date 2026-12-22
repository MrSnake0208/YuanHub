<template>
  <div class="mailbox-container">
    <div class="mail-quick" :class="{ 'is-empty': !mailCount && !pendingClaim }">
      <Mail :size="22" class="mail-quick-icon" aria-hidden="true" />
      <strong><span>待领<span class="mail-word">邮件</span></span> <b>{{ loaded ? mailCount : '—' }}</b> 封</strong>
      <span v-if="loaded && scheduleSummary" class="mail-summary mail-schedule-summary">{{ scheduleSummary }}</span>
      <span v-if="loaded && (mailCount || scheduleDays === 0)" class="mail-summary mail-quick-totals" :hidden="!mailCount">
        <template v-if="mailCount"><span :class="{ 'is-zero': storedTotals.coins === 0 }">{{ storedTotals.coins.toLocaleString() }} {{ itemName('baijinbi') }}</span><span class="mail-totals-separator"> · </span><span :class="{ 'is-zero': storedTotals.tickets === 0 }">{{ storedTotals.tickets.toLocaleString() }} {{ itemName('fuchuan') }}</span></template>
        <span v-if="scheduleDays === 0" class="mail-schedule-expired" hidden>月卡已到期</span>
      </span>
      <div class="mail-quick-actions">
        <button v-if="loaded && mailCount || pendingClaim" type="button" class="btn ghost" :aria-label="pendingClaim ? undefined : '记录邮件领取'" :disabled="disabled || busy || conflict" @click="pendingClaim ? panel = 'claim' : openPanel('claim')">
          <template v-if="pendingClaim">确认领取结果</template><span v-else>记录<span class="mail-claim-suffix">领取</span></span>
        </button>
        <button type="button" :class="loaded && mailCount || pendingClaim ? 'mail-manage' : 'btn ghost'" aria-label="管理邮件储备（录入／调整储备）" :disabled="disabled || locked || !loaded || conflict" @click="openPanel('manage')">管理</button>
      </div>
    </div>
    <p v-if="error && !panel" class="mail-feedback" role="alert">{{ error }}</p>
    <button v-if="accountId && !loaded && !loading || conflict" type="button" class="mail-manage" :disabled="locked || disabled" @click="reload">重新读取</button>
    <p v-if="loading" class="sr-only skeleton-status" role="status">正在读取邮件…</p>
    <InventoryQuickDialog :open="!!panel" :title="panel === 'claim' ? '记录邮件领取' : '待领邮件'" :locked="locked" :backdrop-dirty="claimDraftDirty" @close="closePanel">
      <template #default>
        <p v-if="loading" class="panel-note" role="status">正在读取邮件…</p>
        <div v-else-if="!loaded && error"><p role="alert">{{ error }}</p><button type="button" class="mail-manage" @click="reload">重新读取</button></div>
      <form v-if="panel === 'manage' && loaded" :id="`${claimId}-manage`" class="mailbox-manage-form" @submit.prevent="save">
        <fieldset aria-label="白金币邮件" class="panel-fields mail-card" :disabled="locked || disabled || conflict">
          <MailboxScheduleFields :key="`coins-${editorRevision}`" v-model="draft.white_coin_schedule" title="白金币邮件" :today="today" :coin-options="coinOptions" :has-included-mail="draft.white_coin_mails.some(row => row.coins_per_mail === draft.white_coin_schedule?.coins_per_mail && row.count > 0)" coins @status="scheduleStatus.coins = $event">
            <div class="mail-card-summary"><div><p>待领 <strong>{{ draft.white_coin_mails.reduce((sum, row) => sum + (Number(row.count) || 0), 0) }}</strong> 封</p><p v-if="draft.white_coin_mails.length === 1" class="mail-card-reward">每封 {{ draft.white_coin_mails[0].coins_per_mail }} 白金币</p><p v-else v-for="(row, index) in draft.white_coin_mails" :key="index" class="mail-card-reward">{{ row.count }} 封 · 每封 {{ row.coins_per_mail }} 白金币</p></div><button type="button" class="mail-manage" aria-label="调整白金币邮件" :aria-expanded="adjustCoins" @click="adjustCoins = !adjustCoins">{{ adjustCoins ? '收起调整' : '调整封数' }}<ChevronRight :size="14" aria-hidden="true" /></button></div>
            <div v-if="adjustCoins" class="mail-adjustments">
              <p class="panel-note">调整已有待领邮件，不会转入背包。</p>
          <div v-for="(row, index) in draft.white_coin_mails" :key="index" class="mailbox-row">
            <label>单封奖励<input v-model.number="row.coins_per_mail" :aria-label="`第${index + 1}行每封白金币`" type="number" min="0" :max="LIMIT" step="1" required inputmode="numeric" /></label>
            <div class="mail-count-field"><label :for="`${claimId}-reserve-${index}`">未领取封数</label><div class="mail-stepper">
              <button type="button" :aria-label="`减少第${index + 1}行白金币邮件一封`" :disabled="!amountValid(row.count) || row.count === 0" @click="row.count--">−</button>
              <input :id="`${claimId}-reserve-${index}`" v-model.number="row.count" :aria-label="`第${index + 1}行白金币邮件封数`" type="number" min="0" :max="LIMIT" step="1" required inputmode="numeric" />
              <button type="button" :aria-label="`增加第${index + 1}行白金币邮件一封`" :disabled="!amountValid(row.count) || row.count === LIMIT" @click="row.count++">＋</button>
            </div></div>
            <button type="button" class="mail-manage" :aria-label="`移除第${index + 1}行白金币邮件`" @click="draft.white_coin_mails.splice(index, 1)">移除</button>
          </div>
          <button type="button" class="btn ghost mail-add" :disabled="draft.white_coin_mails.length >= 20" @click="draft.white_coin_mails.push({ count: 0, coins_per_mail: 90 })"><Plus :size="16" aria-hidden="true" />添加奖励分组</button>
            </div>
          </MailboxScheduleFields>
        </fieldset>
        <fieldset aria-label="符传邮件" class="panel-fields mail-card" :disabled="locked || disabled || conflict">
          <MailboxScheduleFields :key="`tickets-${editorRevision}`" v-model="draft.fu_chuan_schedule" title="符传邮件" :today="today" :has-included-mail="draft.fu_chuan_mail_count > 0" @status="scheduleStatus.tickets = $event">
            <div class="mail-card-summary"><div><p>待领 <strong>{{ draft.fu_chuan_mail_count }}</strong> 封</p><p class="mail-card-reward">每封 3 普通符传</p></div><button type="button" class="mail-manage" aria-label="调整符传邮件" :aria-expanded="adjustTickets" @click="adjustTickets = !adjustTickets">{{ adjustTickets ? '收起调整' : '调整封数' }}<ChevronRight :size="14" aria-hidden="true" /></button></div>
            <div v-if="adjustTickets" class="mail-adjustments">
              <p class="panel-note">调整已有待领邮件，不会转入背包。</p>
<div class="mail-count-field"><label :for="`${claimId}-reserve-tickets`">未领取封数</label><div class="mail-stepper">
          <button type="button" aria-label="减少符传邮件一封" :disabled="!amountValid(draft.fu_chuan_mail_count) || draft.fu_chuan_mail_count === 0" @click="draft.fu_chuan_mail_count--">−</button>
          <input :id="`${claimId}-reserve-tickets`" v-model.number="draft.fu_chuan_mail_count" aria-label="符传邮件封数" type="number" min="0" :max="LIMIT" step="1" required inputmode="numeric" />
          <button type="button" aria-label="增加符传邮件一封" :disabled="!amountValid(draft.fu_chuan_mail_count) || draft.fu_chuan_mail_count === LIMIT" @click="draft.fu_chuan_mail_count++">＋</button>
        </div></div>
            </div>
          </MailboxScheduleFields>
        </fieldset>
        <p class="panel-note">每天北京时间 05:00 累计，到期停止；已有邮件保留。</p>
      </form>

      <form v-if="panel === 'claim' && selection" class="mailbox-claim-form" @submit.prevent="claim">
        <fieldset class="panel-fields mail-claim-fields" :disabled="locked || disabled || conflict">
          <div class="mail-claim-heading"><p class="panel-note">填写本次实际领取的封数，未领取的填 0。</p><button type="button" class="mail-manage mail-claim-fill" @click="selectAllMails">全部填入</button></div>
          <div class="mail-claim-list">
            <div v-for="(row, index) in stored.white_coin_mails" v-show="row.count > 0" :key="index" class="mail-claim-row">
              <div class="mail-claim-resource">
                <img :src="itemIconUrl('baijinbi')" alt="" class="mail-claim-icon" @load="showItemIcon" @error="hideFailedItemIcon" />
                <div><strong>{{ itemName('baijinbi') }}邮件</strong><p class="mail-claim-meta"><span>每封 {{ row.coins_per_mail }} {{ itemName('baijinbi') }}</span><span>待领 {{ row.count }} 封</span></p></div>
              </div>
              <label class="mail-claim-input">本次领取（封）<input v-model.number="selection.white_coin_mail_counts[index]" :aria-label="`第${index + 1}组白金币邮件本次领取封数`" :aria-invalid="!!claimErrors.coins[index]" :aria-describedby="claimErrors.coins[index] ? `${claimId}-coin-${index}-error` : undefined" type="number" min="0" :max="row.count" step="1" inputmode="numeric" required /></label>
              <p v-if="claimErrors.coins[index]" :id="`${claimId}-coin-${index}-error`" class="mail-claim-error" role="alert"><CircleAlert :size="14" aria-hidden="true" />{{ claimErrors.coins[index] }}</p>
            </div>
            <div v-if="stored.fu_chuan_mail_count" class="mail-claim-row">
              <div class="mail-claim-resource">
                <img :src="itemIconUrl('fuchuan')" alt="" class="mail-claim-icon" @load="showItemIcon" @error="hideFailedItemIcon" />
                <div><strong>{{ itemName('fuchuan') }}邮件</strong><p class="mail-claim-meta"><span>每封 3 张</span><span>待领 {{ stored.fu_chuan_mail_count }} 封</span></p></div>
              </div>
              <label class="mail-claim-input">本次领取（封）<input v-model.number="selection.fu_chuan_mail_count" aria-label="符传邮件本次领取封数" :aria-invalid="!!claimErrors.tickets" :aria-describedby="claimErrors.tickets ? `${claimId}-ticket-error` : undefined" type="number" min="0" :max="stored.fu_chuan_mail_count" step="1" inputmode="numeric" required /></label>
              <p v-if="claimErrors.tickets" :id="`${claimId}-ticket-error`" class="mail-claim-error" role="alert"><CircleAlert :size="14" aria-hidden="true" />{{ claimErrors.tickets }}</p>
            </div>
          </div>
        </fieldset>
        <div class="mail-claim-result" :class="{ 'is-invalid': !claimValid, 'has-reward': claimValid && (claimTotals.coins || claimTotals.tickets) }" aria-live="polite" aria-atomic="true">
          <Gift :size="28" aria-hidden="true" />
          <div><p class="panel-note">背包预计增加</p><p class="mail-claim-totals"><span>{{ claimTotals.coins.toLocaleString() }} {{ itemName('baijinbi') }}</span> · <span>{{ claimTotals.tickets.toLocaleString() }} {{ itemName('fuchuan') }}</span></p></div>
        </div>
        <p v-if="claimValid" class="panel-note">待领邮件减少 {{ selection.white_coin_mail_counts.reduce((sum, count) => sum + count, 0) + selection.fu_chuan_mail_count }} 封；剩余 {{ (storedTotals.coins - claimTotals.coins).toLocaleString() }} 白金币 · {{ (storedTotals.tickets - claimTotals.tickets).toLocaleString() }} 符传。</p>
        <p v-if="!claimValid" class="mail-claim-status is-invalid" role="alert"><CircleAlert :size="14" aria-hidden="true" />存在数量错误，暂不能确认记录。</p>
        <p v-else class="panel-note mail-claim-status"><Info :size="14" aria-hidden="true" />只记录刚领取、尚未计入当前数量的邮件。</p>
        <p v-if="error" role="alert">{{ error }}</p>
        <button v-if="conflict" type="button" class="mail-manage" @click="reload">重新读取</button>
        <p v-if="pendingClaim && !busy" role="status">领取结果尚未确认，请原样重试。</p>
        <div class="panel-actions"><button type="button" class="btn ghost" :disabled="locked" @click="closePanel">取消</button><button type="submit" class="btn primary" :disabled="busy || disabled || conflict || !claimValid || !claimTotals.coins && !claimTotals.tickets">{{ busy ? '记录中…' : pendingClaim ? '原样重试领取' : '确认记录领取' }}</button></div>
      </form>
      </template>
      <template v-if="panel === 'manage' && loaded" #footer>
        <div class="mail-manage-footer">
          <p v-if="saveHint" class="panel-note" :role="valid && !conflict ? 'status' : 'alert'">{{ saveHint }}</p>
          <p v-if="error" role="alert">{{ error }}</p>
          <button v-if="conflict || staleDay" type="button" class="mail-manage" :disabled="locked" @click="reload">重新读取</button>
          <div class="mail-footer-row"><div class="mail-manage-total" aria-live="polite"><p>合计待领 <strong>{{ draftMailCount }}</strong> 封</p><p class="mail-card-reward">{{ totals.coins.toLocaleString() }} {{ itemName('baijinbi') }} · {{ totals.tickets.toLocaleString() }} {{ itemName('fuchuan') }}</p></div>
            <div class="panel-actions"><button v-if="canSave" type="button" class="btn ghost" :disabled="locked" @click="closePanel">取消</button><button v-if="canSave" :form="`${claimId}-manage`" type="submit" class="btn primary" :disabled="locked || disabled || conflict || !valid">{{ busy ? '保存中…' : '保存设置' }}</button><button v-else type="button" class="btn primary" :disabled="locked" @click="closePanel">完成</button></div>
          </div>
        </div>
      </template>
    </InventoryQuickDialog>
  </div>
</template>
<script setup>
import { createUuid } from '../../utils/createUuid.js'
import { computed, inject, onBeforeUnmount, ref, useId, watch } from 'vue'
import { ChevronRight, CircleAlert, Gift, Info, Mail, Plus } from '@lucide/vue'
import { matchedRouteKey, onBeforeRouteLeave } from 'vue-router'
import { confirmDisplayedReads } from '../../api/readCache.js'
import { getMailboxReserve, saveMailboxReserve, claimMailboxReserve } from '../../api/mailboxReserve.js'
import { hideFailedItemIcon, itemIconUrl, itemName, showItemIcon } from '../../store/itemCatalog.js'
import { subscribeAccountEvents } from '../../store/accountEvents.js'
import MailboxScheduleFields from './MailboxScheduleFields.vue'
import { businessDate, addCalendarDays } from '../../utils/businessDay.js'
import InventoryQuickDialog from './InventoryQuickDialog.vue'
import { dialog } from '../../utils/dialog.js'

const props = defineProps({ accountId: { type: String, required: true }, userId: { type: String, required: true }, disabled: Boolean })
const emit = defineEmits(['busy', 'recorded', 'saved'])
const LIMIT = 1000000
const claimId = useId()
const empty = () => ({ white_coin_mails: [], fu_chuan_mail_count: 0, white_coin_schedule: null, fu_chuan_schedule: null })
const today = ref(businessDate()), clockDay = ref(businessDate())
const editorRevision = ref(0), scheduleStatus = ref({})
const adjustCoins = ref(false), adjustTickets = ref(false)
const staleDay = computed(() => today.value !== clockDay.value)
function resetEditors() {
  scheduleStatus.value = {}
  editorRevision.value++
}
const draft = ref(empty()), baseline = ref(''), version = ref(0), updatedAt = ref(null)
const loading = ref(false), loaded = ref(false), busy = ref(false), conflict = ref(false), error = ref('')
const panel = ref(''), selection = ref(null), pendingClaim = ref(null)
const locked = computed(() => busy.value || !!pendingClaim.value)
watch(locked, value => emit('busy', value), { flush: 'sync' })
const stored = computed(() => baseline.value ? JSON.parse(baseline.value) : empty())
const mailCount = computed(() => stored.value.white_coin_mails.reduce((sum, row) => sum + row.count, 0) + stored.value.fu_chuan_mail_count)
const storedTotals = computed(() => ({ coins: stored.value.white_coin_mails.reduce((sum, row) => sum + row.count * row.coins_per_mail, 0), tickets: stored.value.fu_chuan_mail_count * 3 }))
const claimValid = computed(() => selection.value && selection.value.white_coin_mail_counts.every((count, index) => amountValid(count) && count <= stored.value.white_coin_mails[index].count) && amountValid(selection.value.fu_chuan_mail_count) && selection.value.fu_chuan_mail_count <= stored.value.fu_chuan_mail_count)
const claimTotals = computed(() => ({ coins: selection.value?.white_coin_mail_counts.reduce((sum, count, index) => sum + (Number(count) || 0) * stored.value.white_coin_mails[index].coins_per_mail, 0) || 0, tickets: (selection.value?.fu_chuan_mail_count || 0) * 3 }))
const claimErrors = computed(() => ({
  coins: selection.value?.white_coin_mail_counts.map((count, index) => claimFieldError(count, stored.value.white_coin_mails[index].count)) || [],
  tickets: claimFieldError(selection.value?.fu_chuan_mail_count, stored.value.fu_chuan_mail_count)
}))
function claimFieldError(count, max) {
  if (Number.isInteger(count) && count > max) return `最多可领取 ${max} 封，当前多填了 ${count - max} 封`
  return amountValid(count) ? '' : `领取封数须为 0 至 ${max} 之间的整数。`
}
async function openPanel(value) {
  const token = sequence
  if (!await confirmDisplayedReads(props.accountId, ['mailbox']) || token !== sequence) return
  if (today.value !== businessDate() && !dirty.value && !locked.value) { await (loadPromise = load()); if (!loaded.value) return }
  if (props.disabled || locked.value || !loaded.value || conflict.value) return
  error.value = ''
  if (value === 'claim') resetClaimSelection()
  if (value === 'manage') { resetEditors(); adjustCoins.value = false; adjustTickets.value = false }
  panel.value = value
}
function resetClaimSelection() {
  selection.value = { white_coin_mail_counts: stored.value.white_coin_mails.map(() => 0), fu_chuan_mail_count: 0 }
}
function selectAllMails() {
  if (props.disabled || locked.value || conflict.value || !loaded.value) return
  selection.value = { white_coin_mail_counts: stored.value.white_coin_mails.map(row => row.count), fu_chuan_mail_count: stored.value.fu_chuan_mail_count }
}
async function closePanel() {
  const seq = sequence
  if (!(await confirmDiscard()) || seq !== sequence || locked.value) return
  draft.value = JSON.parse(baseline.value || JSON.stringify(empty()))
  panel.value = ''; selection.value = null; error.value = ''; resetEditors()
}
let sequence = 0
let loadPromise = null
let pendingVersion = -1, refreshPending = false, remoteTimer
const dirty = computed(() => loaded.value && (JSON.stringify(draft.value) !== baseline.value || Object.values(scheduleStatus.value).some(value => value.dirty)))
const claimDraftDirty = computed(() => panel.value === 'claim' && !dirty.value && !!selection.value &&
  (selection.value.white_coin_mail_counts.some(count => Number(count) > 0) || Number(selection.value.fu_chuan_mail_count) > 0))
const canSave = computed(() => loaded.value && (dirty.value || !updatedAt.value))
const amountValid = value => Number.isInteger(value) && value >= 0 && value <= LIMIT
const amountsValid = computed(() => amountValid(draft.value.fu_chuan_mail_count) && draft.value.white_coin_mails.length <= 20 && draft.value.white_coin_mails.every(row => amountValid(row.count) && amountValid(row.coins_per_mail)))
const coinOptions = computed(() => [...new Set(draft.value.white_coin_mails.map(row => row.coins_per_mail).filter(value => amountValid(value) && value > 0))])
const scheduleIncomplete = computed(() => Object.values(scheduleStatus.value).some(value => !value.valid))
const scheduleError = computed(() => {
  if (staleDay.value) return '已到新的一天，请重新读取后核对剩余天数和今日领取状态。'
  if (scheduleIncomplete.value) return ''
  for (const key of ['white_coin_schedule', 'fu_chuan_schedule']) {
    const value = draft.value[key]
    if (!value) continue
    if (!addCalendarDays(value.start_date, 0) || !addCalendarDays(value.end_date, 0) || value.end_date < value.start_date) return '请填写有效的月卡剩余天数。'
    if (value.start_date !== stored.value[key]?.start_date && value.start_date < today.value) return '请重新设置月卡剩余天数和今日领取状态。'
    if (key === 'white_coin_schedule' && !coinOptions.value.includes(value.coins_per_mail)) return '累计分组已变化，请在「月卡设置」选择分组，或在「调整封数」中恢复原奖励。'
  }
  return ''
})
const valid = computed(() => amountsValid.value && !scheduleIncomplete.value && !scheduleError.value)
const saveHint = computed(() => props.disabled ? '当前账号暂不可编辑。' : conflict.value ? '数据已变化，请重新读取后再修改。' : !amountsValid.value ? '封数及每封奖励须为 0 至 1000000 的整数，请展开调整修正。' : scheduleError.value)
const scheduleDays = computed(() => {
  const dates = [stored.value.white_coin_schedule, stored.value.fu_chuan_schedule].filter(Boolean).map(value => value.end_date)
  if (!dates.length) return null
  const end = dates.sort().at(-1)
  return Math.max(0, Math.round((Date.parse(end) - Date.parse(today.value)) / 86400000)) || 0
})
const scheduleSummary = computed(() => scheduleDays.value === null ? '' : scheduleDays.value ? `月卡自动累计 · 最长剩余 ${scheduleDays.value} 天` : '月卡自动累计已到期')
watch(() => draft.value.white_coin_schedule, value => {
  if (value && !draft.value.white_coin_mails.length) draft.value.white_coin_mails.push({ count: 0, coins_per_mail: value.coins_per_mail })
})
const editableSchedule = (value, coins) => value ? { start_date: value.start_date, end_date: value.end_date, ...(coins ? { coins_per_mail: value.coins_per_mail } : {}) } : null
const draftMailCount = computed(() => draft.value.white_coin_mails.reduce((sum, row) => sum + (amountValid(row.count) ? row.count : 0), 0) + (amountValid(draft.value.fu_chuan_mail_count) ? draft.value.fu_chuan_mail_count : 0))
const totals = computed(() => ({
  coins: draft.value.white_coin_mails.reduce((sum, row) => sum + (amountValid(row.count) && amountValid(row.coins_per_mail) ? row.count * row.coins_per_mail : 0), 0),
  tickets: amountValid(draft.value.fu_chuan_mail_count) ? draft.value.fu_chuan_mail_count * 3 : 0
}))
function apply(data) {
  if (data.account_id !== props.accountId) throw new Error('返回的游戏账号不匹配，请重新读取')
  draft.value = { white_coin_mails: data.white_coin_mails.map(row => ({ count: row.count, coins_per_mail: row.coins_per_mail })), fu_chuan_mail_count: data.fu_chuan_mail_count, white_coin_schedule: editableSchedule(data.white_coin_schedule, true), fu_chuan_schedule: editableSchedule(data.fu_chuan_schedule, false) }
  baseline.value = JSON.stringify(draft.value)
  version.value = data.version
  updatedAt.value = data.updated_at
  today.value = businessDate()
  clockDay.value = today.value
  resetEditors()
  loaded.value = true
  conflict.value = false
}
function mailboxErrorMessage(err, fallback, networkMessage = fallback) {
  return /Failed to fetch|NetworkError|Load failed/i.test(err.message) ? networkMessage : err.message || fallback
}
async function load(display = false) {
  const seq = ++sequence, account = props.accountId, user = props.userId
  loading.value = true
  loaded.value = false
  error.value = ''
  try {
    const data = await getMailboxReserve(account, user, display ? () => {
      if (seq === sequence && !dirty.value && !locked.value) loadPromise = load(true)
    } : undefined)
    if (seq === sequence && data.version >= pendingVersion) apply(data)
  } catch (err) {
    if (seq === sequence) error.value = mailboxErrorMessage(err, '邮箱储备读取失败', '网络连接失败，请检查连接后重试。')
  } finally {
    if (seq === sequence) loading.value = false
  }
}
async function confirmDiscard() {
  if (locked.value) return false
  if (!dirty.value) return true
  const seq = sequence
  const confirmed = await dialog.confirm({ title: '放弃未保存的邮箱储备？', message: '已保存的数据不受影响。', confirmText: '放弃修改', cancelText: '继续编辑' })
  return confirmed && seq === sequence
}
async function reload() {
  if (!(await confirmDiscard())) return
  await (loadPromise = load())
  if (loaded.value && panel.value === 'claim') resetClaimSelection()
}
async function save() {
  clockDay.value = businessDate()
  if (!loaded.value || locked.value || props.disabled || conflict.value || !canSave.value || !valid.value) return
  const seq = sequence, account = props.accountId, user = props.userId
  busy.value = true
  error.value = ''
  try {
    const manualTodayIncluded = ['coins', 'tickets'].filter(type => scheduleStatus.value[type]?.includedToday)
    const data = await saveMailboxReserve(account, user, { expected_version: version.value, ...JSON.parse(JSON.stringify(draft.value)), ...(manualTodayIncluded.length ? { manual_today_included: manualTodayIncluded } : {}) })
    if (seq === sequence) { apply(data); panel.value = ''; emit('saved', account) }
  } catch (err) {
    if (seq === sequence) {
      error.value = [400, 401, 403, 404, 409, 422].includes(err.status) ? mailboxErrorMessage(err, '保存失败，草稿已保留') : '保存结果尚未确认，请重新读取并核对储备后再修改。'
      conflict.value = err.status === 409 || ![400, 401, 403, 404, 422].includes(err.status)
    }
  } finally {
    if (seq === sequence) busy.value = false
  }
}
async function claim() {
  if (props.disabled || busy.value || conflict.value || !loaded.value || dirty.value) return
  const seq = sequence, account = props.accountId, user = props.userId
  if (!pendingClaim.value) {
    if (!claimValid.value || !claimTotals.value.coins && !claimTotals.value.tickets) return
    pendingClaim.value = { expected_version: version.value, operation_id: createUuid(), selection: JSON.parse(JSON.stringify(selection.value)) }
  }
  busy.value = true; error.value = ''
  try {
    const data = await claimMailboxReserve(account, user, pendingClaim.value)
    if (seq !== sequence) return
    if (data?.account_id !== account || !Number.isSafeInteger(data.version) || data.version <= pendingClaim.value.expected_version) throw new Error('领取结果无法确认，请原样重试')
    apply(data); pendingClaim.value = null; panel.value = ''; selection.value = null
    emit('recorded', account)
    window.dispatchEvent(new CustomEvent('yuanhub:mailbox-updated', { detail: { accountId: account, userId: user } }))
  } catch (err) {
    if (seq !== sequence) return
    error.value = mailboxErrorMessage(err, '领取结果无法确认，请原样重试')
    if ([400, 401, 403, 404, 409, 422].includes(err.status)) { pendingClaim.value = null; conflict.value = true }
  } finally { if (seq === sequence) busy.value = false }
}
watch(() => [props.accountId, props.userId], () => {
  clearTimeout(remoteTimer)
  remoteTimer = undefined
  pendingVersion = -1; refreshPending = false
  ++sequence
  resetEditors()
  draft.value = empty()
  baseline.value = ''
  version.value = 0
  updatedAt.value = null
  loaded.value = false
  loading.value = false
  busy.value = false
  pendingClaim.value = null; panel.value = ''; selection.value = null
  conflict.value = false
  error.value = ''
  emit('busy', false)
  loadPromise = props.accountId && props.userId ? load(true) : null
}, { immediate: true, flush: 'sync' })
function beforeUnload(event) {
  if (dirty.value || locked.value) { event.preventDefault(); event.returnValue = '' }
}
const refreshBlocked = computed(() => dirty.value || claimDraftDirty.value || locked.value || loading.value || props.disabled || conflict.value ||
  Object.values(scheduleStatus.value).some(value => value.editing))
function refreshIfSafe(event) {
  clockDay.value = businessDate()
  if (event?.detail && (event.detail.accountId !== props.accountId || event.detail.userId !== props.userId)) return
  if (Number.isSafeInteger(event?.detail?.version)) pendingVersion = Math.max(pendingVersion, event.detail.version)
  else if (event?.detail) refreshPending = true
  if (!props.accountId || !props.userId || refreshBlocked.value || document.visibilityState === 'hidden') return
  if (!refreshPending && pendingVersion <= version.value && today.value === clockDay.value) return
  refreshPending = false; pendingVersion = -1
  loadPromise = load().then(() => { if (loaded.value && panel.value === 'claim') resetClaimSelection() })
}
function scheduleRemoteRefresh() {
  if (remoteTimer || document.visibilityState === 'hidden') return
  remoteTimer = setTimeout(() => { remoteTimer = undefined; refreshIfSafe() }, 100)
}
const stopMailboxEvents = subscribeAccountEvents(({ event, data }) => {
  if (data?.preview || data?.account_id !== props.accountId) return
  if (event === 'mailbox_changed' && Number.isSafeInteger(data.version)) pendingVersion = Math.max(pendingVersion, data.version)
  else if (event === 'mailbox_changed' || event === 'account_stream_open' && data.reconnected) refreshPending = true
  else return
  scheduleRemoteRefresh()
})
watch(refreshBlocked, blocked => { if (!blocked && (refreshPending || pendingVersion > version.value)) scheduleRemoteRefresh() })
const refreshTimer = window.setInterval(refreshIfSafe, 30000)
window.addEventListener('focus', refreshIfSafe)
document.addEventListener('visibilitychange', refreshIfSafe)
window.addEventListener('yuanhub:mailbox-updated', refreshIfSafe)
window.addEventListener('beforeunload', beforeUnload)
if (inject(matchedRouteKey, null)?.value) onBeforeRouteLeave(confirmDiscard)
onBeforeUnmount(() => { clearTimeout(remoteTimer); stopMailboxEvents(); window.clearInterval(refreshTimer); ++sequence; document.removeEventListener('visibilitychange', refreshIfSafe); window.removeEventListener('focus', refreshIfSafe); window.removeEventListener('yuanhub:mailbox-updated', refreshIfSafe); window.removeEventListener('beforeunload', beforeUnload); emit('busy', false) })
async function openManage() {
  const seq = sequence
  await loadPromise
  if (seq === sequence) openPanel('manage')
}
defineExpose({ confirmDiscard, openManage })
</script>
<style scoped src="./mailboxReserveDesktop.css"></style>
<style scoped src="./mailboxReserveMobile.css"></style>
