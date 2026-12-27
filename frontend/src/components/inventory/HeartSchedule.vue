<template>
  <div ref="root" class="sh-heart-report" :class="{ hs: active }">
    <div class="sh-heart-top" :class="{ 'hs-top': active }">
      <div v-if="batch" class="sh-seg" role="group" aria-label="心纸视图">
        <button type="button" class="sh-seg-btn" :class="{ 'is-active': !active }" :aria-pressed="!active" @click="emit('switch-view', false)">变化记录</button>
        <button type="button" class="sh-seg-btn" :class="{ 'is-active': active }" :aria-pressed="active" @click="emit('switch-view', true)">升星日程</button>
      </div>
      <slot v-if="!active && !emptyPeriod" name="filters" />
      <div v-if="active && batch" class="hs-tools">
        <button type="button" class="sh-pill-btn" :class="{ 'is-active': onlyFav }" :aria-pressed="onlyFav" @click="onlyFav = !onlyFav"><Star :size="13" />特别关注</button>
        <button v-if="isPhone" type="button" class="sh-pill-btn hs-find" :class="{ 'is-active': finding }" aria-label="找密探" :aria-expanded="finding" @click="toggleFind"><Search :size="14" /></button>
        <div v-if="!isPhone || finding" class="sh-search-box hs-search"><Search :size="13" class="sh-muted" /><input class="field-unstyled" ref="searchInput" v-model.trim="search" type="search" placeholder="找密探…" aria-label="找密探" /></div>
      </div>
    </div>

    <div v-if="active && loading" class="sh-empty-bar" role="status">正在算日程…</div>
    <div v-else-if="active && !rows.length && !choices" class="sh-card hs-empty">
      <strong>还排不出日程</strong>
      <span>盘点一次心纸，就能看到谁先升星。</span>
      <button type="button" class="sh-btn-primary" @click="emit('count-hearts')">盘点心纸</button>
    </div>
    <template v-else-if="active || !emptyPeriod">
      <slot v-if="!active" name="overview" />
      <div v-else-if="!batch.join_date" class="sh-card hs-join">
        填一次入坑日期，就能排出日程
        <button type="button" class="sh-btn-primary" aria-haspopup="dialog"
          @click="join = { anchor: $event.currentTarget, revision: batch.revision }">填入坑日期</button>
      </div>
      <JoinDateEditor v-if="join" :anchor="join.anchor" :today="batch.today" :busy="busy" :error="error" @close="closeJoin" @save="saveJoin" />
      <!-- 桌面：未来一年一眼看完，点月份跳到对应位置 -->
      <section v-if="active && batch.join_date && !isPhone" class="sh-card hs-year" aria-label="未来一年的升星分布">
        <button v-for="item in strip" :key="item.key" type="button" class="hs-month" :class="{ 'is-now': item === strip[0] }"
          :disabled="!item.rows.length" :aria-label="item.label + ' ' + item.rows.length + ' 位'" @click="jump(item.rows[0])">
          <span class="hs-stack" aria-hidden="true">
            <small v-if="item.rows.length > 3" class="sh-num">+{{ item.rows.length - 3 }}</small>
            <AgentIcon v-for="row in item.rows.slice(0, 3).reverse()" :key="row.id" :row="row" />
          </span>
          <span class="hs-month-label sh-num"><i v-if="item.next">明年</i>{{ item.label }}</span>
        </button>
      </section>

      <div class="sh-split" :class="{ 'is-mobile-detail': mobileDetail }">
        <slot v-if="!active" name="master" />
        <section v-else class="sh-card sh-report-panel sh-split-master hs-master">
          <div ref="list" class="sh-report-scroll hs-list" tabindex="0" role="region" aria-label="升星日程">
            <div v-if="ready.length" class="hs-ready">
              <h3>现在就能升<b class="sh-num">{{ ready.length }}</b></h3>
              <div class="hs-ready-list">
                <button v-for="row in ready" :key="row.id" type="button" class="hs-ready-item" :class="{ 'is-selected': isSelected(row) }"
                  :aria-pressed="isSelected(row)" @click="select(row)">
                  <AgentIcon :row="row" /><strong>{{ row.name }}</strong><span>到 {{ row.target }}</span>
                </button>
              </div>
            </div>

            <div v-if="checks.length" class="hs-check">
              <button type="button" class="hs-fold" :aria-expanded="open.check" @click="open.check = !open.check">
                <span class="hs-fold-text"><b class="sh-num">{{ checks.length }}</b> 位要先核对<span class="sh-muted">{{ checkNames }}</span></span><ChevronDown :size="15" />
              </button>
              <template v-if="open.check">
                <button v-for="row in checks" :key="row.id" type="button" class="hs-row is-check" :aria-pressed="isSelected(row)" :class="{ 'is-selected': isSelected(row) }" @click="select(row)">
                  <AgentIcon :row="row" /><strong>{{ row.name }}</strong><span class="hs-issue">{{ row.issue }}</span><ChevronRight :size="14" class="sh-muted" />
                </button>
              </template>
            </div>

            <div v-if="misses || blanks.length || choices" class="hs-check hs-blank">
              <span class="sh-num">
                <template v-if="misses"><b class="is-miss">{{ misses }}</b> 位可能漏记了</template>
                <template v-else-if="blanks.length"><b>{{ blanks.length }}</b> 位没有招募记录</template>
                <template v-else><b>{{ choices }}</b> 个池还没记自选了谁</template>
                <small v-if="note">{{ note }}</small>
              </span>
              <button type="button" class="sh-btn-ghost" aria-haspopup="dialog" @click="emit('batch', $event.currentTarget)">补抽到次数</button>
            </div>

            <div v-if="showRumor" class="hs-check hs-blank">
              <span class="sh-num">传闻送的 <b>10</b> 片还没扣<small>不扣的话，日期会偏早</small></span>
              <button type="button" class="sh-btn-ghost" aria-haspopup="dialog" @click="emit('rumor', $event.currentTarget)">选领过的</button>
            </div>

            <section v-for="group in groups" :key="group.key" class="hs-group" :class="{ 'is-near': group.near }">
              <component :is="group.near ? 'h3' : 'button'" class="hs-when" :type="group.near ? undefined : 'button'"
                :aria-expanded="group.near ? undefined : isOpen(group)" @click="!group.near && (open[group.key] = !isOpen(group))">
                <span><small v-if="group.prefix">{{ group.prefix }}</small>{{ group.title }}</span>
                <i class="sh-num">{{ group.rows.length }} 位</i>
                <template v-if="!group.near">
                  <span v-if="!isOpen(group)" class="hs-peek" aria-hidden="true"><AgentIcon v-for="row in group.rows.slice(0, 5)" :key="row.id" :row="row" /></span>
                  <ChevronDown :size="15" />
                </template>
              </component>
              <div v-if="group.near || isOpen(group)" class="hs-rows">
                <button v-for="row in group.rows" :key="row.id" type="button" class="hs-row" :data-id="row.id"
                  :class="{ 'is-selected': isSelected(row) }" :aria-pressed="isSelected(row)" @click="select(row)">
                  <span class="hs-day sh-num"><span :class="{ 'hs-early': row.missing }">{{ dayText(row, group) }}</span><small v-if="group.near && row.waitDays <= 30">{{ row.waitDays ? row.waitDays + ' 天后' : '今天' }}</small></span>
                  <AgentIcon :row="row" />
                  <span class="hs-name"><strong>{{ row.name }}</strong><Star v-if="row.fav" :size="12" class="sh-fav-star" /><span v-if="row.missing" class="hs-badge">可能偏早</span><small>到 {{ row.target }}</small></span>
                  <span class="hs-nums sh-num"><span class="hs-pace" :class="{ 'is-warn': row.missing }">{{ shortPace(row.daysPerPiece) }}</span><span class="hs-gap">差 <b>{{ row.gap }}</b> 片</span></span>
                </button>
              </div>
            </section>

            <div v-if="unowned.length" class="hs-unowned">
              <button type="button" class="hs-fold" :aria-expanded="open.unowned" @click="open.unowned = !open.unowned">
                <span class="hs-fold-text sh-num">{{ unowned.length }} 位还没抽到</span><ChevronDown :size="15" />
              </button>
              <template v-if="open.unowned">
                <button v-for="row in unowned" :key="row.id" type="button" class="hs-row is-unowned"
                  :class="{ 'is-selected': isSelected(row) }" :aria-pressed="isSelected(row)" @click="select(row)">
                  <AgentIcon :row="row" /><strong>{{ row.name }}</strong><span class="hs-gap sh-num">{{ row.holding }} 片</span>
                </button>
              </template>
            </div>
            <p v-if="!scoped.length" class="hs-none sh-muted">没有找到</p>
            <p v-else-if="rest" class="hs-none sh-muted">{{ rest }}</p>
          </div>
        </section>
        <slot />
      </div>
    </template>
  </div>
