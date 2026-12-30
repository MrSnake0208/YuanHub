<template>
  <section class="shot-entry" :class="{ filled: phase !== 'idle', dragging, brief }" aria-label="从结算截图识别"
    :inert="disabled" @dragover.prevent="dragging = !blocked" @dragleave.prevent="dragging = false" @drop.prevent="dropFiles">
    <input ref="fileInput" hidden type="file" accept="image/*" multiple tabindex="-1" aria-label="选择结算截图" :disabled="blocked" @change="pickFiles" />
    <button v-if="phase === 'idle'" type="button" class="shot-pick" :disabled="disabled" @click="choose()">
      <span class="shot-pick-icon" aria-hidden="true"><ScanLine :size="18" /></span>
      <span><b>{{ dragging ? '松手开始识别' : brief ? '结算截图' : '传结算截图自动填' }}</b><small>派遣、据点情报 · 本机识别 · 可选多张</small></span>
      <i aria-hidden="true">选图</i>
    </button>
    <template v-else>
      <div class="shot-head">
        <button type="button" class="shot-stack" :disabled="blocked || !readable" :aria-label="`对照 ${previews.length} 张截图`" @click="openViewer()">
          <img v-for="image in previews.slice(0, 3)" :key="image.index" :src="image.src" alt="" />
        </button>
        <div class="shot-summary" role="status">
          <b>{{ headline }}</b>
          <small v-if="subline">{{ subline }}</small>
          <span v-if="phase === 'reading'" class="shot-progress"><i :style="{ transform: `scaleX(${Math.min(1, (progress.done + .3) / progress.total)})` }" /></span>
        </div>
        <div class="shot-actions">
          <button v-if="phase === 'reading'" type="button" class="text-button" @click="cancel">取消</button>
          <template v-else>
            <button v-if="readable" type="button" class="outline-button" @click="openViewer()">对照原图</button>
            <button v-if="readable" type="button" class="text-button" @click="choose()">补图</button>
            <button type="button" class="text-button" @click="undo">{{ readable ? '撤销' : '收起' }}</button>
          </template>
        </div>
      </div>
      <ul v-if="phase === 'done' && issues.length" class="shot-issues">
        <li v-for="issue in issues" :key="issue.key" :class="{ 'with-crops': issue.crops }">
          <template v-if="issue.stamina">
            <button v-if="issue.stamina.image.bowl" type="button" class="shot-crop stamina-crop" :style="staminaCrop(issue.stamina.image)"
              aria-label="在原图里查看" @click="openViewer(issue.stamina.image.index)" />
            <CircleAlert v-else :size="18" aria-hidden="true" />
            <label :for="issue.stamina.reading ? undefined : `shot-stamina-${issue.key}`">
              <b v-if="issue.unsplit">没法自动分到洛阳、寿春</b>
              <b v-else>第 {{ issue.stamina.image.index + 1 }} 张的体力</b>
              <small v-if="issue.manual">已按下方手填的体力记录</small>
              <small v-else-if="issue.unsplit">请在下方体力里手动填</small>
              <small v-else>{{ issue.stamina.image.bowl ? '没看清，填括号前的数字' : '没找到体力，照原图填括号前的数字' }}</small>
            </label>
            <input v-if="!issue.stamina.reading" :id="`shot-stamina-${issue.key}`" :disabled="issue.manual" :value="issue.stamina.image.fixedStamina ?? ''"
              :aria-label="`第 ${issue.stamina.image.index + 1} 张的体力`" type="text" inputmode="numeric" enterkeyhint="done" @focus="$event.target.select()" placeholder="体力"
              @input="fixStamina(issue.stamina, $event.target)" @keydown.enter.prevent="$event.target.blur()" />
          </template>
          <template v-else-if="issue.cell">
            <button type="button" class="shot-crop" :style="cropStyle(issue.cell)" :aria-label="`在原图里查看${issue.cell.name}`" @click="openViewer(issue.cell.image)" />
            <label :for="`shot-count-${issue.key}`"><b>{{ issue.cell.name }}</b><small>数量没看清，照图填一下</small></label>
            <input :id="`shot-count-${issue.key}`" :value="issue.cell.fixed ?? ''" type="text" inputmode="numeric" enterkeyhint="done" @focus="$event.target.select()" placeholder="数量"
              @input="fixCount(issue.cell, $event.target)" @keydown.enter.prevent="$event.target.blur()" />
          </template>
          <template v-else>
            <CircleAlert v-if="!issue.crops" :size="18" aria-hidden="true" />
            <span><b>{{ issue.title }}</b><small>{{ issue.text }}</small></span>
            <div v-if="issue.action" class="issue-actions">
              <button type="button" class="outline-button touch-target" @click="issue.run">{{ issue.action }}</button>
              <button v-if="issue.failure" type="button" class="text-button" :disabled="!canSendWhole(issue.failure)"
                :aria-label="issue.failure.report.status || '发给我们整张截图'" @click="sendWhole(issue.failure)">{{ issue.failure.report.status || '发给我们' }}</button>
            </div>
            <div v-if="issue.crops" class="shot-crops">
              <button v-for="cell in issue.crops" :key="cell.key" type="button" class="shot-crop" :style="cropStyle(cell)"
                :aria-label="`查看第 ${cell.image + 1} 张原图第 ${cell.row + 1} 行第 ${cell.col + 1} 格`" @click="openViewer(cell.image)" />
            </div>
          </template>
        </li>
      </ul>
      <details v-if="phase === 'done' && skipped.length" class="shot-skipped">
        <summary><span>没有记入的 {{ skipped.length }} 格</span><small>五铢钱、粮草等不记账</small><ChevronDown :size="14" aria-hidden="true" /></summary>
        <div class="shot-crops"><button v-for="cell in skipped" :key="cell.key" type="button" class="shot-crop" :style="cropStyle(cell)" aria-label="在原图里查看" @click="openViewer(cell.image)" /></div>
        <p>里面有该记的？<button type="button" class="touch-target" @click="emit('pick-manual')">去手动点选</button></p>
      </details>
    </template>

    <InventoryQuickDialog :open="!!viewed" title="对照原图" @close="viewing = -1">
      <div v-if="viewed" class="shot-viewer">
        <div v-if="previews.length > 1" class="shot-tabs" role="group" aria-label="切换截图">
          <button v-for="image in previews" :key="image.index" type="button" class="touch-target" :aria-pressed="viewing === image.index" @click="viewing = image.index">第 {{ image.index + 1 }} 张</button>
        </div>
        <div class="shot-board" :style="{ aspectRatio: `${viewed.window.width} / ${frame.height}` }">
          <img :src="viewed.src" alt="" :style="frame.style" />
          <span v-for="cell in viewed.cells" :key="cell.key" class="shot-mark" :class="markClass(cell)" :style="markStyle(cell)">
            <template v-if="cell.eligible"><i>{{ cell.name }}</i><b>{{ cell.count ?? cell.fixed ?? '？' }}</b></template>
            <i v-else-if="isUnrecognizedReward(cell)">没认出</i>
            <i v-else-if="cell.state === 'clipped' && !cell.repeat" class="cut">未露全</i>
          </span>
        </div>
        <p class="shot-legend">左下角是数量，变暗的不记入{{ viewed.cells.some(cell => cell.repeat) ? '或已在另一张算过' : '' }}。<template v-if="viewed.cells.some(isUnrecognizedReward)">标着「没认出」的格子不会自动记入。</template></p>
      </div>
      <template #footer>
        <label class="shot-sharing">自动发送有识别问题的游戏窗口截图
          <input type="checkbox" role="switch" :checked="sharing" @change="emit('sharing', $event.target.checked)" />
        </label>
      </template>
    </InventoryQuickDialog>
  </section>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { ChevronDown, CircleAlert, ScanLine } from '@lucide/vue'
