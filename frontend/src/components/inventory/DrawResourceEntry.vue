<template>
  <component :is="embedded ? 'div' : 'details'" class="draw-resource-entry" :class="{ 'is-embedded': embedded, 'is-saved': !!saved }" @toggle="onToggle">
    <summary v-if="!embedded">符传快捷记账 <span>获得、使用与白金币兑换</span></summary>
    <div v-if="!embedded" class="draw-content draw-status">
      <p>请记录尚未入账的实际变动。修改当前余额请用「更新数量」。</p>
      <p v-if="loading" role="status">正在读取抽卡资源库存…</p>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-if="notice" class="action-feedback" role="status">{{ notice }}</p>
      <button v-if="!context && !loading || conflict" type="button" class="btn ghost" :disabled="locked || disabled" @click="load">重新读取库存</button>
    </div>
    <form v-if="embedded || context" :class="{ 'ledger-layout': embedded }" @submit.prevent="submit">
      <div class="draw-content" :class="{ 'ledger-input': embedded }" :inert="!!saved">
        <div v-if="embedded && action !== 'exchange'" class="draw-entry-note">
          <p :class="{ 'reserve-space': heartUse || coinUse }">只想改当前余额，请用「更新数量」。</p>
          <p v-if="action === 'use'" :class="{ 'reserve-space': !heartUse }">在密探页点「提升」会自动扣心纸，这里别再记。</p>
          <p v-if="action === 'use'" :class="{ 'reserve-space': !coinUse }">换符传请到「兑换」里记，这里别再记。</p>
        </div>
        <fieldset v-if="context" :disabled="disabled || locked || conflict">
          <div class="draw-fields">
            <label v-if="!embedded">操作<select v-model="action"><option value="gain">获得奖励</option><option value="use">使用资源</option><option value="exchange">白金币兑换</option></select></label>
            <fieldset v-if="embedded" class="resource-choice">
              <legend>{{ resourceLabel }}</legend>
              <div class="exchange-options resource-options" :class="{ 'use-resource-options': action === 'use' }">
                <label v-for="resource in resourceOptions" :key="resource.id">
                  <input v-model="fields.ticketId" type="radio" name="draw-resource" :value="resource.id" />
                  <span class="resource-option-icon" aria-hidden="true">
                    <FileText v-if="resource.id === 'xinzhi'" :size="20" />
                    <img v-else-if="!failedResourceIcons.has(resourceIcon(resource.id))" :src="resourceIcon(resource.id)" alt="" width="40" height="40" @error="fallbackItemIcon($event) || failedResourceIcons.add(resourceIcon(resource.id))" />
                    <span v-else>{{ itemName(resource.id, resource.name).slice(0, 1) }}</span>
                  </span>
                  <span class="resource-option-copy">
                    <b>{{ resource.id === 'zhuyu' ? itemName('zhuyu') + '换' + itemName('baijinbi') : itemName(resource.id, resource.name) }}</b>
                    <small>{{ resource.id === 'xinzhi' ? (isPhone ? '选密探' : '按密探扣减') : isPhone && action === 'use' ? resourceBalanceLabel(resource.id).replace('现有 ', '') : resourceBalanceLabel(resource.id) }}</small>
                  </span>
                  <span class="option-check" aria-hidden="true"><Check :size="11" /></span>
                </label>
              </div>
            </fieldset>
            <label v-else>{{ resourceLabel }}
              <select v-model="fields.ticketId">
                <option v-for="resource in resourceOptions" :key="resource.id" :value="resource.id">{{ resource.id === 'zhuyu' ? itemName('zhuyu') + '换' + itemName('baijinbi') : itemName(resource.id, resource.name) }}</option>
              </select>
            </label>
            <div v-if="!heartUse">
              <component :is="embedded ? 'div' : 'label'" class="draw-quantity-field">
                <label v-if="embedded" :for="quantityId">数量（{{ quantityUnit }}）</label>
                <template v-else>数量（{{ quantityUnit }}）</template>
                <span class="draw-quantity">
                  <button type="button" :aria-label="`减少${resourceName}数量`" :disabled="Number(fields.quantity) <= step" @click="adjust(-1)"><Minus :size="14" aria-hidden="true" /></button>
                  <input :class="{ 'field-unstyled': embedded }" :id="embedded ? quantityId : undefined" v-model="fields.quantity" type="text" inputmode="numeric" :enterkeyhint="embedded ? 'done' : undefined" @focus="embedded && $event.target.select()" :aria-label="`${resourceName}数量`" required />
                  <button type="button" :aria-label="`增加${resourceName}数量`" @click="adjust(1)"><Plus :size="14" aria-hidden="true" /></button>
                </span>
              </component>
            </div>
          </div>
          <div v-if="coinUse || (embedded && action === 'use')" class="draw-fields" :class="{ 'reserve-space': !purposeActive }" :inert="!purposeActive">
            <fieldset v-if="embedded" class="coin-purpose">
              <legend>用途</legend>
              <div class="exchange-options purpose-options">
                <label v-for="option in purposeOptions" :key="option">
                  <input v-model="purpose.choice" type="radio" :name="heartUse ? 'heart-purpose' : 'coin-purpose'" :value="option" />
                  <b>{{ option === 'other' ? '其他' : option }}</b><small v-if="option === 'other'">自行填写</small><span class="option-check" aria-hidden="true"><Check :size="11" /></span>
                </label>
              </div>
            </fieldset>
            <label v-else>用途<select v-model="purpose.choice"><option value="兑换体力">兑换体力</option><option value="商店购买">商店购买</option><option value="other">其他（自行填写）</option></select></label>
            <div v-if="customPurposeOpen || reserveCustomPurpose" class="custom-purpose" :class="{ 'reserve-space': !customPurposeOpen }" :inert="!customPurposeOpen">
              <label>自定义用途<input v-model="purpose.custom" type="text" :maxlength="embedded ? undefined : 64" :placeholder="embedded ? '选填' : '例如：购买材料'" :aria-invalid="showPurposeError || undefined" :aria-describedby="showPurposeError ? purposeErrorId : undefined" :disabled="!customPurposeOpen" :required="!embedded" @blur="purpose.touched = true" @invalid="purpose.touched = true" @keydown.enter="purpose.touched = true" /></label>
              <p v-if="showPurposeError" :id="purposeErrorId" class="draw-error" role="alert">{{ purposeError }}</p>
            </div>
          </div>
          <label v-if="!embedded && action === 'exchange' && fields.ticketId !== 'zhuyu'">兑换渠道<select v-model="fields.exchangeChannel"><option value="standard">常规 · 200 白金币/张</option><option v-if="fields.ticketId === 'fuchuan'" value="monthly-shop">月卡商店 · 1600 白金币/10 张</option></select></label>
          <fieldset v-else-if="action === 'exchange' && fields.ticketId === 'fuchuan'" class="exchange-channel">
            <legend>兑换渠道</legend>
            <div class="exchange-options">
              <label><input v-model="fields.exchangeChannel" type="radio" name="exchange-channel" value="standard" /><b>常规</b><small>200 白金币 / 张</small><span class="option-check" aria-hidden="true"><Check :size="11" /></span></label>
              <label><input v-model="fields.exchangeChannel" type="radio" name="exchange-channel" value="monthly-shop" /><b>月卡商店</b><small>10 张起 · 1600/10 张</small><span class="option-check" aria-hidden="true"><Check :size="11" /></span></label>
            </div>
          </fieldset>
          <p v-else-if="action === 'exchange'">{{ fields.ticketId === 'zhuyu' ? '每个茱萸兑换 50 白金币，仅记录已实际领取的白金币。' : '兑换渠道：常规 · 200 白金币/张' }}</p>
          <label v-if="action === 'gain'">奖励来源<input v-model="fields.source" type="text" maxlength="64" placeholder="例如：活动奖励、邮件奖励" required /></label>
          <p v-if="!embedded && coinUse" class="draw-help">兑换符传请在「兑换」中记录，避免重复扣减。</p>
          <p v-if="action === 'exchange' && fields.exchangeChannel === 'monthly-shop'" class="draw-help">每份 10 张普通符传。请按实际购买数量记录，购买资格和剩余限购次数以游戏内为准。</p>
        </fieldset>
        <HeartPaperUsePicker v-if="heartUse" :agents="agentOptions"
          :selected="heartEntries" :balances="agentContext?.balances" :error="agentOptionsError" :disabled="disabled || locked || conflict || !context"
          @change="setHeartQuantity" @retry="load()" />
      </div>
      <component :is="embedded ? 'aside' : 'div'" :class="embedded ? ['ledger-slip', `show-${slipPart}`, { 'is-open': slipOpen }] : 'draw-content'" :aria-label="embedded ? '本次变动账单' : undefined" @click.self="slipOpen = false">
        <section :class="embedded ? 'ledger-slip-body' : 'draw-summary'" :aria-label="embedded ? '余额变化明细' : undefined" :aria-live="embedded ? undefined : 'polite'">
          <h4 :class="{ 'ledger-title': embedded }">{{ embedded ? '余额变化' : '本次库存变化' }} <span v-if="!embedded && timeCheck.iso && Date.parse(timeCheck.iso) <= now" class="backfill-tag">补录</span></h4>
          <div :inert="!!saved" v-if="context && action !== 'gain'" :class="embedded ? 'ledger-time' : 'bill-time'">
            <template v-if="embedded">
              <div :id="`${timeEditorId}-label`" class="ledger-time-title">时间</div>
              <div class="ledger-time-options" role="group" :aria-labelledby="`${timeEditorId}-label`">
                <button ref="timeButton" type="button" :disabled="locked || disabled || conflict" :aria-pressed="!backfillSelected" @click="backfillSelected && restoreNow()">现在</button>
                <button type="button" :disabled="locked || disabled || conflict" :aria-pressed="backfillSelected" :aria-expanded="editingTime" :aria-controls="timeEditorId" @click="!editingTime && toggleTime()">选时间</button>
              </div>
              <p class="ledger-time-summary">{{ billTimeLabel }}</p>
            </template>
            <div v-else class="bill-time-row">
              <span>时间　{{ fields.time ? billTimeLabel : '现在 · ' + billTimeLabel }}</span>
              <button ref="timeButton" type="button" :disabled="locked || disabled || conflict" :aria-expanded="editingTime" :aria-controls="timeEditorId" @click="toggleTime">{{ editingTime ? '收起' : fields.time ? '修改' : '补录过去时间' }}</button>
              <button v-if="fields.time" type="button" :disabled="locked || disabled || conflict" @click="restoreNow">恢复为现在</button>
            </div>
            <fieldset v-if="embedded || editingTime" v-show="editingTime" :id="timeEditorId" :disabled="locked || disabled || conflict" :aria-describedby="timeCheck.error ? timeErrorId : undefined">
              <RewardDateTimePicker v-if="editingTime" inline :precise="!embedded" :disabled="locked || disabled || conflict" :date="editorTime.date" :clock="editorTime.clock"
                @update:date="setTime('date', $event)" @update:clock="setTime('clock', $event)" />
              <small v-if="cutoff !== null" class="ledger-time-note">最早可补录到 {{ formatTime((Math.floor(cutoff / timeStep) + 1) * timeStep, !embedded) }}</small>
              <small v-else-if="!timeCheck.error" class="ledger-time-note">所选资源暂无可用的补录范围</small>
            </fieldset>
            <p v-if="timeCheck.error" :id="timeErrorId" class="draw-error" role="alert">{{ timeCheck.error }}</p>
          </div>
          <div ref="ledgerDetail" :class="[embedded && 'ledger-rule draw-ledger-detail', embedded && action === 'use' && 'draw-use-ledger', heartUse && 'draw-heart-ledger']"
            :aria-live="embedded ? 'polite' : undefined">
            <template v-if="embedded">
              <p v-if="loading" role="status">正在读取抽卡资源库存…</p>
              <p v-if="error && !saved" class="draw-error" role="alert">{{ error }}</p>
              <p v-if="notice" class="action-feedback" role="status">{{ notice }}</p>
              <button v-if="!context && !loading || conflict || heartUse && agentContextError" type="button" class="btn ghost" :disabled="locked || disabled" @click="load">重新读取库存</button>
            </template>
            <template v-if="context">
              <p v-if="!saved && preview.status" role="status">{{ preview.status }}</p>
              <p v-else-if="!saved && preview.error && preview.error !== purposeError" class="draw-error"><CircleAlert :size="16" aria-hidden="true" />{{ preview.error }}</p>
              <p v-else-if="!embedded && preview.error" class="draw-help">填写用途后可查看库存变化。</p>
              <ul v-else-if="saved || !preview.error" class="draw-preview">
                <li v-for="row in saved ? saved.rows : preview.rows" :key="row.id">
                  <template v-if="embedded">
                    <img v-if="heartUse" class="xinzhi-icon" :src="xinzhiIconUrl(row.id)" :data-rarity="xinzhiRarity(row.id, agentOptionsById.get(row.id)?.rarity)"
                      alt="" width="28" height="28" @load="onXinzhiLoad" @error="fallbackXinzhiIcon($event) || ($event.currentTarget.hidden = true)" />
                    <img v-else :src="resourceIcon(row.id)" alt="" width="28" height="28" @load="showItemIcon" @error="hideFailedItemIcon" />
                    <strong class="draw-row-heading"><span>{{ row.name }}</span> <span class="draw-delta" :class="{ 'is-increase': row.count > 0 }">{{ row.count > 0 ? '+' : '−' }}{{ Math.abs(row.count).toLocaleString() }}</span></strong>
                    <span class="draw-flow">{{ row.before.toLocaleString() }} → {{ row.after.toLocaleString() }}</span>
                    <span v-if="heartUse && !saved" class="row-stepper">
                      <button type="button" :disabled="disabled || locked" :aria-label="`${row.name}少扣一张`" @click="setHeartQuantity(row, -row.count - 1)"><Minus :size="12" aria-hidden="true" /></button>
                      <input class="field-unstyled" :value="heartEntries.find(entry => entry.id === row.id)?.quantity" type="text" inputmode="numeric" enterkeyhint="done" :aria-label="`${row.name}扣几张`" :disabled="disabled || locked" @focus="$event.target.select()" @change="editRow(row, $event.target)" />
                      <button type="button" :disabled="disabled || locked || !row.after" :aria-label="`${row.name}多扣一张`" @click="setHeartQuantity(row, -row.count + 1)"><Plus :size="12" aria-hidden="true" /></button>
                    </span>
                  </template>
                  <template v-else><strong>{{ row.name }} <span>{{ row.count > 0 ? '+' : '−' }}{{ Math.abs(row.count).toLocaleString() }}</span></strong><span>{{ row.before.toLocaleString() }} → {{ row.after.toLocaleString() }}</span></template>
                </li>
              </ul>
              <div v-if="heartUse && unavailableAgents.length" class="unavailable-agents">
                <button v-for="agent in unavailableAgents" :key="agent.id" type="button" class="btn ghost" :disabled="disabled || locked"
                  @click="setHeartQuantity(agent, 0)">移除{{ agent.name }}</button>
              </div>
            </template>
            <p v-if="embedded && pending && !saving" role="status">结果尚未确认，草稿已锁定；请原样重试，确认前不要在其他入口重复记录。</p>
          </div>
        </section>
        <p v-if="!embedded && pending && !saving">结果尚未确认，草稿已锁定；请原样重试，确认前不要在其他入口重复记录。</p>
        <div v-if="embedded" class="ledger-footer">
          <p v-if="saved && error" class="undo-error" role="alert">{{ error }}</p>
          <div v-if="saved" class="saved-row" role="status"><span><Check :size="15" aria-hidden="true" />{{ saved.text }}</span><button type="button" :disabled="locked || disabled" @click="undoSaved">撤销</button></div>
          <div v-else class="slip-bar">
            <button type="button" class="slip-when" :aria-expanded="slipOpen && slipPart === 'time'" @click="openSlip('time')"><Clock :size="15" aria-hidden="true" />{{ backfillSelected ? billTimeLabel : '现在' }}</button>
            <button type="button" class="slip-open" :aria-expanded="slipOpen && slipPart === 'items'" @click="openSlip(timeCheck.error ? 'time' : 'items')">
              <span class="slip-count" :class="{ 'is-problem': slipProblem }" aria-live="polite">{{ slipSummary }}</span>
              <ChevronUp :size="16" :class="{ rotated: slipOpen && slipPart === 'items' }" aria-hidden="true" />
            </button>
          </div>
          <button v-if="saved" type="button" class="ledger-primary" :disabled="locked" @click="startNext">再记一笔</button>
          <button v-else type="submit" class="ledger-primary" :disabled="saveDisabled" :aria-describedby="saveHint ? saveHintId : undefined">{{ saving ? '正在记账…' : pending ? '原样重试' : '保存记录' }}</button>
          <p v-if="saveHint" :id="saveHintId" class="ledger-hint">{{ saveHint }}</p>
        </div>
      </component>
      <div v-if="!embedded">
        <button type="submit" class="btn primary" :disabled="saveDisabled">{{ saving ? '正在记账…' : pending ? '原样重试' : '确认记账' }}</button>
      </div>
    </form>
  </component>
