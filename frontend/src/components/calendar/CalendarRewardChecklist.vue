<template>
  <p v-if="loading && !groups.length" class="calendar-hint" role="status">正在读取奖励清单…</p>
  <div v-if="readError" class="rw-feedback" role="alert">
    {{ readError }} <button type="button" @click="load">重试读取</button>
  </div>
  <section
    v-if="groups.length || (ready && maintainer)"
    class="rw-section"
    :class="{ 'is-preview': preview, 'is-saving': saving }"
    :aria-labelledby="preview ? undefined : 'calendar-rewards-title'"
    :aria-busy="saving || undefined"
  >
    <div v-if="!preview" class="rw-head">
      <div class="rw-head-main">
        <h3 id="calendar-rewards-title" class="calendar-operation-heading">奖励</h3>

        <span
          v-if="groups.length && checkable && isAllCollected"
          class="rw-complete-pill"
          role="status"
        >
          <Check :size="12" :stroke-width="2.75" aria-hidden="true" />
          已集齐 {{ collectedCount }}/{{ total }}
        </span>
        <span
          v-else-if="groups.length && checkable"
          class="rw-ratio"
          role="status"
        >
          <span class="rw-ratio-label">已获得</span>
          <strong class="rw-ratio-num">{{ collectedCount }}</strong>
          <span class="rw-ratio-sep">/</span>
          <span class="rw-ratio-total">{{ total }}</span>
        </span>
        <span v-else-if="groups.length" class="rw-ratio-static">
          共 <strong>{{ total }}</strong> 项
        </span>

        <span v-if="groups.length && checkable" class="rw-saving" :class="{ 'is-hidden': !saving }" role="status">
          <span class="rw-saving-dot" aria-hidden="true"></span>
          保存中…
        </span>
      </div>

      <div v-if="showFilterToggle || (maintainer && groups.length)" class="rw-head-actions">
        <button
          v-if="showFilterToggle"
          type="button"
          ref="filterButton"
          class="rw-filter-btn"
          :aria-pressed="onlyUncollected"
          @click="onlyUncollected = !onlyUncollected"
        >
          {{ onlyUncollected ? '查看全部' : `仅看未获 ${remainingCount}` }}
        </button>
        <RouterLink
          v-if="maintainer && groups.length"
          class="rw-edit-btn"
          :to="editTarget"
        >
          <Pencil :size="13" aria-hidden="true" />
          <span>编辑奖励</span>
        </RouterLink>
      </div>
    </div>

    <div
      v-if="!preview && groups.length && checkable"
      class="rw-progress"
      role="progressbar"
      :aria-valuenow="collectedCount"
      :aria-valuemin="0"
      :aria-valuemax="total"
      :aria-label="`已获得 ${collectedCount} / ${total} 项奖励`"
    >
      <span
        class="rw-progress-fill"
        :class="{ 'is-complete': isAllCollected }"
        :style="{ width: `${progressPercent}%` }"
      ></span>
    </div>

    <div v-if="!groups.length" class="rw-empty">
      <div class="rw-empty-copy">
        <Gift :size="16" class="rw-empty-icon" aria-hidden="true" />
        <p class="calendar-hint">本期还没有奖励清单，录入后玩家可逐项记录获得进度。</p>
      </div>
      <RouterLink class="rw-empty-btn" :to="editTarget">
        <Plus :size="15" aria-hidden="true" />
        <span>录入奖励</span>
      </RouterLink>
    </div>

    <template v-else>
      <div class="rw-ledger">
        <div
          v-for="group in visibleGroups"
          :key="group.key"
          class="rw-group"
          :class="{ 'is-group-done': checkable && group.isDone }"
        >
          <div class="rw-group-head">
            <h4 class="rw-group-title">
              <span class="rw-group-main">{{ group.parts.main }}</span>
              <span v-if="group.parts.condition" class="rw-group-cond">{{ group.parts.condition }}</span>
            </h4>
            <span
              v-if="checkable"
              class="rw-group-badge"
              :class="{ 'is-done': group.isDone }"
            >
              <Check v-if="group.isDone" :size="11" :stroke-width="2.75" aria-hidden="true" />
              <span>{{ group.collectedCount }}/{{ group.totalCount }}</span>
            </span>
            <span v-else class="rw-group-badge is-static">{{ group.totalCount }} 项</span>
          </div>

          <ul class="rw-items">
            <li v-for="(item, index) in group.items" :key="item.id || index">
              <label
                v-if="checkable"
                class="rw-chip"
                :class="{
                  'is-collected': collected.has(item.id),
                  'is-disabled': saving,
                }"
              >
                <input
                  class="rw-chip-input"
                  type="checkbox"
                  :checked="collected.has(item.id)"
                  :disabled="writeLocked"
                  @change="toggleReward(item, $event)"
                >
                <span class="rw-check" aria-hidden="true">
                  <Check v-if="collected.has(item.id)" :size="11" :stroke-width="3" />
                </span>
                <span v-if="item.type" class="rw-type">{{ item.type }}</span>
                <span class="rw-name">{{ item.name }}</span>
                <span v-if="item.amount" class="rw-amount">×{{ item.amount }}</span>
              </label>

              <span v-else class="rw-chip is-static">
                <span v-if="item.type" class="rw-type">{{ item.type }}</span>
                <span class="rw-name">{{ item.name }}</span>
                <span v-if="item.amount" class="rw-amount">×{{ item.amount }}</span>
              </span>
            </li>
          </ul>
        </div>
      </div>

      <div v-if="!preview" class="rw-foot">
        <p v-if="modeHint" class="rw-mode-hint">
          <Info :size="13" aria-hidden="true" />
          <span>{{ modeHint }}</span>
        </p>
        <p v-if="updatedAt" class="rw-source">玩家共同整理 · {{ updatedAt }}更新</p>
      </div>
      <p v-if="writeError" class="rw-feedback" role="alert">{{ writeError }}</p>
    </template>
  </section>
