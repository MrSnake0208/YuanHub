<template>
  <div class="pcx-submit" :class="{ 'is-sheet': inSheet }">
    <div class="pcx-submit-target">
      <strong>{{ operator.name }} · {{ item.label }}</strong>
      <span>拍图前请确认主辅星全空。</span>
    </div>

    <input ref="picker" type="file" hidden accept="image/jpeg,image/png,image/webp,.jpg,.jpeg,.png,.webp" :disabled="busy" @change="pickImages" />
    <section v-for="group in groups" :key="group.kind" class="pcx-upload-group">
      <component :is="inSheet ? 'h3' : 'h4'" class="pcx-upload-title">{{ group.title }}</component>
      <template v-if="group.kind === 'panel'">
        <ShotGuide v-bind="shotPropsOf(item)" />
        <ShotGuide v-if="item.group === 'level' || item.group === 'break'" v-bind="currentXiuweiGuide" class="pcx-compact-guide" />
      </template>
      <figure v-else-if="group.kind === 'star'" class="pcx-shot is-marked">
        <div class="pcx-shot-photo">
          <img src="/examples/operator-contribution/huaji-page.webp" alt="化极页截图示意" loading="lazy" width="719" height="1279" />
          <span class="pcx-shot-mark pcx-shot-photo-mark" style="left: 6%; top: 6%; width: 88%; height: 17%" aria-hidden="true"></span>
        </div>
        <figcaption>拍下化极页的当前星级节点。</figcaption>
      </figure>
      <template v-else>
        <p class="pcx-inline-note">属性详情里的奇闻属性（漆园蝶）</p>
        <ShotGuide v-bind="oddityGuide" />
      </template>

      <button v-if="!group.images.length" type="button" class="pcx-drop" :disabled="busy"
        :aria-label="'选择' + group.title" @click="openPicker(group, false)">
        <ImagePlus :size="20" aria-hidden="true" />选择截图
      </button>
      <template v-else>
        <div class="pcx-thumbs">
          <div v-for="(image, index) in group.images" :key="image.url" class="pcx-thumb">
            <button type="button" class="pcx-thumb-open" :aria-label="'放大' + group.title + '第 ' + (index + 1) + ' 张'"
              :disabled="busy" @click="$emit('zoom', { url: image.url })">
              <img :src="image.url" alt="" />
            </button>
            <button type="button" class="pcx-thumb-remove touch-target" :aria-label="'移除' + group.title + '第 ' + (index + 1) + ' 张'"
              :disabled="busy" @click="$emit('remove', image.url)"><X :size="13" aria-hidden="true" /></button>
          </div>
        </div>
        <div class="pcx-shot-tools">
          <button v-if="group.images.length < group.limit" type="button" class="pcx-text-btn touch-target"
            :disabled="busy" @click="openPicker(group, true)"><Plus :size="15" aria-hidden="true" />继续选图</button>
          <button type="button" class="pcx-text-btn touch-target" :aria-label="'更换' + group.title"
            :disabled="busy" @click="openPicker(group, false)"><RefreshCw :size="14" aria-hidden="true" />{{ group.images.length > 1 ? '换这组图' : '换图' }}</button>
        </div>
      </template>
    </section>

    <p v-if="draft.error" class="pcx-inline-note is-danger" role="alert">
      <AlertCircle :size="15" aria-hidden="true" /><span>{{ draft.error }}</span>
    </p>
    <footer class="pcx-submit-foot">
      <p v-if="missing" class="pcx-submit-why" role="status">还缺{{ missing }}。</p>
      <div class="pcx-submit-actions">
        <button v-if="inSheet" type="button" class="pcx-btn is-secondary" :disabled="busy" @click="$emit('cancel')">稍后再说</button>
        <button type="button" class="pcx-btn is-primary" :disabled="!!missing || busy || disabled" @click="$emit('submit')">
          <Loader2 v-if="busy" :size="15" class="pcx-spin" aria-hidden="true" />
          {{ busy ? '正在提交…' : draft.failed ? '重试提交' : '提交核对' }}
        </button>
      </div>
    </footer>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { AlertCircle, ImagePlus, Loader2, Plus, RefreshCw, X } from '@lucide/vue'
import ShotGuide from './ShotGuide.vue'
import { CONTRIBUTION_IMAGE_GROUPS, currentXiuweiGuide, missingImageGroups, oddityGuide, shotPropsOf } from './model.js'

const props = defineProps({
  operator: { type: Object, required: true },
  item: { type: Object, required: true },
  draft: { type: Object, required: true },
  inSheet: Boolean,
  disabled: Boolean
})
const emit = defineEmits(['pick', 'remove', 'zoom', 'submit', 'cancel'])
const picker = ref(null)
let selection
const busy = computed(() => props.draft.busy)
const groups = computed(() => CONTRIBUTION_IMAGE_GROUPS.map(group => ({
  ...group,
  images: props.draft.images.filter(image => image.kind === group.kind)
})))
const missing = computed(() => missingImageGroups(props.draft.images).map(group => group.title).join('、'))

function openPicker(group, append) {
  const input = picker.value
  if (!input) return
  selection = { kind: group.kind, append }
  input.multiple = group.limit > 1
  input.click()
}

function pickImages(event) {
  if (selection) emit('pick', selection.kind, Array.from(event.target.files), selection.append)
  selection = null
  event.target.value = ''
}
</script>