import { canReportFailure, isUnrecognizedReward, problemReports } from '../../utils/rewardScreenshot/report.js'
import { inferDispatchStamina, splitDispatchStamina } from '../../utils/rewardScreenshot/dispatchStamina.js'
import InventoryQuickDialog from './InventoryQuickDialog.vue'
import { MAX_STAMINA_COST } from '../../data/inventory/exchange.js'
import { BASE_INTEL_CHANNEL, DISPATCH_COMBO, MIXED_REWARDS, SHOUCHUN_DISPATCH_CHANNEL, rewardOptionsForChannel } from '../../data/inventory/rewardChannels.js'

const props = defineProps({ brief: Boolean, sharing: Boolean, sendFailure: Function, readFeiyunLocation: Function, manualStaminaTypes: Array, disabled: Boolean, entities: Array, catalogPending: Boolean, catalogUnavailable: Boolean })
const emit = defineEmits(['sharing', 'apply', 'pick-manual', 'retry-catalog'])
const fileInput = ref(null)
const dragging = ref(false)
const images = ref([])
const warnings = ref([])
const viewing = ref(-1)
const progress = ref(null)
const pending = shallowRef(null)
const retry = shallowRef(null)
let controller
let replacing = -1
const groups = ref([])
const staminaIssues = computed(() => groups.value.filter(group => !group.reading || !group.split).map(group => ({
  key: 'stamina-' + group.image.index, stamina: group,
  unsplit: !group.split && (group.reading || group.image.fixedStamina),
  manual: [...group.types].every(type => props.manualStaminaTypes.includes(type)),
})))
const missingStamina = computed(() => staminaIssues.value.filter(issue => !issue.stamina.split && !issue.manual).length)