</template>

<script setup>
import { createUuid } from '../../utils/createUuid.js'
import { computed, inject, nextTick, onBeforeUnmount, reactive, ref, useId, watch } from 'vue'
import { matchedRouteKey, onBeforeRouteLeave } from 'vue-router'
import { Check, ChevronUp, CircleAlert, Clock, FileText, Minus, Plus } from '@lucide/vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { auth } from '../../store/auth.js'
import { getDrawResources, recordDrawResources } from '../../api/drawResources.js'
import { deleteRecord, getCurrent } from '../../api/inventory.js'
import { getOperatorCatalog } from '../../api/operator.js'
import { fallbackXinzhiIcon, onXinzhiLoad } from '../../api/images.js'
import { xinzhiIconUrl } from '../../store/operatorCatalog.js'
import { agentMatchesGame } from '../../data/inventory/agentManifest.js'
import { fallbackItemIcon, hideFailedItemIcon, itemIconUrl as resourceIcon, itemName, showItemIcon } from '../../store/itemCatalog.js'
import { DRAW_TICKETS, drawBackfillCutoff, drawResourceName, drawResourcePreview, resourceEntrySummary } from '../../data/inventory/drawResources.js'
import { manualRewardTimestamp } from '../../data/inventory/rewardChannels.js'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'
import { entryTimeLabel } from './rewardEntryTime.js'
import HeartPaperUsePicker from './HeartPaperUsePicker.vue'
import RewardDateTimePicker from './RewardDateTimePicker.vue'
import { dialog } from '../../utils/dialog.js'

