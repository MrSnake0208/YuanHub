<template>
  <figure class="pcx-shot is-marked" :class="{ 'is-compact': compact }">
    <div v-if="image" class="pcx-shot-photo" :aria-hidden="compact || undefined">
      <img
        :src="image"
        :alt="button ? button + '预览截图示意' : title + '截图示意'"
        :style="{ objectPosition: imagePosition || '50% 100%' }"
        loading="lazy"
        width="719"
        height="1279"
      />
      <span v-if="mark" class="pcx-shot-mark pcx-shot-photo-mark" :style="mark" aria-hidden="true"></span>
    </div>
    <div v-else class="pcx-shot-screen" role="img" :aria-label="title + '截图示意'" :aria-hidden="compact || undefined">
      <p class="pcx-shot-title"><span class="pcx-shot-mark">{{ title }}</span></p>
      <div class="pcx-shot-cols" :class="{ 'is-single': single }">
        <div class="pcx-shot-col">
          <span class="pcx-shot-head">当前</span>
          <span class="pcx-shot-lv">{{ lv.before }}</span>
          <span class="pcx-shot-row"><i>生命</i><b class="pcx-shot-mark">—</b></span>
          <span class="pcx-shot-row"><i>攻击</i><b class="pcx-shot-mark">—</b></span>
        </div>
        <template v-if="!single">
          <span class="pcx-shot-arrow" aria-hidden="true">›</span>
          <div class="pcx-shot-col is-after">
            <span class="pcx-shot-head">{{ afterHead }}</span>
            <span class="pcx-shot-lv">{{ lv.after }}</span>
            <span class="pcx-shot-row"><i>生命</i><b class="pcx-shot-mark">—</b></span>
            <span class="pcx-shot-row"><i>攻击</i><b class="pcx-shot-mark">—</b></span>
          </div>
        </template>
      </div>
      <span v-if="button" class="pcx-shot-btn">{{ button }}</span>
    </div>
    <template v-if="compact">
      <span class="pcx-shot-tag" aria-hidden="true">
        <ZoomIn :size="11" aria-hidden="true" />示意
      </span>
      <button type="button" class="pcx-shot-zoom" :aria-label="'放大查看' + title + '示意图'" @click="$emit('zoom')"></button>
    </template>
    <figcaption v-else-if="caption">{{ caption }}</figcaption>
  </figure>
</template>

<script setup>
import { ZoomIn } from '@lucide/vue'
import { DEFAULT_SHOT_CAPTION } from './model.js'

defineEmits(['zoom'])
defineProps({
  title: { type: String, required: true },
  lv: { type: Object, default: () => ({}) },
  single: Boolean,
  afterHead: String,
  button: String,
  image: String,
  imagePosition: String,
  caption: { type: String, default: DEFAULT_SHOT_CAPTION },
  compact: Boolean,
  mark: Object
})
</script>