const phase = computed(() => progress.value ? 'reading' : images.value.length || retry.value || pending.value ? 'done' : 'idle')
const blocked = computed(() => props.disabled || phase.value === 'reading' || viewing.value >= 0)
const previews = computed(() => images.value.filter(image => image.status === 'ok'))
const readable = computed(() => !!previews.value.length)
const cells = computed(() => previews.value.flatMap(image => image.cells.filter(cell => !cell.repeat)))
const skipped = computed(() => cells.value.filter(cell => !cell.eligible && cell.state !== 'clipped' && !isUnrecognizedReward(cell)))
const fixes = computed(() => cells.value.filter(cell => cell.eligible && cell.state === 'no-count'))
const missing = computed(() => new Set(fixes.value.filter(cell => !cell.fixed).map(cell => `${cell.entityType}:${cell.id}`)).size)
const rewards = computed(() => {
  const totals = new Map()
  for (const cell of cells.value) {
    if (!cell.eligible) continue
    const key = `${cell.entityType}:${cell.id}`
    if (!totals.has(key)) totals.set(key, { entity_type: cell.entityType, id: cell.id, name: cell.name, count: 0 })
    const entry = totals.get(key), kind = images.value[cell.image].kind
    const count = cell.count ?? cell.fixed ?? 0
    entry.count += count
    // 数量未读出也要保留这一格的来源。
    entry[kind] = (entry[kind] ?? 0) + count
  }
  return totals
})
const mixed = computed(() => {
  const entries = [...rewards.value.values()]
  return entries.some(entry => entry.intel != null) && entries.some(entry => entry.dispatch != null)
})
const headline = computed(() => {
  if (progress.value) {
    const { done, total } = progress.value
    return pending.value ? '正在准备奖励目录…' : `正在识别 ${Math.min(done + 1, total)} / ${total}`
  }
  if (pending.value) return '密探目录暂时不可用'
  if (retry.value && !readable.value) return '识别数据没加载出来'
  if (!readable.value) return '没有认出奖励'
  const filled = [...rewards.value.values()].filter(entry => entry.count).length
  const rest = [missing.value && `${missing.value} 种数量`, missingStamina.value && `${missingStamina.value} 笔体力`].filter(Boolean)
  return `已填进 ${filled} 种` + (rest.length ? `，还有 ${rest.join('、')}要填` : '')
})
const subline = computed(() => {
  if (progress.value) return '正在本机识别图片'
  if (!readable.value) return ''
  const intel = previews.value.filter(image => image.kind === 'intel').length
  const dispatch = previews.value.length - intel
  const repeated = previews.value.some(image => image.cells.some(cell => cell.repeat))
  const summary = intel && dispatch ? `${intel} 张情报、${dispatch} 张派遣${mixed.value ? '，已相加' : ''}`
    : `${previews.value.length} 张${intel ? BASE_INTEL_CHANNEL : '派遣'}截图${groups.value.length > 1 ? '，已相加' : ''}`
  return summary + (repeated ? '，重复的行只算一次' : '')
})