const props = defineProps({ accountId: { type: String, required: true }, userId: { type: String, required: true }, game: { type: String, required: true }, disabled: Boolean, embedded: Boolean, operation: { type: String, default: 'use' } })
const emit = defineEmits(['busy', 'recorded'])
const context = ref(null), loading = ref(false), saving = ref(false), confirming = ref(false), pending = ref(null), conflict = ref(false)
const action = ref('gain')
const freshFields = () => ({
  ticketId: 'fuchuan', heartEntries: [], quantity: '1', source: '', exchangeChannel: 'standard', time: null,
  coinPurpose: { choice: '兑换体力', custom: '', touched: false },
  heartPurpose: { choice: '化极', custom: '', touched: false }
})
const forms = reactive({ gain: freshFields(), use: freshFields(), exchange: freshFields() })
const fields = computed(() => forms[action.value])
const resourceLabel = computed(() => action.value === 'exchange' ? (props.embedded ? '换什么' : '兑换项目') : action.value === 'use' ? (props.embedded ? '用了什么' : '资源类型') : '符传类型')
const resourceOptions = computed(() => {
  if (action.value === 'use') {
    const options = [...DRAW_TICKETS, { id: 'baijinbi', name: '白金币' }, { id: 'jizhi', name: '鸡炙' }]
    if (props.embedded) options.push({ id: 'xinzhi', name: '密探心纸' })
    return options
  }
  if (action.value === 'exchange') return [...DRAW_TICKETS, { id: 'zhuyu', name: '茱萸兑换白金币' }]
  return DRAW_TICKETS
})
const failedResourceIcons = reactive(new Set())
const purposeErrorId = useId()
const quantityId = useId()
const saveHintId = useId()
const ledgerDetail = ref(null)
const draftBaselines = {}
const error = ref(''), notice = ref('')
let sequence = 0, opened = props.embedded
const locked = computed(() => saving.value || confirming.value || !!pending.value)
const coinUse = computed(() => action.value === 'use' && fields.value.ticketId === 'baijinbi')
const heartUse = computed(() => props.embedded && action.value === 'use' && fields.value.ticketId === 'xinzhi')
const agentOptions = ref(null), agentOptionsError = ref(''), agentContext = ref(null), agentContextError = ref('')
const heartEntries = computed(() => forms.use.heartEntries)
const agentIdsKey = computed(() => heartEntries.value.map(entry => entry.id).join(','))
const agentOptionsById = computed(() => new Map(agentOptions.value?.map(agent => [agent.id, agent])))
const unavailableAgents = computed(() => agentOptions.value
  ? heartEntries.value.filter(entry => !agentOptionsById.value.has(entry.id))
  : [])
