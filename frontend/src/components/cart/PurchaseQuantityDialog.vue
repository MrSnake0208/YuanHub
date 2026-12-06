<template>
  <Teleport to="body">
    <div class="modal-mask is-raised pqd-mask" v-on="backdropClose">
      <div
        ref="panelRef"
        class="modal pqd-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="pqd-title"
        tabindex="-1"
      >
        <div class="modal-head">
          <h3 id="pqd-title">{{ quantity > 0 ? '修改已购件数' : '记录已购件数' }}</h3>
          <button type="button" class="pqd-close" aria-label="关闭弹窗" :disabled="busy" @click="close">
            <X :size="18" />
          </button>
        </div>

        <form class="pqd-form" novalidate @submit.prevent="submit">
          <div class="pqd-pkg-row">
            <strong class="pqd-pkg-name">{{ pkg.name }}</strong>
            <span class="pqd-pkg-limit">
              {{ pkg.limit === 999 ? '不限购' : `限购 ${pkg.limit} 件` }}
            </span>
          </div>

          <p v-if="pkg.limit === 999 || !pkg.quotaBatch" class="pqd-unverified-note">
            <Info :size="14" aria-hidden="true" />
            <span v-if="pkg.limit === 999">不限购礼包可记录已购件数；新建方案时固定放入 1 件，不按已购扣减。</span>
            <span v-else>该礼包刷新周期尚未核实，记录仍会保留，但「按剩余可购新建」暂不自动扣减。</span>
          </p>

          <div class="pqd-field">
            <label for="pqd-input" class="pqd-label">实际已买件数</label>
            <div class="pqd-stepper">
              <button
                type="button"
                class="pqd-step-btn touch-target"
                :disabled="busy || numericValue <= 0"
                aria-label="减少已购件数"
                @click="step(-1)"
              >
                <Minus :size="15" :stroke-width="2.4" />
              </button>
              <input
                id="pqd-input"
                ref="inputRef"
                v-model.trim="draft"
                type="text"
                inputmode="numeric"
                autocomplete="off"
                class="pqd-input"
                :aria-invalid="!!validation"
                aria-describedby="pqd-hint"
                :readonly="busy"
                @focus="focusQuantity"
              />
              <button
                type="button"
                class="pqd-step-btn touch-target"
                :disabled="busy || numericValue >= pkg.limit"
                aria-label="增加已购件数"
                @click="step(1)"
              >
                <Plus :size="15" :stroke-width="2.4" />
              </button>
            </div>
            <small id="pqd-hint" class="pqd-hint">
              可填 0 至 {{ pkg.limit }} 的整数，填 0 清除记录
            </small>
          </div>

          <div v-if="quickOptions.length > 0" class="pqd-quick-row" role="group" aria-label="快捷件数">
            <button
              v-for="opt in quickOptions"
              :key="opt.value"
              type="button"
              class="pqd-quick-chip"
              :class="{ on: numericValue === opt.value }"
              :aria-pressed="numericValue === opt.value"
              :disabled="busy"
              @click="pickQuick(opt.value)"
            >
              {{ opt.label }}
            </button>
          </div>

          <p v-if="validation || error" class="pqd-error" role="alert">{{ validation || error }}</p>

          <div class="modal-foot pqd-foot">
            <button
              v-if="quantity > 0"
              type="button"
              class="pqd-clear-btn"
              :disabled="busy"
              @click="$emit('save', 0)"
            >
              <RotateCcw :size="13" aria-hidden="true" />
              <span>清除记录</span>
            </button>
            <div class="pqd-foot-right">
              <button type="button" class="btn ghost" :disabled="busy" @click="close">取消</button>
              <button type="submit" class="btn primary" :disabled="busy">{{ busy ? '保存中…' : '保存' }}</button>
            </div>
          </div>
        </form>
      </div>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { X, Minus, Plus, RotateCcw, Info } from '@lucide/vue'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'

const props = defineProps({
  pkg: { type: Object, required: true },
  quantity: { type: Number, required: true },
  busy: Boolean,
  error: { type: String, default: '' },
})
const emit = defineEmits(['close', 'save'])
const initial = String(props.quantity || 1)
const draft = ref(initial)
const validation = ref('')
const panelRef = ref(null)
const inputRef = ref(null)
const visible = ref(true)
useBodyScrollLock(visible)
useModalFocus(visible, panelRef, {
  initialFocus: () => inputRef.value,
  onEscape: close,
  preventRestoreScroll: true,
})
const backdropClose = useBackdropClose(close, { busy: () => props.busy || draft.value !== initial })

watch(draft, () => { validation.value = '' })
const numericValue = computed(() => /^\d+$/.test(draft.value) ? Number(draft.value) : 0)
const quickOptions = computed(() => {
  const limit = props.pkg.limit
  if (limit <= 1) return []
  if (limit === 999) return [1, 2, 3, 5].map(value => ({ value, label: `${value} 件` }))
  const values = limit <= 5 ? Array.from({ length: limit }, (_, i) => i + 1) : [1, Math.floor(limit / 2), limit]
  return values.map(value => ({ value, label: value === limit ? `已购满 (${limit})` : `${value} 件` }))
})

