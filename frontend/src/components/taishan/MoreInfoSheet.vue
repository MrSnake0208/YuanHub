<template>
  <TaishanSheet v-slot="{ requestClose, setScrollBody }" labelledby="more-info-title" @close="emit('close')">
    <header class="tsf-sheet-head">
      <div>
        <h2 id="more-info-title">{{ mode === 'advice' ? '培养建议' : '换人清单' }}</h2>
        <p class="tsf-sheet-sub">
          {{ mode === 'advice' ? '优先列出最容易补上的位置。' : '和上次记录的人选比一比。' }}
        </p>
      </div>
      <button class="tsf-icon-btn touch-target" type="button" aria-label="关闭" @click="requestClose()">
        <X :size="18" aria-hidden="true" />
      </button>
    </header>

    <div :ref="setScrollBody" class="tsf-sheet-body">
      <template v-if="mode === 'advice'">
        <ol v-if="suggestions.length" class="tsf-advice-list">
          <li v-for="(item, idx) in suggestions" :key="item.id" class="tsf-advice-row">
            <span class="tsf-advice-rank" :class="{ 'is-first': idx === 0 }" aria-hidden="true">{{ idx + 1 }}</span>
            <TaishanAvatar v-if="item.agent" class="tsf-advice-av" :agent="item.agent" :size="34" />
            <span v-else class="tsf-advice-av is-placeholder" aria-hidden="true">?</span>

            <div class="tsf-advice-main">
              <div class="tsf-advice-title">
                <strong v-if="item.agent">{{ item.agent.name }}</strong>
                <b class="tsf-advice-action-text" :class="`is-${item.kind}`">{{ item.actionText }}</b>
              </div>
              <p class="tsf-advice-meta">
                <span>{{ item.stageName }} · {{ item.condTitle }}</span>
                <template v-if="item.gapDetail">
                  <span class="tsf-dot" aria-hidden="true">·</span>
                  <span>{{ item.gapDetail }}</span>
                </template>
              </p>
            </div>

            <div class="tsf-advice-cta">
              <button
                v-if="item.kind === 'missing-panel' && item.agent"
                type="button"
                class="tsf-mini-btn is-accent touch-target"
                @click="emit('open-panel', item.agent.id)"
              >填数值</button>
              <button
                v-else
                type="button"
                class="tsf-mini-btn touch-target"
                @click="emit('locate-seat', { stageIdx: item.stageIdx, seatKey: item.seatKey })"
              >看位置</button>
            </div>
          </li>
        </ol>
        <p v-else class="tsf-v4-empty">当前已通关的关卡没有待补空缺。</p>
      </template>

      <template v-else>
        <div v-if="garrisonChanges.length" class="tsf-garrison-changes">
          <ul>
            <li v-for="change in garrisonChanges" :key="change.key">
              <strong>{{ change.stageName }} · {{ change.title }}</strong>
              <span v-if="change.removed.length">换下 {{ changeNames(change.removed) }}</span>
              <span v-if="change.removed.length && change.added.length" aria-hidden="true"> → </span>
              <span v-if="change.added.length">
                {{ change.removed.length ? '换上' : '补入' }} {{ changeNames(change.added) }}
              </span>
            </li>
          </ul>
        </div>
        <p v-else class="tsf-v4-empty">和上次记录相比，没有换人。</p>
      </template>
    </div>

    <footer class="tsf-sheet-foot">
      <span class="tsf-foot-hint">{{ mode === 'advice' ? `共 ${suggestions.length} 条建议` : `共 ${garrisonChanges.length} 处变动` }}</span>
      <button type="button" class="tsf-btn-primary" @click="requestClose()">关闭</button>
    </footer>
  </TaishanSheet>
</template>

<script setup>
import { X } from '@lucide/vue'
import TaishanAvatar from '@/components/taishan/TaishanAvatar.vue'
import TaishanSheet from '@/components/taishan/TaishanSheet.vue'

defineProps({
  mode: { type: String, required: true },
  suggestions: { type: Array, required: true },
  garrisonChanges: { type: Array, required: true },
  changeNames: { type: Function, required: true },
})

const emit = defineEmits(['close', 'open-panel', 'locate-seat'])
</script>