</template>

<script setup>
import { computed, inject, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { routeLocationKey } from 'vue-router'
import { Check, Gift, Info, Pencil, Plus } from '@lucide/vue'
import { getCalendarRewards } from '@/api/activityCalendarRewards.js'
import { calendarEnded, serverToday } from '@/data/activityCalendar.js'
import { CALENDAR_SUBSCRIPTIONS } from '@/data/activityCalendarSubscriptions.js'
import { countItems, splitGroupTitle } from '@/data/calendarRewardText.js'
import { auth } from '@/store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '@/utils/authPermissions.js'

const props = defineProps({
  event: { type: Object, default: null },
  previewGroups: { type: Array, default: null },
})

const route = inject(routeLocationKey, null)
const context = inject(CALENDAR_SUBSCRIPTIONS, null)
const resource = ref(null), loading = ref(false), readError = ref(''), writeError = ref('')
const change = ref(null), filterButton = ref(null)
let readRevision = 0
const busyControl = {}
const preview = computed(() => props.previewGroups !== null)
const id = computed(() => props.event?.id || '')
const user = computed(() => context?.identity?.value || '')
const ready = computed(() => !!resource.value && !readError.value)
const groups = computed(() => props.previewGroups ?? resource.value?.groups ?? [])
const updatedAt = computed(() => resource.value?.updated_at ? dateLabel.format(new Date(resource.value.updated_at)) : '')
const dateLabel = new Intl.DateTimeFormat('zh-CN', { timeZone: 'Asia/Shanghai', month: 'long', day: 'numeric' })
const record = computed(() => context?.byId.value[id.value])
const saving = computed(() => !!change.value)
const maintainer = computed(() => !!id.value && !!user.value && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.ACTIVITY_REWARD_WRITE))
const editTarget = computed(() => ({
  name: 'calendar-rewards', params: { eventId: id.value },
  state: { calendarReturn: { ...route?.query, event: id.value, detail: '1' } },
}))
const mode = computed(() => {
  if (!user.value || !context?.account.value || context.account.value.game !== props.event?.game) return 'readonly'
  if (record.value?.subscribed) return 'subscribed'
  if (context.loading.value || context.error.value) return 'pending'
  const now = context.now.value
  if (calendarEnded(props.event, serverToday(new Date(now)), now)) return 'expired'
  return 'unsubscribed'
})
const writeLocked = computed(() => saving.value || loading.value || !ready.value || context?.loading.value || !!context?.error.value)
const collected = computed(() => {
  const ids = new Set(record.value?.reward_collected_ids || [])
  if (change.value?.collected) ids.add(change.value.id)
  else if (change.value) ids.delete(change.value.id)
  return ids
})

