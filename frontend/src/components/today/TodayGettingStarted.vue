<template>
  <section class="gs-card" aria-labelledby="gs-card-title">
    <header class="gs-head">
      <div class="gs-head-main">
        <h2 id="gs-card-title" class="gs-title">开始使用</h2>
        <span v-if="stage !== 'auth'" class="gs-progress" :aria-label="`已完成 ${doneCount} 项，共 3 项`">{{ doneCount }} / 3</span>
      </div>
      <button type="button" class="gs-dismiss" @click="$emit('dismiss')">不再显示</button>
    </header>

    <div v-if="stage === 'auth'" class="gs-auth-row">
      <p class="gs-auth-copy">登录后建立游戏账号，记录密探、库存与日常事项。</p>
      <div class="gs-auth-actions">
        <router-link :to="{ path: '/login', query: { redirect: '/' } }" class="gs-btn gs-btn-primary">
          登录 <ArrowRight :size="15" aria-hidden="true" />
        </router-link>
        <router-link to="/register" class="gs-btn gs-btn-secondary">注册</router-link>
      </div>
    </div>

    <div v-else class="gs-grid">
      <ol class="gs-steps" aria-label="开始使用步骤" role="list">
        <li v-for="(step, index) in steps" :key="step.key" class="gs-step"
          :class="{ 'is-done': step.status === 'ready', 'is-current': step === nextStep, 'is-unknown': step.status === 'unknown' }"
          :aria-current="step === nextStep ? 'step' : undefined">
          <span class="gs-step-badge" :class="{ 'is-done': step.status === 'ready', 'is-current': step === nextStep, 'is-unknown': step.status === 'unknown' }" aria-hidden="true">
            <Check v-if="step.status === 'ready'" :size="13" :stroke-width="2.5" />
            <CircleAlert v-else-if="step.status === 'unknown'" :size="14" />
            <template v-else>{{ index + 1 }}</template>
          </span>
          <div class="gs-step-body">
            <span class="gs-step-name">{{ step.title }}</span>
            <span v-if="step.status === 'ready'" class="gs-step-fact" :title="step.fact">{{ step.fact }}</span>
            <span v-else-if="step.status === 'unknown'" class="gs-step-unknown-text">暂时无法读取，无需重复录入</span>
            <span v-else class="gs-step-hint">{{ step.hint }}</span>
          </div>

          <div v-if="step.status === 'unknown' || step === nextStep" class="gs-step-action">
            <button v-if="step.status === 'unknown'" type="button" class="gs-text-link is-info" :disabled="retrying"
              :aria-label="`重试读取${step.shortName}`" @click="$emit('retry')">
              <RefreshCw :size="13" aria-hidden="true" />重试
            </button>
            <button v-else-if="step.key === 'account'" type="button" class="gs-btn gs-btn-primary gs-create-account"
              aria-haspopup="dialog" @click="$emit('create-account', $event.currentTarget)">
              创建游戏账号 <ArrowRight :size="15" aria-hidden="true" />
            </button>
            <router-link v-else :to="step.to" :class="bothDataMissing ? 'gs-text-link' : 'gs-btn gs-btn-primary'">
              {{ step.actionLabel }} <ArrowRight :size="15" aria-hidden="true" />
            </router-link>
          </div>
        </li>
      </ol>

      <div v-if="syncAllowed && missingData.length" class="gs-shortcut" :class="{ 'is-primary': bothDataMissing }">
        <template v-if="bothDataMissing">
          <p class="gs-shortcut-desc"><Link2 :size="15" aria-hidden="true" />MaaYuan 一步同步密探和库存</p>
          <router-link :to="maaYuanConnectTo" class="gs-btn gs-btn-primary">连接 MaaYuan</router-link>
        </template>
        <router-link v-else :to="maaYuanConnectTo" class="gs-text-link is-info">
          <Link2 :size="14" aria-hidden="true" />或连接 MaaYuan 自动同步{{ missingData[0].shortName }}
        </router-link>
      </div>
    </div>
  </section>
