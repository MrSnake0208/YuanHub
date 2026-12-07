<template>
  <div>
    <IslandSidebar />
    <main id="main-content" class="adm-main">
      <div class="adm-wrap">
        <AdminPageHeader title="内测管理">
          <template v-if="data" #context>
            {{ data.campaign.accessMode === 'BETA' ? '内测模式' : modeLabels[data.campaign.accessMode] }}<span class="adm-context-sep">·</span>配置版本 <b>{{ data.configVersion }}</b>
            <span class="adm-beta-campaign"><span class="adm-context-sep">·</span>活动 {{ data.campaign.campaignId }}</span>
          </template>
          <template #actions>
            <button class="adm-icon touch-target" type="button" aria-label="刷新内测管理状态" title="刷新内测管理状态" :disabled="busy" @click="load">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
          </template>
        </AdminPageHeader>

        <section class="adm-beta-content" aria-label="内测设置" :aria-busy="busy">
          <p v-if="error" class="adm-alert" role="alert">{{ error }}</p>
          <p v-if="message" class="adm-beta-notice" role="status">{{ message }}</p>
          <div v-if="loading && !data" class="adm-pane adm-beta-skeleton" role="status">
            <span class="adm-sr-only">正在读取内测管理状态…</span>
            <i class="skeleton-fill skeleton-title" aria-hidden="true" />
            <i v-for="n in 3" :key="n" class="skeleton-fill skeleton-control" aria-hidden="true" />
          </div>
          <template v-if="data">
            <div v-if="data.campaign.localTestMode" class="adm-beta-notice" role="note">
              <b>本地内测模式</b><span>当前操作隔离活动 {{ data.campaign.campaignId }}，不会修改正式内测的快照、报名或资格。</span>
            </div>
            <div v-if="!data.configured || data.snapshotStatus !== 'READY'" class="adm-alert" role="note">
              <span><b>活动尚未初始化</b>。普通用户的受限功能默认关闭，管理员仍可直接进入。请先使用后端准备工具核实来源、导入并锁定快照；本页不能上传普通用户申请或绕过配额发资格。</span>
            </div>

            <section class="adm-pane adm-beta-panel" aria-labelledby="adm-beta-settings-title">
              <header class="adm-pane-head">
                <div>
                  <h2 id="adm-beta-settings-title">运营操作</h2>
                  <dl class="adm-beta-metrics" aria-label="名额概览">
                    <div v-for="metric in metrics" :key="metric.label"><dt>{{ metric.label }}</dt><dd>{{ metric.value }}</dd></div>
                  </dl>
                </div>
              </header>

              <div class="adm-form adm-beta-form">
                <label class="adm-field">
                  <span>本次变更原因（必填，写入审计）</span>
                  <textarea ref="reasonInput" id="beta-admin-reason" v-model.trim="reason" maxlength="300" rows="2" :disabled="busy" placeholder="例如：同步流程稳定，开放下一批候补" />
                </label>
                <section class="adm-beta-group" aria-labelledby="beta-capacity-title">
                  <h3 id="beta-capacity-title">自定义扩容</h3>
                  <form class="adm-beta-capacity-form" @submit.prevent="submitCapacity">
                    <label class="adm-field">
                      <span>目标总容量（人）</span>
                      <input id="beta-capacity-target" ref="capacityInput" v-model.number="targetCapacity" type="number" inputmode="numeric" step="1" :min="data.campaign.capacity + 1" :max="data.capacityHardLimit" :disabled="disabled" :aria-invalid="capacityError ? 'true' : 'false'" :aria-describedby="capacityError ? 'beta-capacity-hint beta-capacity-error' : 'beta-capacity-hint'" />
                    </label>
                    <button class="adm-btn adm-btn-primary" type="submit" :disabled="disabled || !capacityValid">确认扩容</button>
                  </form>
                  <p id="beta-capacity-hint">
                    <template v-if="addedCount > 0 && !capacityError">本次将新增 <b>{{ addedCount }}</b> 个公开名额。</template>
                    <template v-else>填写目标总容量后，这里会显示本次新增的公开名额。</template>
                  </p>
                  <p v-if="capacityError" id="beta-capacity-error" class="adm-beta-error" role="alert">{{ capacityError }}</p>
                  <p>已开通 {{ data.campaign.grantedCount }} + 有效预留 {{ data.campaign.reservedRemaining }} / 当前容量 {{ data.campaign.capacity }}。预留不是已使用账号；扩容只增加公开名额，Share 预留不变，已有候补按顺序递补。系统安全上限 {{ data.capacityHardLimit }} 人。</p>
                </section>

                <section class="adm-beta-group" aria-labelledby="beta-admissions-title">
                  <h3 id="beta-admissions-title">新增与候补</h3>
                  <p>候补 {{ data.waitingCount }} 人 · {{ data.campaign.admissionsPaused ? '暂停新增' : '正常新增' }}</p>
                  <p v-if="data.campaign.pauseReason">暂停说明：{{ data.campaign.pauseReason }}</p>
                  <div class="adm-beta-actions">
                    <button class="adm-btn" type="button" :disabled="disabled" @click="toggleAdmissions">{{ data.campaign.admissionsPaused ? '恢复新增' : '暂停新增' }}</button>
                  </div>
                  <p>暂停新增不延长 72 小时预留期；预留到期仍会释放，恢复后继续递补。</p>
                </section>

                <section class="adm-beta-group" aria-labelledby="beta-access-mode-title">
                  <h3 id="beta-access-mode-title">开放状态</h3>
                  <p>名额按规则自动分配，公开名额按报名顺序分配，不做逐人审核，也没有超额开通入口。</p>
                  <div class="adm-beta-actions">
                    <button class="adm-btn" type="button" :disabled="disabled || data.campaign.accessMode === 'CLOSED'" @click="changeMode('CLOSED')">维护关闭</button>
                    <button class="adm-btn" type="button" :disabled="disabled || !!data.publicOpenedAt || data.snapshotStatus !== 'READY' || data.campaign.accessMode === 'BETA'" @click="changeMode('BETA')">进入内测模式</button>
                    <button class="adm-btn" type="button" :disabled="disabled || data.campaign.accessMode === 'OPEN'" @click="changeMode('OPEN')">正式开放</button>
                  </div>
                  <p>管理员不参与内测资格与名额分配，在任意开放状态下均可直接进入普通云功能；普通用户仍按当前内测规则进入。</p>
                </section>

                <section v-if="data.campaign.localTestMode" class="adm-beta-group" aria-labelledby="adm-beta-test-title">
                  <h3 id="adm-beta-test-title">本地内测</h3>
                  <div class="adm-beta-actions">
                    <button class="adm-btn adm-beta-reset" type="button" :disabled="disabled" @click="resetLocal">重置本地内测</button>
                  </div>
                </section>
              </div>
            </section>

            <div class="adm-beta-information">
              <section class="adm-pane adm-beta-panel" aria-labelledby="adm-beta-snapshot-title">
                <header class="adm-pane-head"><h2 id="adm-beta-snapshot-title">{{ data.campaign.localTestMode ? '本地模拟快照' : 'Share 固定快照' }}</h2></header>
                <div class="adm-beta-details">
                  <dl><dt>状态</dt><dd>{{ data.snapshotStatus }}</dd><dt>版本</dt><dd>{{ data.snapshotId || '尚未配置' }}</dd><dt>名单条目</dt><dd>{{ data.campaign.localTestMode ? '全部已激活账号（模拟）' : data.snapshotCount }}</dd><dt>对应时点</dt><dd>{{ time(data.campaign.snapshotAt) }}</dd><dt>锁定时间</dt><dd>{{ time(data.snapshotLockedAt) }}</dd><dt>来源依据</dt><dd>{{ data.snapshotSourceNote || '尚未提供' }}</dd></dl>
                  <p v-if="data.campaign.localTestMode">本地测试把所有已激活账号视为预留资格用户，只用于覆盖预留与公开名额逻辑；不会读取正式 Share 快照。</p>
                  <p v-else>名单锁定后不可追加。条目数量不代表人人都有名额，首批共同预留仅 {{ data.campaign.reservedInitial }} 个。</p>
                </div>
              </section>

              <section class="adm-pane adm-beta-panel" aria-labelledby="adm-beta-maintenance-title">
                <header class="adm-pane-head"><h2 id="adm-beta-maintenance-title">期限维护</h2></header>
                <div class="adm-beta-details">
                  <dl>
                    <dt>开始</dt><dd>{{ time(data.campaign.startsAt) }}</dd>
                    <dt>预留结束</dt><dd>{{ time(data.campaign.reservedUntil) }}</dd>
                    <dt>已释放预留</dt><dd>{{ data.releasedCount }}</dd>
                    <dt>释放记录</dt><dd>{{ time(data.releasedAt) }}</dd>
                    <dt>本实例最近维护</dt><dd>{{ time(data.lastMaintenanceAt) }}</dd>
                    <dt>正式开放记录</dt><dd>{{ time(data.publicOpenedAt) }}</dd>
                  </dl>
                  <p v-if="data.lastMaintenanceError" class="adm-beta-error">{{ data.lastMaintenanceError }}</p>
                </div>
              </section>
            </div>
          </template>
        </section>
      </div>
    </main>
  </div>
