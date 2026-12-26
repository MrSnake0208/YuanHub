<template>
  <aside class="wb" :class="{ 'is-drawer': drawer }" aria-label="预算账单工作台">
    <!-- 顶部固定区：总览 + 累充目标 ==================== -->
    <div class="wb-top">
      <button
        v-if="drawer"
        type="button"
        class="wb-grip"
        aria-label="收起账单抽屉"
        @click="$emit('close')"
      >
        <span></span>
      </button>
      <div class="wb-head">
        <div class="wb-head-title">
          <Receipt :size="16" aria-hidden="true" />
          <h2>预算账单</h2>
          <span class="wb-head-count">{{ cartItems.length }} 种 · {{ totalItemQty }} 件</span>
        </div>
        <button
          v-if="drawer"
          data-receipt-close
          type="button"
          class="wb-close-btn touch-target"
          aria-label="关闭账单抽屉"
          @click="$emit('close')"
        >
          <X :size="16" />
          <span>收起</span>
        </button>
      </div>

      <!-- 四项核心数字（总价、总抽数、总积分、平均每抽） -->
      <div class="wb-summary">
        <div class="wb-total-row">
          <div class="wb-total-main">
            <span class="wb-total-label">预计支出</span>
            <strong class="wb-total-amount">{{ budgetTotalStatus || formatMoney(totalAmount, currency) }}</strong>
          </div>
          <div class="wb-total-tags">
            <span class="wb-chip">{{ currency }}</span>
            <span v-if="discountPercent != null && discountPercent < 100" class="wb-chip is-accent">{{ discountPercent }}%</span>
            <span v-if="hasUsdItems && currency !== 'USD'" class="wb-total-usd">
              原标 {{ formatMoney(totalUsd, 'USD') }}
            </span>
          </div>
        </div>

        <div class="wb-metrics">
          <div class="wb-metric">
            <span class="wb-metric-k">总抽数</span>
            <strong class="wb-metric-v">{{ formatDraws(totalDraws) }}<small>抽</small></strong>
          </div>
          <div class="wb-metric">
            <span class="wb-metric-k">总积分</span>
            <strong class="wb-metric-v">{{ formatCompactNumber(totalPoints) }}</strong>
          </div>
          <div class="wb-metric">
            <span class="wb-metric-k" title="仅计含抽数的礼包，不含无抽数礼包">
              平均每抽<em class="wb-metric-note">仅含抽</em>
            </span>
            <strong class="wb-metric-v is-accent">
              {{ totalDraws > 0 ? formatMoney(avgDrawCost, currency, 2) : '—' }}
            </strong>
          </div>
        </div>

        <label class="wb-initial-row">
          <span class="wb-initial-label"><Gift :size="13" aria-hidden="true" />已有初始积分</span>
          <input
            type="number"
            min="0"
            inputmode="numeric"
            class="wb-initial-input"
            :value="initialPoints || ''"
            placeholder="0"
            aria-label="已有初始积分"
            @input="onInitialChange($event.target.value)"
          />
        </label>
      </div>

      <!-- 累充目标条（有进行中活动时常驻固定；无活动时默认折叠为一行说明） -->
      <button
        v-if="activeCampaign"
        type="button"
        class="wb-goal is-active"
        @click="activeTab = 'milestones'"
      >
        <div class="wb-goal-top">
          <span class="wb-goal-name">
            <span class="wb-goal-dot" aria-hidden="true"></span>
            {{ activeCampaign.name }}
          </span>
          <span class="wb-goal-tier">
            <template v-if="activeCampaign.allUnlocked">已全解锁 {{ formatCompactNumber(activeCampaign.maxPoints) }} 档</template>
            <template v-else-if="activeCampaign.currentTier">已达 {{ formatCompactNumber(activeCampaign.currentTier.points) }} 档</template>
            <template v-else>未达首档</template>
            <ChevronRight :size="13" aria-hidden="true" />
          </span>
        </div>

        <div class="wb-goal-bar" role="progressbar" :aria-valuenow="Math.round(activeCampaign.percentToNext)" aria-valuemin="0" aria-valuemax="100">
          <span class="wb-goal-bar-fill" :style="{ width: activeCampaign.percentToNext + '%' }"></span>
        </div>

        <div class="wb-goal-detail">
          <template v-if="activeCampaign.nextTier">
            <span class="wb-goal-gap">
              差 <b>{{ formatCompactNumber(activeCampaign.remaining) }}</b> 分达 {{ formatCompactNumber(activeCampaign.nextTier.points) }} 档
            </span>
            <span v-if="activeCampaign.nextTier.rewards?.length" class="wb-goal-rewards">
              <RewardChip
                v-for="r in activeCampaign.nextTier.rewards"
                :key="r.name"
                :reward="r"
                compact
              />
            </span>
          </template>
          <template v-else>
            <span class="wb-goal-gap">已解锁全部 {{ activeCampaign.tiers.length }} 档奖励</span>
          </template>
        </div>
      </button>

      <button
        v-else
        type="button"
        class="wb-goal is-inactive"
        @click="openHistoryTab"
      >
        <span class="wb-goal-inactive-text">当前无进行中累充活动</span>
        <span class="wb-goal-inactive-link">
          查看档位 ({{ historyCampaigns.length }})
          <ChevronRight :size="13" aria-hidden="true" />
        </span>
      </button>

      <!-- 中间内容区 Tab 栏 -->
      <div class="wb-tabs" role="tablist" aria-label="清单与累充档位切换" @keydown="moveTabFocus">
        <button
          type="button"
          role="tab"
          class="wb-tab"
          :aria-selected="activeTab === 'items'"
          :tabindex="activeTab === 'items' ? 0 : -1"
          id="cart-tab-items" aria-controls="cart-pane-items"
          @click="activeTab = 'items'"
        >
          <span>已选清单</span>
          <span class="wb-tab-badge">{{ cartItems.length }}</span>
        </button>
        <button
          type="button"
          role="tab"
          class="wb-tab"
          :aria-selected="activeTab === 'milestones'"
          :tabindex="activeTab === 'milestones' ? 0 : -1"
          id="cart-tab-milestones" aria-controls="cart-pane-milestones"
          @click="activeTab = 'milestones'"
        >
          <span>累充档位</span>
          <span v-if="activeCampaign" class="wb-tab-badge is-gold">
            {{ activeCampaign.unlocked.length }}/{{ activeCampaign.tiers.length }}
          </span>
          <span v-else-if="historyCampaigns.length" class="wb-tab-badge">参考</span>
        </button>
      </div>
    </div>

    <!-- ==================== 中间独立滚动区 ==================== -->
    <div class="wb-mid">
      <!-- Tab 1：可删改单行清单 -->
      <div v-if="activeTab === 'items'" class="wb-items-pane" role="tabpanel" id="cart-pane-items" aria-labelledby="cart-tab-items">
        <div v-if="cartItems.length === 0" class="wb-empty">
          <ShoppingCart :size="26" class="wb-empty-ic" aria-hidden="true" />
          <p class="wb-empty-title">清单还是空的</p>
          <p class="wb-empty-sub">在礼包目录点加号逐项挑选，或直接以整套礼包起步再删减。</p>

          <div class="wb-empty-starts">
            <button
              type="button"
              class="wb-start-btn"
              :disabled="!allPackagesReady"
              @click="$emit('start-all')"
            >
              <span class="wb-start-main">
                <Gift :size="14" aria-hidden="true" />
                <strong>用全部礼包新建</strong>
              </span>
              <span class="wb-start-meta">按限购放满</span>
            </button>

            <button
              type="button"
              class="wb-start-btn"
              :disabled="!!remainingReason"
              :title="remainingReason || undefined"
              @click="$emit('start-remaining')"
            >
              <span class="wb-start-main">
                <Check :size="14" aria-hidden="true" />
                <strong>按剩余可购新建</strong>
              </span>
              <span class="wb-start-meta">
                {{ remainingMeta }}
              </span>
            </button>

            <div v-if="purchaseStatus === 'error'" class="wb-start-error" role="alert">
              <span>已购记录读取失败</span>
              <button type="button" class="wb-retry-btn" @click="$emit('retry-purchases')">重试</button>
            </div>
          </div>
        </div>

        <template v-else>
          <ul class="wb-item-list">
            <li v-for="item in cartItems" :key="item.id" class="wb-item">
              <div class="wb-item-name" :title="item.name">
                <span>{{ itemNames.get(item.id).prefix }}</span>
                <b v-if="itemNames.get(item.id).suffix" class="wb-item-tier">{{ itemNames.get(item.id).suffix }}</b>
                <span v-if="item.discountEligible === false && discountPercent != null && discountPercent < 100" class="wb-item-nodisc">不打折</span>
              </div>

              <div class="wb-item-qty">
                <button
                  type="button"
                  class="wb-mini-btn touch-target"
                  :aria-label="`减少 ${item.name}`"
                  @click="$emit('set-qty', item.id, Math.max(0, (cart[item.id] || 0) - 1))"
                >
                  <Minus :size="11" :stroke-width="2.6" />
                </button>
                <CartQuantityInput
                  class="wb-mini-input field-unstyled"
                  :qty="cart[item.id] || 0" :limit="item.limit"
                  :aria-label="`清单中 ${item.name} 数量`"
                  @set-qty="$emit('set-qty', item.id, $event)" @limit="$emit('limit', $event)"
                />
                <button
                  type="button"
                  class="wb-mini-btn touch-target"
                  :disabled="(cart[item.id] || 0) >= item.limit"
                  :aria-label="`增加 ${item.name}`"
                  @click="$emit('set-qty', item.id, Math.min(item.limit, (cart[item.id] || 0) + 1))"
                >
                  <Plus :size="11" :stroke-width="2.6" />
                </button>
              </div>

              <div class="wb-item-amt">
                {{ formatMoney(item.calculatedPrice == null ? null : item.calculatedPrice * (cart[item.id] || 0), currency) }}
              </div>

              <button
                type="button"
                class="wb-item-rm touch-target"
                :title="`移除 ${item.name}`"
                :aria-label="`从清单移除 ${item.name}`"
                @click="$emit('set-qty', item.id, 0)"
              >
                <X :size="13" />
              </button>
            </li>
          </ul>

          <details class="wb-pricing-details">
            <summary>计价明细 · 支付比例 {{ discountPercent }}%</summary>
            <div class="wb-detail-row"><span>礼包积分</span><b>{{ formatCompactNumber(cartPoints) }} 分</b></div>
            <div v-if="initialPoints > 0" class="wb-detail-row"><span>初始积分</span><b>{{ formatCompactNumber(initialPoints) }} 分</b></div>
            <div v-if="hasUsdItems" class="wb-detail-row"><span>美元标价小计（折前）</span><b>{{ formatMoney(totalUsd, 'USD') }}</b></div>
            <div v-if="discountPercent != null && discountPercent < 100" class="wb-detail-row"><span>折前预算 ({{ currency }})</span><b>{{ formatMoney(originalTotal, currency) }}</b></div>
            <div v-if="currency !== 'CNY'" class="wb-detail-row"><span>折合人民币</span><b>{{ formatMoney(totalCny, 'CNY') }}</b></div>
            <p class="wb-detail-note">
              <template v-if="rateEntries.length">参考汇率：{{ rateEntries.map(([code, rate]) => `1 ${code} = ${rate} CNY`).join('；') }}。</template>
              金额仅供预算参考，实际标价与累充规则以游戏内商店为准。
            </p>
          </details>
        </template>
      </div>

      <!-- Tab 2：累充档位（进行中展开；无进行中时历史默认折叠） -->
      <div v-else class="wb-tiers-pane" role="tabpanel" id="cart-pane-milestones" aria-labelledby="cart-tab-milestones">
        <!-- 进行中活动 -->
        <div v-for="campaign in activeCampaigns" :key="campaign.id" class="wb-camp-block">
          <div class="wb-camp-head">
            <div>
              <strong>{{ campaign.name }}</strong>
              <span class="wb-camp-tag is-live">进行中</span>
            </div>
            <span class="wb-camp-time">
              {{ formatLedgerTime(campaign.starts_at, campaign.time_zone) }} — {{ formatLedgerTime(campaign.ends_at, campaign.time_zone) }} · {{ campaign.time_zone }}
            </span>
          </div>

          <p class="wb-hist-note">{{ campaign.label }}<template v-if="campaign.source_note"> · {{ campaign.source_note }}</template></p>
          <ul class="wb-tier-list">
            <li
              v-for="tier in campaign.tiers"
              :key="tier.points"
              class="wb-tier-row"
              :class="{
                'is-done': totalPoints >= tier.points,
                'is-next': campaign.nextTier && campaign.nextTier.points === tier.points,
              }"
            >
              <span class="wb-tier-pts">{{ formatCompactNumber(tier.points) }}</span>
              <span class="wb-tier-rwd">
                <RewardChip
                  v-for="r in tier.rewards"
                  :key="r.name"
                  :reward="r"
                  :muted="totalPoints >= tier.points"
                />
              </span>
              <span class="wb-tier-state">
                <template v-if="totalPoints >= tier.points">
                  <Check :size="13" :stroke-width="2.8" />
                </template>
                <template v-else-if="campaign.nextTier && campaign.nextTier.points === tier.points">
                  差{{ formatCompactNumber(tier.points - totalPoints) }}
                </template>
                <template v-else>—</template>
              </span>
            </li>
          </ul>
        </div>

        <!-- 历史累充活动（默认折叠！） -->
        <div class="wb-history-wrap">
          <p v-if="!activeCampaigns.length && !historyCampaigns.length" class="wb-history-intro">当前游戏暂无已发布累充活动。</p>
          <p v-else-if="!activeCampaign" class="wb-history-intro">
            当前无进行中累充活动。展开下方活动可按当前 {{ formatCompactNumber(totalPoints) }} 积分预览档位。
          </p>
          <div v-else-if="historyCampaigns.length" class="wb-history-divider">其他累充活动 · 仅供参考</div>

          <details
            v-for="hist in historyCampaigns"
            :key="hist.id"
            class="wb-hist-details"
          >
            <summary class="wb-hist-summary">
              <ChevronRight :size="14" class="wb-hist-arrow" aria-hidden="true" />
              <span class="wb-hist-name">{{ hist.name }}</span>
              <span class="wb-hist-badge">{{ hist.label }}</span>
              <span class="wb-hist-preview">预览 {{ hist.unlocked.length }}/{{ hist.tiers.length }} 档</span>
            </summary>
            <div class="wb-hist-body">
              <p class="wb-hist-note">{{ formatLedgerTime(hist.starts_at, hist.time_zone) }} — {{ formatLedgerTime(hist.ends_at, hist.time_zone) }} · {{ hist.time_zone }}</p>
              <p class="wb-hist-note">{{ hist.source_note || '档位仅供预览，不代表当前可领取奖励。' }}</p>
              <ul class="wb-tier-list">
                <li
                  v-for="tier in hist.tiers"
                  :key="tier.points"
                  class="wb-tier-row"
                  :class="{ 'is-done': totalPoints >= tier.points }"
                >
                  <span class="wb-tier-pts">{{ formatCompactNumber(tier.points) }}</span>
                  <span class="wb-tier-rwd">
                    <RewardChip
                      v-for="r in tier.rewards"
                      :key="r.name"
                      :reward="r"
                      :muted="totalPoints >= tier.points"
                    />
                  </span>
                  <span class="wb-tier-state">
                    <Check v-if="totalPoints >= tier.points" :size="13" :stroke-width="2.6" />
                    <template v-else>—</template>
                  </span>
                </li>
              </ul>
            </div>
          </details>
        </div>
      </div>
    </div>

    <!-- ==================== 底部固定区：主次操作 ==================== -->
    <div class="wb-foot">
      <div v-if="isDirty || pricingMessage" class="wb-dirty-strip" :role="pricingMessage ? 'status' : undefined">
        <span class="wb-dirty-dot" aria-hidden="true"></span>
        <span>{{ pricingMessage || '有未保存修改，刷新或切换账号前请先保存' }}</span>
      </div>
      <div class="wb-actions">
        <button type="button" class="wb-btn is-primary" :disabled="!!pricingMessage" @click="$event.currentTarget.focus({ preventScroll: true }); $emit('save-plan')">
          <Save :size="15" aria-hidden="true" />
          <span>保存方案</span>
        </button>
        <button
          type="button"
          class="wb-btn is-ghost"
          :disabled="cartItems.length === 0 || !!pricingMessage || exportBusy"
          :aria-busy="exportBusy"
          @click="$emit('export')"
        >
          <Download :size="15" aria-hidden="true" />
          <span>{{ exportBusy ? '生成中…' : '导出长图' }}</span>
        </button>
        <button
          type="button"
          class="wb-btn is-ghost is-icon-text"
          :disabled="cartItems.length === 0"
          @click="$emit('clear')"
        >
          <Trash2 :size="15" aria-hidden="true" />
          <span>清空</span>
        </button>
      </div>
    </div>
  </aside>
