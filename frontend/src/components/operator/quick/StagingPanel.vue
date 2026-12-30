<template>
  <!-- 桌面同页右侧分栏（≥1200px） -->
  <aside class="staging-desktop" aria-label="待保存修改清单">
    <div class="staging-card">
      <div class="staging-head">
        <div class="staging-title-row">
          <h2 class="staging-title">待保存清单</h2>
          <span class="staging-count" :class="{ active: diffs.length > 0 }">{{ diffs.length }} 位</span>
        </div>
        <button
          v-if="diffs.length > 0"
          type="button"
          class="staging-clear-btn"
          :disabled="saving"
          @click="$emit('clear-all')"
        >
          全部撤销
        </button>
      </div>

      <div class="staging-target">
        <span class="staging-target-text">{{ accountLabel }}</span>
        <button
          type="button"
          class="rule-info-btn"
          :aria-expanded="showRulePopover"
          aria-label="查看保存保护说明"
          @click="showRulePopover = !showRulePopover"
        >
          <ShieldCheck :size="14" aria-hidden="true" />
          <span>保留命盘星石</span>
        </button>
        <div v-if="showRulePopover" class="rule-popover" role="note">
          保存仅更新星阶、等级、修为与拥有状态，已有命盘一、命盘二与已装备星石完整保留；写入后立即生效，退出页面不撤销。
        </div>
      </div>

      <div v-if="linkedPairs.length > 0" class="staging-sp-note" role="status">
        <Link2 :size="14" aria-hidden="true" />
        <span>SP 联动：{{ linkedPairs.join('、') }} 将同步等级与修为</span>
      </div>

      <div v-if="saveError" class="staging-error-box" role="alert">
        <TriangleAlert :size="15" aria-hidden="true" />
        <span>{{ saveError }}</span>
      </div>

      <!-- 成功反馈横条（不触发布局重排，原位呈现在清单区顶部） -->
      <div v-if="savedFeedback && diffs.length === 0" class="staging-saved-box" role="status">
        <div class="staging-saved-head">
          <CircleCheck :size="18" aria-hidden="true" />
          <strong>已保存 {{ savedFeedback.count }} 位密探</strong>
        </div>
        <p class="staging-saved-meta">已写入「{{ savedFeedback.accountLabel }}」，退出不会撤销。</p>
        <p v-if="savedFeedback.warnings?.length" class="staging-saved-warn">提示：{{ savedFeedback.warnings.join('；') }}</p>
        <div class="staging-saved-actions">
          <button type="button" class="btn-secondary-sm" @click="$emit('go-roster')">返回密探名册</button>
          <button type="button" class="btn-ghost-sm" @click="$emit('dismiss-saved')">继续录入</button>
        </div>
      </div>

      <div v-else-if="diffs.length === 0" class="staging-empty">
        <ListChecks :size="24" class="staging-empty-icon" aria-hidden="true" />
        <p class="staging-empty-title">暂无待保存改动</p>
        <p class="staging-empty-sub">
          {{ activePath === 'batch' ? '在左侧勾选密探并点击「加入待保存」，修改前后对比会汇总在这里。' : '在左侧直接点选星阶或修改等级修为，改动会实时汇总在这里。' }}
        </p>
        <p v-if="sessionSavedCount > 0" class="staging-session-pill">
          本次已保存 <b>{{ sessionSavedCount }}</b> 位
        </p>
      </div>

      <ul v-else class="staging-list" aria-label="修改前后对比列表">
        <li v-for="item in diffs" :key="item.id" class="staging-item">
          <div class="staging-item-top">
            <span v-if="(item.op.avatarSrc || getOperator(item.op.id)?.avatarLink) && !brokenAvatars[item.id]" class="staging-avatar">
              <OperatorImage batch :operator-id="item.op.id" :src="item.op.avatarSrc" :alt="item.op.name" @error="brokenAvatars[item.id] = true" />
            </span>
            <span v-else class="staging-monogram">{{ monogram(item.op) }}</span>

            <div class="staging-item-info">
              <div class="staging-item-name-row">
                <span class="staging-item-name">{{ item.op.name }}</span>
                <span v-if="item.autoLinked" class="staging-tag linked">SP联动</span>
                <span v-else-if="item.isNew" class="staging-tag added">新增</span>
                <span v-else-if="item.isRemoved" class="staging-tag removed">取消拥有</span>
              </div>
              <div class="staging-diff-line">
                <span class="diff-before">{{ item.beforeText }}</span>
                <ArrowRight :size="12" class="diff-arrow" aria-hidden="true" />
                <span class="diff-after" :class="{ danger: item.isRemoved }">{{ item.afterText }}</span>
              </div>
            </div>

            <div class="staging-item-ops">
              <button
                type="button"
                class="staging-icon-btn"
                title="撤销此项改动"
                :aria-label="`撤销${item.op.name}的改动`"
                :disabled="saving"
                @click="$emit('revert', item.id)"
              >
                <X :size="15" aria-hidden="true" />
              </button>
            </div>
          </div>
        </li>
      </ul>

      <div class="staging-foot">
        <button
          type="button"
          class="staging-save-btn"
          :disabled="saving || diffs.length === 0"
          @click="$emit('save')"
        >
          <LoaderCircle v-if="saving" :size="16" class="spin-icon" aria-hidden="true" />
          <span>{{ saving ? '正在保存…' : diffs.length > 0 ? `保存 ${diffs.length} 项改动` : '暂无改动可保存' }}</span>
        </button>
      </div>
    </div>
  </aside>

  <!-- 窄屏固定底栏（≤1199px）：批量勾选时在上方多一条操作行，保存按钮始终不变 -->
  <div class="mobile-bottom-bar" role="region" aria-label="快捷录入底部操作栏">
    <!-- 批量录入时常驻：未勾选显示第 ② 步提示，勾选后原位变成计数，底栏高度不跳 -->
    <div v-if="activePath === 'batch'" class="mobile-select-row">
      <span v-if="batchSelectedCount > 0" class="mobile-select-count">已勾 <b>{{ batchSelectedCount }}</b> 位</span>
      <span v-else class="mobile-select-count hint"><span class="step-no">2</span>点头像勾选你拥有的密探</span>
      <button v-if="batchSelectedCount > 0" type="button" class="mobile-select-clear" :disabled="saving" @click="$emit('clear-batch')">清空</button>
      <button
        type="button"
        class="mobile-select-stamp"
        :disabled="saving || !batchApplicableCount"
        @click="$emit('stamp-batch')"
      >
        {{ batchApplicableCount === null ? '先选星级' : `加入待保存 (${batchApplicableCount})` }}
      </button>
    </div>
    <div class="mobile-bar-main">
      <button
        type="button"
        class="mobile-bar-summary"
        :aria-expanded="sheetOpen"
        @click="sheetOpen = !sheetOpen"
      >
        <span class="mobile-bar-badge" :class="{ active: diffs.length > 0 }">{{ diffs.length }}</span>
        <span class="mobile-bar-label">
          <strong>{{ mobileTitle }}</strong>
          <small v-if="saveError" class="mobile-bar-err">{{ saveError }}</small>
          <small v-else-if="diffs.length > 0">点击核对前后变化</small>
          <small v-else-if="savedFeedback">已保存 {{ savedFeedback.count }} 位</small>
          <small v-else>暂无待保存改动</small>
        </span>
        <ChevronUp :size="16" class="mobile-bar-chevron" :class="{ open: sheetOpen }" aria-hidden="true" />
      </button>

      <button
        type="button"
        class="mobile-bar-cta"
        :disabled="saving || diffs.length === 0"
        @click="$emit('save')"
      >
        <LoaderCircle v-if="saving" :size="16" class="spin-icon" aria-hidden="true" />
        <span>{{ saving ? '保存中…' : diffs.length > 0 ? `保存 (${diffs.length})` : '保存改动' }}</span>
      </button>
    </div>
  </div>

  <!-- 窄屏待保存清单底部抽屉（≤1199px） -->
  <div v-if="sheetOpen" class="mobile-sheet-mask" @click.self="sheetOpen = false">
    <section class="mobile-sheet" role="dialog" aria-modal="true" aria-label="待保存修改预览">
      <div class="sheet-handle-wrap" @click="sheetOpen = false">
        <span class="sheet-handle" aria-hidden="true"></span>
      </div>
      <div class="sheet-head">
        <div class="staging-title-row">
          <h2 class="staging-title">待保存清单</h2>
          <span class="staging-count" :class="{ active: diffs.length > 0 }">{{ diffs.length }} 位</span>
        </div>
        <div class="sheet-head-actions">
          <button
            v-if="diffs.length > 0"
            type="button"
            class="staging-clear-btn"
            :disabled="saving"
            @click="$emit('clear-all')"
          >
            全部撤销
          </button>
          <button type="button" class="sheet-close-btn" aria-label="收起清单" @click="sheetOpen = false">
            <X :size="18" aria-hidden="true" />
          </button>
        </div>
      </div>

      <div class="sheet-subbar">
        <span>写入目标：{{ accountLabel }}</span>
        <span>保留已有命盘与星石</span>
      </div>

      <div v-if="linkedPairs.length > 0" class="staging-sp-note sheet-sp-note" role="status">
        <Link2 :size="14" aria-hidden="true" />
        <span>SP 联动：{{ linkedPairs.join('、') }} 将同步等级与修为</span>
      </div>

      <div v-if="saveError" class="staging-error-box sheet-error-box" role="alert">
        <TriangleAlert :size="15" aria-hidden="true" />
        <span>{{ saveError }}</span>
      </div>

      <div class="sheet-body">
        <div v-if="savedFeedback && diffs.length === 0" class="staging-saved-box" role="status">
          <div class="staging-saved-head">
            <CircleCheck :size="18" aria-hidden="true" />
            <strong>已保存 {{ savedFeedback.count }} 位密探</strong>
          </div>
          <p class="staging-saved-meta">已写入「{{ savedFeedback.accountLabel }}」，退出不会撤销。</p>
          <p v-if="savedFeedback.warnings?.length" class="staging-saved-warn">提示：{{ savedFeedback.warnings.join('；') }}</p>
          <div class="staging-saved-actions">
            <button type="button" class="btn-secondary-sm" @click="sheetOpen = false; $emit('go-roster')">返回密探名册</button>
            <button type="button" class="btn-ghost-sm" @click="sheetOpen = false; $emit('dismiss-saved')">继续录入</button>
          </div>
        </div>

        <div v-else-if="diffs.length === 0" class="staging-empty">
          <ListChecks :size="24" class="staging-empty-icon" aria-hidden="true" />
          <p class="staging-empty-title">暂无待保存改动</p>
          <p class="staging-empty-sub">在页面中勾选并加入待保存，或直接修改星阶与练度即可在此核对。</p>
        </div>

        <ul v-else class="staging-list" aria-label="修改前后对比列表">
          <li v-for="item in diffs" :key="item.id" class="staging-item">
            <div class="staging-item-top">
              <span v-if="(item.op.avatarSrc || getOperator(item.op.id)?.avatarLink) && !brokenAvatars[item.id]" class="staging-avatar">
                <OperatorImage batch :operator-id="item.op.id" :src="item.op.avatarSrc" :alt="item.op.name" @error="brokenAvatars[item.id] = true" />
              </span>
              <span v-else class="staging-monogram">{{ monogram(item.op) }}</span>
              <div class="staging-item-info">
                <div class="staging-item-name-row">
                  <span class="staging-item-name">{{ item.op.name }}</span>
                  <span v-if="item.autoLinked" class="staging-tag linked">SP联动</span>
                  <span v-else-if="item.isNew" class="staging-tag added">新增</span>
                  <span v-else-if="item.isRemoved" class="staging-tag removed">取消拥有</span>
                </div>
                <div class="staging-diff-line">
                  <span class="diff-before">{{ item.beforeText }}</span>
                  <ArrowRight :size="12" class="diff-arrow" aria-hidden="true" />
                  <span class="diff-after" :class="{ danger: item.isRemoved }">{{ item.afterText }}</span>
                </div>
              </div>
              <button
                type="button"
                class="staging-icon-btn"
                :aria-label="`撤销${item.op.name}的改动`"
                :disabled="saving"
                @click="$emit('revert', item.id)"
              >
                <X :size="16" aria-hidden="true" />
              </button>
            </div>
          </li>
        </ul>
      </div>

      <div class="sheet-foot">
        <button
          type="button"
          class="staging-save-btn"
          :disabled="saving || diffs.length === 0"
          @click="$emit('save')"
        >
          <LoaderCircle v-if="saving" :size="16" class="spin-icon" aria-hidden="true" />
          <span>{{ saving ? '正在保存…' : diffs.length > 0 ? `保存全部 ${diffs.length} 项改动` : '暂无改动可保存' }}</span>
        </button>
      </div>
    </section>
  </div>