</template>

<script setup>
import { computed } from 'vue'
import { allowsToolSync } from '../../config/toolAccess.js'
import { ArrowRight, Check, CircleAlert, Link2, RefreshCw } from '@lucide/vue'

const props = defineProps({
  stage: { type: String, required: true },
  stepStates: { type: Object, required: true },
  maaYuanConnectTo: { type: Object, required: true },
  retrying: Boolean
})
defineEmits(['create-account', 'dismiss', 'retry'])

const stepMeta = [
  { key: 'account', title: '创建游戏账号', hint: '为游戏存档分开保存记录' },
  { key: 'operator', title: '录入密探', hint: '先录常用的几位，之后随时补', shortName: '密探', actionLabel: '手动录入', to: '/operator?tab=current' },
  { key: 'inventory', title: '录入库存', hint: '盘点常用素材，查看养成缺口', shortName: '库存', actionLabel: '手动盘点', to: '/inventory' }
]
const steps = computed(() => stepMeta.map(step => ({ ...step, ...props.stepStates[step.key] })))
const nextStep = computed(() => steps.value.find(step => step.status === 'empty'))
const doneCount = computed(() => steps.value.filter(step => step.status === 'ready').length)
const missingData = computed(() => props.stage === 'data'
  ? steps.value.filter(step => step.key !== 'account' && step.status === 'empty') : [])
const syncAllowed = computed(allowsToolSync)
const bothDataMissing = computed(() => syncAllowed.value && missingData.value.length === 2)
</script>

<style scoped>
.gs-card {
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
  color: var(--ink);
  margin-bottom: 14px;
}

.gs-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.gs-head-main {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 4px 10px;
  min-width: 0;
}

.gs-title {
  margin: 0;
  color: var(--theme-strong-text, var(--tea));
  font-family: var(--font-s);
  font-size: 16px;
  font-weight: 800;
  line-height: 1.4;
}

.gs-progress {
  display: inline-flex;
  align-items: center;
  padding: 1px 8px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--cream);
  color: var(--ink-60);
  font-family: var(--font-d);
  font-size: 12px;
  font-weight: 700;
  line-height: 1.5;
  font-variant-numeric: tabular-nums;
}

.gs-dismiss {
  flex: none;
  display: inline-flex;
  align-items: center;
  min-height: var(--control-h-sm);
  padding: 0 6px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-35);
  font-family: var(--font-b);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}

@media (hover: hover) {
  .gs-dismiss:hover {
    color: var(--ink);
    background: var(--theme-wash, color-mix(in srgb, var(--ink) 6%, transparent));
  }
}

.gs-dismiss:focus-visible,
.gs-btn:focus-visible,
.gs-text-link:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 2px;
}

/* 未登录单行 */
.gs-auth-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px 16px;
  margin-top: 8px;
}

.gs-auth-copy {
  margin: 0;
  color: var(--ink-60);
  font-size: 13.5px;
  line-height: 1.55;
}

.gs-auth-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

/* 清单容器 */
.gs-grid {
  display: grid;
  gap: 10px;
  margin-top: 8px;
}

.gs-steps {
  display: grid;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.gs-step {
  display: grid;
  grid-template-columns: 22px minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  min-height: var(--control-h);
  padding: 5px 10px;
  border: 1px solid transparent;
  border-radius: 9px;
}

.gs-step.is-current {
  min-height: 48px;
  padding: 8px 10px;
  border-color: var(--line);
  border-inline-start: 3px solid var(--accent);
  background: var(--cream);
}

.gs-step.is-done {
  min-height: 32px;
  padding: 4px 10px;
}

.gs-step.is-unknown {
  min-height: var(--control-h);
  padding: 5px 10px;
  border-style: dashed;
  border-color: var(--theme-info-line, color-mix(in srgb, var(--brand-blue) 34%, transparent));
  background: var(--theme-info-wash, color-mix(in srgb, var(--brand-blue) 5%, transparent));
}

.gs-step-badge {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink-35);
  font-family: var(--font-d);
  font-size: 11px;
  font-weight: 800;
}

