<template>
  <span v-if="linked" v-bind="$attrs" class="operator-image" :style="{ aspectRatio: ratio }">
    <span class="crop-window" :style="windowStyle">
      <img :key="link" v-fade-in="fadeIn && link" v-batch-image.roster="batch ? link : null"
        :src="batch ? undefined : link" :alt="alt" :style="imageStyle"
        loading="lazy" decoding="async" @error="fail(link)" />
    </span>
  </span>
  <img v-else-if="local && batch" v-bind="$attrs" :key="'batch:' + local" v-batch-image.roster="local" v-fade-in="fadeIn"
    :alt="alt" decoding="async" @error="fail(local)" />
  <img v-else-if="local" v-bind="$attrs" :key="local" v-fade-in="fadeIn && local" :src="local" :alt="alt"
    loading="lazy" decoding="async" @error="fail(local)" />
  <slot v-else />
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { avatarUrl } from '@/api/images.js'
import { getOperator } from '@/store/operatorCatalog.js'
import { batchImageDirective as vBatchImage } from '@/utils/batchImage.js'
import { operatorImageFade as vFadeIn } from '@/utils/operatorImageFade.js'
import '@/styles/operator-image-fade.css'
import { resolveOperatorPortrait } from '@/utils/operatorPortrait.js'
import { avatarMask, portraitMask } from './operatorImageCrop.js'

defineOptions({ inheritAttrs: false })
const props = defineProps({
  operatorId: { type: String, required: true },
  src: { type: String, default: '' },
  alt: { type: String, default: '' },
  portrait: Boolean,
  batch: Boolean,
  fadeIn: Boolean,
  contain: Boolean,
  positionY: { type: Number, default: 50 },
  preview: Object,
})
const emit = defineEmits(['error'])
const entry = computed(() => props.preview || (props.operatorId && getOperator(props.operatorId)))
const link = computed(() => props.portrait ? entry.value?.portraitLink : entry.value?.avatarLink)
const crop = computed(() => (props.portrait ? entry.value?.portraitCrop : entry.value?.avatarCrop) || {})
const failed = ref(new Set())
watch([link, () => props.src, () => props.operatorId], () => failed.value.clear())
const original = computed(() => {
  if (props.preview) return ''
  if (props.src && !failed.value.has(props.src)) return props.src
  if (!props.operatorId) return ''
  const avatar = '/avatar/' + props.operatorId + '.webp'
  const fallback = props.portrait ? resolveOperatorPortrait(props.operatorId)
    : avatarUrl(entry.value?.avatar?.startsWith(avatar + '?v=') ? entry.value.avatar : avatar)
  return fallback && !failed.value.has(fallback) && fallback.split('?')[0] !== props.src.split('?')[0] ? fallback : ''
})
// 仅生产网页展示按编号分流 3/5，分享与导出继续使用原始地址。
const avatarCdn = import.meta.env.PROD && import.meta.env.MODE === 'production'
  ? import.meta.env.VITE_AVATAR_CDN_ORIGIN : ''
const local = computed(() => {
  const src = original.value
  if (!src || props.portrait || !avatarCdn || !/^https:\/\/[a-z0-9.-]+$/i.test(avatarCdn)) return src
  const match = /^\/avatar\/char_(\d+)_[\w-]+\.webp(?:\?v=(?:[\da-f]{16}|[\da-f]{64}))?$/i.exec(src)
  if (!match || Number(match[1]) % 5 >= 3) return src
  const cdn = avatarCdn + src
  return failed.value.has(cdn) ? src : cdn
})
const linked = computed(() => !local.value && link.value && !failed.value.has(link.value))

function fail(url) {
  failed.value.add(url)
  if (!linked.value && !local.value) emit('error')
}

// 先按原图框的比例还原裁切结果，再沿用所在页面的 cover / contain 和垂直对齐。
const ratio = computed(() => props.portrait ? 391 / 285 : crop.value.mask === '192x192' ? 1 : 228 / 366)
const windowStyle = computed(() => ({
  width: (props.contain ? 'min' : 'max') + '(100cqw, ' + (100 * ratio.value) + 'cqh)',
  aspectRatio: ratio.value,
  top: props.positionY + '%',
  transform: 'translate(-50%, -' + props.positionY + '%)',
  ...(props.portrait ? portraitMask(crop.value) : avatarMask(props.operatorId, crop.value)),
}))
const imageStyle = computed(() => {
  const { x = 0, y = 0, w = 1, h = 1 } = crop.value
  if (!(w > 0 && h > 0)) return {}
  return { width: 100 / w + '%', height: 100 / h + '%', left: -100 * x / w + '%', top: -100 * y / h + '%' }
})
</script>

<style scoped>
img:not([src]) { opacity: 0; }
:where(.operator-image) { display: block; position: relative; width: 100%; height: 100%; overflow: hidden; container-type: size; }
.crop-window { display: block; position: absolute; left: 50%; overflow: hidden; mask-size: 100% 100%; mask-repeat: no-repeat; }
.crop-window > img { display: block; position: absolute; max-width: none; max-height: none; object-fit: fill; border-radius: 0; }
</style>