</template>

<script setup>
import OperatorImage from '@/components/operator/OperatorImage.vue'
import { getOperator } from '@/store/operatorCatalog.js'
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue'
import {
  ArrowRight,
  CircleCheck,
  ChevronUp,
  Link2,
  ListChecks,
  LoaderCircle,
  ShieldCheck,
  TriangleAlert,
  X,
} from '@lucide/vue'
import { monogram } from './quickEntryUtils.js'

const props = defineProps({
  diffs: { type: Array, default: () => [] },
  linkedPairs: { type: Array, default: () => [] },
  accountLabel: { type: String, default: '' },
  activePath: { type: String, default: 'quick' },
  saving: { type: Boolean, default: false },
  saveError: { type: String, default: '' },
  savedFeedback: { type: Object, default: null },
  sessionSavedCount: { type: Number, default: 0 },
  batchSelectedCount: { type: Number, default: 0 },
  batchApplicableCount: { type: Number, default: null },
})

defineEmits(['revert', 'clear-all', 'save', 'focus-op', 'go-roster', 'dismiss-saved', 'stamp-batch', 'clear-batch'])

const mobileTitle = computed(() => {
  const changes = props.diffs.filter((item) => item.starChange)
  if (!changes.length) return '待保存清单'
  return changes.length === 1 ? changes[0].starChange : `${changes.length} 位星级有变`
})

