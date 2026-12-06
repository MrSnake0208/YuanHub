<template>
  <div class="plan-start-strip" :class="{ 'is-empty-cart': empty }">
    <div class="pss-actions">
      <span class="pss-label">方案起点</span>
      <button
        type="button"
        class="pss-btn touch-target"
        title="按限购放满全部公共礼包（不限购放 1 件），方便再删减"
        :disabled="!allReady"
        @click="$emit('start', 'all')"
      >
        <Gift :size="13" aria-hidden="true" />
        <span>用全部礼包新建</span>
      </button>
      <button
        type="button"
        class="pss-btn touch-target"
        :disabled="!!remainingReason"
        :title="remainingReason || '按限购放满并扣除已核实周期的已购件数'"
        @click="$emit('start', 'remaining')"
      >
        <Check :size="13" aria-hidden="true" />
        <span>按剩余可购新建</span>
        <span
          v-if="!remainingReason && verifiedPurchasedCount > 0"
          class="pss-count"
        >
          扣 {{ verifiedPurchasedCount }}
        </span>
      </button>
      <button
        ref="startInfoTriggerRef"
        type="button"
        class="pss-info-btn touch-target"
        :class="{ on: startInfoOpen }"
        :aria-expanded="startInfoOpen"
        aria-haspopup="dialog"
        aria-label="查看方案起点与已购扣减说明"
        @click.stop="startInfoOpen ? closeStartInfo() : startInfoOpen = true"
      >
        <CircleHelp :size="14" aria-hidden="true" />
      </button>
      <Teleport to="body">
        <div
          v-if="startInfoOpen"
          ref="startInfoPopRef"
          class="start-info-pop"
          role="dialog"
          aria-label="方案起点与已购扣减说明"
          @click.stop
        >
          <div class="sip-head">
            <strong>方案起点与已购记录</strong>
            <button type="button" class="sip-close" aria-label="关闭说明" @click="closeStartInfo">
              <X :size="14" />
            </button>
          </div>
          <dl class="sip-list">
            <div>
              <dt>用全部礼包新建</dt>
              <dd>所有公共礼包按限购放满（不限购放 1 件），适合先全选再逐项删减。</dd>
            </div>
            <div>
              <dt>按剩余可购新建</dt>
              <dd>只扣除已核实批次的限购礼包，买满的不放入；未核实的照常放满并提示数量。不限购仍放 1 件。</dd>
            </div>
            <div>
              <dt>行内已购标记</dt>
              <dd>登录后跟随游戏子账号，游客存本机。已核实且限购 1 件的礼包点一下即可标记或恢复；其他礼包可填写件数。</dd>
            </div>
          </dl>
        </div>
      </Teleport>
    </div>

    <div
      class="pss-status"
      :class="{ 'is-abnormal': purchaseStatus === 'unavailable' || purchaseStatus === 'error' }"
    >
      <span v-if="purchaseStatus === 'ready' && purchasedCount > 0" class="pss-status-ok">
        已记已购 {{ purchasedCount }} 款
      </span>
      <span v-else-if="purchaseStatus === 'unavailable'" class="pss-status-muted">
        <Info :size="12" aria-hidden="true" />
        <span>未选子账号 · 不可记已购</span>
      </span>
      <div v-else-if="purchaseStatus === 'error'" class="pss-status-err" role="alert">
        <span>已购读取失败</span>
        <button type="button" class="pss-retry-btn touch-target" @click="$emit('retry')">
          <RotateCcw :size="11" aria-hidden="true" />
          <span>重试</span>
        </button>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref } from 'vue'
import { Gift, Check, CircleHelp, Info, RotateCcw, X } from '@lucide/vue'
import { useCartPopover } from './useCartPopover.js'

defineProps({
  empty: Boolean,
  allReady: Boolean,
  remainingReason: String,
  purchaseStatus: String,
  purchasedCount: Number,
  verifiedPurchasedCount: Number,
})
defineEmits(['start', 'retry'])

const startInfoOpen = ref(false)
const { trigger: startInfoTriggerRef, panel: startInfoPopRef, dismiss: closeStartInfo } =
  useCartPopover(startInfoOpen, () => { startInfoOpen.value = false })
</script>