</template>

<script setup>
import { RefreshCw } from '@lucide/vue'
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import { dialog } from '@/utils/dialog.js'
import '@/styles/skeleton.css'
import { getBetaAdmin, resetLocalBeta, updateBetaAdmin } from '../../api/beta.js'
import { beta } from '../../store/beta.js'
import { formatBetaTime } from '../../utils/betaAccess.js'

const modeLabels = { CLOSED: '维护关闭', BETA: '进入内测模式', OPEN: '正式开放' }
const modeConsequences = {
  CLOSED: '普通用户将暂停使用受限云功能；管理员仍可直接进入，账号和管理入口保留。',
  BETA: '进入内测后仍须满足开始时间、快照和当前容量限制。',
  OPEN: '将取消所有来源的内测资格限制，之后不能退回旧内测配额，仅可维护关闭。'
}
const data = ref(null)
const busy = ref(false)
const loading = ref(false)
let isMounted = false
const error = ref('')
const message = ref('')
const reason = ref('')
const reasonInput = ref(null)
const targetCapacity = ref(null)
const capacityInput = ref(null)
const disabled = computed(() => busy.value || !data.value?.configured || data.value.snapshotStatus !== 'READY')
const hasTargetInput = computed(() => targetCapacity.value !== null && targetCapacity.value !== '' && targetCapacity.value !== undefined)
const targetNumber = computed(() => (typeof targetCapacity.value === 'number' && Number.isInteger(targetCapacity.value) && targetCapacity.value > 0 ? targetCapacity.value : null))
const capacityError = computed(() => {
  if (!data.value || !hasTargetInput.value) return ''
  if (targetNumber.value === null) return '目标容量必须是正整数'
  if (targetNumber.value <= data.value.campaign.capacity) return '目标容量必须大于当前容量'
  if (targetNumber.value > data.value.capacityHardLimit) return '目标容量超过系统安全上限'
  return ''
})
const addedCount = computed(() => (!data.value || targetNumber.value === null ? 0 : targetNumber.value - data.value.campaign.capacity))
const capacityValid = computed(() => !!data.value && hasTargetInput.value && targetNumber.value !== null && capacityError.value === '')
const metrics = computed(() => data.value ? [
  { label: '当前容量', value: data.value.campaign.capacity }, { label: '已开通', value: data.value.campaign.grantedCount },
  { label: '公开剩余', value: data.value.campaign.publicRemaining }, { label: '有效预留', value: data.value.campaign.reservedRemaining },
  { label: '预留已用', value: data.value.reservedGrantedCount }, { label: '候补人数', value: data.value.waitingCount }
] : [])
function time(value) { return data.value?.configured ? formatBetaTime(value, data.value?.campaign.announcementTimezone) : '尚未配置' }
async function load() {
  if (busy.value) return
  busy.value = true
  loading.value = true
  error.value = ''
  try { data.value = await getBetaAdmin() } catch (e) { error.value = e.message || '内测管理状态加载失败，请刷新重试。' }
  finally { busy.value = false; loading.value = false }
}
async function mutate(action, payload, confirmation, afterSuccess) {
  if (disabled.value) return
  if (reason.value.trim().length < 2) {
    error.value = '请先填写 2～300 字的变更原因，运营操作会写入审计记录。'
    message.value = ''
    reasonInput.value?.focus()
    return
  }
  const update = { ...payload, reason: reason.value, expected_config_version: data.value.configVersion }
  busy.value = true
  let succeeded = false
  try {
    if (!await dialog.confirm(confirmation) || !isMounted) return
    error.value = ''
    message.value = ''
    data.value = await updateBetaAdmin(action, update)
    message.value = '服务器已确认变更，名额将按统一规则处理。'; reason.value = ''
    await beta.refresh()
    succeeded = true
  } catch (e) {
    if (e.status === 409 || e.status === 503) {
      try { data.value = await getBetaAdmin() } catch (_) { /* Preserve the original operation error. */ }
    }
    error.value = e.message || '变更结果暂未确认，请刷新后检查。'
  } finally { busy.value = false }
  if (succeeded && afterSuccess) await afterSuccess()
}
function toggleAdmissions() {
  const paused = !data.value.campaign.admissionsPaused
  const label = paused ? '暂停新增' : '恢复新增'
  return mutate('admissions', { paused }, {
    title: label + '？',
    message: paused ? '将暂停所有新增资格，已开通用户仍可使用。预留仍会按期释放。' : '将恢复新增资格，并优先按顺序递补已有候补。',
    confirmText: label
  })
}