const showRulePopover = ref(false)
const sheetOpen = ref(false)
const brokenAvatars = reactive({})

function onKeydown(event) {
  if (event.key === 'Escape' && sheetOpen.value) {
    sheetOpen.value = false
  }
}

watch(sheetOpen, (open) => {
  if (typeof document !== 'undefined') {
    document.body.style.overflow = open ? 'hidden' : ''
  }
  if (typeof window !== 'undefined') {
    if (open) window.addEventListener('keydown', onKeydown)
    else window.removeEventListener('keydown', onKeydown)
  }
})

onBeforeUnmount(() => {
  if (typeof document !== 'undefined' && sheetOpen.value) {
    document.body.style.overflow = ''
  }
  if (typeof window !== 'undefined') {
    window.removeEventListener('keydown', onKeydown)
  }
})
</script>

<style scoped>
.staging-desktop {
  display: block;
  position: sticky;
  top: 20px;
  min-width: 0;
}

@media (max-width: 1199px) {
  .staging-desktop {
    display: none;
  }
}

.staging-card {
  display: flex;
  flex-direction: column;
  max-height: calc(100dvh - 40px);
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 18px;
  overflow: hidden;
}

.staging-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 14px 16px 12px;
  border-bottom: 1px solid var(--line);
}

.staging-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.staging-title {
  margin: 0;
  font-family: var(--font-s);
  font-weight: 900;
  font-size: 17px;
  color: var(--theme-strong-text, var(--tea));
  letter-spacing: 0.03em;
}