</template>

<script setup>
import { ref, computed } from 'vue'
import {
  Receipt,
  Gift,
  ShoppingCart,
  Minus,
  Plus,
  X,
  Save,
  Download,
  Trash2,
  ChevronRight,
  Check,
} from '@lucide/vue'
import {
  formatMoney,
  formatCompactNumber,
  formatDraws,
  parseLiannianMeta,
} from './cartUtils.js'
import { formatLedgerTime } from '../../utils/ledgerCatalog.js'
import CartQuantityInput from './CartQuantityInput.vue'
import RewardChip from './RewardChip.vue'

const props = defineProps({
  drawer: { type: Boolean, default: false },
  cartItems: { type: Array, default: () => [] },
  cart: { type: Object, default: () => ({}) },
  currency: { type: String, default: 'CNY' },
  discountPercent: { type: Number, default: 100 },
  referenceRates: { type: Object, required: true },
  budgetTotalStatus: String,
  pricingMessage: String,
  exportBusy: Boolean,
  totalAmount: { type: Number, default: 0 },
  originalTotal: { type: Number, default: 0 },
  totalCny: { type: Number, default: 0 },
  totalUsd: { type: Number, default: 0 },
  hasUsdItems: { type: Boolean, default: false },
  totalDraws: { type: Number, default: 0 },
  avgDrawCost: { type: Number, default: null },
  cartPoints: { type: Number, default: 0 },
  initialPoints: { type: Number, default: 0 },
  totalPoints: { type: Number, default: 0 },
  activeCampaigns: { type: Array, required: true },
  historyCampaigns: { type: Array, default: () => [] },
  isDirty: { type: Boolean, default: false },
  allPackagesReady: Boolean,
  remainingReason: String,
  remainingMeta: String,
  purchaseStatus: String,
})

