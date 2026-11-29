<template>
  <div class="battle-draft-tools">
    <template v-if="cloudCaption">
      <p v-if="!mobile" class="battle-draft-caption">{{ cloudCaption }}</p>
      <p v-if="!mobile" class="battle-draft-caption">仅本人可见，换设备登录同一账号即可继续编辑；图片不会自动上传。</p>
      <ul class="battle-draft-list" aria-label="云端攻略">
        <li v-for="item in drafts" :key="item.id" :class="{ 'is-current': item.id === currentId }">
          <button type="button" class="battle-draft-open" :aria-current="item.id === currentId ? 'true' : undefined" :disabled="busy" @click="emit('open', item.id)">
            <Check v-if="item.id === currentId" :size="14" aria-hidden="true" />
            <span class="battle-draft-name">{{ item.title }}</span>
            <span v-if="mobile && item.id === currentId" class="battle-draft-editing">编辑中</span>
          </button>
          <button type="button" class="battle-draft-delete" :class="{ 'touch-target': mobile }" :aria-label="`删除攻略：${item.title}`" title="删除攻略" :disabled="busy" @click="emit('remove', item, $event.detail === 0)"><Trash2 :size="14" aria-hidden="true" /></button>
        </li>
      </ul>
      <hr>
    </template>
    <button type="button" class="battle-draft-create" :disabled="createDisabled" :title="fullTitle" @click="emit('create')"><Plus :size="14" aria-hidden="true" />新建攻略</button>
    <div class="battle-draft-import-export">
      <button type="button" :disabled="importDisabled" @click="emit('import')">{{ cloudCaption ? '导入为新攻略' : '导入攻略文件' }}</button>
      <button type="button" :disabled="busy" @click="emit('export')">导出攻略文件</button>
    </div>
    <template v-if="!mobile">
      <hr>
      <button type="button" class="battle-draft-clear" :disabled="clearDisabled" @click="emit('clear', $event)"><Eraser :size="16" aria-hidden="true" />清空当前攻略</button>
    </template>
    <template v-if="roster">
      <hr>
      <div class="battle-draft-roster">
        <p v-if="!roster.error" class="battle-draft-caption">{{ roster.count ? `已读取 ${roster.count} 位我的密探，选人时自动带入配置` : '当前账号暂无已拥有的密探，可手动填写' }}</p>
        <button type="button" :class="{ 'touch-target': mobile }" :disabled="roster.loading" :title="roster.loaded ? '密探名册有改动时重新读取；不会覆盖已编辑的阵容' : undefined" @click="emit('readAccount')">{{ roster.error ? '重试读取' : mobile ? '重新读取' : '重新读取我的密探' }}</button>
      </div>
    </template>
  </div>
</template>

<script setup>
import { Check, Eraser, Plus, Trash2 } from '@lucide/vue'

defineProps({
  cloudCaption: String,
  drafts: Array,
  currentId: String,
  busy: Boolean,
  createDisabled: Boolean,
  importDisabled: Boolean,
  clearDisabled: Boolean,
  fullTitle: String,
  roster: Object,
  mobile: Boolean,
})
const emit = defineEmits(['open', 'remove', 'create', 'import', 'export', 'clear', 'readAccount'])
</script>