.staging-count {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 22px;
  padding: 0 8px;
  border-radius: 999px;
  background: var(--paper);
  border: 1px solid var(--line);
  color: var(--ink-60);
  font-family: var(--font-d);
  font-weight: 800;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.staging-count.active {
  background: var(--yellow);
  border-color: var(--yellow-deep);
  color: var(--ink);
}

.staging-clear-btn {
  border: none;
  background: transparent;
  color: var(--ink-60);
  font-size: 12.5px;
  font-weight: 700;
  padding: 4px 8px;
  border-radius: 8px;
  cursor: pointer;
}

.staging-clear-btn:hover:not(:disabled) {
  color: var(--theme-danger-text, var(--rouge));
  background: var(--theme-danger-wash, var(--paper));
}

.staging-clear-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.staging-target {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 9px 16px;
  background: var(--cream);
  border-bottom: 1px solid var(--line);
  font-size: 12px;
  color: var(--ink-60);
}

.staging-target-text {
  font-weight: 700;
  color: var(--ink);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rule-info-btn {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: none;
  background: transparent;
  color: var(--ink-60);
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
  padding: 2px 4px;
  border-radius: 6px;
}

.rule-info-btn:hover {
  color: var(--ink);
  background: var(--paper);
}

.rule-popover {
  position: absolute;
  top: calc(100% + 4px);
  right: 12px;
  left: 12px;
  z-index: var(--z-popover);
  padding: 10px 12px;
  border-radius: 10px;
  background: var(--surface);
  border: 1px solid var(--line);
  color: var(--ink);
  font-size: 12px;
  line-height: 1.6;
}

.staging-sp-note {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 8px 16px;
  background: var(--theme-info-wash, var(--paper));
  border-bottom: 1px solid var(--line);
  color: var(--theme-info-text, var(--brand-blue));
  font-size: 12px;
  font-weight: 600;
  line-height: 1.45;
}

.staging-sp-note svg {
  flex: none;
  margin-top: 2px;
}

.staging-error-box {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 9px 14px;
  background: var(--theme-danger-wash, var(--paper));
  border-bottom: 1px solid var(--theme-danger-line, var(--line));
  color: var(--theme-danger-text, var(--rouge));
  font-size: 12px;
  font-weight: 600;
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.staging-error-box svg {
  flex: none;
  margin-top: 2px;
}

.staging-empty {
  padding: 36px 20px;
  text-align: center;
  color: var(--ink-60);
}

.staging-empty-icon {
  color: var(--ink-35);
  margin-bottom: 8px;
}

.staging-empty-title {
  margin: 0;
  font-size: 14px;
  font-weight: 700;
  color: var(--ink);
}

.staging-empty-sub {
  margin: 6px 0 0;
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--ink-60);
}

.staging-session-pill {
  display: inline-block;
  margin-top: 14px;
  padding: 4px 12px;
  border-radius: 999px;
  background: var(--paper);
  border: 1px solid var(--line);
  font-size: 12px;
  color: var(--ink-60);
}

.staging-session-pill b {
  font-family: var(--font-d);
  color: var(--theme-accent-text, var(--accent-strong));
}

.staging-saved-box {
  margin: 14px;
  padding: 14px;
  border-radius: 14px;
  background: var(--theme-success-bg, var(--cream));
  border: 1px solid var(--theme-success-line, var(--line));
  color: var(--theme-success-text, var(--tea));
}

.staging-saved-head {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 14px;
}

.staging-saved-meta,
.staging-saved-warn {
  margin: 6px 0 0;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--ink-60);
  overflow-wrap: anywhere;
}

.staging-saved-actions {
  display: flex;
  gap: 8px;
  margin-top: 12px;
}

.btn-secondary-sm,
.btn-ghost-sm {
  min-height: var(--control-h-sm);
  padding: 0 12px;
  border-radius: 9px;
  font-size: 12.5px;
  font-weight: 700;
  cursor: pointer;
}

.btn-secondary-sm {
  border: 1px solid var(--tea);
  background: var(--tea);
  color: var(--on-strong);
}

.btn-ghost-sm {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
}

.staging-list {
  list-style: none;
  margin: 0;
  padding: 8px 12px;
  overflow-y: auto;
  flex: 1;
  min-height: 140px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.staging-item {
  padding: 9px 10px;
  border-radius: 12px;
  background: var(--paper);
  border: 1px solid var(--line);
}

.staging-item-top {
  display: flex;
  align-items: center;
  gap: 9px;
}

.staging-avatar,
.staging-monogram {
  width: 32px;
  height: 32px;
  border-radius: 8px;
  flex: none;
  border: 1px solid var(--line);
  background: var(--surface);
  overflow: hidden;
}

.staging-avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.staging-monogram {
  display: grid;
  place-items: center;
  font-family: var(--font-s);
  font-weight: 800;
  font-size: 14px;
  color: var(--ink-60);
}

.staging-item-info {
  flex: 1;
  min-width: 0;
}

.staging-item-name-row {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.staging-item-name {
  font-size: 13.5px;
  font-weight: 800;
  color: var(--ink);
}

.staging-tag {
  font-size: 10.5px;
  font-weight: 700;
  padding: 1px 6px;
  border-radius: 5px;
  line-height: 1.4;
}

.staging-tag.added {
  background: var(--yellow);
  color: var(--ink);
}

.staging-tag.linked {
  background: var(--theme-info-bg, var(--mist));
  color: var(--theme-info-text, var(--slate-deep));
}

.staging-tag.removed {
  background: var(--theme-danger-wash, var(--surface));
  color: var(--theme-danger-text, var(--rouge));
}

.staging-diff-line {
  margin-top: 3px;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.diff-before {
  color: var(--ink-60);
}

.diff-arrow {
  color: var(--ink-35);
  flex: none;
}

.diff-after {
  font-weight: 800;
  color: var(--theme-accent-text, var(--accent-strong));
}

.diff-after.danger {
  color: var(--theme-danger-text, var(--rouge));
}

.staging-item-ops {
  display: flex;
  align-items: center;
  gap: 2px;
  flex: none;
}

.staging-icon-btn {
  position: relative;
  width: 28px;
  height: 28px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}

.staging-icon-btn:hover:not(:disabled) {
  background: var(--surface);
  color: var(--ink);
}

.staging-icon-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.staging-foot {
  padding: 12px 14px;
  border-top: 1px solid var(--line);
  background: var(--surface);
}

.staging-save-btn {
  width: 100%;
  min-height: var(--control-h-lg);
  padding: 0 16px;
  border: none;
  border-radius: 12px;
  background: var(--tea);
  color: var(--on-strong);
  font-family: var(--font-b);
  font-size: 14px;
  font-weight: 800;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  cursor: pointer;
  transition: background-color 0.2s var(--ease);
}

.staging-save-btn:hover:not(:disabled) {
  background: var(--accent);
}

.staging-save-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.spin-icon {
  animation: quick-spin 0.9s linear infinite;
}

@keyframes quick-spin {
  to {
    transform: rotate(360deg);
  }
}

/* ---------------- 窄屏底栏与底部抽屉（≤1199px） ---------------- */
.mobile-bottom-bar {
  display: none;
}

@media (max-width: 1199px) {
  .mobile-bottom-bar {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: var(--z-sticky-controls);
    display: flex;
    flex-direction: column;
    padding: 0 14px calc(10px + env(safe-area-inset-bottom));
    background: var(--surface);
    border-top: 1px solid var(--line);
  }

  .mobile-sheet-mask {
    justify-content: center;
  }

  .mobile-sheet {
    max-width: 640px;
  }
}

.mobile-bar-main {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  max-width: 640px;
  margin: 0 auto;
  padding-top: 10px;
}

.mobile-select-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  max-width: 640px;
  margin: 0 auto;
  padding: 8px 0;
  border-bottom: 1px dashed var(--line);
}

.mobile-select-count {
  flex: 1;
  min-width: 0;
  font-size: 13px;
  color: var(--ink-60);
  font-variant-numeric: tabular-nums;
}

/* 平板的刷子面板自带加入按钮，这一行只给手机 */
@media (min-width: 768px) {
  .mobile-select-row {
    display: none;
  }
}

.mobile-select-count.hint {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--ink);
  font-weight: 700;
}

.step-no {
  flex: none;
  display: inline-grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--tea);
  color: var(--on-strong);
  font-family: var(--font-d);
  font-size: 11px;
  font-weight: 800;
}

.mobile-select-count b {
  font-family: var(--font-d);
  color: var(--theme-accent-text, var(--accent-strong));
}

.mobile-select-clear {
  min-height: 36px;
  padding: 0 10px;
  border: none;
  border-radius: 9px;
  background: transparent;
  color: var(--ink-60);
  font-size: 13px;
  font-weight: 700;
  cursor: pointer;
}

.mobile-select-stamp {
  min-width: 10.5em;
  white-space: nowrap;
  min-height: 36px;
  padding: 0 14px;
  border: 1px solid var(--yellow-deep);
  border-radius: 10px;
  background: var(--yellow);
  color: var(--ink);
  font-size: 13px;
  font-weight: 800;
  cursor: pointer;
}

.mobile-select-stamp:disabled,
.mobile-select-clear:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.mobile-bar-summary {
  flex: 1;
  min-width: 0;
  min-height: 44px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--cream);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
}