async function load() {
  const revision = ++readRevision
  readError.value = ''
  if (!id.value || !user.value) return
  loading.value = true
  try {
    const result = await getCalendarRewards(id.value, user.value)
    if (revision === readRevision) resource.value = result
  } catch {
    if (revision === readRevision) readError.value = '奖励清单读取失败。'
  } finally {
    if (revision === readRevision) loading.value = false
  }
}

watch([id, user], () => {
  resource.value = null
  loading.value = false
  void load()
}, { immediate: true, flush: 'sync' })
watch(() => [context?.key?.value, context?.epoch?.value], () => {
  change.value = null
  onlyUncollected.value = false
  writeError.value = ''
  context?.setBusy(busyControl, false)
}, { flush: 'sync' })
onBeforeUnmount(() => {
  readRevision++
  change.value = null
  context?.setBusy(busyControl, false)
})

const onlyUncollected = ref(false)
const checkable = computed(() => mode.value === 'subscribed' || mode.value === 'unsubscribed')
const total = computed(() => countItems(groups.value))

function groupCount(group) {
  return group.items.filter(item => collected.value.has(item.id)).length
}

const collectedCount = computed(() =>
  groups.value.reduce((sum, group) => sum + groupCount(group), 0),
)
const remainingCount = computed(() => Math.max(0, total.value - collectedCount.value))
const isAllCollected = computed(() => total.value > 0 && collectedCount.value === total.value)
const progressPercent = computed(() => (total.value ? Math.round((collectedCount.value / total.value) * 100) : 0))
const showFilterToggle = computed(
  () => checkable.value && total.value > 0 && collectedCount.value > 0 && remainingCount.value > 0,
)

watch(showFilterToggle, available => {
  if (!available) onlyUncollected.value = false
})

const visibleGroups = computed(() => {
  const mapped = groups.value.map((group, index) => {
    const doneCount = groupCount(group)
    const items = onlyUncollected.value && checkable.value
      ? group.items.filter(item => !collected.value.has(item.id))
      : group.items
    return {
      key: index,
      parts: splitGroupTitle(group.title),
      items,
      collectedCount: doneCount,
      totalCount: group.items.length,
      isDone: group.items.length > 0 && doneCount === group.items.length,
    }
  })
  return onlyUncollected.value && checkable.value
    ? mapped.filter(group => group.items.length > 0)
    : mapped
})

const modeHint = computed(() => {
  if (mode.value === 'unsubscribed') return '勾选任意一项后会自动订阅本期。'
  if (mode.value === 'pending') return context.error.value ? '订阅状态读取失败，重试订阅后可记录进度。' : '正在读取当前账号的奖励进度…'
  if (mode.value === 'readonly') return props.event && context?.account.value && user.value
    ? `切换到${props.event.game}账号后可记录进度。`
    : '登录并选择游戏账号后可记录进度。'
  if (mode.value === 'expired') return '本期已截止，未订阅时仅可查看。'
  return ''
})

