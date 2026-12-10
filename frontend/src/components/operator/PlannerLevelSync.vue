<template>
  <Teleport to="body" :disabled="!isPhone">
    <div :class="isPhone ? 'level-sheet-mask' : 'level-inline'" v-on="isPhone ? backdropClose : {}">
      <section ref="panel" class="level-panel ledger-popover" :role="isPhone ? 'dialog' : undefined"
        :aria-modal="isPhone || undefined" :aria-labelledby="titleId" tabindex="-1" @keydown.esc.stop="close">
        <span v-if="isPhone" class="level-grip" aria-hidden="true"></span>
        <div class="level-heading">
          <h3 :id="titleId"><label :for="levelId">{{ name }}在游戏里升到了</label></h3>
          <div class="level-stepper">
            <button type="button" aria-label="降低等级" :disabled="executeBusy || value <= targetInput.min" @click="step(-1)">−</button>
            <span class="level-value">Lv<input :id="levelId" ref="levelInput" v-bind="targetInput" type="number" inputmode="numeric" step="1" :disabled="executeBusy"
              @input="emit('target-change', $event)" @change="emit('target-change', $event)" @keydown.enter.prevent="$event.target.blur()"></span>
            <button type="button" aria-label="提高等级" :disabled="executeBusy || value >= targetInput.max" @click="step(1)">+</button>
          </div>
        </div>
        <p class="level-hint">{{ suggestedLevel > 0 ? '默认填到当前库存可升的等级，已计入兵书和突破材料，不超过目标。请按实际等级修改。' : '先用下一级展示所需材料，可按实际等级修改。' }}</p>
        <label v-if="showBreakthrough" class="level-breakthrough">
          <input type="checkbox" :checked="breakthrough" :disabled="breakthroughDisabled" @change="emit('breakthrough-change', $event)">
          已突破？不计这次突破材料
        </label>
        <p v-if="previewBusy" role="status">正在核对库存与养成版本…</p>
        <p v-else-if="previewError" role="alert">{{ previewError }} <button type="button" @click="emit('retry')">重试</button></p>
        <template v-else-if="preview">
          <ul class="level-costs">
            <li v-for="item in displayRequirements" :key="(item.entity_type || item.entityType) + ':' + item.id">
              <img v-if="resourceIcon(item.id)" :src="resourceIcon(item.id)" alt="" width="32" height="32" @error="hideFailedItemIcon">
              <span>{{ requirementName(item) }}</span>
              <b>−{{ format(requirementValue(item, 'required')) }}</b>
              <span class="level-stock" :class="{ 'level-gap': requirementValue(item, 'balance_after') < 0 }">
                库存 {{ format(requirementValue(item, 'owned')) }}<template v-if="requirementValue(item, 'balance_after') < 0"> · 还差 {{ format(-requirementValue(item, 'balance_after')) }}</template><template v-else> → {{ format(requirementValue(item, 'balance_after')) }}</template>
              </span>
            </li>
            <li v-if="moneyRequired > 0">
              <span class="level-coin" aria-hidden="true">铢</span><span>五铢钱</span><b>−{{ format(moneyRequired) }}</b><span class="level-stock">游戏内消耗，站内不扣</span>
            </li>
          </ul>
          <p v-if="!displayRequirements.length">无需扣除库存道具</p>
          <p v-if="confirmHint" class="level-blocked" role="status">{{ confirmHint }}</p>
          <p v-for="reason in blockingReasons" :key="reason.code + ':' + reason.message" class="level-blocked" role="status">{{ reasonMessage(reason) }}</p>
        </template>
        <footer class="level-actions">
          <button type="button" :disabled="executeBusy" @click="close">取消</button>
          <button type="button" class="level-confirm" :disabled="executeBusy || !available || !preview || value !== Number(preview.to)" @click="emit('execute')">{{ executeBusy ? '正在同步…' : '确认并扣库存' }}</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, onMounted, ref, useId, watch } from 'vue'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { hideFailedItemIcon } from '../../store/itemCatalog.js'