const failures = {
  'too-small': ['太小，看不清数量', '请用手机里的原图，别用聊天软件压缩过的'],
  'no-reward': ['里没找到奖励', '请选派遣或据点情报的结算页'],
  'decode-failed': ['打不开', '换成 PNG 或 JPG 再试']
}
const issues = computed(() => {
  if (pending.value) return [{ key: 'catalog', title: '请重新加载奖励目录', text: '目录就绪后会自动填入', action: '重新加载奖励目录', run: () => emit('retry-catalog') }]
  const list = fixes.value.map(cell => ({ key: cell.key, cell }))
  const crops = cells.value.filter(isUnrecognizedReward)
  if (crops.length) list.push({
    key: 'unknown', crops, title: `有 ${crops.length} 格没认出`, text: '该记的话请手动补上',
    action: '去手动点选', run: () => emit('pick-manual')
  })
  list.push(...staminaIssues.value)
  if (retry.value) list.push({ key: 'load', title: '识别数据没加载出来', text: '检查网络后重试', action: '重试', run: () => read(retry.value) })
  for (const image of images.value) {
    const name = `第 ${image.index + 1} 张`
    if (image.status !== 'ok') {
      const [title, text] = failures[image.status]
      list.push({ key: image.index, title: name + title, text, failure: image, action: '重新选图', run: () => choose(image.index) })
    }
  }
  for (const key of ['multi-window', 'clipped-row', 'no-overlap']) {
    const indices = new Set(warnings.value.filter(warning => warning.type === key).flatMap(warning => warning.images))
    if (!indices.size) continue
    const name = mixed.value ? `第 ${[...indices].sort((a, b) => a - b).map(i => i + 1).join('、')} 张` : ''
    if (key === 'multi-window') list.push({ key, title: (name || '图里') + '有两个结算画面', text: '只记了左边那个，另一个请裁开后再传' })
    if (key === 'clipped-row') list.push({ key, title: name + '有一行没露全', text: '在游戏里滑到底再截一张，补进来自动接上', action: '补一张', run: () => choose() })
    if (key === 'no-overlap') list.push({ key, title: (name || '两张图') + '没接上', text: '已按两次结算相加，如果是同一次请补中间那张', action: '补一张', run: () => choose() })
  }
  return list
})

function canSendWhole(image) {
  return image.sendable && (!image.report.status || image.report.status === '重试')
}
async function sendWhole(image) {
  if (!canSendWhole(image)) return
  image.report.status = '发送中…'
  image.report.status = await props.sendFailure(image) ? '已发送' : '重试'
}