</template>

<script setup>
import { computed, nextTick, reactive, ref, shallowRef, watch } from 'vue'
import { ChevronDown, ChevronRight, Search, Star } from '@lucide/vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { RUMOR, rumorCount, shortPace } from '../../data/inventory/duplicateEstimate.js'
import { scheduleGroups, unownedRows } from '../../data/inventory/heartSchedule.js'
import AgentIcon from './HeartScheduleIcon.vue'
import JoinDateEditor from './JoinDateEditor.vue'

const props = defineProps({
  batch: Object, active: Boolean, rows: Array, selectedId: String, mobileDetail: Boolean,
  emptyPeriod: Boolean, save: Function, loading: Boolean
})
const emit = defineEmits(['switch-view', 'select', 'count-hearts', 'show-list', 'batch', 'rumor'])
const { isPhone, isDesktop } = useViewportTier()
const onlyFav = ref(false)
const search = ref('')
const open = reactive({ check: false, unowned: false })
const root = ref(null)
const list = ref(null)
function focusList() {
  const target = list.value || root.value?.querySelector('.sh-agent-list')
  target?.focus({ preventScroll: true })
}
defineExpose({ focusList })

const scoped = computed(() => props.rows.filter(row => (!onlyFav.value || row.fav) && (!search.value || row.name.includes(search.value))))
const of = status => scoped.value.filter(row => row.status === status)
const blanks = computed(() => scoped.value.filter(row => row.blank))
const misses = computed(() => scoped.value.filter(row => row.missing).length)
const choices = computed(() => props.batch?.unclaimed_choices?.length || 0)
const showRumor = computed(() => props.batch.rumor_set === false && Object.values(props.batch.items).some(info => {
  const count = rumorCount(info)
  return count != null && (info.rumor || count >= RUMOR)
}))
const note = computed(() => [
  misses.value && blanks.value.length && blanks.value.length + ' 位没有招募记录',
  (misses.value || blanks.value.length) && choices.value && choices.value + ' 个池没记自选'
].filter(Boolean).join(' · '))
const ready = computed(() => of('ready'))
const unowned = computed(() => unownedRows(scoped.value))
const checks = computed(() => of('check').sort((a, b) => a.priority - b.priority))
const checkNames = computed(() => checks.value.slice(0, 3).map(row => row.name).join('、') + (checks.value.length > 3 ? ' 等' : ''))
const calendar = computed(() => scheduleGroups(scoped.value, props.batch.today))
const groups = computed(() => calendar.value.groups)
const strip = computed(() => calendar.value.strip)
const rest = computed(() => [[of('idle').length, '还没捡到过'], [of('full').length, '已满']].filter(([count]) => count).map(([count, label]) => count + ' 位' + label).join('，'))
// 手机一开始不高亮任何一行，看过详情返回后才标出刚才那位。
const visited = ref(false)
const isSelected = row => props.selectedId === row.id && (isDesktop.value || visited.value)
const finding = ref(false)
const searchInput = ref(null)
function toggleFind() {
  finding.value = !finding.value
  if (finding.value) nextTick(() => searchInput.value?.focus())
  else search.value = ''
}
// 筛到特别关注或搜索时，远处的分组直接展开。
const isOpen = group => open[group.key] ?? (onlyFav.value || !!search.value)
// 核对后可能移到折叠的年份，返回时仍能定位到这位密探。
watch(() => props.mobileDetail, (show, previous) => {
  if (show || !previous || !props.active || !props.batch) return
  if (checks.value.some(row => row.id === props.selectedId)) open.check = true
  if (unowned.value.some(row => row.id === props.selectedId)) open.unowned = true
  const group = groups.value.find(group => group.rows.some(row => row.id === props.selectedId))
  if (group && !group.near) open[group.key] = true
})
const dayText = (row, group) => {
  const [, m, d] = row.eta.split('-').map(Number)
  return group.near ? d + '日' : m + '月'
}
function select(row) {
  visited.value = true
  emit('select', row.id)
}
async function jump(row) {
  const group = groups.value.find(group => group.rows.includes(row))
  if (!group.near) open[group.key] = true
  if (!isDesktop.value) emit('show-list')
  else select(row)
  await nextTick()
  const target = list.value?.querySelector(`[data-id="${CSS.escape(row.id)}"]`)
  if (!target) return
  if (isDesktop.value) {
    const top = target.getBoundingClientRect().top - list.value.getBoundingClientRect().top
    list.value.scrollBy({ top: top - target.closest('.hs-group').firstElementChild.offsetHeight, behavior: 'smooth' })
  } else target.scrollIntoView({ block: 'center', behavior: 'smooth' })
}
const join = shallowRef(null)
const busy = ref(false)
const error = ref('')
function closeJoin() {
  const anchor = join.value.anchor
  join.value = null
  error.value = ''
  nextTick(() => anchor.focus())
}
async function saveJoin(date) {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    await props.save({ action: 'join', join_date: date, expected_revision: join.value.revision })
    closeJoin()
  } catch (e) {
    error.value = e?.status === 409 ? '记录变了，请关闭后重新填写。' : '这次没保存，请重试。'
  } finally {
    busy.value = false
  }
}
</script>