defineOptions({ inheritAttrs: false })
const props = defineProps({
  name: String, suggestedLevel: Number, targetInput: { type: Object, required: true },
  showBreakthrough: Boolean, breakthrough: Boolean, breakthroughDisabled: Boolean, available: Boolean,
  previewBusy: Boolean, previewError: String, preview: Object, executeBusy: Boolean,
  displayRequirements: Array, blockingReasons: Array, resourceIcon: Function,
  requirementName: Function, requirementValue: Function, reasonMessage: Function,
})
const emit = defineEmits(['close', 'retry', 'execute', 'target-change', 'breakthrough-change'])
const { isPhone } = useViewportTier()
const panel = ref(null)
const levelInput = ref(null)
const titleId = 'planner-level-sync-' + useId()
const levelId = titleId + '-input'
const value = computed(() => Number(props.targetInput.value))
const moneyRequired = computed(() => Number(props.preview?.money_required ?? props.preview?.moneyRequired ?? 0))
const format = amount => amount.toLocaleString('zh-CN')
const confirmHint = computed(() => {
  if (!props.preview || props.available && value.value === Number(props.preview.to)) return ''
  if (value.value !== Number(props.preview.to)) return '请填写有效等级，等待库存核对完成。'
  const gaps = props.displayRequirements.filter(item => props.requirementValue(item, 'balance_after') < 0)
    .map(item => props.requirementName(item) + ' ' + format(-props.requirementValue(item, 'balance_after')))
  if (gaps.length) return '还缺 ' + gaps.join('、') + '。可调低等级或补录库存后再同步。'
  return props.blockingReasons.length ? '' : '暂时不能同步这个等级，请核对等级与库存。'
})
function close() { if (!props.executeBusy) emit('close') }
function step(amount) {
  levelInput.value.value = String(value.value + amount)
  emit('target-change', { target: levelInput.value })
}
const backdropClose = useBackdropClose(close, { busy: () => props.executeBusy })
useModalFocus(() => isPhone.value, panel, { initialFocus: () => panel.value, onEscape: close, preventScroll: true, preventRestoreScroll: true })
let previewRevealed = false
onMounted(() => { if (!isPhone.value) panel.value?.focus({ preventScroll: true }) })
watch(() => props.preview, preview => {
  if (!preview || isPhone.value || previewRevealed) return
  previewRevealed = true
  panel.value?.scrollIntoView({ block: 'nearest' })
}, { flush: 'post' })
watch(isPhone, mobile => { if (!mobile) panel.value?.focus({ preventScroll: true }) }, { flush: 'post' })
watch(isPhone, (mobile, _, onCleanup) => {
  if (!mobile) return
  const previous = document.body.style.overflow
  document.body.style.overflow = 'hidden'
  onCleanup(() => { document.body.style.overflow = previous })
}, { immediate: true })
</script>

<style scoped>
.level-inline { grid-column: 1 / -1; padding: 4px 0; }
.level-panel { min-width: 0; padding: 16px; border: 1px solid var(--line); border-radius: 14px; background: var(--theme-surface, var(--surface)); color: var(--ink); }
.level-heading { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
h3 { margin: 0; font: 800 16px var(--font-b); }
.level-stepper, .level-actions { display: flex; align-items: center; }
button, input[type=number] { border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); min-height: var(--control-h-sm); font: 700 14px var(--font-b); }
button { padding: 0 12px; cursor: pointer; }
button:disabled { opacity: .5; cursor: not-allowed; }
.level-stepper { border: 1px solid var(--line); border-radius: 10px; }
.level-stepper button { width: 38px; padding: 0; border: 0; background: var(--cream); font-size: 18px; }
.level-value { display: inline-flex; align-items: center; justify-content: center; padding-inline: 6px; font: 800 15px var(--font-d); }
.level-stepper input { width: 32px; min-width: 0; padding: 0; border: 0; text-align: center; font-family: var(--font-d); appearance: textfield; }
.level-stepper input::-webkit-inner-spin-button { appearance: none; }
.level-hint, .level-breakthrough { margin: 8px 0; color: var(--ink-60); font-size: 13px; }
.level-coin { display: grid; place-items: center; flex: none; width: 32px; height: 32px; border-radius: 50%; background: var(--yellow); color: var(--theme-accent-text, var(--accent-strong)); font: 900 14px var(--font-s); }
.level-costs { margin: 8px 0; padding: 0; list-style: none; border-top: 1px dashed var(--line); }
.level-inline .level-costs { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); column-gap: 16px; }
.level-costs li { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 10px; padding: 8px 0; border-bottom: 1px dashed var(--line); font-size: 15px; }
.level-costs img { flex: none; width: 32px; height: 32px; }
.level-costs b, .level-gap { color: var(--theme-danger-text, var(--rouge)); }
.level-blocked { margin: 8px 0; color: var(--theme-danger-text, var(--rouge)); font-size: 14px; }
.level-stock { margin-left: auto; font-family: var(--font-d); }
.level-actions { justify-content: flex-end; gap: 8px; margin-top: 12px; }
.level-confirm { border-color: var(--tea); background: var(--theme-control-bg, var(--tea)); color: var(--on-strong); }
.level-sheet-mask { position: fixed; z-index: var(--z-overlay-panel); inset: 0; display: flex; align-items: flex-end; background: var(--theme-overlay, rgba(73, 59, 44, .38)); }
.level-sheet-mask .level-panel { width: 100%; max-height: 85dvh; overflow-y: auto; overscroll-behavior: contain; padding: 8px 18px 0; border-radius: 20px 20px 0 0; }
.level-sheet-mask .level-actions { position: sticky; bottom: 0; padding: 8px 0 calc(16px + env(safe-area-inset-bottom)); background: var(--theme-surface, var(--surface)); }
.level-sheet-mask .level-actions > button { flex: 1; min-height: var(--control-h-lg); }
.level-grip { display: block; width: 40px; height: 4px; margin: 2px auto 12px; border-radius: 4px; background: var(--line); }
</style>