const activeContext = computed(() => heartUse.value ? agentContext.value : context.value)
const purposeActive = computed(() => coinUse.value || heartUse.value)
const purpose = computed(() => heartUse.value ? fields.value.heartPurpose : fields.value.coinPurpose)
const purposeOptions = computed(() => heartUse.value ? ['化极', '觉醒', 'other'] : ['兑换体力', '商店购买', 'other'])
const customPurposeOpen = computed(() => purposeActive.value && purpose.value.choice === 'other')
const reserveCustomPurpose = computed(() => props.embedded && action.value === 'use' &&
  (fields.value.coinPurpose.choice === 'other' || fields.value.heartPurpose.choice === 'other'))
const quantityUnit = computed(() => ['baijinbi', 'zhuyu', 'jizhi'].includes(fields.value.ticketId) ? '个' : '张')
const resourceName = computed(() => drawResourceName(fields.value.ticketId))
const step = computed(() => action.value === 'exchange' && fields.value.exchangeChannel === 'monthly-shop' ? 10 : 1)
function draftFor(operation) {
  const { ticketId, heartEntries, quantity, coinPurpose, heartPurpose, exchangeChannel, source, time } = forms[operation]
  const entityType = ticketId === 'xinzhi' ? 'agent' : 'item'
  let channel = source.trim()
  if (operation === 'use') {
    const usePurpose = entityType === 'agent' ? heartPurpose : ticketId === 'baijinbi' ? coinPurpose : null
    channel = usePurpose?.choice || 'use'
    if (channel === 'other') channel = usePurpose.custom.trim() || (props.embedded ? '其他' : '')
  }
  if (operation === 'exchange') channel = exchangeChannel
  if (entityType === 'agent') return { action: operation, entityType, entries: heartEntries, channel, time }
  return { action: operation, ticketId, entityType, quantity, channel, time }
}
const draft = computed(() => draftFor(action.value))
const timeEditorId = useId(), timeErrorId = useId(), timeButton = ref(null)
const editingTime = ref(false), editorSeed = ref(null), now = ref(Date.now())
const backfillSelected = computed(() => editingTime.value || !!fields.value.time)
const editorTime = computed(() => fields.value.time || editorSeed.value)
const timeStep = props.embedded ? 60000 : 1000
const cutoff = computed(() => drawBackfillCutoff(draft.value, activeContext.value?.earliest_backfill_at))
const timeCheck = computed(() => {
  if (!fields.value.time) return {}
  let iso
  try { iso = manualRewardTimestamp(fields.value.time.date, fields.value.time.clock) }
  catch (err) {
    if (props.embedded && entryTimeLabel(fields.value.time)) return { incomplete: true }
    return { error: err.message }
  }
  if (Date.parse(iso) > now.value) return { iso, error: '发生时间不能晚于现在' }
  if (cutoff.value === null) return { iso, error: '无法确定补录范围，请确认所选资源已盘点并重新读取库存' }
  if (Date.parse(iso) <= cutoff.value) {
    const agent = heartUse.value && heartEntries.value.find(entry =>
      Date.parse(agentContext.value.earliest_backfill_at[entry.id]) === cutoff.value)
    return { iso, error: agent ? `发生时间须晚于${agent.name}心纸最近一次盘点或变动` : '发生时间须晚于所选资源最近一次盘点或变动' }
  }
  return { iso }
})
const billTimeLabel = computed(previous => {
  if (props.embedded && fields.value.time) return entryTimeLabel(fields.value.time, previous || formatTime(now.value))
  if (!fields.value.time) return formatTime(now.value)
  return timeCheck.value.iso ? formatTime(timeCheck.value.iso, !props.embedded) : '待填写'
})
function formatTime(value, seconds = false) {
  const date = new Date(value)
  const year = date.getFullYear() === new Date().getFullYear() ? '' : date.getFullYear() + '年'
  const clock = date.toTimeString().slice(0, seconds ? 8 : 5)
  return `${year}${date.getMonth() + 1}月${date.getDate()}日 ${clock}`
}
function toggleTime() {
  if (!editingTime.value) {
    const date = new Date()
    const local = new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString()
    editorSeed.value = { date: local.slice(0, 10), clock: props.embedded ? local.slice(11, 16) + ':00' : local.slice(11, 19) }
    now.value = date.getTime()
  }
  editingTime.value = !editingTime.value
}
function setTime(key, value) {
  fields.value.time = { ...editorTime.value, [key]: value }
  now.value = Date.now()
}
async function restoreNow() {
  fields.value.time = null
  editingTime.value = false
  now.value = Date.now()
  await nextTick()
  timeButton.value?.focus()
}
watch(action, () => { editingTime.value = false })
watch(context, (value, _, onCleanup) => {
  if (!value) return
  now.value = Date.now()
  const timer = window.setInterval(() => { now.value = Date.now() }, 1000)
  onCleanup(() => window.clearInterval(timer))
})
const purposeError = computed(() => {
  if (!customPurposeOpen.value) return ''
  const { channel } = draft.value
  if (!props.embedded) return !channel || channel.length > 64 ? '请填写 1–64 字的白金币用途' : ''
  if (channel.length > 64) return '用途不能超过 64 字'
  if (heartUse.value && channel.includes('派遣')) return '心纸用途不能包含「派遣」'
  return ''
})
const showPurposeError = computed(() => (props.embedded || purpose.value.touched) && !!purposeError.value)
const preview = computed(() => {
  if (props.embedded && purposeError.value) return { error: purposeError.value }
  if (heartUse.value) {
    if (agentOptionsError.value) return { status: '重新读取心纸库存后可继续记账。' }
    if (agentContextError.value) return { error: agentContextError.value }
    if (!agentOptions.value) return { status: '正在读取心纸库存…' }
    if (unavailableAgents.value.length) {
      const { name } = unavailableAgents.value[0]
      return { error: `${name}心纸无可用余额，请移除后再记账。` }
    }
    if (!agentOptions.value.length) return { status: '当前账号没有已盘点且有余额的密探心纸。' }
    if (!heartEntries.value.length) return { status: '选择密探后可核对心纸余额。' }
    if (!agentContext.value) return { status: '正在核对所选密探的心纸余额…' }
  }
  try { return { rows: drawResourcePreview(draft.value, activeContext.value?.balances), error: '' } }
  catch (err) { return { rows: [], error: err.message } }
})
const slipOpen = ref(false)
const { isPhone } = useViewportTier()
const slipPart = ref('items')
function openSlip(part) {
  slipOpen.value = !(slipOpen.value && slipPart.value === part); slipPart.value = part
}
const slipProblem = computed(() => !!timeCheck.value.error || !preview.value.status && !!preview.value.error && preview.value.error !== purposeError.value)
// 扣减结果常驻底栏，不用点开也能核对。
const slipSummary = computed(() => {
  if (loading.value) return '正在读取库存…'
  if (!context.value) return '库存没读到'
  if (timeCheck.value.error) return '时间不对，点开修改'
  if (heartUse.value && !heartEntries.value.length) return '还没选密探'
  const rows = preview.value.rows || []
  if (slipProblem.value) return /不足/.test(preview.value.error) ? '库存不足' : '点开查看问题'
  if (!rows.length) return preview.value.status || preview.value.error || ''
  if (heartUse.value && rows.length > 1) return `${rows.length} 位  ` + rows.map(row => `${row.name.replace(/心纸$/, '')}−${-row.count}`).join(' ')
  return rows.map(row => rows.length > 1 ? `${row.name} ${row.count > 0 ? '+' : '−'}${Math.abs(row.count).toLocaleString()}` : `${row.name} ${row.before.toLocaleString()} → ${row.after.toLocaleString()}`).join('，')
})
// 保存后停在原处：说清用了多少、还剩多少，撤销会把内容放回来接着改
const saved = ref(null)
function savedText(rows) {
  const gain = rows.find(row => row.count > 0), spent = rows.filter(row => row.count < 0)
  if (spent.length > 1) return `${spent.length} 位心纸共用了 ${spent.reduce((sum, row) => sum - row.count, 0)} 张`
  return (gain ? `${gain.name} +${gain.count.toLocaleString()}，` : `用了 ${(-spent[0].count).toLocaleString()} ${heartUse.value ? '张' : ''}`) + `${spent[0].name}${gain ? '' : '，'}还剩 ${spent[0].after.toLocaleString()}`
}
function startNext() {
  if (!saved.value || locked.value) return
  if (heartUse.value) heartEntries.value.splice(0)
  fields.value.time = null
  editingTime.value = false
  saved.value = null
  error.value = ''
  draftBaselines[action.value] = JSON.stringify(draft.value)
  context.value = null
  void load()
}
async function undoSaved() {
  const receipt = saved.value
  if (!receipt || locked.value || props.disabled || receipt.generation !== auth.sessionGeneration || String(auth.userInfo?.id || '') !== props.userId) return
  const seq = sequence, { accountId, userId } = props
  const current = () => seq === sequence && receipt === saved.value && receipt.generation === auth.sessionGeneration &&
    props.accountId === accountId && props.userId === userId && String(auth.userInfo?.id || '') === userId
  saving.value = true
  error.value = ''
  try {
    const deleted = await deleteRecord(receipt.recordId, accountId)
    if (!current()) return
    if (deleted !== true) throw new Error('未收到删除确认，请到操作历史核对。')
    saved.value = null
    context.value = null
    emit('recorded', accountId)
  } catch (err) {
    if (current()) error.value = `撤销失败，${err.message || '请到操作历史核对。'}`
  } finally { if (seq === sequence) saving.value = false }
  if (seq === sequence && !saved.value) await load()
}
watch(error, message => { if (message && !saved.value) { slipPart.value = 'items'; slipOpen.value = true } })
const saveDisabled = computed(() => !!saved.value || !context.value || saving.value || confirming.value || props.disabled || conflict.value ||
  !pending.value && (!preview.value.rows?.length || !!timeCheck.value.error || !!timeCheck.value.incomplete))