<style scoped>
.plan-start-strip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
  min-height: 40px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--line);
  background: var(--surface);
  transition: background-color 0.14s var(--ease);
}
.plan-start-strip.is-empty-cart {
  background: color-mix(in srgb, var(--cream) 55%, var(--surface));
}
.pss-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.pss-label {
  flex: none;
  font-size: 11.5px;
  font-weight: 700;
  color: var(--ink-60);
  margin-right: 2px;
  white-space: nowrap;
}
.pss-btn {
  position: relative;
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--cream);
  color: var(--theme-strong-text, var(--tea));
  font-family: var(--font-b);
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
  white-space: nowrap;
  transition: border-color 0.14s var(--ease), background-color 0.14s var(--ease);
}
.pss-btn::after {
  content: '';
  position: absolute;
  top: 50%;
  left: -2px;
  right: -2px;
  width: auto;
  height: 40px;
  transform: translateY(-50%);
}
.pss-btn:disabled {
  opacity: 0.48;
  background: var(--surface);
  color: var(--ink-60);
  cursor: not-allowed;
}
@media (hover: hover) {
  .pss-btn:hover:not(:disabled) {
    border-color: var(--tea);
    background: var(--paper);
  }
}
.pss-count {
  padding: 1px 5px;
  border-radius: 999px;
  background: var(--theme-info-bg, var(--theme-info-wash, color-mix(in srgb, var(--brand-blue) 10%, transparent)));
  color: var(--theme-info-text, var(--brand-blue));
  font-family: var(--font-d);
  font-size: 10.5px;
  font-weight: 700;
  line-height: 1.2;
}
.pss-info-btn {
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
.pss-info-btn::after {
  content: '';
  position: absolute;
  top: 50%;
  left: 0;
  right: -6px;
  width: auto;
  height: 40px;
  transform: translateY(-50%);
}
.pss-info-btn.on {
  border-color: var(--line);
  background: var(--paper);
  color: var(--ink);
}
@media (hover: hover) {
  .pss-info-btn:hover {
    background: var(--paper);
    color: var(--ink);
  }
}
.pss-status {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
  flex: 0 1 auto;
  min-width: 0;
}
.pss-status-ok {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--theme-success-text, #47704b);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.pss-status-muted {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--ink-60);
  white-space: nowrap;
}
.pss-status-err {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 2px 3px 2px 8px;
  border: 1px solid var(--theme-danger-line, color-mix(in srgb, var(--rouge) 35%, var(--line)));
  border-radius: 7px;
  background: var(--theme-danger-bg, color-mix(in srgb, var(--rouge) 8%, var(--surface)));
  color: var(--theme-danger-text, var(--rouge));
  font-size: 11.5px;
  font-weight: 600;
  white-space: nowrap;
}
.pss-retry-btn {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 22px;
  padding: 0 7px;
  border: 1px solid var(--theme-danger-line, color-mix(in srgb, var(--rouge) 40%, var(--line)));
  border-radius: 5px;
  background: var(--surface);
  color: var(--theme-danger-text, var(--rouge));
  font-family: var(--font-b);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
}
.pss-retry-btn::after {
  content: '';
  position: absolute;
  top: 50%;
  left: -4px;
  right: -4px;
  width: auto;
  height: 40px;
  transform: translateY(-50%);
}

/* 说明浮层（按需展开，不在页面上铺长段灰字） */
.start-info-pop {
  visibility: hidden;
  max-height: calc(100dvh - 132px);
  overflow-y: auto;
  position: fixed;
  z-index: var(--z-popover);
  width: min(312px, calc(100vw - 16px));
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: 11px;
  background: var(--surface);
  color: var(--ink);
  box-shadow: 0 10px 26px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16);
}
.sip-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding-bottom: 7px;
  margin-bottom: 7px;
  border-bottom: 1px solid var(--line);
  font-size: 12.5px;
  color: var(--theme-strong-text, var(--tea));
}
.sip-close {
  width: 24px;
  height: 24px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.sip-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 0;
}
.sip-list dt {
  font-size: 12px;
  font-weight: 700;
  color: var(--ink);
}
.sip-list dd {
  margin: 2px 0 0;
  font-size: 11.5px;
  line-height: 1.45;
  color: var(--ink-60);
}

@media (min-width: 1200px) and (max-width: 1399px) {
  .pss-label { display: none; }
}
@media (max-width: 767px) {
  .plan-start-strip {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
    padding: 6px 10px;
  }
  .pss-actions {
    width: 100%;
    gap: 5px;
  }
  .pss-label {
    display: none;
  }
  .pss-btn {
    padding: 0 clamp(4px, 2vw, 8px);
    gap: 4px;
  }
  .pss-info-btn {
    margin-left: auto;
  }
  .pss-status:not(.is-abnormal) {
    display: none;
  }
  .pss-status.is-abnormal {
    justify-content: space-between;
    width: 100%;
  }
  .pss-status-err {
    width: 100%;
    justify-content: space-between;
  }
}
</style>