<style scoped>
.hs-blank { display: flex; align-items: center; justify-content: space-between; gap: 10px; min-height: 40px; padding: 0 10px 0 14px; font-size: 12.5px; }
.hs-blank b { font-size: 15px; }
.hs-blank .sh-btn-ghost { position: relative; flex: none; height: 28px; }
.hs-blank .sh-btn-ghost::after { content: ''; position: absolute; inset: -6px 0; }
.hs-blank small { display: block; margin-top: 1px; color: var(--ink-60); font-size: 12px; }
.hs-blank:has(small) { min-height: 54px; }
.hs-blank .is-miss, .hs-early, .hs-row .hs-pace.is-warn { color: var(--theme-danger-text, var(--rouge)); }
.hs-early { border-bottom: 1.5px dashed currentColor; }
.hs-pace.is-warn { font-weight: 700; }
.hs-badge { padding: 1px 6px; border-radius: 5px; background: color-mix(in srgb, var(--rouge) 12%, var(--surface)); color: var(--theme-danger-text, var(--rouge)); font-size: 11px; font-weight: 800; line-height: 1.3; }
.is-selected .hs-badge { background: color-mix(in srgb, var(--surface) 75%, transparent); }
.hs-tools { display: flex; align-items: center; gap: 8px; }
.hs-search { min-width: 170px; }
.hs-join { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin-top: 12px; padding: 10px 14px; font-size: 13px; }