const saveHint = computed(() => {
  if (saved.value || !saveDisabled.value || saving.value || confirming.value || loading.value || error.value) return ''
  return props.disabled ? '选择可用账号后可记账' : ''
})
function resourceBalanceLabel(id) {
  const balance = context.value?.balances?.[id]
  return Number.isInteger(balance) && balance >= 0 ? `现有 ${balance.toLocaleString()}` : '未盘点'
}
watch([error, notice], ([message, receipt]) => {
  if (props.embedded && !saved.value && props.operation === action.value && (message || receipt)) ledgerDetail.value?.scrollIntoView?.({ block: 'nearest' })
}, { flush: 'post' })
watch(locked, value => emit('busy', value), { flush: 'sync' })
watch([() => forms.exchange.ticketId, () => forms.exchange.exchangeChannel], ([ticketId, exchangeChannel]) => {
  if (ticketId !== 'fuchuan') forms.exchange.exchangeChannel = 'standard'
  else if (exchangeChannel === 'monthly-shop' && (Number(forms.exchange.quantity) < 10 || Number(forms.exchange.quantity) % 10 !== 0)) forms.exchange.quantity = '10'
})
function adjust(direction) {
  const value = Number(fields.value.quantity)
  if (Number.isInteger(value)) fields.value.quantity = String(Math.min(2147483647, Math.max(step.value, value + direction * step.value)))
}
function editRow(row, input) {
  const count = Math.min(row.before, Number(input.value))
  if (/^\d+$/.test(input.value) && count > 0) setHeartQuantity(row, count)
  input.value = heartEntries.value.find(entry => entry.id === row.id)?.quantity ?? ''
}
function setHeartQuantity(agent, quantity) {
  const index = heartEntries.value.findIndex(entry => entry.id === agent.id)
  if (quantity === 0) {
    if (index !== -1) heartEntries.value.splice(index, 1)
  } else if (index !== -1) {
    heartEntries.value[index].quantity = quantity
  } else {
    heartEntries.value.push({ id: agent.id, name: agent.name, quantity })
  }
}
async function readContext(account, user, game, agentIds) {
  const data = await (agentIds ? getDrawResources(account, user, agentIds) : getDrawResources(account, user))
  if (data.account_id !== account || data.game !== game || !Number.isSafeInteger(data.inventory_revision) || data.inventory_revision < 0 ||
    agentIds?.some(id => !Object.hasOwn(data.balances || {}, id) || !Object.hasOwn(data.earliest_backfill_at || {}, id))) {
    throw new Error('库存上下文不匹配，请重新读取')
  }
  return data
}
watch([heartUse, context], async ([isHeart, data], _, onCleanup) => {
  agentOptions.value = null
  agentOptionsError.value = ''
  if (!isHeart || !data) return
  const { accountId, userId, game } = props
  let active = true
  onCleanup(() => { active = false })
  try {
    const [current, catalog] = await Promise.all([
      getCurrent({ accountId, entityType: 'agent' }, { expectedUserId: userId, fresh: true }),
      getOperatorCatalog({ waitForFresh: true })
    ])
    if (!active) return
    const [stock] = current
    if (stock && (stock.account_id !== accountId || stock.user_id !== userId || stock.entity_type !== 'agent')) {
      throw new Error('心纸库存与当前账号不匹配')
    }
    agentOptions.value = catalog.operators.flatMap(agent => {
      const entry = stock?.entries?.[agent.id]
      return entry && Number.isInteger(entry.count) && entry.count > 0 &&
        (stock.full_baseline_at || entry.listed_baseline_at) && agentMatchesGame(agent, game)
        ? [{ ...agent, count: entry.count }] : []
    }).sort((a, b) => (b.rarity || 0) - (a.rarity || 0) || a.name.localeCompare(b.name, 'zh-CN'))
  } catch (err) {
    if (active) agentOptionsError.value = err.message || '心纸库存读取失败'
  }
})
watch([heartUse, context, () => !!agentOptions.value, agentIdsKey], async ([isHeart, data, optionsReady, ids], _, onCleanup) => {
  agentContext.value = null
  agentContextError.value = ''
  if (!isHeart || !data || !optionsReady || !ids || unavailableAgents.value.length) return
  let active = true
  onCleanup(() => { active = false })
  try {
    const next = await readContext(props.accountId, props.userId, props.game, ids.split(','))
    if (!active) return
    agentOptions.value = agentOptions.value.flatMap(agent => {
      if (!Object.hasOwn(next.balances, agent.id)) return [agent]
      const count = next.balances[agent.id]
      return count > 0 ? [{ ...agent, count }] : []
    })
    agentContext.value = next
  } catch (err) {
    if (active) agentContextError.value = err.message || '心纸余额读取失败'
  }
})
async function load({ keepError = false } = {}) {
  if (locked.value || !props.accountId || !props.userId || props.disabled) return
  const seq = ++sequence, account = props.accountId, user = props.userId, game = props.game
  context.value = null; loading.value = true; conflict.value = false
  if (!keepError) error.value = ''
  try {
    const data = await readContext(account, user, game)
    if (seq !== sequence) return
    context.value = data
  } catch (err) { if (seq === sequence) error.value = err.message || '库存读取失败' }
  finally { if (seq === sequence) loading.value = false }
}
function onToggle(event) { opened = event.currentTarget.open; if (opened && !context.value && !loading.value) load() }
async function submit() {
  if (purposeError.value) purpose.value.touched = true
  now.value = Date.now()
  if (saveDisabled.value) return
  const seq = sequence, account = props.accountId, user = props.userId
  if (!pending.value) {
    const body = {
      account_id: account, game: props.game, operation_id: createUuid(), expected_inventory_revision: activeContext.value.inventory_revision,
      action: action.value, channel: draft.value.channel
    }
    if (heartUse.value) {
      body.entity_type = 'agent'
      body.entries = heartEntries.value.map(({ id, quantity }) => ({ id, quantity: Number(quantity) }))
    } else {
      body.ticket_id = draft.value.ticketId
      body.quantity = Number(draft.value.quantity)
    }
    const rows = preview.value.rows
    if (timeCheck.value.iso) body.occurred_at = timeCheck.value.iso
    if (!props.embedded) {
      const details = rows.map(row => `${row.name} ${row.count > 0 ? '+' : '−'}${Math.abs(row.count)}，余额 ${row.after}`).join(heartUse.value ? '\n' : '；')
      confirming.value = true
      let confirmed
      try {
        confirmed = await dialog.confirm({ title: '确认本次资源记账？', message: body.occurred_at ? `补录 ${formatTime(body.occurred_at, true)}。\n${details}` : details, confirmText: '确认记账', cancelText: '返回修改' })
      } finally { if (seq === sequence) confirming.value = false }
      if (!confirmed || seq !== sequence || props.disabled) return
    }
    pending.value = body
  }
  const savedRows = preview.value.rows, generation = auth.sessionGeneration
  saving.value = true; error.value = ''; notice.value = ''
  let refreshConflict = false
  try {
    const result = await recordDrawResources(pending.value, user)
    if (seq !== sequence || generation !== auth.sessionGeneration) return
    if (result?.account_id !== account || result?.record_id !== `yuanhub:draw:${pending.value.operation_id}`) throw new Error('返回结果无法确认')
    if (pending.value.entity_type === 'agent') {
      const counts = new Map(result.entries?.map(entry => [entry.id, entry.count]))
      if (result.entity_type !== 'agent' || result.record_type !== 'resource_delta' ||
        result.entries?.length !== pending.value.entries.length ||
        !pending.value.entries.every(entry => counts.get(entry.id) === -entry.quantity)) {
        throw new Error('心纸扣减结果无法确认，请原样重试')
      }
    }
    const occurredAt = pending.value.occurred_at
    if (occurredAt && Date.parse(result.effective_at) !== Date.parse(occurredAt)) throw new Error('返回的发生时间无法确认，请原样重试')
    if (props.embedded) {
      saved.value = { rows: savedRows, text: (occurredAt ? '已记好 ' + billTimeLabel.value + ' ' : '') + savedText(savedRows), recordId: result.record_id, generation }
      slipOpen.value = false
      pending.value = null
      emit('recorded', account)
      return
    }
    notice.value = (occurredAt ? `已补录 ${formatTime(result.effective_at, true)}：` : '已记录：') + resourceEntrySummary(result.entries, result.record_type)
    if (pending.value.entity_type === 'agent') heartEntries.value.splice(0)
    pending.value = null
    fields.value.time = null
    editingTime.value = false
    draftBaselines[action.value] = JSON.stringify(draft.value)
    context.value = null
    emit('recorded', account)
  } catch (err) {
    if (seq !== sequence) return
    error.value = err.message || '记账结果无法确认'
    if ([400, 404, 409, 422].includes(err.status)) {
      pending.value = null
      refreshConflict = err.status === 409
      conflict.value = err.status !== 422
    }
  } finally { if (seq === sequence) saving.value = false }
  if (seq === sequence && !pending.value && (refreshConflict || !error.value)) await load({ keepError: refreshConflict })
}
function hasDraft() {
  return Object.keys(forms).some(operation => {
    if (saved.value && action.value === operation) return operation === 'use' && !heartUse.value && heartEntries.value.length > 0
    return operation === 'use' && heartEntries.value.length || JSON.stringify(draftFor(operation)) !== draftBaselines[operation]
  })
}
async function confirmDiscard() {
  if (locked.value) return false
  if (!hasDraft()) return true
  const seq = sequence
  const confirmed = await dialog.confirm({ title: '放弃记账草稿？', message: '本次尚未提交的内容将清空。', confirmText: '放弃草稿', cancelText: '继续填写' })
  return confirmed && seq === sequence
}
watch(() => props.operation, (value, previous) => {
  slipOpen.value = false
  if (saved.value) startNext()
  if (!props.embedded || !['use', 'exchange'].includes(value)) return
  action.value = value
  if (previous === 'gain') {
    context.value = null
    void load()
  }
})
watch(() => [props.accountId, props.userId, props.game, auth.sessionGeneration], () => {
  saved.value = null; slipOpen.value = false
  ++sequence; context.value = null; pending.value = null; loading.value = false; saving.value = false; confirming.value = false; conflict.value = false
  action.value = 'gain'; error.value = ''; notice.value = ''
  editingTime.value = false
  for (const operation of Object.keys(forms)) {
    forms[operation] = freshFields()
    draftBaselines[operation] = JSON.stringify(draftFor(operation))
  }
  if (props.embedded) action.value = ['use', 'exchange'].includes(props.operation) ? props.operation : 'use'
  if (opened) load()
}, { immediate: true, flush: 'sync' })
watch(() => props.disabled, value => {
  if (!value && opened && !context.value && !loading.value && !locked.value && !conflict.value) load()
})
function beforeUnload(event) { if (locked.value) { event.preventDefault(); event.returnValue = '' } }
window.addEventListener('beforeunload', beforeUnload)
if (inject(matchedRouteKey, null)?.value) onBeforeRouteLeave(confirmDiscard)
onBeforeUnmount(() => { ++sequence; window.removeEventListener('beforeunload', beforeUnload); emit('busy', false) })
defineExpose({ confirmDiscard, hasDraft, locked })
</script>

