<template>
  <Teleport to="body">
    <div class="modal-mask is-raised" v-on="backdropClose">
      <div ref="panel" class="modal" role="dialog" aria-modal="true" aria-labelledby="cart-save-title" tabindex="-1">
        <div class="modal-head">
          <h3 id="cart-save-title">{{ asNew ? '另存为新方案' : '保存方案' }}</h3>
          <button type="button" aria-label="关闭保存方案弹窗" @click="$emit('close')"><X :size="20" /></button>
        </div>
        <form @submit.prevent="submitSave(existing)">
          <p v-if="account" class="save-tip">保存到：{{ account.game }} · {{ account.name }}</p>
          <div class="fgrid">
            <div class="full">
              <label>方案名称 <em>*</em></label>
              <input ref="nameInput" v-model="draftName" aria-label="方案名称" type="text" maxlength="50" required placeholder="如：周年庆-代号鸢" />
            </div>
          </div>

          <p v-if="loggedIn" class="save-tip">
            <Cloud :size="14" />
            <span>{{ existing ? '将覆盖云端「' + (name || '当前方案') + '」，也可另存为新方案。' : '将保存到云端「我的方案」，随时可加载复原。' }}</span>
          </p>
          <p v-else class="save-tip guest">
            <HardDrive :size="14" />
            <span>当前为游客模式：方案将暂存在本机浏览器。登录后可把方案保存到云端。</span>
          </p>

          <div class="modal-foot">
            <button type="button" class="btn ghost" @click="$emit('close')">取消</button>
            <button
              v-if="existing"
              type="button"
              class="btn ghost"
              :disabled="saving"
              @click="submitSave(false)"
            >另存为新方案</button>
            <button type="submit" class="btn primary" :disabled="saving">
              {{ saving ? '保存中…' : (existing ? '覆盖当前方案' : '保存') }}
            </button>
          </div>
        </form>
      </div>
    </div>
  </Teleport>
</template>

<script setup>
import { ref, watch } from 'vue'
import { X, Cloud, HardDrive } from '@lucide/vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useModalFocus } from '../../composables/useModalFocus.js'

const props = defineProps({
  name: { type: String, default: '' },
  asNew: Boolean,
  existing: { type: Boolean, default: false },
  saving: { type: Boolean, default: false },
  loggedIn: { type: Boolean, default: false },
  account: { type: Object, default: null }
})

const emit = defineEmits(['close', 'save'])
const panel = ref(null)
const nameInput = ref(null)
useModalFocus(ref(true), panel, { initialFocus: () => nameInput.value, onEscape: () => emit('close') })

const draftName = ref(props.asNew ? '' : props.name)
watch(() => props.name, (v) => { draftName.value = v })
const backdropClose = useBackdropClose(() => emit('close'), {
  dirty: () => draftName.value !== (props.asNew ? '' : props.name),
  busy: () => props.saving,
})

// overwrite：true=覆盖当前方案（PUT）；false=另存为新方案（POST）
function submitSave(overwrite) {
  if (props.saving) return
  if (!draftName.value || !draftName.value.trim()) return
  emit('save', { name: draftName.value, overwrite })
}
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.save-tip{
  background:var(--paper);border:1px solid var(--line);border-radius:12px;color:var(--ink-60);
}
.save-tip svg{color:var(--theme-info-text, var(--brand-blue))}
.save-tip.guest{background:var(--yellow);border-color:var(--yellow-deep);color:var(--ink)}
.save-tip.guest svg{color:var(--theme-accent-text, var(--accent-strong))}
</style>
<style scoped src="./planSaveDialogDesktop.css"></style>
<style scoped src="./planSaveDialogMobile.css"></style>