const emit = defineEmits(['close', 'set-qty', 'update-initial', 'limit', 'save-plan', 'export', 'clear', 'start-all', 'start-remaining', 'retry-purchases'])

const activeTab = ref('items')
const activeCampaign = computed(() => props.activeCampaigns[0])
const itemNames = computed(() => new Map(props.cartItems.map(item => {
  const meta = item.category === '恋念' && parseLiannianMeta(item)
  return [item.id, meta
    ? { prefix: meta.seriesKey + ' · ', suffix: meta.shortLabel }
    : { prefix: item.name }]
})))
const rateEntries = computed(() => Object.entries(props.referenceRates).filter(([code]) =>
  code === props.currency || props.cartItems.some(item => item.originalCurrency === code),
))

const totalItemQty = computed(() =>
  Object.values(props.cart).reduce((sum, q) => sum + (q || 0), 0),
)

function onInitialChange(raw) {
  const n = parseInt(raw, 10)
  emit('update-initial', Number.isFinite(n) && n > 0 ? n : 0)
}

function openHistoryTab() {
  activeTab.value = 'milestones'
}

function moveTabFocus(event) {
  const keys = ['ArrowLeft', 'ArrowRight', 'Home', 'End']
  if (!keys.includes(event.key)) return
  event.preventDefault()
  const tabs = [...event.currentTarget.querySelectorAll('[role="tab"]')]
  const index = event.key === 'Home' ? 0 : event.key === 'End' ? 1 : 1 - tabs.indexOf(document.activeElement)
  tabs[index]?.focus()
}
</script>