async function toggleReward(item, event) {
  const input = event.target, value = input.checked, focused = document.activeElement === input
  input.checked = collected.value.has(item.id)
  if (writeLocked.value || !checkable.value) return
  const pending = { id: item.id, collected: value }
  change.value = pending
  context.setBusy(busyControl, true)
  writeError.value = ''
  try {
    await context.collectReward(id.value, item.id, value)
  } catch (error) {
    if (change.value !== pending) return
    if (error?.status === 409 || !error?.status || error.status >= 500) {
      writeError.value = '奖励记录需要确认，已请求最新清单和订阅状态。'
      void load()
      void context.load()
    } else {
      writeError.value = error.message || '保存奖励失败，请重试。'
    }
  } finally {
    if (change.value === pending) {
      change.value = null
      context.setBusy(busyControl, false)
      await nextTick()
      if (focused && document.activeElement === document.body) {
        if (input.isConnected && !input.disabled) input.focus({ preventScroll: true })
        else filterButton.value?.focus({ preventScroll: true })
      }
    }
  }
}
</script>

<style scoped>
.rw-section {
  margin-top: 14px;
  padding-top: 14px;
  border-top: 1px solid var(--line);
}
.rw-section.is-preview {
  margin-top: 0;
  padding-top: 0;
  border-top: 0;
}

/* ---- 顶栏 ---- */
.rw-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 6px 12px;
}
.rw-head-main {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 10px;
  min-width: 0;
}
.rw-head-main .calendar-operation-heading {
  margin: 0;
}
.rw-ratio {
  display: inline-flex;
  align-items: baseline;
  gap: 2px;
  font-size: 13px;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}
.rw-ratio-label {
  margin-right: 3px;
  font-size: 12px;
}
.rw-ratio-num {
  font-family: var(--font-d);
  font-size: 14px;
  font-weight: 800;
  color: var(--theme-strong-text, var(--tea));
}
.rw-ratio-sep {
  color: var(--ink-35);
  font-size: 12px;
}
.rw-ratio-total {
  font-family: var(--font-d);
  font-size: 13px;
  font-weight: 700;
  color: var(--ink-60);
}
.rw-ratio-static {
  font-size: 12.5px;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}
.rw-ratio-static strong {
  font-family: var(--font-d);
  font-weight: 700;
  color: var(--ink);
}
.rw-complete-pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 9px;
  border: 1px solid var(--theme-success-line, color-mix(in srgb, var(--yellow-deep) 75%, var(--line)));
  border-radius: 999px;
  background: var(--theme-success-wash, color-mix(in srgb, var(--yellow) 36%, var(--surface)));
  color: var(--theme-success-text, var(--accent-strong));
  font-size: 12px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  line-height: 1.4;
}
.rw-saving {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  color: var(--theme-accent-text, var(--accent-strong));
}
.rw-saving.is-hidden {
  visibility: hidden;
}
.rw-saving-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  animation: rw-pulse 1.1s ease-in-out infinite;
}
@keyframes rw-pulse {
  0%, 100% { opacity: 0.35; }
  50% { opacity: 1; }
}

.rw-head-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}
.rw-filter-btn,
.rw-edit-btn {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 28px !important;
  padding: 3px 9px !important;
  font-size: 12px !important;
  line-height: 1.35 !important;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 0.16s ease, border-color 0.16s ease, color 0.16s ease;
}
/* 透明伪元素外扩至 ≥ 44px 触控热区 */
.rw-filter-btn::before,
.rw-edit-btn::before {
  content: "";
  position: absolute;
  inset: -8px -4px;
}
.rw-filter-btn {
  border: 1px solid var(--line) !important;
  border-radius: 999px !important;
  background: var(--surface) !important;
  color: var(--ink-60) !important;
}
.rw-filter-btn[aria-pressed="true"] {
  border-color: var(--theme-strong-text, var(--tea)) !important;
  background: var(--tea) !important;
  color: var(--on-strong) !important;
}
.rw-edit-btn {
  padding-inline: 6px !important;
  border: 1px solid transparent !important;
  border-radius: 8px !important;
  background: transparent !important;
  color: var(--theme-info-text, var(--brand-blue)) !important;
  text-decoration: none;
}

/* ---- 进度条 ---- */
.rw-progress {
  margin-top: 9px;
  height: 4px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--line) 55%, var(--cream));
  overflow: hidden;
}
.rw-progress-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: var(--theme-success-control, var(--accent));
  transition: width 0.28s var(--ease);
}
.rw-progress-fill.is-complete {
  background: var(--theme-success-line, var(--tea));
}

