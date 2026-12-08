<template>
  <TaishanSheet v-slot="{ requestClose, setScrollBody }" labelledby="more-info-title" @close="emit('close')">
    <header class="tsf-sheet-head" :class="{ 'tsf-advice-sheet-head': mode === 'advice' }" @click="helpOpen = false">
      <div class="tsf-advice-head-copy">
        <div v-if="mode === 'advice'" class="tsf-advice-title-line">
          <h2 id="more-info-title">培养建议</h2>
          <button
            ref="helpButton"
            type="button"
            class="tsf-help-btn touch-target"
            :aria-expanded="helpOpen"
            :aria-controls="helpOpen ? 'tsf-advice-help-popover' : undefined"
            aria-label="暂不培养说明"
            @click.stop="helpOpen = !helpOpen"
          ><Info :size="15" aria-hidden="true" /></button>
        </div>
        <h2 v-else id="more-info-title">换人清单</h2>
        <p class="tsf-sheet-sub">
          {{ mode === 'advice' ? '优先列出最容易补上的位置。' : '和上次记录的人选比一比。' }}
        </p>
      </div>
      <button class="tsf-icon-btn touch-target" type="button" aria-label="关闭" @click="requestClose()">
        <X :size="18" aria-hidden="true" />
      </button>
      <div
        v-if="helpOpen"
        id="tsf-advice-help-popover"
        class="tsf-help-popover"
        role="region"
        aria-label="暂不培养说明"
        @click.stop
      >
        <p>标记「暂不培养」后，不会再推荐这位密探去升级或补面板；已经达标的密探仍照常镇守。</p>
        <p>设置按当前账号保存在本机，可随时恢复。</p>
      </div>
    </header>

    <div :ref="setScrollBody" class="tsf-sheet-body" @click="helpOpen = false">
      <template v-if="mode === 'advice'">
        <ol v-if="adviceRows.length" class="tsf-advice-list">
          <li
            v-for="({ key, item, recentIds, traceIds }, idx) in adviceRows"
            :key="key"
            class="tsf-advice-row"
            :class="{
              'is-replaced': recentIds.length && item.kind !== 'no-candidate',
              'is-no-candidate': item.kind === 'no-candidate',
            }"
          >
            <span class="tsf-advice-rank" :class="{ 'is-first': idx === 0 && item.agent }" aria-hidden="true">{{ idx + 1 }}</span>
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
                v-if="item.agent"
                type="button"
                class="tsf-skip-btn touch-target"
                :aria-label="`暂不培养 ${item.agent.name}`"
                @click="skipAgent(item.agent.id, key, $event)"
              >暂不培养</button>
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

            <div v-if="traceIds.length" class="tsf-advice-trace">
              <span class="tsf-advice-trace-text" role="status">
                已跳过 <del>{{ traceIds.map(id => trainingAgent(id).name).join('、') }}</del>
                <template v-if="item.agent">，改推 <b>{{ item.agent.name }}</b></template>
                <template v-else>，暂无其他候选</template>
              </span>
              <button
                type="button"
                class="tsf-text-btn tsf-trace-undo touch-target"
                @click="restoreRow(recentIds.length ? recentIds.slice(-1) : traceIds, $event)"
              >{{ recentIds.length ? '撤销' : '恢复候选' }}</button>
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

    <section
      v-if="mode === 'advice' && dockIds.length"
      class="tsf-skip-dock"
      :class="{ 'is-all-restored': !skippedIds.length }"
      aria-label="暂不培养名单"
      @click="helpOpen = false"
    >
      <div class="tsf-skip-dock-head">
        <span class="tsf-skip-dock-title">
          暂不培养
          <span class="tsf-skip-dock-count">{{ skippedIds.length }}</span>
          <span v-if="!skippedIds.length" class="tsf-skip-dock-restored">已全部恢复</span>
        </span>
        <button
          v-if="skippedIds.length || restoreAllSnapshot.length"
          type="button"
          class="tsf-text-btn tsf-skip-dock-action touch-target"
          @click="toggleRestoreAll"
        >{{ skippedIds.length ? '全部恢复' : '撤销' }}</button>
      </div>
      <ul class="tsf-skip-chips">
        <li v-for="{ agent, restored } in dockAgents" :key="agent.id">
          <button
            type="button"
            class="tsf-skip-chip touch-target"
            :class="{ 'is-restored': restored }"
            :aria-label="restored ? `重新把 ${agent.name} 设为暂不培养` : `恢复推荐 ${agent.name}`"
            @click="toggleDockAgent(agent.id)"
          >
            <TaishanAvatar :agent="agent" :size="20" />
            <span class="tsf-skip-chip-name">{{ agent.name }}</span>
            <span v-if="restored" class="tsf-skip-chip-state">已恢复</span>
            <X v-else :size="13" class="tsf-skip-chip-ic" aria-hidden="true" />
          </button>
        </li>
      </ul>
    </section>

    <footer class="tsf-sheet-foot" @click="helpOpen = false">
      <span class="tsf-foot-hint">{{ mode === 'advice' ? `共 ${suggestions.length} 条建议` : `共 ${garrisonChanges.length} 处变动` }}</span>
      <button type="button" class="tsf-btn-primary" @click="requestClose()">关闭</button>
    </footer>
  </TaishanSheet>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, shallowRef, watch } from 'vue'