<style scoped>
.draw-resource-entry { margin: 16px 0; padding: 12px 16px; border: 1px solid var(--line); border-radius: 12px; color: var(--ink); background: var(--surface); }
.draw-resource-entry.is-embedded { margin: 0; padding: 0; border: 0; background: transparent; }
.is-embedded .btn { transition: none; }
.draw-status { margin-top: 16px; }
summary { cursor: pointer; font-weight: 700; }
summary span { font-weight: 400; }
p { line-height: 1.6; overflow-wrap: anywhere; }
fieldset { min-width: 0; margin: 0; padding: 0; border: 0; }
.draw-fields { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.draw-fields + :is(.draw-fields, label), .exchange-channel, .draw-help { margin-top: 12px; }
label, .custom-purpose { display: grid; align-content: start; gap: 6px; min-width: 0; }
input:not([type="radio"]), select { box-sizing: border-box; min-width: 0; width: 100%; min-height: var(--control-h); padding: 5px var(--field-native-end, 8px) 5px 8px; color: var(--ink); font: inherit; font-weight: 400; }
.draw-quantity { display: flex; gap: 8px; }
.draw-quantity input { flex: 1; text-align: center; font-variant-numeric: tabular-nums; }
.draw-quantity button { flex: 0 0 var(--control-h); min-height: var(--control-h); display: grid; place-items: center; padding: 0; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); color: var(--ink); cursor: pointer; }
.exchange-channel legend, .resource-choice legend, .coin-purpose legend { margin-bottom: 6px; padding: 0; }
.exchange-options { display: flex; flex-wrap: wrap; gap: 8px; }
.exchange-options label { display: inline-flex; align-items: center; gap: 8px; min-height: var(--control-h-sm); max-width: 100%; padding: 6px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); cursor: pointer; transition: color .15s, background-color .15s; }
.exchange-options label:has(input:checked) { background: var(--cream); font-weight: 700; }
.exchange-options label:has(input:focus-visible) { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.exchange-options label:has(input:disabled) { cursor: not-allowed; }
.exchange-options input { flex: none; margin: 0; }
.draw-summary { margin: 16px 0; padding: 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--cream); }
.draw-summary h4 { margin: 0 0 8px; font-size: 14px; }
.draw-preview { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 160px), 1fr)); gap: 8px 16px; margin: 0; padding: 0; list-style: none; }
.draw-preview li { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 8px; font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
.draw-preview li > span, .draw-help { color: var(--ink-60); }
.draw-summary p, .custom-purpose p { margin: 0; }
.draw-error { color: var(--theme-danger-text, var(--rouge)); }
.draw-summary .draw-error { display: flex; align-items: baseline; gap: 8px; }
.draw-error svg { flex: none; align-self: center; }
[aria-invalid="true"] { border-color: var(--theme-danger-text, var(--rouge)); }
:is(input:not([type="radio"]), select, button, summary):focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
button:disabled { opacity: .5; cursor: not-allowed; }
.is-embedded .ledger-input > :is(.draw-entry-note, fieldset) { max-width: 520px; }
.is-embedded .draw-entry-note { display: grid; margin: 0 0 16px; padding: 12px; border-radius: 10px; background: var(--cream); color: var(--ink-60); font-size: 13px; }
.draw-entry-note p { grid-area: 1 / 1; margin: 0; }
.reserve-space { visibility: hidden; }
.is-embedded .draw-fields { grid-template-columns: minmax(0, 1fr); gap: 16px; }
.is-embedded .draw-fields + :is(.draw-fields, p), .is-embedded .exchange-channel { margin-top: 16px; }
.is-embedded :is(label, legend) { font: 600 13px/1.5 var(--font-b); }
.is-embedded .draw-quantity-field { display: grid; align-content: start; gap: 6px; min-width: 0; }
.is-embedded :is(input:not([type="radio"]), select) { padding: 5px var(--field-native-end, 10px) 5px 10px; border-radius: 10px; font: 400 14px var(--font-b); }
.is-embedded .draw-quantity { width: min(176px, 100%); gap: 4px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
.is-embedded .draw-quantity button { flex-basis: 36px; min-height: 36px; border: 0; border-radius: 8px; background: transparent; transition: background-color .15s; }
.is-embedded .draw-quantity button:hover:not(:disabled) { background: var(--cream); }
.is-embedded .draw-quantity input { min-height: 36px; padding: 4px; border: 0; border-inline: 1px solid var(--line); border-radius: 0; background: var(--field-bg); }
.is-embedded .draw-quantity button:focus-visible { outline-offset: -3px; }
.is-embedded .draw-quantity:has(input:focus) { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: -2px; }
.is-embedded :is(.draw-quantity, .row-stepper) input:focus { outline: none; }
.is-embedded .exchange-options { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
.is-embedded :is(.purpose-options, .resource-options) { grid-template-columns: repeat(3, minmax(0, 1fr)); }
.is-embedded .resource-options.use-resource-options { grid-template-columns: repeat(auto-fit, minmax(min(100%, 144px), 1fr)); }
.is-embedded .exchange-options label {
  position: relative;
  display: grid;
  align-content: center;
  gap: 2px;
  min-height: 52px;
  padding: 8px 28px 8px 12px;
  border: 0;
  border-radius: 12px;
  box-shadow: inset 0 0 0 1px var(--line);
}
.is-embedded .exchange-options label:hover { background: var(--cream); }
.is-embedded .exchange-options label:has(input:checked) { box-shadow: inset 0 0 0 1.5px var(--theme-focus, var(--tea)); }
.is-embedded .exchange-options small { color: var(--ink-60); font-size: 12px; font-weight: 400; font-variant-numeric: tabular-nums; }
.is-embedded .exchange-options input { position: absolute; width: 1px; height: 1px; clip-path: inset(50%); }
.is-embedded .resource-options label { grid-template-columns: 40px minmax(0, 1fr); align-items: center; gap: 8px; min-height: 56px; padding: 8px 24px 8px 8px; }
.is-embedded .purpose-options label { padding-inline: 8px 18px; }
.resource-option-icon { width: 40px; height: 40px; display: grid; place-items: center; overflow: hidden; border-radius: 50%; background: var(--cream); color: var(--ink); }
.resource-option-icon img { width: 100%; height: 100%; object-fit: contain; }
.resource-option-copy { display: grid; gap: 2px; overflow-wrap: anywhere; }
.resource-option-copy b { font-size: 14px; line-height: 1.35; }
.option-check { position: absolute; top: 8px; right: 8px; display: none; width: 16px; height: 16px; place-items: center; border-radius: 50%; background: var(--tea); color: var(--on-strong); }
.exchange-options label:has(input:checked) .option-check { display: grid; }
.is-embedded .draw-help, .is-embedded .draw-ledger-detail p { margin: 0; font-size: 13px; }
.is-embedded fieldset > .draw-help { margin-top: 12px; }
.draw-ledger-detail { display: grid; gap: 12px; }
.draw-use-ledger { min-height: 60px; align-content: start; }
.bill-time { margin-bottom: 12px; font-size: 13px; }
.bill-time-row { display: flex; flex-wrap: wrap; align-items: center; gap: 0 8px; }
.bill-time-row > span { margin-inline-end: auto; font-variant-numeric: tabular-nums; }
.bill-time-row button { min-width: 32px; min-height: 36px; padding: 0 4px; color: var(--theme-strong-text, var(--tea)); background: transparent; border: 0; cursor: pointer; }
.bill-time small { color: var(--ink-60); }
.backfill-tag { margin-inline-start: 8px; padding: 2px 8px; border-radius: 999px; background: var(--paper); color: var(--theme-strong-text, var(--tea)); font: 600 12px/1.5 var(--font-b); }
.draw-ledger-detail button { justify-self: start; min-height: 36px; padding-block: 8px; }
.draw-ledger-detail .draw-error { display: flex; align-items: center; gap: 8px; }
.is-embedded .draw-preview { grid-template-columns: minmax(0, 1fr); gap: 12px; }
.is-embedded .draw-preview li { display: grid; grid-template-columns: 28px minmax(0, 1fr); align-items: center; gap: 0 8px; font-size: 13px; }
.is-embedded .draw-preview img { object-fit: contain; }
.draw-row-heading { grid-column: 2; display: flex; justify-content: space-between; gap: 8px; }
.draw-delta { color: var(--theme-danger-text, var(--rouge)); }
.draw-delta.is-increase { color: var(--theme-success-text, oklch(from var(--tea) l c 145)); }
.draw-flow { grid-column: 2 / -1; font-size: 12px; }
.draw-heart-ledger { block-size: 160px; overflow-y: auto; }
.unavailable-agents { display: flex; flex-wrap: wrap; gap: 8px; }
@media (max-width: 767px) {
  summary span { display: block; margin-top: 4px; font-size: 13px; }
  .draw-fields { grid-template-columns: minmax(0, 1fr); }
  input:not([type="radio"]), select { font-size: 16px; }
  .is-embedded :is(input:not([type="radio"]), select) { font-size: 16px; }
  .is-embedded .resource-options { grid-template-columns: minmax(0, 1fr); }
}
@media (prefers-reduced-motion: reduce) {
  .exchange-options label, .is-embedded .draw-quantity button { transition: none; }
}
.saved-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 36px; font-size: 13px; }
.saved-row svg { margin-right: 5px; vertical-align: -2px; }
.saved-row button { position: relative; flex: none; min-height: 30px; padding: 0 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); font: 600 13px var(--font-b); }
.row-stepper { display: inline-flex; align-items: center; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); }
.row-stepper button { position: relative; display: grid; place-items: center; width: 36px; height: 36px; border: 0; background: transparent; color: var(--ink-60); cursor: pointer; }
.row-stepper button::after { content: ""; position: absolute; inset: -7px 0; }
.row-stepper button:disabled { opacity: .4; cursor: not-allowed; }
.is-embedded .draw-heart-ledger { block-size: auto; }
.is-embedded .draw-heart-ledger .draw-preview li { grid-template-columns: 28px minmax(0, 1fr) auto; }
.is-embedded .draw-heart-ledger .row-stepper { grid-area: 1 / 3 / span 2; }
.is-embedded .draw-heart-ledger .draw-delta { display: none; }
.is-embedded .draw-heart-ledger .draw-flow { grid-column: 2; }
.slip-bar { display: none; }
.slip-count.is-problem { color: var(--theme-danger-text, var(--rouge)); font-weight: 600; }
@media (max-width: 767px) {
  .is-embedded .use-resource-options :is(.resource-option-icon, .resource-option-icon img) { width: 28px; height: 28px; }
  .is-embedded .use-resource-options small { white-space: nowrap; font-size: 11px; letter-spacing: -.02em; }
  .is-embedded .purpose-options label { align-content: center; }
  .is-embedded .purpose-options small { display: none; }
}
.is-embedded .row-stepper input { width: 40px; min-height: 34px; padding: 0; border: 0; background: transparent; font-size: 16px; text-align: center; font-variant-numeric: tabular-nums; box-shadow: none; }
.is-embedded .row-stepper:focus-within { border-color: var(--theme-focus, var(--tea)); box-shadow: inset 0 0 0 1px var(--theme-focus, var(--tea)); }
.is-embedded .saved-row > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.is-embedded.is-saved :is(.ledger-input, .ledger-time) { opacity: .6; }
.is-embedded .undo-error { position: absolute; bottom: 100%; inset-inline: 0; margin: 0; padding: 8px 16px; background: var(--surface); color: var(--theme-danger-text, var(--rouge)); }
@media (max-width: 767px) {
  .is-embedded .draw-entry-note { margin-bottom: 8px; padding: 0; background: none; font-size: 12px; }
  .is-embedded .resource-options:not(.use-resource-options) { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .is-embedded .resource-options:not(.use-resource-options) label { grid-template-columns: minmax(0, 1fr); justify-items: center; gap: 2px; min-height: 80px; padding: 6px 2px; text-align: center; }
  .is-embedded .resource-options:not(.use-resource-options) b { font-size: 13px; }
  .is-embedded .resource-options:not(.use-resource-options) .resource-option-icon { width: 32px; height: 32px; }
  .is-embedded .resource-options.use-resource-options { grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 6px; }
  .is-embedded .use-resource-options label { grid-template-columns: minmax(0, 1fr); justify-items: center; gap: 2px; min-height: 68px; padding: 5px 0 4px; text-align: center; }
  .is-embedded .use-resource-options .resource-option-copy { gap: 0; }
  .is-embedded .use-resource-options b { white-space: nowrap; font-size: 12px; letter-spacing: -.02em; }
  .is-embedded .use-resource-options .option-check { top: -5px; right: -4px; }
  .is-embedded .resource-choice:has(.use-resource-options) legend { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .is-embedded .coin-purpose legend { float: left; width: 40px; margin: 0; line-height: 36px; }
  .is-embedded .purpose-options label { min-height: 36px; padding-block: 0; }
}
</style>
