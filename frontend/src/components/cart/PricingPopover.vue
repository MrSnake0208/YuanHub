<template>
  <div class="pricing-pop" role="dialog" aria-label="计价设置" @click.stop>
    <div class="pricing-pop-head">
      <strong>计价与汇率设置</strong>
      <button type="button" class="pricing-pop-close touch-target" aria-label="关闭计价设置" @click="$emit('close')">
        <X :size="15" />
      </button>
    </div>

    <div class="pricing-pop-body">
      <div class="pricing-field">
        <label for="cart-currency">预算显示币种</label>
        <select
          id="cart-currency"
          :value="pricing.currency"
          @change="updateField('currency', $event.target.value)"
        >
          <option v-for="code in ledgerCurrencies" :key="code" :value="code">
            {{ currencyNames[code] }} ({{ code }})
          </option>
        </select>
      </div>

      <div class="pricing-field">
        <label for="cart-discount">支付比例（折后百分比）</label>
        <div class="pricing-discount-row">
          <div class="pricing-pct-wrap">
            <input
              id="cart-discount"
              type="number"
              min="0.01"
              max="100"
              step="any"
              :value="pricing.discount_percent"
              @input="updateDiscount($event.target.value)"
            />
            <span>%</span>
          </div>
          <button
            type="button"
            class="pricing-quick-btn"
            :aria-pressed="Number(pricing.discount_percent) === 100"
            @click="updateField('discount_percent', 100)"
          >
            不打折
          </button>
          <button
            type="button"
            class="pricing-quick-btn"
            :aria-pressed="Number(pricing.discount_percent) === 95"
            @click="updateField('discount_percent', 95)"
          >
            九五折
          </button>
          <button
            type="button"
            class="pricing-quick-btn"
            :aria-pressed="Number(pricing.discount_percent) === 90"
            @click="updateField('discount_percent', 90)"
          >
            九折
          </button>
        </div>
        <p class="pricing-hint">仅影响预算金额，不改变积分与抽数；单个礼包可在行尾「…」菜单排除折扣。</p>
      </div>

      <div class="pricing-rates-block">
        <div class="pricing-rates-title">参考汇率（1 外币 = ? CNY）</div>
        <div class="pricing-rates-grid">
          <label>
            <span>USD → CNY</span>
            <input
              type="number"
              step="0.01"
              min="0"
              :value="legacyUsd ? usdDraft : (pricing.rates.USD ?? '')"
              :aria-invalid="usdError ? true : undefined"
              :aria-describedby="usdError ? 'cart-usd-error' : undefined"
              :placeholder="legacyUsd ? undefined : '默认 ' + usdRate"
              @input="legacyUsd ? $emit('update:usdRate', $event.target.value) : onExtraRate('USD', $event.target.value)"
            />
          </label>
          <label>
            <span>HKD → CNY</span>
            <input
              type="number"
              step="0.01"
              min="0.000001" max="1000000"
              placeholder="如 0.92"
              :value="pricing.rates.HKD ?? ''"
              @input="onExtraRate('HKD', $event.target.value)"
            />
          </label>
          <label>
            <span>JPY → CNY</span>
            <input
              type="number"
              step="0.001"
              min="0.000001" max="1000000"
              placeholder="如 0.048"
              :value="pricing.rates.JPY ?? ''"
              @input="onExtraRate('JPY', $event.target.value)"
            />
          </label>
        </div>
        <p v-if="usdError" id="cart-usd-error" class="pricing-error" role="alert">{{ usdError }}；当前仍按 {{ usdRate }} 换算。</p>
        <p class="pricing-hint">港币、日元汇率需手动填写。修改显示币种不会改写原礼包标价。</p>
      </div>
    </div>
  </div>
</template>

<script setup>
import { X } from '@lucide/vue'
import { ledgerCurrencies, currencyNames } from '../../utils/ledgerPricing.js'

const props = defineProps({
  pricing: { type: Object, required: true },
  legacyUsd: Boolean,
  usdDraft: String,
  usdError: String,
  usdRate: { type: Number, required: true },
})

const emit = defineEmits(['update:pricing', 'update:usdRate', 'close'])

function updateField(key, val) {
  emit('update:pricing', { ...props.pricing, [key]: val })
}

function updateDiscount(raw) {
  updateField('discount_percent', raw === '' ? '' : Number(raw))
}

function onExtraRate(code, raw) {
  updateField('rates', { ...props.pricing.rates, [code]: raw === '' ? '' : Number(raw) })
}
</script>

<style scoped>
.pricing-pop {
  width: min(360px, calc(100vw - 24px));
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
  box-shadow: 0 12px 32px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16);
  color: var(--ink);
  overflow: hidden;
}
.pricing-pop-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 14px;
  background: var(--cream);
  border-bottom: 1px solid var(--line);
  font-size: 13px;
}
.pricing-pop-close {
  position: relative;
  width: 26px;
  height: 26px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.pricing-pop-close::after {
  content: '';
  position: absolute;
  left: 50%;
  top: 50%;
  width: 44px;
  height: 44px;
  transform: translate(-50%, -50%);
}
@media (hover: hover) {
  .pricing-pop-close:hover {
    background: var(--paper);
    color: var(--ink);
  }
}

.pricing-pop-body {
  padding: 12px 14px 14px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.pricing-field {
  display: flex;
  flex-direction: column;
  gap: 5px;
}
.pricing-field > label {
  font-size: 12px;
  font-weight: 700;
  color: var(--ink-60);
}
.pricing-field select,
.pricing-pct-wrap input,
.pricing-rates-grid input {
  width: 100%;
  min-height: 34px;
  padding: 5px 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  font-family: var(--font-b);
  font-size: 13px;
}
.pricing-discount-row {
  display: flex;
  align-items: center;
  gap: 6px;
}
.pricing-pct-wrap {
  position: relative;
  width: 82px;
  flex: none;
}
.pricing-pct-wrap input {
  padding-right: 22px;
  font-family: var(--font-d);
  font-weight: 700;
}
.pricing-pct-wrap span {
  position: absolute;
  right: 8px;
  top: 50%;
  transform: translateY(-50%);
  font-size: 12px;
  color: var(--ink-60);
  pointer-events: none;
}
.pricing-quick-btn {
  flex: 1;
  min-height: 34px;
  padding: 4px 6px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}
.pricing-quick-btn[aria-pressed="true"] {
  background: var(--tea);
  border-color: var(--tea);
  color: var(--on-strong);
}
.pricing-rates-block {
  border-top: 1px dashed var(--line);
  padding-top: 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.pricing-rates-title {
  font-size: 12px;
  font-weight: 700;
  color: var(--ink-60);
}
.pricing-rates-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}
.pricing-rates-grid label {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 11px;
  color: var(--ink-60);
}
.pricing-rates-grid input {
  font-family: var(--font-d);
  font-size: 12.5px;
  padding: 5px 8px;
}
.pricing-hint {
  font-size: 11.5px;
  line-height: 1.5;
  color: var(--ink-60);
}
.pricing-pop :focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: -2px; }
.pricing-error { font-size: 12px; color: var(--theme-danger-text, var(--rouge)); }
@media (max-width: 767px) {
  .pricing-pop input, .pricing-pop select { font-size: 16px; }
}
</style>
