<template>
  <div
    class="crow"
    :class="{
      'is-selected': qty > 0,
      'is-nested': nested,
      'is-menu-open': menuOpen,
      'is-purchased-full': purchaseState === 'full',
    }"
  >
    <!-- 列1：数量步进器（桌面/平板行首；手机重排至下层右侧） -->
    <div class="crow-qty">
      <div class="crow-stepper" :class="{ 'has-qty': qty > 0 }">
        <button
          type="button"
          class="crow-step-btn touch-target"
          :disabled="qty <= 0"
          :aria-label="`减少 ${pkg.name} 数量`"
          @click="$emit('set-qty', Math.max(0, qty - 1))"
        >
          <Minus :size="13" :stroke-width="2.4" />
        </button>
        <CartQuantityInput
          class="crow-qty-input"
          :qty="qty" :limit="pkg.limit"
          title="点击数字可直接输入数量"
          :aria-label="`${pkg.name} 数量，限购 ${pkg.limit === 999 ? '不限' : pkg.limit}`"
          @set-qty="$emit('set-qty', $event)" @limit="$emit('limit', $event)"
        />
        <button
          type="button"
          class="crow-step-btn touch-target"
          :disabled="qty >= pkg.limit"
          :aria-label="`增加 ${pkg.name} 数量`"
          @click="$emit('set-qty', Math.min(pkg.limit, qty + 1))"
        >
          <Plus :size="13" :stroke-width="2.4" />
        </button>
      </div>
    </div>

    <!-- 列2：名称与元信息 -->
    <div class="crow-info">
      <div class="crow-title-line">
        <span class="crow-name" :title="pkg.name">{{ flatTier ? flatTier.seriesKey + ' · ' : displayName }}</span>
        <b v-if="flatTier" class="crow-name-tail">{{ flatTier.shortLabel }}</b>
        <span v-if="showCategory && categoryLabel" class="crow-cat-tag">{{ categoryLabel }}</span>
        <span v-if="isBestValue" class="crow-flag is-best">最划算</span>
        <span v-if="isCustom && (!showCategory || categoryLabel !== '自定义')" class="crow-flag is-custom">自定义</span>
        <span v-if="pkg.discountEligible === false" class="crow-flag is-nodisc">不打折</span>
        <button
          v-if="!isCustom"
          type="button"
          class="crow-purchase-btn is-desktop touch-target"
          :class="[`is-${purchaseState}`, { 'is-disabled': purchaseDisabled }]"
          :aria-disabled="purchaseDisabled"
          :title="purchaseTooltip"
          :aria-label="`${pkg.name}：${purchaseLabel}，${purchaseTooltip}`"
          @click.stop="onPurchaseClick"
        >
          <Info v-if="purchaseState === 'unverified'" :size="11" :stroke-width="2.4" aria-hidden="true" />
          <Check v-else-if="purchaseState !== 'none'" :size="11" :stroke-width="2.8" aria-hidden="true" />
          <Check v-else :size="11" :stroke-width="2.2" class="crow-purchase-ghost-ic" aria-hidden="true" />
          <span class="crow-purchase-text">{{ purchaseLabel }}</span>
        </button>
      </div>
      <div class="crow-meta">
        <span>{{ pkg.points }} 积分</span>
        <span v-if="pkg.draws > 0" class="crow-meta-draws">{{ pkg.draws }} 抽</span>
        <span v-if="pkg.extra" class="crow-meta-extra" :title="pkg.extra">{{ pkg.extra }}</span>
        <span class="crow-meta-limit" :class="{ 'is-max': qty > 0 && qty >= pkg.limit && pkg.limit !== 999 }">
          {{ pkg.limit === 999 ? '不限购' : (qty >= pkg.limit ? `限购 ${pkg.limit}/${pkg.limit}` : `限购 ${pkg.limit}`) }}
        </span>
      </div>
    </div>

    <!-- 列3：每抽成本（无抽数不渲染无信息标签） -->
    <div class="crow-cost">
      <span
        v-if="pkg.draws > 0 && pkg.perDraw != null"
        class="crow-cost-pill"
        :class="{ 'is-best': isBestValue }"
      >
        {{ formatMoney(pkg.perDraw, currency, 2) }}/抽
      </span>
      <span v-else class="crow-cost-empty" aria-hidden="true">—</span>
      <button
        v-if="!isCustom"
        type="button"
        class="crow-purchase-btn is-mobile touch-target"
        :class="[`is-${purchaseState}`, { 'is-disabled': purchaseDisabled }]"
        :aria-disabled="purchaseDisabled"
        :title="purchaseTooltip"
        :aria-label="`${pkg.name}：${purchaseLabel}，${purchaseTooltip}`"
        @click.stop="onPurchaseClick"
      >
        <Info v-if="purchaseState === 'unverified'" :size="11" :stroke-width="2.4" aria-hidden="true" />
        <Check v-else-if="purchaseState !== 'none'" :size="11" :stroke-width="2.8" aria-hidden="true" />
        <Check v-else :size="11" :stroke-width="2.2" class="crow-purchase-ghost-ic" aria-hidden="true" />
        <span class="crow-purchase-text">{{ purchaseLabel }}</span>
      </button>
    </div>

    <!-- 列4：单价与原币 -->
    <div class="crow-price">
      <div class="crow-price-main">{{ formatMoney(pkg.calculatedPrice, currency) }}</div>
      <div v-if="subPriceText" class="crow-price-sub">{{ subPriceText }}</div>
    </div>

    <!-- 列5：清零 ×（数量为 0 时继续占位）+ 低频操作「…」菜单 -->
    <div class="crow-tail">
      <button
        type="button"
        class="crow-zero-btn touch-target"
        :class="{ 'is-hidden': qty <= 0 }"
        :tabindex="qty > 0 ? 0 : -1"
        :aria-hidden="qty <= 0"
        :title="`清零 ${pkg.name}`"
        :aria-label="`清零 ${pkg.name} 数量`"
        @click="$emit('set-qty', 0)"
      >
        <X :size="13" :stroke-width="2.4" />
      </button>

      <div class="crow-more-wrap">
        <button
          ref="moreBtnRef"
          type="button"
          class="crow-more-btn touch-target"
          :aria-expanded="menuOpen"
          
          :aria-label="`${pkg.name} 更多操作`"
          @click.stop="$emit('toggle-menu', pkg.id)"
        >
          <MoreHorizontal :size="16" />
        </button>

        <Teleport to="body">
          <div
            v-if="menuOpen"
            ref="menuRef"
            class="crow-menu"
            role="group" :aria-label="`${pkg.name} 操作`"
            @click.stop
          >
            <p v-if="pkg.extra" class="crow-menu-note">{{ pkg.extra }}</p>
            <button
              type="button"
              class="crow-menu-item"
              :aria-pressed="pkg.discountEligible !== false"
              @click="dismissMenu(); $emit('toggle-discount', pkg)"
            >
              <span class="crow-menu-check" :class="{ on: pkg.discountEligible !== false }">
                <Check v-if="pkg.discountEligible !== false" :size="11" :stroke-width="3" />
              </span>
              <span>参与方案折扣</span>
              <span v-if="!discountActive" class="crow-menu-hint">当前不打折</span>
            </button>

            <button
              type="button"
              class="crow-menu-item"
              @click="dismissMenu(); $emit(isCustom ? 'edit-custom' : 'copy-custom', pkg)"
            >
              <Pencil v-if="isCustom" :size="14" />
              <Copy v-else :size="14" />
              <span>{{ isCustom ? '编辑自定义礼包' : '复制为自定义' }}</span>
            </button>

            <button v-if="isCustom" type="button" class="crow-menu-item" @click="dismissMenu(); $emit('copy-custom', pkg)">
              <Copy :size="14" />复制自定义礼包
            </button>

            <template v-if="!isCustom">
              <button type="button" class="crow-menu-item" :disabled="!!purchase.reason"
                @click="dismissMenu(); $emit('edit-purchase', pkg)">
                <Check :size="14" />
                <span>{{ purchasedQty > 0 ? '修改已购件数' : '记录已购' }}</span>
                <span v-if="purchasedQty > 0" class="crow-menu-hint">{{ purchaseState === 'full' ? '已购满' : `${purchasedQty} 件` }}</span>
              </button>
              <p v-if="purchase.reason" class="crow-menu-note">{{ purchase.reason }}</p>
              <button v-if="purchase.qty > 0" type="button" class="crow-menu-item" :disabled="!!purchase.reason"
                @click="dismissMenu(); $emit('clear-purchase', pkg)">
                <RotateCcw :size="14" />清除已购
              </button>
            </template>

            <button
              type="button"
              class="crow-menu-item"
              :disabled="pkg.limit === 999 || qty >= pkg.limit"
              @click="$emit('set-qty', pkg.limit); dismissMenu()"
            >
              <ChevronsUp :size="14" />
              <span>买满限购</span>
              <span class="crow-menu-hint">
                {{ pkg.limit === 999 ? '不限购' : (qty >= pkg.limit ? '已满' : `限 ${pkg.limit}`) }}
              </span>
            </button>

            <button
              v-if="qty > 0"
              type="button"
              class="crow-menu-item"
              @click="$emit('set-qty', 0); dismissMenu()"
            >
              <RotateCcw :size="14" />
              <span>清零（当前 {{ qty }}）</span>
            </button>

            <button
              v-if="isCustom"
              type="button"
              class="crow-menu-item is-danger"
              @click="dismissMenu(); $emit('delete-custom', pkg)"
            >
              <Trash2 :size="14" />
              <span>删除自定义礼包</span>
            </button>
          </div>
        </Teleport>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, toRef } from 'vue'
