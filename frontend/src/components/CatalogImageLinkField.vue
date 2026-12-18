<template>
  <div class="catalog-link">
    <label>
      {{ label }}
      <input v-model.trim="link" type="url" inputmode="url" placeholder="https://" :disabled="disabled"
        autocomplete="off" autocapitalize="off" spellcheck="false" :aria-invalid="invalid" />
    </label>
    <button v-if="link" type="button" class="adm-btn adm-btn-sm adm-btn-quiet" :disabled="disabled" @click="link = ''">清除链接</button>
    <slot v-if="preview && !failed" name="preview" :url="preview" :fail="() => failed = true">
      <img :key="preview" crossorigin="anonymous" :src="preview"
        :alt="label + '预览'" width="40" height="40" @error="failed = true" />
    </slot>
    <small v-if="link && (invalid || failed || unavailable)" class="link-error" role="alert">
      {{ unavailable ? '无法读取允许的域名，暂时不能预览。' : invalid ? '请填写允许域名下的 HTTPS 图片链接。' : '图片加载失败，请检查链接。' }}
    </small>
    <small>链接随表单保存。优先显示链接图，加载失败时依次使用上传文件和静态图。</small>
  </div>
</template>

<script setup>
import { computed, onMounted, ref, watch } from 'vue'
import { getCatalogImageHosts } from '@/api/itemCatalogAdmin.js'

defineProps({ label: { type: String, required: true }, disabled: Boolean })
const link = defineModel({ type: String, required: true })
const hosts = ref(null)
const unavailable = ref(false)
const preview = ref('')
const failed = ref(false)
const invalid = computed(() => {
  if (!link.value || !hosts.value) return false
  try {
    const url = new URL(link.value)
    return !/^https:\/\//i.test(link.value) || !!url.username || !!url.password || !hosts.value.includes(url.hostname)
  } catch { return true }
})

onMounted(async () => {
  try {
    hosts.value = await getCatalogImageHosts()
  } catch { unavailable.value = true }
})

watch([link, hosts], ([value, allowed], _, onCleanup) => {
  failed.value = false
  preview.value = ''
  if (!value || !allowed || invalid.value) return
  const timer = setTimeout(() => { preview.value = value }, 300)
  onCleanup(() => clearTimeout(timer))
})
</script>

<style scoped>
.catalog-link { flex: none; display: flex; flex-wrap: wrap; align-items: end; gap: 6px; min-width: 0; margin-bottom: 8px; }
.catalog-link label { display: grid; flex: 1 1 12rem; gap: 4px; min-width: 0; }
.catalog-link input { width: 100%; min-width: 0; }
.catalog-link img { object-fit: contain; flex: none; }
.catalog-link small { flex-basis: 100%; color: var(--ink-60); font: 400 var(--fs-secondary) var(--font-b); }
.catalog-link .link-error { color: var(--theme-danger-text, var(--rouge)); }
</style>