/* ---- 空清单（维护者） ---- */
.rw-empty {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px 14px;
  margin-top: 10px;
  padding: 12px 14px;
  border: 1px dashed var(--line);
  border-radius: 12px;
  background: color-mix(in srgb, var(--paper) 38%, var(--surface));
}
.rw-empty-copy {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  flex: 1 1 200px;
  min-width: 0;
}
.rw-empty-icon {
  flex: none;
  margin-top: 2px;
  color: var(--ink-60);
}
.rw-empty-copy .calendar-hint {
  margin: 0;
  font-size: 13px;
  line-height: 1.55;
}
.rw-empty-btn {
  position: relative;
  box-sizing: border-box;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: var(--control-h) !important;
  padding: 6px 14px !important;
  border: 1px solid var(--tea) !important;
  border-radius: 10px !important;
  background: var(--tea) !important;
  color: var(--on-strong) !important;
  font-size: 13px !important;
  font-weight: 700;
  text-decoration: none;
}
.rw-empty-btn::before {
  content: "";
  position: absolute;
  inset: -4px 0;
}

/* ---- 清单账册容器 ---- */
.rw-ledger {
  margin-top: 10px;
  border: 1px solid color-mix(in srgb, var(--line) 82%, transparent);
  border-radius: 14px;
  background: color-mix(in srgb, var(--paper) 42%, var(--surface));
  overflow: hidden;
}
.rw-section.is-preview .rw-ledger {
  margin-top: 0;
}
.rw-group {
  padding: 11px 13px 12px;
}
.rw-group + .rw-group {
  border-top: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
}
.rw-group-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 8px;
}
.rw-group-title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 6px;
  margin: 0;
  min-width: 0;
  overflow-wrap: anywhere;
  font: 700 13px/1.45 var(--font-b);
  color: var(--theme-strong-text, var(--tea));
}
.rw-group.is-group-done .rw-group-main {
  color: var(--ink-60);
}
.rw-group-cond {
  display: inline-flex;
  align-items: center;
  padding: 1px 7px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--line) 26%, transparent);
  color: var(--ink-60);
  font-size: 11px;
  font-weight: 600;
  line-height: 1.4;
}
.rw-group-badge {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-family: var(--font-d);
  font-size: 12px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  color: var(--theme-accent-text, var(--accent-strong));
}
.rw-group-badge.is-done {
  color: var(--theme-success-text, var(--ink-60));
  font-weight: 600;
}
.rw-group-badge.is-static {
  font-family: var(--font-b);
  font-weight: 500;
  color: var(--ink-35);
}