import { Minus, Plus, X, MoreHorizontal, Copy, Pencil, Trash2, Check, RotateCcw, ChevronsUp, Info } from '@lucide/vue'
import { formatMoney, parseLiannianMeta } from './cartUtils.js'
import CartQuantityInput from './CartQuantityInput.vue'
import { useCartPopover } from './useCartPopover.js'

const props = defineProps({
  pkg: { type: Object, required: true },
  qty: { type: Number, default: 0 },
  currency: { type: String, default: 'CNY' },
  discountActive: { type: Boolean, default: false },
  isCustom: { type: Boolean, default: false },
  isBestValue: { type: Boolean, default: false },
  showCategory: { type: Boolean, default: false },
  categoryLabel: { type: String, default: '' },
  nested: { type: Boolean, default: false },
  shortName: { type: String, default: '' },
  menuOpen: { type: Boolean, default: false },
  purchase: { type: Object, default: () => ({ qty: null, reason: '已购记录不可用' }) },
})

const emit = defineEmits([
  'set-qty',
  'limit',
  'toggle-menu',
  'close-menu',
  'toggle-discount',
  'copy-custom',
  'edit-custom',
  'delete-custom',
  'quick-purchase',
  'purchase-blocked',
  'edit-purchase',
  'clear-purchase',
])