.gs-step-badge.is-current {
  border-color: var(--tea);
  background: var(--tea);
  color: var(--on-strong);
}

.gs-step-badge.is-done {
  border-color: var(--theme-success-line, #c6dacd);
  background: var(--theme-success-bg, #e5eee5);
  color: var(--theme-success-text, #365b43);
}

.gs-step-badge.is-unknown {
  border-color: transparent;
  background: transparent;
  color: var(--theme-info-text, var(--brand-blue));
}

.gs-step-body {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 2px 10px;
  min-width: 0;
}

.gs-step-name {
  font-size: 14px;
  font-weight: 600;
  line-height: 1.45;
  color: var(--ink-60);
}

.gs-step.is-current .gs-step-name {
  font-weight: 800;
  color: var(--theme-strong-text, var(--tea));
}

.gs-step.is-done .gs-step-name {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-60);
}

.gs-step.is-unknown .gs-step-name {
  font-size: 13.5px;
  font-weight: 700;
  color: var(--ink);
}

.gs-step-fact {
  color: var(--theme-success-text, #365b43);
  font-size: 12px;
  font-weight: 600;
  line-height: 1.45;
}

.gs-step-hint {
  color: var(--ink-60);
  font-size: 12px;
  line-height: 1.45;
}

.gs-step-unknown-text {
  color: var(--theme-info-text, var(--brand-blue));
  font-size: 12px;
  line-height: 1.45;
}

.gs-text-link:disabled {
  opacity: .55;
  cursor: not-allowed;
}

.gs-step-action {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  flex: none;
}

/* 按钮体系：复用站内茶棕与纸面边线 */
.gs-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: var(--control-h);
  padding: 0 14px;
  border-radius: 9px;
  font-family: var(--font-b);
  font-size: 13px;
  font-weight: 700;
  line-height: 1;
  text-decoration: none;
  white-space: nowrap;
  cursor: pointer;
  border: 1px solid transparent;
}

.gs-btn-primary {
  background: var(--tea);
  border-color: var(--tea);
  color: var(--on-strong);
}

.gs-btn-secondary {
  background: var(--surface);
  border-color: var(--line);
  color: var(--theme-strong-text, var(--tea));
}

@media (hover: hover) {
  .gs-btn-primary:hover {
    background: var(--tea-deep);
    border-color: var(--tea-deep);
  }
  .gs-btn-secondary:hover {
    background: var(--cream);
    border-color: var(--tea);
  }
}

.gs-text-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: var(--control-h-sm);
  padding: 0 6px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
  font-family: var(--font-b);
  font-size: 12.5px;
  font-weight: 600;
  text-decoration: none;
  white-space: nowrap;
  cursor: pointer;
}

.gs-text-link.is-info {
  color: var(--theme-info-text, var(--brand-blue));
}

@media (hover: hover) {
  .gs-text-link:hover:not(:disabled) {
    color: var(--theme-strong-text, var(--tea));
    background: var(--theme-wash, color-mix(in srgb, var(--ink) 6%, transparent));
  }
}

/* MaaYuan 同步捷径：卡片底部单行，顶部虚线，不套框 */
.gs-shortcut {
  display: flex;
  align-items: center;
  gap: 8px 16px;
  padding-top: 10px;
  border-top: 1px dashed var(--line);
}

.gs-shortcut-desc {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  color: var(--ink);
  font-size: 13px;
  font-weight: 600;
  line-height: 1.45;
}

.gs-shortcut-desc svg {
  flex: none;
  color: var(--theme-info-text, var(--brand-blue));
}

.gs-shortcut .gs-text-link {
  margin-left: -6px;
}
</style>
<style scoped src="./todayGettingStartedDesktop.css"></style>
<style scoped src="./todayGettingStartedMobile.css"></style>