function step(delta) {
  draft.value = String(Math.max(0, Math.min(props.pkg.limit, numericValue.value + delta)))
}

function pickQuick(value) {
  draft.value = String(value)
}

function focusQuantity(event) {
  event.target.select()
  event.target.scrollIntoView?.({ block: 'nearest' })
}

function close() {
  if (!props.busy) emit('close')
}

function submit() {
  if (props.busy) return
  const qty = Number(draft.value)
  if (!/^\d+$/.test(draft.value) || !Number.isInteger(qty) || qty < 0 || qty > props.pkg.limit) {
    validation.value = `请输入 0 至 ${props.pkg.limit} 的整数。`
    inputRef.value?.focus()
    return
  }
  emit('save', qty)
}
</script>

<style scoped>
.pqd-modal {
  max-width: 396px;
}
.pqd-close {
  position: relative;
  display: grid;
  place-items: center;
}
.pqd-form {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.pqd-pkg-row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--cream);
}
.pqd-pkg-name {
  font-size: 14px;
  font-weight: 700;
  color: var(--ink);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pqd-pkg-limit {
  flex: none;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}
.pqd-unverified-note {
  margin: 0;
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 8px 10px;
  border: 1px dashed var(--line);
  border-radius: 8px;
  background: var(--paper);
  color: var(--ink-60);
  font-size: 12px;
  line-height: 1.45;
}
.pqd-unverified-note svg {
  flex: none;
  margin-top: 2px;
  color: var(--theme-strong-text, var(--tea));
}
.pqd-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.pqd-label {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--ink);
}
.pqd-stepper {
  display: grid;
  grid-template-columns: 38px minmax(0, 1fr) 38px;
  align-items: center;
  height: 40px;
  padding: 2px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
}
.pqd-stepper:focus-within {
  border-color: var(--accent);
}
.pqd-step-btn {
  position: relative;
  height: 34px;
  border: none;
  border-radius: 7px;
  background: var(--paper);
  color: var(--ink);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.pqd-step-btn::after {
  content: '';
  position: absolute;
  top: 50%;
  left: 0;
  right: 0;
  width: auto;
  height: 44px;
  transform: translateY(-50%);
}
.pqd-step-btn:disabled {
  opacity: 0.35;
  cursor: default;
}
@media (hover: hover) {
  .pqd-step-btn:hover:not(:disabled) {
    background: var(--yellow);
  }
}
.pqd-input {
  --input-font-size: 17px;
  width: 100%;
  height: 34px;
  border: none !important;
  background: transparent !important;
  text-align: center;
  font-family: var(--font-d);
  font-size: 17px !important;
  font-weight: 800;
  color: var(--theme-strong-text, var(--tea));
  font-variant-numeric: tabular-nums;
  outline: none;
  box-shadow: none !important;
  padding: 0 6px !important;
}
.pqd-hint {
  font-size: 11.5px;
  color: var(--ink-60);
}
.pqd-quick-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.pqd-quick-chip {
  height: 30px;
  padding: 0 11px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink-60);
  font-family: var(--font-b);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  font-variant-numeric: tabular-nums;
}
.pqd-quick-chip.on {
  border-color: var(--tea);
  background: var(--tea);
  color: var(--on-strong);
}
@media (hover: hover) {
  .pqd-quick-chip:hover:not(.on):not(:disabled) {
    border-color: var(--ink-60);
    background: var(--cream);
    color: var(--ink);
  }
}
.pqd-error {
  margin: 0;
  font-size: 12px;
  font-weight: 600;
  color: var(--theme-danger-text, var(--rouge));
}
.pqd-foot {
  margin: 4px -20px -20px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.pqd-foot-right {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 8px;
}
.pqd-clear-btn {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 36px;
  padding: 0 10px;
  border: 1px solid transparent;
  border-radius: 9px;
  background: transparent;
  color: var(--theme-danger-text, var(--rouge));
  font-family: var(--font-b);
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}
@media (hover: hover) {
  .pqd-clear-btn:hover:not(:disabled) {
    border-color: var(--theme-danger-line, color-mix(in srgb, var(--rouge) 35%, var(--line)));
    background: var(--theme-danger-bg, color-mix(in srgb, var(--rouge) 8%, var(--surface)));
  }
}
@media (max-width: 767px) {
  .pqd-input {
    --input-font-size: 16px;
    font-size: 16px !important;
  }
  .pqd-modal { max-width: none; }
  .pqd-foot {
    margin: 4px -16px -16px;
  }
  .pqd-foot-right {
    flex: 1;
  }
  .pqd-foot-right .btn {
    flex: 1;
  }
}
</style>