const displayName = computed(() => props.shortName || props.pkg.name)
const flatTier = computed(() => props.showCategory && props.pkg.category === '恋念' && parseLiannianMeta(props.pkg))
const purchaseDisabled = computed(() => Boolean(props.purchase.reason))
const purchasedQty = computed(() => props.purchase.qty ?? 0)
const oneTapPurchase = computed(() => Boolean(props.purchase.batch) && props.purchase.limit === 1)
const purchaseState = computed(() => {
  const { batch, limit } = props.purchase
  if (purchasedQty.value <= 0) return 'none'
  if (!batch) return 'unverified'
  return limit !== 999 && purchasedQty.value >= limit ? 'full' : 'partial'
})
const purchaseLabel = computed(() => {
  const qty = purchasedQty.value
  if (purchaseState.value === 'none') return '记已购'
  if (purchaseState.value === 'unverified') return `已记录 ${qty} 件 · 周期未核实`
  if (purchaseState.value === 'full') return '已购满'
  if (props.purchase.limit === 999) return `已购 ${qty} 件`
  return `已购 ${qty}/${props.purchase.limit}`
})
const purchaseTooltip = computed(() => {
  if (purchaseDisabled.value) return props.purchase.reason
  if (purchaseState.value === 'unverified') return '该礼包刷新周期尚未核实，按剩余可购新建时不扣减；点击修改或清除'
  if (oneTapPurchase.value) return purchasedQty.value > 0 ? '点击恢复未购状态' : '点击一键标记已购满'
  return purchasedQty.value > 0 ? '点击修改或清除已购件数' : '点击记录已购件数'
})

