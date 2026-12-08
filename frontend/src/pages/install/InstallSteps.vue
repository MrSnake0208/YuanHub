<template>
  <ol class="step-list" :class="{ 'in-dialog': inDialog }" role="list" aria-label="当前设备安装步骤">
    <li v-for="(step, index) in steps" :key="step.text" class="step-item">
      <span class="step-num" aria-hidden="true">{{ index + 1 }}</span>
      <div class="step-content">
        <span class="step-text">{{ step.text }}</span>
        <button v-if="step.copyLink" type="button" class="btn-copy-inline touch-target" @click="copyLink">
          <Check v-if="copied" :size="14" aria-hidden="true" />
          <Copy v-else :size="14" aria-hidden="true" />
          <span aria-live="polite">{{ copied ? '已复制' : '复制链接' }}</span>
        </button>
        <p v-if="step.copyLink && copyError" class="copy-error" role="alert">复制失败，请从地址栏复制链接。</p>
      </div>
    </li>
  </ol>
</template>

<script setup>
import { ref } from 'vue'
import { Check, Copy } from '@lucide/vue'
import { copyText } from '@/utils/copyText.js'

defineProps({
  steps: { type: Array, required: true },
  inDialog: Boolean
})

const copied = ref(false)
const copyError = ref(false)

async function copyLink() {
  try {
    await copyText(window.location.href)
    copied.value = true
    copyError.value = false
  } catch {
    copied.value = false
    copyError.value = true
  }
}
</script>

<style scoped>
.step-list {
  margin-top: 0;
}

.step-list {
  margin: 22px 0 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.step-item {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}

.step-num {
  width: 26px;
  height: 26px;
  margin-top: 1px;
  border-radius: 50%;
  background: var(--paper);
  border: 1px solid var(--line);
  font-family: var(--font-d);
  font-size: 13px;
  font-weight: 900;
  color: var(--theme-strong-text, var(--tea));
  display: grid;
  place-items: center;
  flex: none;
  font-variant-numeric: tabular-nums;
}

.step-content {
  min-width: 0;
  flex: 1;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 10px;
}

.step-text {
  font-size: var(--fs-body);
  line-height: 1.65;
  font-weight: 600;
  color: var(--ink);
  overflow-wrap: anywhere;
}

/* 非实心行内复制按钮（用于 iPhone 非 Safari 等换浏览器场景） */
.btn-copy-inline {
  min-height: 30px;
  padding: 4px 10px;
  border-radius: 9px;
  border: 1px solid var(--line);
  background: var(--cream);
  color: var(--theme-strong-text, var(--tea));
  font-family: var(--font-b);
  font-size: 12.5px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
  transition: border-color .2s, background-color .2s;
}

.btn-copy-inline:hover {
  border-color: var(--accent);
  background: var(--paper);
}


.btn-copy-inline:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 3px;
}

.copy-error {
  margin: 0;
  font-size: var(--fs-secondary);
  color: var(--theme-danger-text, var(--rouge));
}

@media (max-width: 767px) {
  .step-list {
    margin-top: 18px;
    gap: 12px;
  }

  .step-text {
    font-size: 14.5px;
    line-height: 1.6;
  }
}

@media (hover: none) {
  .btn-copy-inline:hover {
    border-color: var(--line);
    background: var(--cream);
  }
}

.step-list.in-dialog {
  margin-top: 0;
}
</style>
