<template>
  <div class="pcx-submit" :class="{ 'is-sheet': inSheet }">
    <div class="pcx-submit-target">
      <p><span class="pcx-muted">补这一项</span> <strong>{{ operator.name }} · {{ item.label }}</strong></p>
      <ul v-if="covered.length > 1" class="pcx-covered">
        <li v-for="target in covered" :key="target.id" :class="{ 'is-filled': target.filled }">
          {{ target.label }}<span>{{ target.filled ? '已确认，用于复核' : '还缺' }}</span>
        </li>
      </ul>
      <p v-if="covered.length > 1" class="pcx-muted pcx-covered-note">
        预览截图同屏有两列，一张图可以对上 {{ covered.length }} 项。<template v-if="item.group === 'level'">当前面板只对应所拍的等级。</template>
      </p>
    </div>

    <div class="pcx-state-edit">
      <p>按{{ draft.cultivation ? '你填写的拍摄状态' : '你的记录' }}：<strong>{{ cultivationLabel(cultivation, operator.rarity) }}</strong></p>
      <button type="button" class="pcx-text-btn" :aria-expanded="editing" :disabled="busy" @click="editing = !editing">{{ editing ? '收起' : '修正这次拍摄的状态' }}</button>
      <div v-if="editing" class="pcx-state-fields">
        <label>等级<input type="number" min="1" max="100" inputmode="numeric" :value="cultivation?.level" :disabled="busy" @input="setLevel($event.target.value)" /></label>
        <label>修为<input type="number" min="1" max="17" inputmode="numeric" :value="cultivation?.elite" :disabled="busy" @input="setNumber('elite', $event.target.value)" /></label>
        <label>化极<select :value="cultivation?.stage ?? ''" :disabled="busy" @change="setStage($event.target.value)">
          <option value="">未记录</option>
          <option v-for="stage in maxStage" :key="stage" :value="stage">{{ stageLabel(stage) }}</option>
        </select></label>
        <label v-if="boundary">等级突破<select :value="cultivation?.level_breakthrough_stage ?? ''" :disabled="busy" @change="setNumber('level_breakthrough_stage', $event.target.value)">
          <option value="">未记录</option>
          <option :value="cultivation.level / 10 - 1">未突破</option>
          <option :value="cultivation.level / 10">已突破</option>
        </select></label>
        <label v-if="cultivation?.stage === 25">觉醒<select :value="cultivation.awakened ?? ''" :disabled="busy" @change="changeState({ awakened: $event.target.value === '' ? null : $event.target.value === 'true' })">
          <option value="">未记录</option><option value="false">未觉醒</option><option value="true">已觉醒</option>
        </select></label>
      </div>
    </div>

    <input ref="picker" type="file" hidden multiple accept="image/jpeg,image/png,image/webp,.jpg,.jpeg,.png,.webp" :disabled="busy" @change="pickImages" />
    <button v-if="!draft.images.length" type="button" class="pcx-drop" :disabled="busy" @click="openPicker(false)">
      <ImagePlus :size="22" aria-hidden="true" />
      <strong>{{ inSheet ? '从相册选图' : '选择截图' }}</strong>
      <small>一次最多 5 张原图，每张不超过 8 MiB</small>
    </button>
    <template v-else>
      <div v-if="draft.images.length === 1" class="pcx-submit-shot">
        <img :src="draft.images[0].url" alt="已选截图" />
        <div class="pcx-shot-tools">
          <button type="button" class="pcx-text-btn touch-target" :disabled="busy" @click="$emit('zoom', { url: draft.images[0].url })"><ZoomIn :size="15" aria-hidden="true" />放大看数字</button>
          <button type="button" class="pcx-text-btn touch-target" :disabled="busy" @click="openPicker(false)"><RefreshCw :size="14" aria-hidden="true" />换一张</button>
          <button type="button" class="pcx-text-btn touch-target" :disabled="busy" @click="openPicker(true)"><Plus :size="15" aria-hidden="true" />再加一张</button>
          <button type="button" class="pcx-text-btn touch-target" :disabled="busy" @click="$emit('remove', 0)">移除</button>
        </div>
      </div>
      <div v-else class="pcx-thumbs">
        <div v-for="(image, index) in draft.images" :key="image.url" class="pcx-thumb">
          <button type="button" class="pcx-thumb-open" :aria-label="`放大第 ${index + 1} 张`" :disabled="busy" @click="$emit('zoom', { url: image.url })">
            <img :src="image.url" alt="" />
          </button>
          <button type="button" class="pcx-thumb-remove touch-target" :aria-label="`移除第 ${index + 1} 张`" :disabled="busy" @click="$emit('remove', index)"><X :size="13" aria-hidden="true" /></button>
        </div>
        <button v-if="draft.images.length < 5" type="button" class="pcx-thumb-add" :disabled="busy" @click="openPicker(true)"><Plus :size="18" aria-hidden="true" />再加一张</button>
        <p class="pcx-muted pcx-thumbs-note">共 {{ draft.images.length }} 张。顺路拍的其他等级也可以一起交，站务按图里的等级对号。</p>
      </div>

      <div class="pcx-need">
        <p class="pcx-need-title">图里要看得清</p>
        <ul><li>{{ item.group === 'level' && !guide.single ? '升级预览或当前面板' : guide.title }}</li><li>{{ guide.single ? '等级、生命和攻击' : '拍预览时保留两列的生命和攻击' }}</li></ul>
        <p class="pcx-muted">数字由站务读图核对，你不用手抄。</p>
      </div>
    </template>

    <label class="pcx-confirm" :class="{ 'is-on': draft.confirmed }">
      <input type="checkbox" :checked="draft.confirmed" :disabled="busy" @change="$emit('change', { confirmed: $event.target.checked })" />
      <span>
        <strong>拍图时{{ operator.name }}符合采集条件</strong>
        <small>{{ conditions.map(condition => condition.label).join('、') }}。</small>
      </span>
    </label>

    <p v-if="draft.error" class="pcx-inline-note is-danger" role="alert">
      <AlertCircle :size="15" aria-hidden="true" /><span>{{ draft.error }}</span>
    </p>
    <p v-if="!draft.images.length || !draft.confirmed" class="pcx-submit-why pcx-muted">{{ !draft.images.length ? '先选一张截图' : '确认采集条件后即可提交' }}</p>

    <footer class="pcx-submit-foot">
      <button v-if="inSheet" type="button" class="pcx-btn is-secondary" :disabled="busy" @click="$emit('cancel')">稍后再说</button>
      <button type="button" class="pcx-btn is-primary" :disabled="!draft.images.length || !draft.confirmed || busy || disabled" @click="$emit('submit')">
        <Loader2 v-if="busy" :size="15" class="pcx-spin" aria-hidden="true" />
        {{ busy ? '正在上传…' : draft.failed ? '重试提交' : draft.images.length > 1 ? `提交 ${draft.images.length} 张核对` : '提交核对' }}
      </button>
    </footer>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { AlertCircle, ImagePlus, Loader2, Plus, RefreshCw, X, ZoomIn } from '@lucide/vue'