/* ---- 奖励项芯片 ---- */
.rw-items {
  display: flex;
  flex-wrap: wrap;
  gap: 10px 7px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.rw-items li {
  min-width: 0;
  max-width: 100%;
}

.rw-chip {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  max-width: 100%;
  min-height: 34px;
  box-sizing: border-box;
  padding: 5px 10px 5px 8px;
  border: 1px solid color-mix(in srgb, var(--tea) 24%, var(--line));
  border-radius: 9px;
  background: var(--theme-surface, var(--surface));
  color: var(--ink);
  font-size: 13.5px;
  line-height: 1.38;
  cursor: pointer;
  user-select: none;
  transition: background-color 0.16s ease, border-color 0.16s ease, color 0.16s ease;
}
/* 透明伪元素外扩：34px + 5px*2 = 44px 最小点击热区 */
.rw-chip::before {
  content: "";
  position: absolute;
  inset: -5px -3px;
}
.rw-chip.is-static {
  cursor: default;
  padding-inline: 9px 10px;
  border-color: var(--line);
}
.rw-chip.is-static::before {
  content: none;
}
.rw-chip.is-disabled {
  cursor: progress;
  opacity: 0.72;
}

.rw-chip-input {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: 0;
  padding: 0;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
.rw-chip:has(.rw-chip-input:focus-visible) {
  outline: 2px solid var(--theme-focus, var(--tea));
  outline-offset: 2px;
}

/* 自绘复选框 */
.rw-check {
  flex: none;
  display: grid;
  place-items: center;
  width: 16px;
  height: 16px;
  border-radius: 5px;
  border: 1.5px solid color-mix(in srgb, var(--tea) 42%, var(--line));
  background: var(--surface);
  color: var(--on-strong);
  transition: background-color 0.16s ease, border-color 0.16s ease;
}

.rw-type {
  flex: none;
  padding: 1px 5px;
  border-radius: 4px;
  background: color-mix(in srgb, var(--line) 24%, transparent);
  color: var(--ink-60);
  font-size: 11px;
  font-weight: 500;
  line-height: 1.35;
}
.rw-name {
  min-width: 0;
  color: var(--ink);
  font-weight: 600;
  overflow-wrap: anywhere;
}
.rw-amount {
  min-width: 0;
  max-width: 45%;
  overflow-wrap: anywhere;
  font-family: var(--font-d);
  font-size: 12px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  color: var(--theme-accent-text, var(--accent-strong));
}

/* 已获得态：浅色蜜黄暖纸、深色青绿淡底，不用删除线 */
.rw-chip.is-collected {
  border-color: var(--theme-success-line, color-mix(in srgb, var(--yellow-deep) 78%, var(--line)));
  background: var(--theme-success-wash, color-mix(in srgb, var(--yellow) 34%, var(--surface)));
}
.rw-chip.is-collected .rw-check {
  border-color: var(--theme-success-control, var(--tea));
  background: var(--theme-success-control, var(--tea));
  color: var(--on-strong);
}
.rw-chip.is-collected .rw-type {
  background: var(--theme-wash, color-mix(in srgb, var(--tea) 10%, transparent));
  color: var(--theme-success-text, var(--ink-60));
}
.rw-chip.is-collected .rw-name {
  color: var(--theme-strong-text, var(--tea));
}
.rw-chip.is-collected .rw-amount {
  color: var(--theme-success-text, var(--ink-60));
}

/* ---- 底部说明 ---- */
.rw-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 4px 12px;
  margin-top: 9px;
}
.rw-mode-hint {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin: 0 !important;
  font-size: 12px;
  line-height: 1.5;
  color: var(--theme-strong-text, var(--tea));
}
.rw-mode-hint svg {
  flex: none;
  color: var(--theme-accent-text, var(--accent-strong));
}
.rw-source {
  margin: 0 0 0 auto !important;
  font-size: 11.5px;
  line-height: 1.5;
  color: var(--ink-35);
}
.rw-feedback {
  margin-block: 9px;
  color: var(--theme-danger-text, var(--rouge));
  font-size: 13px;
}

@media (hover: hover) {
  .rw-chip:not(.is-static):not(.is-disabled):hover {
    border-color: var(--theme-strong-text, var(--tea));
  }
  .rw-chip:not(.is-static):not(.is-disabled):not(.is-collected):hover {
    background: var(--cream);
  }
  .rw-filter-btn:not([aria-pressed="true"]):hover {
    border-color: var(--theme-strong-text, var(--tea)) !important;
    color: var(--ink) !important;
  }
  .rw-edit-btn:hover {
    background: var(--theme-info-wash, color-mix(in srgb, var(--brand-blue) 10%, transparent)) !important;
  }
}

@media not all and (min-width: 768px) {
  .rw-group {
    padding: 10px 11px 11px;
  }
  .rw-chip {
    font-size: 13px;
    padding: 5px 9px 5px 7px;
    gap: 5px;
  }
  .rw-items {
    gap: 10px 6px;
  }
  .rw-source {
    margin-left: 0 !important;
  }
}

@media (prefers-reduced-motion: reduce) {
  .rw-saving-dot {
    animation: none;
  }
  .rw-progress-fill,
  .rw-chip,
  .rw-check {
    transition: none;
  }
}
</style>