/* 未来一年 */
.hs-year { display: grid; grid-template-columns: repeat(13, minmax(0, 1fr)); margin-top: 12px; padding: 8px 6px 0; }
.hs-month { display: flex; flex-direction: column; justify-content: flex-end; align-items: center; gap: 6px; min-width: 0; height: 124px; padding: 0 0 7px; border: 0; border-radius: 9px; background: transparent; color: var(--ink); cursor: pointer; }
.hs-month:disabled { cursor: default; color: var(--ink-35); }
.hs-month:not(:disabled):hover { background: var(--cream); }
.hs-stack { display: flex; flex-direction: column; align-items: center; }
.hs-stack .sh-ava { margin-top: -5px; }
.hs-stack small { margin-bottom: 5px; color: var(--ink-60); font-size: 11px; font-weight: 800; }
.hs-month-label { width: 100%; padding-top: 5px; border-top: 1px solid var(--line); font-size: 12px; font-weight: 800; text-align: center; white-space: nowrap; }
.hs-month-label i { margin-right: 1px; color: var(--ink-60); font-size: 10.5px; font-style: normal; }
.hs-month.is-now .hs-month-label { border-top-color: var(--accent); color: var(--theme-accent-text, var(--accent-strong)); }

/* 现在就能升 */
.hs-ready { border-radius: 13px 13px 0 0; padding: 12px 14px 14px; border-bottom: 1px solid var(--line); background: color-mix(in srgb, var(--yellow) 26%, var(--surface)); }
.hs-ready h3 { display: flex; align-items: baseline; gap: 6px; margin: 0 0 9px; font: 900 17px var(--font-s); }
.hs-ready h3 b { color: var(--theme-accent-text, var(--accent-strong)); font-size: 18px; }
.hs-ready-list { display: flex; flex-wrap: wrap; gap: 7px; }
.hs-ready-item { display: inline-flex; align-items: center; gap: 6px; height: 38px; padding: 0 12px 0 5px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); color: var(--ink); font-size: 13px; cursor: pointer; }
.hs-ready-item span:last-child { color: var(--ink-60); font-size: 12px; }
.hs-ready-item.is-selected { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }

/* 待核对 */
.hs-check { border-bottom: 1px solid var(--line); }
.hs-fold { display: flex; align-items: center; justify-content: space-between; width: 100%; min-height: 40px; padding: 0 14px; border: 0; background: transparent; color: var(--ink); font-size: 12.5px; cursor: pointer; }
.hs-fold-text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.hs-fold-text .sh-muted { margin-left: 8px; font-size: 12px; }
.hs-fold b { color: var(--theme-danger-text, var(--rouge)); font-size: 15px; }
[aria-expanded] > svg { transition: transform .18s; }
[aria-expanded='true'] > svg { transform: rotate(180deg); }