import { cultivationLabel, shotPropsOf } from './model.js'

const props = defineProps({
  operator: { type: Object, required: true },
  item: { type: Object, required: true },
  covered: { type: Array, required: true },
  conditions: { type: Array, required: true },
  draft: { type: Object, required: true },
  inSheet: Boolean,
  disabled: Boolean
})
const emit = defineEmits(['pick', 'remove', 'zoom', 'submit', 'cancel', 'change'])
const picker = ref(null)
const append = ref(false)
const editing = ref(false)
const busy = computed(() => props.draft.busy)
const guide = computed(() => shotPropsOf(props.item))
const cultivation = computed(() => props.draft.cultivation || props.operator.record)
const maxStage = computed(() => props.operator.rarity === 3 ? 19 : 25)
const boundary = computed(() => cultivation.value?.level > 0 && cultivation.value.level <= 90 && cultivation.value.level % 10 === 0)

function openPicker(keep) {
  append.value = keep
  picker.value?.click()
}

function pickImages(event) {
  emit('pick', Array.from(event.target.files), append.value)
  event.target.value = ''
}

function changeState(patch) {
  emit('change', { cultivation: { ...cultivation.value, ...patch } })
}

function setNumber(key, value) {
  changeState({ [key]: value === '' ? null : Number(value) })
}

function setLevel(value) {
  const level = value === '' ? null : Number(value)
  changeState({ level, level_breakthrough_stage: null })
}

function setStage(value) {
  const stage = value === '' ? null : Number(value)
  changeState({ stage, awakened: stage === 25 ? null : false })
}

function stageLabel(stage) {
  const rank = ['一', '二', '三', '四', '五'][Math.floor((stage - 1) / 6)]
  if (stage === 19 && maxStage.value === 19) return '四星满'
  return `${rank}星 · ${(stage - 1) % 6} 节点`
}
</script>