function onPurchaseClick(event) {
  if (purchaseDisabled.value) return emit('purchase-blocked', props.purchase.reason)
  if (oneTapPurchase.value) return emit('quick-purchase', props.pkg, purchasedQty.value > 0 ? 0 : 1)
  event.currentTarget.focus({ preventScroll: true })
  emit('edit-purchase', props.pkg)
}

const subPriceText = computed(() => {
  const parts = []
  if (props.pkg.originalCurrency && props.pkg.originalCurrency !== props.currency) {
    parts.push(formatMoney(props.pkg.originalPrice, props.pkg.originalCurrency))
  } else if (props.currency !== 'CNY' && props.pkg.calculatedPriceCny != null) {
    parts.push(`≈${formatMoney(props.pkg.calculatedPriceCny, 'CNY')}`)
  }
  if (props.discountActive && props.pkg.discountEligible !== false && props.pkg.displayOriginalPrice != null) {
    parts.push(`原 ${formatMoney(props.pkg.displayOriginalPrice, props.currency)}`)
  }
  return parts.join(' · ')
})

const { trigger: moreBtnRef, panel: menuRef, dismiss: dismissMenu } =
  useCartPopover(toRef(props, 'menuOpen'), () => emit('close-menu'))
</script>

<style scoped>
.crow {
  position: relative;
  display: grid;
  grid-template-columns: 96px minmax(0, 1fr) 86px 96px 56px;
  align-items: center;
  column-gap: 10px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  transition: background-color 0.12s var(--ease);
}
.crow:last-child {
  border-bottom: none;
}
.crow.is-selected {
  background: var(--cream);
  box-shadow: inset 3px 0 0 var(--accent);
}
/* 恋念期内行：保持 12px 左内边距使 5 列与普通行及列头严格对齐，以浅色竖线与底色表达层级 */
.crow.is-nested {
  padding-left: 12px;
  background: color-mix(in srgb, var(--surface) 70%, var(--cream));
  box-shadow: inset 3px 0 0 var(--line);
}
.crow.is-nested.is-selected {
  background: var(--cream);
  box-shadow: inset 3px 0 0 var(--accent);
}

/* 已购满轻降噪：不禁用整行（仍可加减/复制），未选入清单时仅柔化名称与价目便于扫读 */
.crow.is-purchased-full:not(.is-selected) {
  background: color-mix(in srgb, var(--paper) 38%, var(--surface));
}
.crow.is-purchased-full:not(.is-selected) .crow-name {
  color: var(--ink-60);
  text-decoration: line-through;
  text-decoration-thickness: 1px;
  text-decoration-color: var(--ink-35);
}
.crow.is-purchased-full:not(.is-selected) .crow-price,
.crow.is-purchased-full:not(.is-selected) .crow-cost-pill {
  opacity: 0.72;
}

@media (hover: hover) {
  .crow:hover {
    background: color-mix(in srgb, var(--yellow) 26%, var(--surface));
  }
  .crow.is-nested:hover {
    background: color-mix(in srgb, var(--yellow) 28%, var(--surface));
  }
  .crow.is-selected:hover,
  .crow.is-nested.is-selected:hover {
    background: color-mix(in srgb, var(--yellow) 36%, var(--cream));
  }
  :global([data-theme="dark"]) .crow:hover {
    background: color-mix(in srgb, var(--theme-highlight, var(--yellow)) 55%, var(--surface));
  }
  :global([data-theme="dark"]) .crow.is-nested:hover {
    background: color-mix(in srgb, var(--theme-highlight, var(--yellow)) 60%, var(--surface));
  }
  :global([data-theme="dark"]) .crow.is-selected:hover,
  :global([data-theme="dark"]) .crow.is-nested.is-selected:hover {
    background: color-mix(in srgb, var(--yellow) 52%, var(--cream));
  }
  .crow:hover .crow-stepper:not(.has-qty) {
    border-color: var(--line);
    background: var(--surface);
  }
  .crow:hover .crow-stepper:not(.has-qty) .crow-step-btn:not(:disabled),
  .crow:hover .crow-stepper:not(.has-qty) .crow-qty-input {
    color: var(--ink-60);
  }
  .crow:hover .crow-purchase-btn.is-none:not(.is-disabled) {
    border-style: solid;
    border-color: var(--line);
    background: var(--surface);
    color: var(--ink-60);
  }
}