import { Info, X } from '@lucide/vue'
import TaishanAvatar from '@/components/taishan/TaishanAvatar.vue'
import TaishanSheet from '@/components/taishan/TaishanSheet.vue'

const props = defineProps({
  mode: { type: String, required: true },
  suggestions: { type: Array, required: true },
  skippedIds: { type: Array, required: true },
  trainingAgent: { type: Function, required: true },
  garrisonChanges: { type: Array, required: true },
  changeNames: { type: Function, required: true },
})

const emit = defineEmits(['close', 'open-panel', 'locate-seat', 'update:skipped-ids'])
const helpOpen = ref(false)
const helpButton = ref(null)
const rows = shallowRef([])
const dockIds = shallowRef([])
const traces = reactive(new Map())
const restoreAllSnapshot = shallowRef([])
const skippedSet = computed(() => new Set(props.skippedIds))
let nextRowKey = 0

if (props.mode === 'advice') {
  watch(() => props.skippedIds, ids => {
    dockIds.value = [...new Set([...dockIds.value, ...ids])]
  }, { immediate: true })

  watch(() => props.suggestions, suggestions => {
    // 同一空位可能有多条换位动作。先保留未变动作，再把新建议填回同一空位的旧行。
    const remaining = new Map(suggestions.map(item => [item.id, item]))
    const updated = new Map()
    for (const { key, item } of rows.value) {
      if (remaining.has(item.id)) {
        updated.set(key, remaining.get(item.id))
        remaining.delete(item.id)
      }
    }
    const vacantRows = rows.value.filter(({ key }) => !updated.has(key))
    vacantRows.sort((a, b) => Number(traces.has(b.key)) - Number(traces.has(a.key)))
    for (const { key, item } of vacantRows) {
      for (const [id, replacement] of remaining) {
        if (replacement.vacancyKey !== item.vacancyKey) continue
        updated.set(key, replacement)
        remaining.delete(id)
        break
      }
    }
    rows.value = [
      ...rows.value.flatMap(({ key }) => updated.has(key) ? [{ key, item: updated.get(key) }] : []),
      ...Array.from(remaining.values(), item => ({ key: nextRowKey++, item })),
    ]
  }, { immediate: true })
}

const adviceRows = computed(() => rows.value.map(({ key, item }) => {
  const recentIds = (traces.get(key) ?? []).filter(id => skippedSet.value.has(id))
  const traceIds = [...new Set([...recentIds, ...(item.skippedAgents ?? []).map(agent => agent.id)])]
  return { key, item, recentIds, traceIds }
}))
const dockAgents = computed(() => dockIds.value.map(id => ({
  agent: props.trainingAgent(id),
  restored: !skippedSet.value.has(id),
})))

async function skipAgent(id, key, event) {
  const button = event.currentTarget
  const row = button.closest('.tsf-advice-row')
  const body = row.closest('.tsf-sheet-body')
  const previousTop = body.scrollTop ? row.getBoundingClientRect().top - body.getBoundingClientRect().top : null
  const hadFocus = document.activeElement === button
  restoreAllSnapshot.value = []
  traces.set(key, [...(traces.get(key) ?? []), id])
  emit('update:skipped-ids', [...props.skippedIds, id])
  await nextTick()
  if (!row.isConnected) return
  if (previousTop != null) {
    body.scrollTop += row.getBoundingClientRect().top - body.getBoundingClientRect().top - previousTop
  }
  if (hadFocus && !button.isConnected) row.querySelector('.tsf-trace-undo')?.focus({ preventScroll: true })
}

function restoreAgents(ids) {
  restoreAllSnapshot.value = []
  const restored = new Set(ids)
  for (const [key, trace] of traces) {
    const remaining = trace.filter(id => !restored.has(id))
    if (remaining.length) traces.set(key, remaining)
    else traces.delete(key)
  }
  emit('update:skipped-ids', props.skippedIds.filter(id => !restored.has(id)))
}

async function restoreRow(ids, event) {
  const button = event.currentTarget
  const row = button.closest('.tsf-advice-row')
  const hadFocus = document.activeElement === button
  restoreAgents(ids)
  if (!hadFocus) return
  await nextTick()
  if (!button.isConnected) (row.querySelector('.tsf-skip-btn') ?? row.querySelector('.tsf-mini-btn'))?.focus({ preventScroll: true })
}

function toggleDockAgent(id) {
  if (skippedSet.value.has(id)) restoreAgents([id])
  else {
    restoreAllSnapshot.value = []
    emit('update:skipped-ids', [...props.skippedIds, id])
  }
}

function toggleRestoreAll() {
  if (props.skippedIds.length) {
    restoreAllSnapshot.value = props.skippedIds
    traces.clear()
    emit('update:skipped-ids', [])
  } else {
    emit('update:skipped-ids', restoreAllSnapshot.value)
    restoreAllSnapshot.value = []
  }
}

function closeHelpOnEscape(event) {
  if (event.key !== 'Escape' || !helpOpen.value) return
  event.stopPropagation()
  helpOpen.value = false
  helpButton.value?.focus()
}

onMounted(() => window.addEventListener('keydown', closeHelpOnEscape, true))
onBeforeUnmount(() => window.removeEventListener('keydown', closeHelpOnEscape, true))
</script>