<style scoped>
.wb {
  display: flex;
  flex-direction: column;
  height: calc(100vh - var(--wb-top, 82px) - 14px);
  height: calc(100dvh - var(--wb-top, 82px) - 14px);
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
  color: var(--ink);
  overflow: hidden;
}
.wb.is-drawer {
  height: 100%;
  max-height: none;
  border: none;
  border-radius: 18px 18px 0 0;
}

/* ==================== 顶部固定区 ==================== */
.wb-top {
  flex: none;
  background: var(--surface);
  border-bottom: 1px solid var(--line);
}
.wb-grip {
  width: 100%;
  height: 16px;
  border: none;
  background: var(--cream);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.wb-grip span {
  width: 36px;
  height: 4px;
  border-radius: 999px;
  background: var(--line);
}
.wb.is-drawer .wb-head {
  padding-top: 4px;
}
.wb-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 14px;
  background: var(--cream);
  border-bottom: 1px solid var(--line);
}
.wb-head-title {
  display: flex;
  align-items: center;
  gap: 7px;
  min-width: 0;
}
.wb-head-title h2 {
  font-family: var(--font-s);
  font-size: 15px;
  font-weight: 900;
  color: var(--theme-strong-text, var(--tea));
  letter-spacing: 0.03em;
}
.wb-head-count {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}
.wb-close-btn {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 8px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
.wb-close-btn::after {
  content: '';
  position: absolute;
  left: 50%;
  top: 50%;
  width: max(100%, 44px);
  height: 44px;
  transform: translate(-50%, -50%);
}

.wb-summary {
  padding: 10px 14px;
  background: var(--cream);
  border-bottom: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.wb-total-row {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
}
.wb-total-main {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.wb-total-label {
  font-size: 11px;
  font-weight: 600;
  color: var(--ink-60);
}
.wb-total-amount {
  font-family: var(--font-d);
  font-size: 26px;
  font-weight: 900;
  line-height: 1.1;
  letter-spacing: -0.02em;
  color: var(--theme-strong-text, var(--tea));
  font-variant-numeric: tabular-nums;
  overflow-wrap: anywhere;
}
.wb-total-tags {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 3px;
  flex: none;
}
.wb-chip {
  display: inline-flex;
  align-items: center;
  padding: 1px 6px;
  border-radius: 5px;
  border: 1px solid var(--line);
  background: var(--surface);
  font-family: var(--font-d);
  font-size: 10.5px;
  font-weight: 700;
  color: var(--ink-60);
}
.wb-chip.is-accent {
  background: var(--yellow);
  border-color: var(--yellow-deep);
  color: var(--ink);
}
.wb-total-usd {
  font-family: var(--font-d);
  font-size: 11px;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}

.wb-metrics {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  padding-top: 8px;
  border-top: 1px dashed var(--line);
}
.wb-metric {
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding-right: 8px;
}
.wb-metric + .wb-metric {
  padding-left: 10px;
  border-left: 1px solid var(--line);
}
.wb-metric-k {
  display: inline-flex;
  align-items: baseline;
  gap: 3px;
  font-size: 11px;
  color: var(--ink-60);
  white-space: nowrap;
}
.wb-metric-note {
  font-style: normal;
  font-size: 9.5px;
  font-weight: 500;
  color: var(--ink-35);
}
.wb-metric-v {
  line-height: 1.2;
  font-family: var(--font-d);
  font-size: 14.5px;
  font-weight: 800;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.wb-metric-v small {
  font-family: var(--font-b);
  font-size: 11px;
  font-weight: 600;
  margin-left: 2px;
  color: var(--ink-60);
}
.wb-metric-v.is-accent {
  color: var(--theme-accent-text, var(--accent-strong));
}

.wb-initial-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 5px 8px;
  border-radius: 8px;
  background: var(--paper);
  border: 1px solid var(--line);
}
.wb-initial-label {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  font-weight: 600;
  color: var(--ink);
}
.wb-initial-input {
  width: 86px;
  height: 28px;
  padding: 2px 8px;
  color: var(--ink);
  text-align: right;
  font-family: var(--font-d);
  font-size: 13px;
  font-weight: 700;
  line-height: 1.15;
  font-variant-numeric: tabular-nums;
}

/* 累充目标固定条 */
.wb-goal {
  width: 100%;
  border: none;
  border-bottom: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 9px 14px;
}
.wb-goal.is-inactive {
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  padding: 8px 14px;
  background: var(--surface);
}
@media (hover: hover) {
  .wb-goal:hover {
    background: var(--cream);
  }
}
.wb-goal-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
}
.wb-goal-name {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-weight: 700;
  color: var(--ink);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.wb-goal-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--accent);
  flex: none;
}
.wb-goal-tier {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex: none;
  font-size: 11.5px;
  font-weight: 700;
  color: var(--theme-accent-text, var(--accent-strong));
  font-variant-numeric: tabular-nums;
}
.wb-goal-bar {
  height: 5px;
  border-radius: 999px;
  background: var(--paper);
  overflow: hidden;
}
.wb-goal-bar-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: var(--accent);
  transition: width 0.2s var(--ease);
}
.wb-goal-detail {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 11.5px;
  line-height: 1.35;
}
.wb-goal-gap {
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}
.wb-goal-gap b {
  font-family: var(--font-d);
  color: var(--theme-accent-text, var(--accent-strong));
}
.wb-goal-rewards {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}
.wb-goal-inactive-text {
  font-size: 12px;
  color: var(--ink-60);
}
.wb-goal-inactive-link {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  font-size: 12px;
  font-weight: 600;
  color: var(--theme-strong-text, var(--tea));
}