function changeMode(mode) {
  return mutate('mode', { access_mode: mode }, {
    title: modeLabels[mode] + '？',
    message: modeConsequences[mode],
    confirmText: modeLabels[mode],
    type: mode === 'OPEN' ? 'danger' : 'info'
  })
}

function submitCapacity() {
  if (disabled.value || !capacityValid.value) return
  const from = data.value.campaign.capacity
  const to = targetNumber.value
  const confirmation = {
    title: '确认扩容？',
    message: [
      `当前容量 ${from} → 目标容量 ${to}`,
      `本次新增 ${to - from} 个公开名额。Share 预留不变，已有候补按顺序递补。`
    ].join('\n'),
    confirmText: '确认扩容'
  }
  return mutate('capacity', { capacity: to }, confirmation, async () => {
    targetCapacity.value = null
    await nextTick()
    capacityInput.value?.focus()
  })
}
async function resetLocal() {
  if (disabled.value || !data.value?.campaign?.localTestMode) return
  if (reason.value.trim().length < 2) {
    error.value = '请先填写 2～300 字的变更原因，重置操作会写入审计记录。'
    message.value = ''
    reasonInput.value?.focus()
    return
  }
  const resetReason = reason.value
  busy.value = true
  try {
    const confirmed = await dialog.confirm({
      title: '重置本地内测？',
      message: '这会清空本地活动的报名、资格和对应资格通知，并立即重新开放测试；正式内测数据不会变化。',
      confirmText: '重置本地内测',
      type: 'danger'
    })
    if (!confirmed || !isMounted) return
    error.value = ''
    message.value = ''
    data.value = await resetLocalBeta(resetReason)
    reason.value = ''
    message.value = '本地内测已重置，可以重新测试报名和资格分配。'
    await beta.refresh()
  } catch (e) {
    error.value = e.message || '本地内测重置失败，请刷新后检查。'
  } finally { busy.value = false }
}
onMounted(() => { isMounted = true; load() })
onBeforeUnmount(() => { isMounted = false })
</script>

<style scoped src="./betaAdminDesktop.css"></style>
<style scoped src="./betaAdminMobile.css"></style>