/* 逐月 */
.hs-group { position: relative; }
.hs-when { position: sticky; top: 0; z-index: 1; display: flex; align-items: baseline; gap: 8px; width: 100%; margin: 0; padding: 12px 14px 5px; border: 0; background: var(--surface); color: var(--ink); font: 900 18px var(--font-s); text-align: left; }
.hs-when small { margin-right: 2px; font-size: 13px; }
.hs-when i { color: var(--ink-60); font-size: 11.5px; font-style: normal; font-weight: 700; }
button.hs-when { align-items: center; min-height: 46px; padding-block: 6px; border-top: 1px solid var(--line); font-size: 14.5px; cursor: pointer; }
button.hs-when > svg { margin-left: auto; color: var(--ink-60); }
.hs-peek { display: inline-flex; margin-left: 4px; }
.hs-peek .sh-ava { width: 22px; height: 22px; margin-left: -6px; }
.hs-rows { padding-bottom: 6px; }
.hs-row { display: grid; grid-template-columns: 44px 28px minmax(0, 1fr) auto; align-items: center; gap: 9px; width: 100%; min-height: 42px; padding: 4px 14px; border: 0; background: transparent; color: var(--ink); font-size: 13px; text-align: left; cursor: pointer; }
.hs-row.is-check { grid-template-columns: 28px auto minmax(0, 1fr) 14px; border-top: 1px solid var(--line); }
.hs-row.is-unowned { grid-template-columns: 28px minmax(0, 1fr) auto; border-top: 1px solid var(--line); }
.hs-row.is-selected { background: var(--yellow); }
.hs-day { font-size: 14px; font-weight: 800; line-height: 1.2; white-space: nowrap; }
.hs-day small { display: block; margin-top: 1px; color: var(--ink-60); font-size: 11px; font-weight: 700; line-height: 1.2; }
.hs-group:not(.is-near) .hs-day { color: var(--ink-60); font-size: 12.5px; }
.hs-name { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 5px; min-width: 0; white-space: nowrap; }
.hs-name small { white-space: nowrap; color: var(--ink-60); font-size: 12px; }
.hs-pace, .hs-issue { color: var(--ink-60); font-size: 12px; white-space: nowrap; }
.hs-issue { overflow: hidden; text-overflow: ellipsis; }
.hs-nums { display: flex; align-items: baseline; }
.hs-gap { min-width: 84px; color: var(--ink-60); font-size: 12px; text-align: right; white-space: nowrap; }
.hs-gap b { color: var(--ink); font-size: 14px; }
.is-selected :is(.hs-pace, .hs-gap, .hs-name small, .hs-day, .hs-day small) { color: var(--ink); }
@media (hover: hover) { .hs-row:not(.is-selected):hover { background: var(--cream); } }
.hs-group + .hs-unowned, .hs-none { border-top: 1px solid var(--line); }
.hs-none { margin: 0; padding: 14px; font-size: 12px; }
.hs-empty { display: grid; justify-items: center; gap: 8px; margin-top: 12px; padding: 48px 16px; font-size: 13px; }
.hs-empty strong { font: 900 18px var(--font-s); }

@media not all and (max-width: 1199px) {
  .hs .sh-split { height: clamp(430px, calc(100dvh - 396px), 640px); }
}
@media (max-width: 767px) {
  .hs-top { gap: 8px; }
  .sh-heart-top :slotted(.sh-heart-filters) { flex-basis: 100%; }
  .hs-tools { flex: 1; justify-content: flex-end; }
  .hs-top { flex-wrap: wrap; }
  .hs-tools { flex-wrap: wrap; }
  .hs-find { width: 32px; padding: 0; justify-content: center; }
  .hs-search { flex: 1 1 100%; order: 3; height: 40px; }
  .hs-when { top: var(--mobile-shell-follow-top, 0); }
  .hs-row { grid-template-columns: 42px 28px minmax(0, 1fr) auto; min-height: 48px; padding-inline: 12px; }
  .hs-nums { flex-direction: column-reverse; align-items: flex-end; line-height: 1.35; }
  .hs-pace { font-size: 11px; }
  .hs-gap { min-width: 0; }
}
@media (min-width: 768px) and (max-width: 1199px) {
  .sh-heart-report .is-mobile-detail :deep(.sh-split-master),
  .sh-heart-report .sh-split:not(.is-mobile-detail) :deep(.sh-split-detail) { display: none; }
  .sh-heart-report :deep(.sh-mobile-back) { display: flex; align-items: center; gap: 6px; padding: 10px 12px; border: 0; background: var(--cream); color: var(--ink); cursor: pointer; }
}
</style>