/* 双 Tab */
.wb-tabs {
  display: grid;
  grid-template-columns: 1fr 1fr;
  padding: 6px 10px 0;
  gap: 6px;
  background: var(--surface);
}
.wb-tab {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 34px;
  border: none;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: var(--ink-60);
  font-family: var(--font-b);
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
}
.wb-tab[aria-selected="true"] {
  color: var(--theme-strong-text, var(--tea));
  border-bottom-color: var(--tea);
}
.wb-tab-badge {
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--paper);
  font-family: var(--font-d);
  font-size: 11px;
  font-weight: 700;
  color: var(--ink-60);
}
.wb-tab[aria-selected="true"] .wb-tab-badge {
  background: var(--yellow);
  color: var(--ink);
}
.wb-tab-badge.is-gold {
  background: var(--yellow);
  color: var(--ink);
}

/* ==================== 中间独立滚动区 ==================== */
.wb-mid {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-width: thin;
}

.wb-empty {
  padding: 28px 18px;
  text-align: center;
  color: var(--ink-60);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
}
.wb-empty-ic {
  color: var(--ink-35);
}
.wb-empty-title {
  font-size: 13.5px;
  font-weight: 700;
  color: var(--ink);
}
.wb-empty-sub {
  font-size: 12px;
  line-height: 1.5;
  max-width: 24ch;
}

