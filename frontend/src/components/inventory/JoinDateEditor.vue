<template>
  <PlannerGrowthOverlay :id="nested ? 'batch-join-date' : undefined" title="哪天入坑" :anchor="anchor" :busy="busy" @close="requestClose">
    <div ref="fields" class="jd-row">
      <select :disabled="busy" v-model.number="year" aria-label="年"><option v-for="n in years" :key="n" :value="n">{{ n }} 年</option></select>
      <select :disabled="busy" v-model.number="month" aria-label="月"><option v-for="n in months" :key="n" :value="n">{{ n }} 月</option></select>
      <select :disabled="busy" v-model.number="date" aria-label="日"><option :value="0">不记得</option><option v-for="n in dates" :key="n" :value="n">{{ n }} 日</option></select>
    </div>
    <p class="jd-note">入坑后才上线的密探，从上线那天算。不记得几号按 1 日算。</p>
    <p v-if="error" class="sh-edit-error" role="alert">{{ error }}</p>
    <div class="jd-foot">
      <button :disabled="busy" v-if="value" type="button" class="sh-btn-text" @click="$emit('save', '')">清除</button>
      <span />
      <button :disabled="busy" type="button" class="sh-btn-ghost" @click="requestClose">取消</button>
      <button :disabled="busy" type="button" class="sh-btn-primary" @click="save">{{ busy ? '保存中…' : '保存' }}</button>
    </div>
  </PlannerGrowthOverlay>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import PlannerGrowthOverlay from '../operator/PlannerGrowthOverlay.vue'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { dialog } from '../../utils/dialog.js'
const props = defineProps({ nested: Boolean, busy: Boolean, error: String, anchor: Object, value: String, today: String })
const emit = defineEmits(['close', 'save'])
const fields = ref(null)
const { isPhone } = useViewportTier()
// PlannerGrowthOverlay 在手机端自行管理焦点，桌面嵌套时也要接管清单的焦点和 Escape。
const panel = computed(() => fields.value?.closest('[role="dialog"]'))
useModalFocus(() => props.nested && !isPhone.value, panel, {
  initialFocus: () => panel.value, onEscape: requestClose, preventScroll: true, preventRestoreScroll: true
})
const [nowYear, nowMonth, nowDate] = props.today.split('-').map(Number)
const saved = props.value ? props.value.split('-').map(Number) : [nowYear, nowMonth, 0]
const year = ref(saved[0]), month = ref(saved[1]), date = ref(saved[2])
const upTo = n => Array.from({ length: n }, (_, i) => i + 1)
const years = upTo(nowYear - 2022).map(n => nowYear + 1 - n)
const months = computed(() => upTo(year.value === nowYear ? nowMonth : 12))
const dates = computed(() => upTo(year.value === nowYear && month.value === nowMonth ? nowDate : new Date(year.value, month.value, 0).getDate()))
watch([months, dates], () => {
  month.value = Math.min(month.value, months.value.length)
  date.value = Math.min(date.value, dates.value.length)
})
function save() {
  emit('save', [year.value, String(month.value).padStart(2, '0'), String(date.value || 1).padStart(2, '0')].join('-'))
}
const dirty = computed(() => year.value !== saved[0] || month.value !== saved[1] || date.value !== saved[2])
async function requestClose() {
  if (props.busy) return
  if (!dirty.value || await dialog.confirm({ title: '放弃未保存的修改？', message: '这次填写的内容会丢失。', confirmText: '放弃修改', cancelText: '继续编辑' })) emit('close')
}
</script>

<style scoped>
:global(#batch-join-date) { z-index: var(--z-overlay-raised); }
.jd-row { display: grid; grid-template-columns: 1.2fr 1fr 1.1fr; gap: 8px; }
.jd-row select { min-width: 0; width: 100%; }
.jd-note { margin: 8px 0 0; color: var(--ink-60); font-size: 12px; }
.jd-foot { display: flex; align-items: center; gap: 6px; margin-top: 14px; }
.jd-foot span { flex: 1; }
.jd-foot :is(.sh-btn-ghost, .sh-btn-primary) { height: 32px; }
</style>