function choose(index = -1) {
  replacing = index
  fileInput.value.multiple = index < 0
  fileInput.value.click()
}
function pickFiles(event) {
  const files = [...event.target.files]
  event.target.value = ''
  addFiles(files, replacing)
}
function dropFiles(event) {
  dragging.value = false
  addFiles([...event.dataTransfer.files])
}
function paste(event) {
  if (blocked.value || !event.clipboardData) return
  const files = [...event.clipboardData.files].filter(file => file.type.startsWith('image/'))
  if (!files.length) return
  event.preventDefault()
  addFiles(files)
}
function addFiles(files, index = -1) {
  if (blocked.value || !files.length) return
  const batch = images.value.map(image => image.file)
  if (index < 0) batch.push(...files)
  else batch[index] = files[0]
  read(batch)
}
async function read(files) {
  const task = new AbortController()
  controller = task
  progress.value = { done: 0, total: files.length }
  try {
    const { recognizeRewardScreenshots } = await import('../../utils/rewardScreenshot/index.js')
    const result = await recognizeRewardScreenshots(files, {
      signal: task.signal,
      onProgress: ({ done, total }) => { if (!task.signal.aborted) progress.value = { done, total } }
    })
    if (task.signal.aborted) return
    pending.value = { result, files }
    finish()
  } catch {
    if (task.signal.aborted) return
    retry.value = files
    progress.value = null
  }
}
function finish() {
  if (!pending.value || props.disabled) return
  if (props.catalogPending) {
    progress.value = { done: 0, total: 1 }
    return
  }
  progress.value = null
  if (props.catalogUnavailable) return
  const { result, files } = pending.value
  const ordered = result.images.slice().sort((a, b) => a.index - b.index)
  const catalogs = new Map()
  for (const image of ordered) {
    if (image.status !== 'ok' || catalogs.has(image.kind)) continue
    const channels = image.kind === 'intel' ? [BASE_INTEL_CHANNEL, BASE_INTEL_CHANNEL] : ['派遣-洛阳', SHOUCHUN_DISPATCH_CHANNEL]
    catalogs.set(image.kind, new Map(['item', 'agent'].flatMap((type, i) =>
      rewardOptionsForChannel(channels[i], props.entities, type).map(entity => [`${type}:${entity.id}`, entity.name]))))
  }
  const kept = new Set(result.rows.flatMap(row => row.cells.map(ref => `${ref.image}-${ref.index}`)))
  // 补图后行顺序可能改变，手填数字跟随原文件及其格子。
  const old = new Map(images.value.map(image => [image.file, image]))
  const next = ordered.map(image => {
    const file = files[image.index]
    const previous = old.get(file)
    const cells = image.cells.map((cell, index) => {
      const key = `${image.index}-${index}`
      const repeat = !kept.has(key)
      const name = catalogs.get(image.kind)?.get(`${cell.entityType}:${cell.id}`)
      const eligible = !repeat && cell.state !== 'clipped' && !!name
      return { ...cell, key, name, eligible, repeat, fixed: previous?.cells[index]?.fixed }
    })
    const report = previous?.report ?? { status: '' }
    return { ...image, cells, file, report, fixedStamina: previous?.fixedStamina, sendable: image.status !== 'decode-failed', src: image.status === 'ok' ? URL.createObjectURL(file) : '' }
  })
  const previous = park()
  images.value = next
  for (const image of images.value) {
    if (!image.sendable) void canReportFailure(image.file).then(ok => { image.sendable = ok })
  }
  warnings.value = result.warnings.filter(warning => warning.type !== 'mixed-kind')
  groups.value = next.some(image => image.kind === 'dispatch') ? dispatchStamina(result.settlements, next) : []
  sync(() => { reset(); resume(previous) }, !files.some(file => old.has(file)))
}
function dispatchStamina(settlements, images) {
  const location = props.readFeiyunLocation()
  const groups = []
  for (const { images: indices, stamina: reading } of settlements) {
    if (images[indices[0]].kind !== 'dispatch') continue
    const shots = indices.map(index => images[index])
    const types = new Set(shots.flatMap(shot => shot.cells.filter(cell => cell.eligible).map(cell => cell.entityType)))
    if (!types.size) continue
    const image = shots.find(shot => shot.fixedStamina) ?? shots.find(shot => shot.bowl) ?? shots[0]
    const split = reading ? splitDispatchStamina(reading.cost, reading.discount, types, location)
      : inferDispatchStamina(image.fixedStamina, types, location)
    groups.push({ image, reading, types, location, split })
  }
  return groups
}
function staminaTotals() {
  const totals = {}
  for (const { split } of groups.value) {
    if (!split) continue
    for (const [id, hours] of Object.entries(split)) {
      const total = totals[id] ??= { with: 0, without: 0 }
      total.with += hours.with
      total.without += hours.without
    }
  }
  return { '派遣-洛阳': totals.luoyang, [SHOUCHUN_DISPATCH_CHANNEL]: totals.shouchun }
}
function fixStamina(group, input) {
  const previous = group.image.fixedStamina, split = group.split
  const value = input.value.trim()
  const cost = /^\d+$/.test(value) && +value > 0 && +value <= MAX_STAMINA_COST ? +value : null
  group.image.fixedStamina = cost
  input.value = cost ?? ''
  group.split = inferDispatchStamina(cost, group.types, group.location)
  sync(() => {
    group.image.fixedStamina = previous
    group.split = split
    input.value = previous ?? ''
  })
}
function staminaCrop({ bowl, src, width, height }) {
  const w = bowl.width * 4, h = w / 2
  const x = Math.max(0, Math.min(width - w, bowl.x - bowl.width * .8))
  const y = Math.max(0, Math.min(height - h, bowl.y - h / 2))
  return {
    backgroundImage: `url("${src}")`, backgroundSize: `${width / w * 100}% auto`,
    backgroundPosition: `${x / (width - w) * 100}% ${y / (height - h) * 100}%`
  }
}
function sync(reject, newBatch = false) {
  const entries = [...rewards.value.values()]
  const types = new Set(entries.filter(entry => entry.count).map(entry => entry.entity_type))
  const channel = mixed.value ? MIXED_REWARDS.id : !types.size ? '' : entries.some(entry => entry.intel) ? BASE_INTEL_CHANNEL
    : types.size > 1 ? DISPATCH_COMBO.id : types.has('agent') ? SHOUCHUN_DISPATCH_CHANNEL : '派遣-洛阳'
  emit('apply', { channel, rewards: rewards.value, stamina: staminaTotals(), undo: !images.value.length, reject, newBatch })
}
function fixCount(cell, input) {
  const previous = cell.fixed
  const value = input.value.trim()
  cell.fixed = /^\d+$/.test(value) && +value > 0 && +value <= 2147483647 ? +value : null
  input.value = cell.fixed ?? ''
  sync(() => { cell.fixed = previous; input.value = previous ?? '' })
}
function cancel() {
  controller?.abort()
  progress.value = pending.value = null
}
function release() {
  for (const image of images.value) if (image.src) URL.revokeObjectURL(image.src)
}
function reset() {
  cancel()
  release()
  images.value = []
  groups.value = []
  warnings.value = []
  retry.value = null
  viewing.value = -1
}
// 暂存时释放预览地址，恢复同一批截图不再触发 apply。
function park() {
  const state = { images: images.value, groups: groups.value, warnings: warnings.value, retry: retry.value }
  reset()
  return state
}
function resume(state) {
  if (!state || phase.value !== 'idle') return false
  for (const image of state.images) {
    if (image.status === 'ok') image.src = URL.createObjectURL(image.file)
  }
  images.value = state.images
  groups.value = state.groups
  warnings.value = state.warnings
  retry.value = state.retry
  return true
}
function undo() {
  reset()
  sync()
}
function cropStyle(cell) {
  const image = images.value[cell.image]
  const size = cell.r * 2 + 8 * image.window.width / 720
  return {
    backgroundImage: `url("${image.src}")`, backgroundSize: `${image.width / size * 100}% auto`,
    backgroundPosition: `${(cell.x - size / 2) / (image.width - size) * 100}% ${(cell.y - size / 2) / (image.height - size) * 100}%`
  }
}
const viewed = computed(() => images.value[viewing.value])
function openViewer(index = previews.value[0].index) { viewing.value = index }
const frame = computed(() => {
  const image = viewed.value
  const { left, width } = image.window
  const ys = image.cells.map(cell => cell.y)
  const top = Math.max(0, Math.min(Math.min(...ys) - 80 * width / 720, image.bowl ? image.bowl.y - image.bowl.width : Infinity))
  const bottom = Math.min(image.height, Math.max(...ys) + 70 * width / 720)
  const height = bottom - top
  const style = { left: `${-left / width * 100}%`, top: `${-top / height * 100}%`, width: `${image.width / width * 100}%` }
  return { top, height, style }
})
function markClass(cell) {
  if (isUnrecognizedReward(cell)) return 'ask'
  return !cell.eligible ? 'muted' : cell.state === 'no-count' && !cell.fixed ? 'ask' : 'ok'
}
function markStyle(cell) {
  const { left, width } = viewed.value.window
  const size = cell.r * 2 + 6 * width / 720
  return { left: `${(cell.x - left) / width * 100}%`, top: `${(cell.y - frame.value.top) / frame.value.height * 100}%`, width: `${size / width * 100}%` }
}
watch(() => props.catalogPending, finish)
watch(() => props.disabled, disabled => {
  if (disabled) {
    cancel()
    viewing.value = -1
  }
})
onMounted(() => document.addEventListener('paste', paste))
onBeforeUnmount(() => {
  document.removeEventListener('paste', paste)
  reset()
})
const hasWarnings = computed(() => warnings.value.length > 0 || issues.value.length > 0 ||
  previews.value.some(image => image.cells.some(cell => cell.repeat)))