.wb-empty-starts {
  margin-top: 10px;
  width: 100%;
  max-width: 280px;
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.wb-start-btn {
  width: 100%;
  min-height: 36px;
  padding: 7px 11px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--cream);
  color: var(--ink);
  font-family: var(--font-b);
  font-size: 12.5px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  cursor: pointer;
  transition: border-color 0.14s var(--ease), background-color 0.14s var(--ease);
}
.wb-start-main {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--theme-strong-text, var(--tea));
}
.wb-start-main strong {
  font-weight: 700;
}
.wb-start-meta {
  font-size: 11px;
  font-weight: 600;
  color: var(--ink-60);
  white-space: nowrap;
}
.wb-start-btn:disabled {
  opacity: 0.5;
  background: var(--surface);
  cursor: not-allowed;
}
@media (hover: hover) {
  .wb-start-btn:hover:not(:disabled) {
    border-color: var(--tea);
    background: var(--paper);
  }
}
.wb-start-error {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 6px 10px;
  border: 1px solid var(--theme-danger-line, color-mix(in srgb, var(--rouge) 35%, var(--line)));
  border-radius: 8px;
  background: var(--theme-danger-bg, color-mix(in srgb, var(--rouge) 8%, var(--surface)));
  color: var(--theme-danger-text, var(--rouge));
  font-size: 11.5px;
  font-weight: 600;
}
.wb-retry-btn {
  padding: 2px 9px;
  border: 1px solid var(--theme-danger-line, color-mix(in srgb, var(--rouge) 40%, var(--line)));
  border-radius: 6px;
  background: var(--surface);
  color: var(--theme-danger-text, var(--rouge));
  font-family: var(--font-b);
  font-size: 11.5px;
  font-weight: 700;
  cursor: pointer;
}