.crow-info {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.crow-title-line {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.crow-name {
  font-size: 13.5px;
  font-weight: 700;
  line-height: 1.3;
  color: var(--ink);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.crow-flag {
  flex: none;
  font-size: 10.5px;
  font-weight: 700;
  line-height: 1.2;
  padding: 1px 5px;
  border-radius: 4px;
}
.crow-cat-tag {
  flex: none;
  font-size: 10.5px;
  font-weight: 600;
  line-height: 1.25;
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--paper);
  color: var(--ink-35);
}
.crow-flag.is-best {
  border-radius: 999px;
  padding: 1px 6px;
  border: 1px solid color-mix(in srgb, var(--accent) 55%, transparent);
  background: var(--surface);
  color: var(--theme-accent-text, var(--accent-strong));
}
.crow-flag.is-custom {
  background: var(--paper);
  border: 1px solid var(--line);
  color: var(--theme-strong-text, var(--tea));
}
.crow-flag.is-nodisc {
  background: var(--theme-wash, rgba(73, 59, 44, 0.06));
  color: var(--ink-60);
}

.crow-meta {
  display: flex;
  flex-wrap: nowrap;
  align-items: center;
  gap: 0 8px;
  white-space: nowrap;
  font-size: 11.5px;
  line-height: 1.35;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}
.crow-meta > span + span::before {
  content: '·';
  margin-right: 8px;
  color: var(--ink-35);
}
.crow-meta-draws {
  color: var(--ink);
  font-weight: 600;
}
.crow-meta > span { flex: none; }
.crow-meta > .crow-meta-extra { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
.crow-name-tail { flex: none; font-size: 13px; white-space: nowrap; }
.crow-meta-extra {
  color: var(--theme-strong-text, var(--tea));
}
.crow-meta-limit.is-max {
  color: var(--theme-accent-text, var(--accent-strong));
  font-weight: 700;
}
/* 行内已购标记与直达操作胶囊（原位切换状态，行高零跳动） */
.crow-purchase-btn {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 22px;
  max-width: 100%;
  min-width: 0;
  padding: 0 7px;
  border-radius: 999px;
  font-family: var(--font-b);
  font-size: 11px;
  font-weight: 600;
  line-height: 1;
  cursor: pointer;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
  transition: background-color 0.14s var(--ease), border-color 0.14s var(--ease), color 0.14s var(--ease);
}
.crow-purchase-btn::after {
  content: '';
  position: absolute;
  top: 50%;
  left: -4px;
  right: -4px;
  width: auto;
  height: 40px;
  transform: translateY(-50%);
}
.crow-purchase-btn.is-desktop {
  margin-left: auto;
  flex: 0 1 auto;
}
.crow-purchase-btn.is-mobile {
  display: none;
}
.crow-purchase-btn svg { flex: none; }
.crow-purchase-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
.crow-purchase-btn.is-none {
  border: 1px dashed color-mix(in srgb, var(--line) 85%, transparent);
  background: transparent;
  color: var(--ink-35);
}
.crow-purchase-ghost-ic {
  opacity: 0.72;
}
.crow-purchase-btn.is-full {
  border: 1px solid var(--theme-success-line, color-mix(in srgb, #47704b 64%, transparent));
  background: var(--theme-success-bg, color-mix(in srgb, #47704b 12%, transparent));
  color: var(--theme-success-text, #47704b);
  font-weight: 700;
}
.crow-purchase-btn.is-partial {
  border: 1px solid var(--theme-info-line, color-mix(in srgb, var(--brand-blue) 38%, transparent));
  background: var(--theme-info-wash, color-mix(in srgb, var(--brand-blue) 10%, transparent));
  color: var(--theme-info-text, var(--brand-blue));
  font-weight: 700;
}
.crow-purchase-btn.is-unverified {
  border: 1px dashed var(--line);
  background: var(--paper);
  color: var(--ink-60);
  font-weight: 600;
}
.crow-purchase-btn.is-disabled {
  opacity: 0.42;
  cursor: not-allowed;
}
@media (hover: hover) {
  .crow-purchase-btn.is-none:not(.is-disabled):hover {
    border-style: solid;
    border-color: var(--ink-60);
    background: var(--cream);
    color: var(--ink);
  }
  .crow-purchase-btn.is-full:not(.is-disabled):hover,
  .crow-purchase-btn.is-partial:not(.is-disabled):hover,
  .crow-purchase-btn.is-unverified:not(.is-disabled):hover {
    filter: brightness(0.96);
  }
}

/* 每抽成本列 */
.crow-cost {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  min-width: 0;
}
.crow-cost-pill {
  display: inline-flex;
  align-items: center;
  padding: 2px 7px;
  border-radius: 6px;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--theme-strong-text, var(--tea));
  font-family: var(--font-d);
  font-size: 12px;
  font-weight: 700;
  line-height: 1.3;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.crow-cost-pill.is-best {
  border-color: color-mix(in srgb, var(--accent) 60%, var(--line));
  color: var(--theme-accent-text, var(--accent-strong));
}
.crow-cost-empty {
  font-size: 12px;
  color: var(--ink-35);
  padding-right: 6px;
}

/* 价格列 */
.crow-price {
  text-align: right;
  min-width: 0;
  font-variant-numeric: tabular-nums;
}
.crow-price-main {
  font-family: var(--font-d);
  font-size: 14px;
  font-weight: 650;
  line-height: 1.25;
  color: var(--theme-strong-text, var(--tea));
  white-space: nowrap;
}
.crow-price-sub {
  font-family: var(--font-d);
  font-size: 11px;
  line-height: 1.25;
  color: var(--ink-60);
  white-space: nowrap;
}

/* 行首数量步进器：未选态降噪（淡框、浅色 0），已选态 --accent 描边并加粗数字 */
.crow-qty {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  min-width: 0;
}
.crow-stepper {
  display: inline-flex;
  align-items: center;
  width: 96px;
  height: 30px;
  border: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
  border-radius: 8px;
  background: transparent;
  padding: 1px;
  transition: border-color 0.14s var(--ease), background-color 0.14s var(--ease);
}
.crow-stepper:focus-within {
  border-color: var(--accent);
  background: var(--surface);
}
.crow-stepper.has-qty {
  border-color: var(--accent);
  background: var(--surface);
}
.crow-step-btn {
  position: relative;
  flex: none;
  width: 24px;
  height: 26px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.crow-stepper.has-qty .crow-step-btn {
  background: color-mix(in srgb, var(--paper) 65%, var(--surface));
  color: var(--ink);
}
/* 热区单侧外扩，不侵占中间输入框与相邻按钮 */
.crow-step-btn:first-of-type::after {
  content: '';
  position: absolute;
  top: 50%;
  left: -12px;
  right: 0;
  height: 44px;
  transform: translateY(-50%);
}
.crow-step-btn:last-of-type::after {
  content: '';
  position: absolute;
  top: 50%;
  left: 0;
  right: -10px;
  height: 44px;
  transform: translateY(-50%);
}
.crow-step-btn:disabled {
  opacity: 0.3;
  cursor: default;
}
@media (hover: hover) {
  .crow-step-btn:hover:not(:disabled) {
    background: var(--yellow);
    color: var(--ink);
  }
}

/* iOS 强制 16px 字号时仍能完整显示 3 位数 */
.crow-qty-input {
  position: relative;
  z-index: 1;
  width: 44px;
  min-width: 44px;
  height: 26px;
  border: none;
  background: transparent;
  text-align: center;
  font-family: var(--font-d);
  font-size: 13px;
  font-weight: 500;
  line-height: 1.15;
  color: var(--ink-35);
  font-variant-numeric: tabular-nums;
  outline: none;
  padding: 0 2px;
}
.crow-stepper.has-qty .crow-qty-input {
  font-weight: 800;
  color: var(--theme-accent-text, var(--accent-strong));
}
.crow-qty-input:focus {
  background: var(--surface);
  border-radius: 4px;
  font-weight: 700;
  color: var(--ink);
  box-shadow: inset 0 0 0 1.5px var(--theme-focus, var(--accent));
}

/* 行尾操作列：清零 ×（始终占位）+ 「…」菜单 */
.crow-tail {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
  min-width: 0;
}

.crow-zero-btn {
  position: relative;
  flex: none;
  width: 24px;
  height: 24px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.crow-zero-btn::after {
  content: '';
  position: absolute;
  top: 50%;
  left: -14px;
  right: -2px;
  height: 44px;
  transform: translateY(-50%);
}
.crow-zero-btn.is-hidden {
  visibility: hidden;
  pointer-events: none;
}
@media (hover: hover) {
  .crow-zero-btn:hover:not(.is-hidden) {
    border-color: var(--line);
    background: var(--paper);
    color: var(--theme-danger-text, var(--rouge));
  }
}

/* 「…」菜单 */
.crow-more-wrap {
  position: relative;
  flex: none;
  display: flex;
  justify-content: center;
}
.crow-more-btn {
  position: relative;
  width: 26px;
  height: 26px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.crow-more-btn::after {
  content: '';
  position: absolute;
  top: 50%;
  left: -2px;
  right: -12px;
  height: 44px;
  transform: translateY(-50%);
}
.crow.is-menu-open .crow-more-btn {
  background: var(--paper);
  border-color: var(--line);
  color: var(--ink);
}
@media (hover: hover) {
  .crow-more-btn:hover {
    background: var(--paper);
    color: var(--ink);
  }
}

.crow-menu {
  visibility: hidden;
  position: fixed;
  z-index: var(--z-popover);
  min-width: 186px;
  max-width: calc(100vw - 16px);
  max-height: calc(100dvh - 24px);
  overflow-y: auto;
  padding: 5px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  color: var(--ink);
  box-shadow: 0 10px 24px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16);
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.crow-menu-item {
  width: 100%;
  min-height: 32px;
  padding: 6px 8px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--ink);
  font-family: var(--font-b);
  font-size: 12.5px;
  font-weight: 600;
  display: flex;
  align-items: center;
  gap: 8px;
  text-align: left;
  cursor: pointer;
  white-space: nowrap;
}
@media (hover: hover) {
  .crow-menu-item:hover:not(:disabled) {
    background: var(--cream);
  }
}
.crow-menu-item:disabled {
  opacity: 0.45;
  cursor: default;
}
.crow-menu-item.is-danger {
  color: var(--theme-danger-text, var(--rouge));
}
.crow-menu-check {
  width: 15px;
  height: 15px;
  border-radius: 4px;
  border: 1.5px solid var(--line);
  background: var(--surface);
  display: grid;
  place-items: center;
  flex: none;
}
.crow-menu-check.on {
  border-color: var(--tea);
  background: var(--tea);
  color: var(--on-strong);
}
.crow-menu-hint {
  margin-left: auto;
  font-size: 11px;
  font-weight: 500;
  color: var(--ink-60);
}

/* 紧凑桌面（1200–1399px）：双栏下正文宽 892–1091px，将单价与每抽合并为一列上下排布，保证名称列 ≥230px */
@media (min-width: 1200px) and (max-width: 1399px) {
  .crow {
    grid-template-columns: 96px minmax(0, 1fr) 104px 56px;
    grid-template-rows: auto auto;
    grid-template-areas:
      'qty info price tail'
      'qty info cost  tail';
    row-gap: 2px;
    column-gap: 10px;
  }
  .crow-qty {
    grid-area: qty;
    align-self: center;
  }
  .crow-info {
    grid-area: info;
    align-self: center;
  }
  .crow-price {
    grid-area: price;
    align-self: end;
  }
  .crow-cost {
    grid-area: cost;
    align-self: start;
    justify-content: flex-end;
  }
  .crow-cost-pill {
    padding: 1px 6px;
    font-size: 11px;
  }
  .crow-cost-empty {
    display: none;
  }
  .crow-tail {
    grid-area: tail;
    align-self: center;
  }
}

/* 手机端（≤767px）：保持紧凑两层行，去掉行内清零 × 避免与 + 热区重叠（清零收进「…」菜单） */
@media (max-width: 767px) {
  .crow {
    grid-template-columns: minmax(0, 1fr) auto 26px;
    grid-template-areas:
      'info price more'
      'cost stepper stepper';
    row-gap: 4px;
    column-gap: 6px;
    padding: 7px 10px;
  }
  .crow.is-nested {
    padding-left: 18px;
  }
  .crow.is-nested:not(.is-selected) {
    box-shadow: none;
  }
  .crow-tail {
    display: contents;
  }
  .crow-zero-btn {
    display: none;
  }
  .crow-info {
    grid-area: info;
    gap: 1px;
  }
  .crow-price {
    grid-area: price;
    align-self: start;
  }
  .crow-more-wrap {
    grid-area: more;
    align-self: start;
  }
  .crow-more-btn::after {
    top: -7px;
    bottom: -4px;
    height: auto;
    transform: none;
  }
  .crow-cost {
    grid-area: cost;
    justify-content: flex-start;
    gap: 6px;
  }
  .crow-cost-empty {
    display: none;
  }
  .crow-cost-pill {
    padding: 1px 6px;
    font-size: 11.5px;
    flex: none;
  }
  .crow-qty {
    grid-area: stepper;
    justify-content: flex-end;
  }
  .crow-name {
    font-size: 13.5px;
    line-height: 1.25;
  }
  .crow-meta {
    flex-wrap: nowrap;
    overflow: hidden;
    gap: 0 6px;
    font-size: 11px;
    line-height: 1.25;
    white-space: nowrap;
  }
  .crow-meta > span {
    flex: none;
  }
  .crow-purchase-btn.is-desktop {
    display: none;
  }
  .crow-purchase-btn.is-mobile {
    display: inline-flex;
    flex: 0 1 auto;
    height: 23px;
    padding: 0 7px;
    font-size: 11px;
  }
  .crow-purchase-btn.is-mobile::after {
    top: -8px;
    bottom: -13px;
    left: -3px;
    right: -2px;
    height: auto;
    transform: none;
  }
  .crow-meta > span + span::before {
    margin-right: 6px;
  }
  .crow-meta-extra {
    flex: 0 1 auto !important;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .crow-price-main {
    font-size: 13.5px;
    line-height: 1.2;
  }
  .crow-price-sub {
    font-size: 10.5px;
    line-height: 1.2;
  }
  .crow-stepper {
    width: auto;
    height: 30px;
  }
  .crow-step-btn {
    width: 26px;
    height: 26px;
  }
  .crow-step-btn:first-of-type::after,
  .crow-step-btn:last-of-type::after {
    top: -6px;
    bottom: -9px;
    height: auto;
    transform: none;
  }
  .crow-qty-input {
    width: 46px;
    min-width: 46px;
    height: 26px;
    font-size: 13px;
  }
}

@media (hover: none) {
  .crow-step-btn,
  .crow-zero-btn,
  .crow-more-btn,
  .crow-menu-item,
  .crow-purchase-btn {
    -webkit-tap-highlight-color: transparent;
  }
}
.crow :focus-visible, .crow-menu :focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: -2px;
}
.crow-menu { max-height: calc(100dvh - 16px); overflow-y: auto; }
.crow-menu-note {
  max-width: 240px;
  padding: 6px 9px;
  border-bottom: 1px solid var(--line);
  color: var(--ink-60);
  font-size: 12px;
  overflow-wrap: anywhere;
}
@media (max-width: 1199px) {
  .crow-menu { max-height: calc(100dvh - 132px); }
}
</style>
