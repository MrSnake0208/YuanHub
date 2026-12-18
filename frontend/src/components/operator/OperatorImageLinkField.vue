<template>
  <details class="image-settings" @toggle="expanded = $event.target.open">
    <summary>{{ label }}链接与裁切 · {{ link ? '使用链接' : '使用本地图' }}</summary>
    <CatalogImageLinkField v-if="expanded" v-model="link" :label="label + '图片链接'" :disabled="disabled">
      <template #preview="{ url, fail }">
        <OperatorImage class="crop-preview" :class="{ portrait }" :operator-id="operatorId" :portrait="portrait"
          :preview="{ [kind + 'Link']: url, [kind + 'Crop']: crop }" :alt="label + '裁切预览'" contain @error="fail" />
      </template>
    </CatalogImageLinkField>
    <template v-if="expanded && link">
      <p>左上角为 0，整张图的宽、高为 1。裁切框可超出图片，超出部分透明。</p>
      <div class="crop-fields">
        <label v-for="(text, key) in fields" :key="key">{{ text }}
          <input v-model.number="crop[key]" type="number" step="any" :disabled="disabled" />
        </label>
        <template v-if="!portrait">
          <label>头像遮罩
            <select v-model="crop.mask" :disabled="disabled" @change="crop.custom = false">
              <option value="228x366">竖图 228 × 366</option>
              <option value="192x192">方图 192 × 192</option>
            </select>
          </label>
          <label v-if="hasCustomMask(operatorId, crop.mask)" class="custom-mask">
            <input v-model="crop.custom" type="checkbox" :disabled="disabled" />使用专属遮罩
          </label>
        </template>
      </div>
      <p v-if="error" role="alert" class="field-error">{{ error }}</p>
    </template>
  </details>
</template>

<script setup>
import { computed, ref } from 'vue'
import CatalogImageLinkField from '../CatalogImageLinkField.vue'
import OperatorImage from './OperatorImage.vue'
import { cropError, hasCustomMask } from './operatorImageCrop.js'

const props = defineProps({ kind: String, operatorId: String, disabled: Boolean })
const link = defineModel('link', { type: String, required: true })
const crop = defineModel('crop', { type: Object, required: true })
const expanded = ref(false)
const portrait = computed(() => props.kind === 'portrait')
const label = computed(() => portrait.value ? '立绘' : '头像')
const rect = { x: '起点 X', y: '起点 Y', w: '宽度', h: '高度' }
const fields = computed(() => portrait.value
  ? { ...rect, feather: '羽化宽度', left: '左侧留白', right: '右侧留白', clipTop: '顶部留白', clipBottom: '底部留白' }
  : rect)
const error = computed(() => cropError(props.kind, crop.value))
</script>

<style scoped>
.image-settings { flex: none; min-width: 0; margin-bottom: 8px; }
.image-settings summary { padding-block: 8px; cursor: pointer; font-weight: 700; }
.image-settings p { margin: 4px 0 8px; color: var(--ink-60); font-size: var(--fs-secondary); }
.crop-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 8rem), 1fr)); gap: 8px; }
.crop-fields label { display: grid; gap: 4px; min-width: 0; }
.crop-fields input, .crop-fields select { width: 100%; min-width: 0; }
.crop-fields .custom-mask { display: flex; align-items: center; }
.custom-mask input { width: auto; }
.crop-preview { flex: none; width: 76px; height: 122px; background: var(--paper); }
.crop-preview.portrait { width: min(100%, 168px); height: 122px; }
</style>