/* 单行可删改清单 */
.wb-item-list {
  list-style: none;
  margin: 0;
  padding: 4px 0;
}
.wb-item {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto 74px 24px;
  align-items: center;
  column-gap: 6px;
  padding: 6px 12px;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
  font-size: 12.5px;
}
.wb-item:last-child {
  border-bottom: none;
}
.wb-item-name {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 4px;
  color: var(--ink);
  font-weight: 600;
}
.wb-item-name > span:first-child {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.wb-item-nodisc {
  flex: none;
  font-size: 10px;
  padding: 0 4px;
  border-radius: 3px;
  background: var(--paper);
  color: var(--ink-60);
}
.wb-item-qty {
  display: inline-flex;
  align-items: center;
  height: 30px;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--paper);
  padding: 1px;
}
.wb-mini-btn {
  position: relative;
  flex: none;
  width: 22px;
  height: 26px;
  border: none;
  border-radius: 5px;
  background: var(--surface);
  color: var(--ink);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.wb-mini-btn:first-of-type::after {
  content: '';
  position: absolute;
  top: 50%;
  left: -10px;
  right: 0;
  height: 38px;
  transform: translateY(-50%);
}
.wb-mini-btn:last-of-type::after {
  content: '';
  position: absolute;
  top: 50%;
  left: 0;
  right: -8px;
  height: 38px;
  transform: translateY(-50%);
}
.wb-mini-btn:disabled {
  opacity: 0.35;
  cursor: default;
}
/* iOS 强制 16px 字号时完整显示 3 位数，并置于按钮热区之上 */
.wb-mini-input {
  position: relative;
  z-index: 1;
  width: 44px;
  min-width: 44px;
  height: 26px;
  border: none;
  background: transparent;
  text-align: center;
  font-family: var(--font-d);
  font-size: 12.5px;
  font-weight: 700;
  line-height: 1.15;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
  outline: none;
  padding: 0 2px;
}
.wb-item-amt {
  text-align: right;
  font-family: var(--font-d);
  font-size: 12.5px;
  font-weight: 700;
  color: var(--theme-strong-text, var(--tea));
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.wb-item-rm {
  position: relative;
  width: 22px;
  height: 22px;
  border: none;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.wb-item-rm::after {
  content: '';
  position: absolute;
  left: 50%;
  top: 50%;
  width: 40px;
  height: 40px;
  transform: translate(-50%, -50%);
}
@media (hover: hover) {
  .wb-item-rm:hover {
    background: var(--paper);
    color: var(--theme-danger-text, var(--rouge));
  }
}

.wb-pricing-details {
  margin: 6px 12px 12px;
  padding-top: 8px;
  border-top: 1px dashed var(--line);
  font-size: 12px;
  color: var(--ink-60);
}
.wb-pricing-details summary {
  cursor: pointer;
  font-weight: 600;
  color: var(--ink);
  padding: 2px 0;
}
.wb-detail-row {
  display: flex;
  justify-content: space-between;
  margin-top: 5px;
  font-variant-numeric: tabular-nums;
}
.wb-detail-row b {
  font-family: var(--font-d);
  color: var(--ink);
}
.wb-detail-note {
  margin-top: 6px;
  font-size: 11px;
  line-height: 1.5;
  color: var(--ink-60);
}

/* 累充档位面板 */
.wb-tiers-pane {
  padding: 10px 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.wb-camp-head {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin-bottom: 6px;
}
.wb-camp-head > div {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
}
.wb-camp-tag {
  font-size: 10.5px;
  font-weight: 700;
  padding: 1px 6px;
  border-radius: 5px;
  background: var(--yellow);
  color: var(--ink);
}
.wb-camp-time {
  font-size: 11px;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}

.wb-tier-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.wb-tier-row {
  display: grid;
  grid-template-columns: 56px minmax(0, 1fr) auto;
  align-items: center;
  column-gap: 8px;
  padding: 6px 8px;
  border-radius: 8px;
  border: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
  background: var(--surface);
  font-size: 11.5px;
  line-height: 1.35;
}
.wb-tier-row.is-done {
  background: var(--cream);
  border-color: var(--line);
}
.wb-tier-row.is-next {
  background: color-mix(in srgb, var(--yellow) 24%, var(--surface));
  border-color: var(--accent);
  box-shadow: inset 3px 0 0 var(--accent);
}
.wb-tier-pts {
  font-family: var(--font-d);
  font-weight: 800;
  color: var(--theme-strong-text, var(--tea));
  font-variant-numeric: tabular-nums;
}
.wb-tier-rwd {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  min-width: 0;
}
.wb-tier-row:not(.is-done):not(.is-next) .wb-tier-rwd,
.wb-tier-row:not(.is-done):not(.is-next) .wb-tier-pts {
  color: var(--ink-60);
}
.wb-tier-state {
  font-family: var(--font-d);
  font-size: 11px;
  font-weight: 700;
  color: var(--ink-60);
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
}
.wb-tier-row.is-done .wb-tier-state {
  color: var(--theme-accent-text, var(--accent-strong));
}
.wb-tier-row.is-next .wb-tier-state {
  color: var(--theme-accent-text, var(--accent-strong));
}

.wb-history-wrap {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.wb-history-intro {
  font-size: 12px;
  line-height: 1.55;
  color: var(--ink-60);
  padding: 6px 8px;
  border-radius: 8px;
  background: var(--cream);
  border: 1px solid var(--line);
}
.wb-history-divider {
  font-size: 11.5px;
  font-weight: 700;
  color: var(--ink-60);
  padding-top: 6px;
  border-top: 1px dashed var(--line);
}
.wb-hist-details {
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  overflow: hidden;
}
.wb-hist-summary {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 9px 10px;
  cursor: pointer;
  list-style: none;
  font-size: 12.5px;
  font-weight: 700;
  color: var(--ink);
}
.wb-hist-summary::-webkit-details-marker {
  display: none;
}
.wb-hist-arrow {
  flex: none;
  color: var(--ink-60);
  transition: transform 0.16s var(--ease);
}
.wb-hist-details[open] .wb-hist-arrow {
  transform: rotate(90deg);
}
.wb-hist-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.wb-hist-badge {
  flex: none;
  font-size: 10.5px;
  font-weight: 600;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--paper);
  color: var(--ink-60);
}
.wb-hist-preview {
  margin-left: auto;
  flex: none;
  font-size: 11px;
  font-weight: 600;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}
.wb-hist-body {
  padding: 0 10px 10px;
  border-top: 1px solid var(--line);
}
.wb-hist-note {
  margin: 8px 0;
  font-size: 11px;
  color: var(--ink-60);
}

/* ==================== 底部固定区 ==================== */
.wb-foot {
  flex: none;
  padding: 10px 12px calc(10px + env(safe-area-inset-bottom));
  border-top: 1px solid var(--line);
  background: var(--cream);
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.wb-dirty-strip {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11.5px;
  color: var(--ink-60);
}
.wb-dirty-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
  flex: none;
}
.wb-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}
.wb-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  height: 36px;
  padding: 0 12px;
  border-radius: 9px;
  font-family: var(--font-b);
  font-size: 13px;
  font-weight: 700;
  cursor: pointer;
  white-space: nowrap;
}
.wb-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.wb-btn.is-primary {
  flex: 1.5;
  border: 1px solid var(--tea);
  background: var(--tea);
  color: var(--on-strong);
}
.wb-btn.is-ghost {
  flex: 1;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--theme-strong-text, var(--tea));
}
.wb-btn.is-icon-text {
  flex: 0 0 auto;
  padding: 0 10px;
}
@media (hover: hover) {
  .wb:not(.is-drawer) .wb-btn.is-primary:hover:not(:disabled) {
    background: var(--tea-deep);
    border-color: var(--tea-deep);
    color: var(--on-strong);
  }
  .wb:not(.is-drawer) .wb-btn.is-ghost:hover:not(:disabled) {
    background: var(--paper);
  }
}
/* 手机抽屉紧凑模式（375×667 小屏下压缩顶部固定区至 ~255px，中间清单可见 ≥6 行） */
@media (max-width: 767px) {
  .wb.is-drawer .wb-grip {
    height: 12px;
  }
  .wb.is-drawer .wb-head {
    padding: 2px 12px 6px;
  }
  .wb.is-drawer .wb-head-title h2 {
    font-size: 14px;
  }
  .wb.is-drawer .wb-summary {
    padding: 6px 12px;
    gap: 5px;
  }
  .wb.is-drawer .wb-total-main {
    flex-direction: row;
    align-items: baseline;
    gap: 6px;
  }
  .wb.is-drawer .wb-total-amount {
    font-size: 21px;
    line-height: 1.1;
  }
  .wb.is-drawer .wb-total-tags {
    flex-direction: row;
    align-items: center;
    gap: 4px;
  }
  .wb.is-drawer .wb-metrics {
    padding-top: 5px;
  }
  .wb.is-drawer .wb-metric {
    padding-right: 6px;
  }
  .wb.is-drawer .wb-metric + .wb-metric {
    padding-left: 8px;
  }
  .wb.is-drawer .wb-metric-v {
    font-size: 13.5px;
  }
  .wb.is-drawer .wb-initial-row {
    padding: 2px 8px;
    border-radius: 7px;
  }
  .wb.is-drawer .wb-initial-label {
    font-size: 11.5px;
  }
  .wb.is-drawer .wb-initial-input {
    width: 78px;
    height: 26px;
    padding: 1px 6px;
  }
  .wb.is-drawer .wb-goal {
    padding: 6px 12px;
    gap: 4px;
  }
  .wb.is-drawer .wb-goal.is-inactive {
    padding: 6px 12px;
  }
  .wb.is-drawer .wb-goal-bar {
    height: 4px;
  }
  .wb.is-drawer .wb-goal-detail {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .wb.is-drawer .wb-goal-gap {
    flex: none;
    white-space: nowrap;
  }
  .wb.is-drawer .wb-goal-rewards {
    flex-wrap: nowrap;
    overflow: hidden;
    min-width: 0;
  }
  .wb.is-drawer .wb-tabs {
    padding: 2px 10px 0;
  }
  .wb.is-drawer .wb-tab {
    height: 30px;
    font-size: 12px;
  }
  .wb.is-drawer .wb-item {
    padding: 4px 12px;
  }
  .wb.is-drawer .wb-foot {
    padding: 8px 12px calc(8px + env(safe-area-inset-bottom));
    gap: 5px;
  }
}

@media (hover: none) {
  .wb-goal,
  .wb-tab,
  .wb-mini-btn,
  .wb-item-rm,
  .wb-btn {
    -webkit-tap-highlight-color: transparent;
  }
}
.wb-total-amount { font-weight: 750; }
.wb-metric-v { font-weight: 700; }
.wb-item-name .wb-item-tier { flex: none; white-space: nowrap; }
.wb :focus-visible:not(:where(.field-unstyled)), .wb-item-qty:has(input:focus) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: -2px; }
.wb-camp-time { white-space: normal; }
.wb-hist-badge { white-space: normal; }
.wb.is-drawer .wb-foot { padding-bottom: max(10px, env(safe-area-inset-bottom)); }
@media (max-width: 767px) {
  .wb.is-drawer .wb-initial-input, .wb-mini-input { font-size: 16px; }
}
</style>