.mobile-bar-badge {
  min-width: 24px;
  height: 24px;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--paper);
  border: 1px solid var(--line);
  color: var(--ink-60);
  font-family: var(--font-d);
  font-weight: 800;
  font-size: 12px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
}

.mobile-bar-badge.active {
  background: var(--yellow);
  border-color: var(--yellow-deep);
  color: var(--ink);
}

.mobile-bar-label {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.mobile-bar-label strong,
.mobile-bar-label small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mobile-bar-label strong {
  font-size: 13px;
  line-height: 1.25;
  color: var(--ink);
}

.mobile-bar-label small {
  font-size: 11px;
  line-height: 1.25;
  color: var(--ink-60);
}

.mobile-bar-label small.mobile-bar-err {
  color: var(--theme-danger-text, var(--rouge));
}

.mobile-bar-chevron {
  flex: none;
  color: var(--ink-60);
  transition: transform 0.2s var(--ease);
}

.mobile-bar-chevron.open {
  transform: rotate(180deg);
}

.mobile-bar-cta {
  flex: none;
  min-width: 122px;
  min-height: 44px;
  padding: 0 16px;
  border: none;
  border-radius: 12px;
  background: var(--tea);
  color: var(--on-strong);
  font-size: 13.5px;
  font-weight: 800;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  cursor: pointer;
}

.mobile-bar-cta:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.mobile-sheet-mask {
  position: fixed;
  inset: 0;
  z-index: var(--z-overlay);
  background: var(--theme-overlay, rgba(73, 59, 44, 0.5));
  display: flex;
  align-items: flex-end;
}

.mobile-sheet {
  width: 100%;
  max-height: 82dvh;
  background: var(--surface);
  border-top: 1px solid var(--line);
  border-radius: 20px 20px 0 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.sheet-handle-wrap {
  padding: 10px 0 4px;
  display: flex;
  justify-content: center;
  cursor: pointer;
}

.sheet-handle {
  width: 36px;
  height: 4px;
  border-radius: 999px;
  background: var(--line);
}

.sheet-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 16px 10px;
  border-bottom: 1px solid var(--line);
}

.sheet-head-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.sheet-close-btn {
  width: var(--control-h);
  height: var(--control-h);
  border: none;
  border-radius: 10px;
  background: transparent;
  color: var(--ink-60);
  display: grid;
  place-items: center;
  cursor: pointer;
}

.sheet-subbar {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 16px;
  background: var(--cream);
  border-bottom: 1px solid var(--line);
  font-size: 12px;
  color: var(--ink-60);
}

.sheet-sp-note {
  border-bottom: 1px solid var(--line);
}

.sheet-error-box {
  border-bottom: 1px solid var(--theme-danger-line, var(--line));
}

.sheet-body {
  flex: 1;
  min-height: 120px;
  overflow-y: auto;
  padding: 8px 0;
}

.sheet-foot {
  padding: 12px 16px calc(12px + env(safe-area-inset-bottom));
  border-top: 1px solid var(--line);
  background: var(--surface);
}

@media (hover: none) {
  .staging-save-btn:hover:not(:disabled) {
    background: var(--tea);
  }

  .staging-clear-btn:hover:not(:disabled),
  .staging-icon-btn:hover:not(:disabled),
  .rule-info-btn:hover {
    background: transparent;
    color: var(--ink-60);
  }
}
</style>