defineExpose({ reset, park, resume, hasWarnings, hasFiles: computed(() => phase.value !== 'idle'), missing, missingStamina, problems: amount => problemReports(images.value, cells.value, amount) })
</script>

<style scoped>
.shot-entry { margin-bottom: 20px; border: 1px dashed color-mix(in srgb, var(--tea) 40%, transparent); border-radius: 12px; background: var(--cream); transition: background-color .15s; }
.shot-entry.filled { border-style: solid; border-color: var(--line); }
.shot-entry.dragging { background: var(--paper); }
button { padding: 0; border: 0; color: inherit; background: transparent; font: inherit; cursor: pointer; }
button:disabled { opacity: .45; cursor: not-allowed; }
button:focus-visible, summary:focus-visible, .shot-issues input:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
b { font-size: 14px; font-weight: 600; }
small { font-size: 12px; font-weight: 400; color: var(--ink-60); }
.shot-pick { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 52px; padding: 6px 10px; text-align: left; border-radius: 12px; }
.shot-pick > span { display: grid; flex: 1; gap: 1px; min-width: 0; line-height: 1.4; }
.shot-pick > .shot-pick-icon { flex: none; place-items: center; width: 34px; height: 34px; border: 1px solid var(--line); border-radius: 9px; background: var(--surface); }
.shot-pick > i { flex: none; padding: 5px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); font: 600 13px/20px var(--font-b); }
.shot-head { display: flex; align-items: center; gap: 12px; min-height: 68px; padding: 10px 12px; }
.shot-stack { display: flex; flex: none; min-width: 32px; }
.shot-stack img { width: 32px; height: 48px; border-radius: 5px; object-fit: cover; object-position: 50% 62%; box-shadow: 0 0 0 1.5px var(--cream); }
.shot-stack img + img { margin-left: -18px; }
.shot-stack:empty::before { content: ''; width: 32px; height: 48px; border-radius: 5px; background: var(--paper); }
.shot-summary { display: grid; flex: 1; gap: 2px; min-width: 0; line-height: 1.4; }
.shot-progress { height: 3px; margin-top: 4px; overflow: hidden; border-radius: 2px; background: var(--paper); }
.shot-progress i { display: block; height: 100%; background: var(--tea); transform-origin: 0 50%; transition: transform .3s; }
.shot-actions button { position: relative; }
.shot-actions button::after { content: ''; position: absolute; inset: -6px 0; }
.shot-actions { display: flex; flex: none; align-items: center; gap: 4px; }
.text-button { min-height: 32px; padding: 0 8px; color: var(--ink-60); font-size: 13px; }
.outline-button { flex: none; min-height: 32px; padding: 0 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); font-size: 13px; font-weight: 600; }
.issue-actions { flex: none; display: grid; justify-items: stretch; gap: 4px; }
.issue-actions .text-button { white-space: nowrap; color: var(--tea); }
.shot-sharing { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 32px; color: var(--ink); font-size: 13px; cursor: pointer; }
.shot-sharing input { appearance: none; flex: none; width: 34px; height: 20px; margin: 0; padding: 3px; border: 0; border-radius: 20px; background: var(--ink-60); cursor: pointer; }
.shot-sharing input::before { content: ''; display: block; width: 14px; height: 14px; border-radius: 50%; background: var(--surface); }
.shot-sharing input:checked { background: var(--tea); }
.shot-sharing input:checked::before { transform: translateX(14px); }
.shot-issues { margin: 0; padding: 0 12px; list-style: none; border-top: 1px solid var(--line); }
.shot-issues li { display: flex; align-items: center; gap: 12px; min-height: 60px; padding: 8px 0; }
.shot-issues li + li { border-top: 1px solid var(--line); }
.shot-issues li > :is(label, span) { display: grid; flex: 1; gap: 2px; min-width: 0; line-height: 1.4; }
.shot-issues li > svg { flex: none; width: 44px; color: var(--theme-danger-text, var(--rouge)); }
.shot-issues input { width: 72px; height: var(--control-h); padding: 5px 8px; border: 1px solid var(--theme-danger-text, var(--rouge)); border-radius: 8px; background: var(--surface); color: inherit; font-size: 16px; text-align: center; }
.shot-issues input:not(:placeholder-shown) { border-color: var(--line); }
.shot-crop { flex: none; width: 44px; height: 44px; border-radius: 8px; background-repeat: no-repeat; }
.stamina-crop { width: 88px; }
.shot-skipped { padding: 0 12px; border-top: 1px solid var(--line); }
.shot-skipped summary { display: flex; align-items: center; gap: 8px; min-height: 40px; font-size: 13px; cursor: pointer; list-style: none; }
.shot-skipped summary::-webkit-details-marker { display: none; }
.shot-skipped summary svg { margin-left: auto; color: var(--ink-60); transition: transform .15s; }
.shot-skipped[open] summary svg { transform: rotate(180deg); }
.shot-issues .with-crops { flex-wrap: wrap; gap: 8px; }
.shot-crops { display: flex; flex-wrap: wrap; flex-basis: 100%; gap: 8px; }
.shot-skipped p { margin: 8px 0 12px; font-size: 12px; color: var(--ink-60); }
.shot-skipped p button { min-height: 24px; color: var(--ink); font-weight: 600; text-decoration: underline; text-underline-offset: 3px; }
.shot-viewer { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; }
.shot-tabs { display: flex; flex-wrap: wrap; justify-self: start; gap: 4px; padding: 4px; border-radius: 999px; background: var(--cream); box-shadow: inset 0 0 0 1px var(--line); }
.shot-tabs button { min-height: 32px; padding: 0 14px; border-radius: 999px; font-size: 13px; color: var(--ink-60); }
.shot-tabs [aria-pressed="true"] { color: var(--ink); background: var(--surface); box-shadow: 0 1px 3px var(--line); }
.shot-board { position: relative; overflow: hidden; border-radius: 10px; }
.shot-board img { position: absolute; max-width: none; }
.shot-mark { position: absolute; aspect-ratio: 1; transform: translate(-50%, -50%); border-radius: 50%; }
.shot-mark.muted { -webkit-backdrop-filter: brightness(.4); backdrop-filter: brightness(.4); }
.shot-mark.ask { box-shadow: 0 0 0 2px var(--rouge); }
.shot-mark :is(i, b) { position: absolute; border-radius: 4px; background: var(--on-surface); color: var(--on-pastel); font: 600 10px/14px var(--font-b); white-space: nowrap; }
.shot-mark i { left: 50%; bottom: 100%; padding: 0 3px; transform: translate(-50%, 4px); }
.shot-mark b { left: 0; bottom: 0; min-width: 18px; padding: 1px 4px; font-size: 12px; text-align: center; font-variant-numeric: tabular-nums; }
.shot-mark .cut { bottom: 50%; transform: translate(-50%, 50%); background: var(--tea-deep); color: var(--on-surface); }
.shot-mark.ask b { background: var(--rouge); color: var(--on-surface); }
.shot-legend { margin: 0; font-size: 12px; color: var(--ink-60); }
@media (min-width: 768px) {
  .shot-mark i { font-size: 12px; line-height: 17px; padding: 0 6px; }
  .shot-mark b { font-size: 14px; }
}
@media (max-width: 767px) {
  .shot-entry { margin-bottom: 16px; }
  .shot-head { gap: 10px; }
  .shot-summary b { font-size: 13px; }
  .shot-actions { flex-wrap: wrap; justify-content: center; gap: 0; width: 84px; }
  .shot-actions .outline-button::after { bottom: 0; }
  .shot-actions .text-button::after { top: 0; }
  .shot-actions .text-button { min-height: 28px; padding: 0 7px; }
}
@media (max-width: 767px) {
  .shot-entry { margin-bottom: 10px; }
  .shot-pick { min-height: 42px; padding-block: 3px; }
  .shot-pick small { display: none; }
  .shot-pick > .shot-pick-icon { width: 28px; height: 28px; }
  .shot-entry.brief:not(.filled) { float: right; width: 104px; height: 44px; white-space: nowrap; margin: 0; padding: 0; }
  .brief:not(.filled) .shot-pick { height: 100%; box-sizing: border-box; grid-template-columns: auto auto; justify-content: center; gap: 6px; min-height: 0; padding: 0 6px; border-radius: 12px; }
  .brief .shot-pick i { display: none; }
  .brief .shot-pick > .shot-pick-icon { width: 20px; height: 20px; border: 0; background: none; }
}
</style>
