<template>
  <section class="pcx-group" :class="{ 'is-open': open, 'is-full': done === group.items.length }">
    <button type="button" class="pcx-group-head" :aria-expanded="open" @click="$emit('toggle')">
      <span class="pcx-group-name">
        <strong>{{ group.label }}</strong>
        <small class="pcx-muted">{{ group.sub }}</small>
      </span>
      <span class="pcx-group-count">
        <b :key="done">{{ done }}</b>/{{ group.items.length }}
        <span v-if="done === group.items.length" class="pcx-group-full">已收齐</span>
      </span>
      <span class="pcx-group-meter" aria-hidden="true"><i :style="{ width: `${(done / group.items.length) * 100}%` }" /></span>
      <ChevronDown :size="16" class="pcx-group-chev" aria-hidden="true" />
    </button>

    <div v-if="open" class="pcx-group-body">
      <ol class="pcx-grid" :style="{ '--cols': group.cols }" :aria-label="`${group.label}，已确认 ${done} / ${group.items.length} 项`">
        <li v-for="item in group.items" :key="item.id">
          <button
            type="button"
            class="pcx-cell"
            :class="[`is-${item.state}`, { 'is-focus': item.id === selectedId, 'is-now': nowIds.includes(item.id) }]"
            :aria-pressed="item.id === selectedId"
            :aria-label="`${item.label}，${TEXT[item.state]}${nowIds.includes(item.id) ? '，你现在能拍' : ''}`"
            :disabled="disabled"
            @click="$emit('select', item)"
          >
            <span class="pcx-cell-text">{{ item.short }}</span>
            <span v-if="item.state === 'mine'" class="pcx-cell-you" aria-hidden="true">你</span>
          </button>
        </li>
      </ol>
      <p class="pcx-grid-legend">
        <span v-for="l in legend" :key="l.state" :class="`pcx-legend-${l.state}`"><i aria-hidden="true" />{{ l.label }} {{ l.count }}</span>
        <span v-if="nowIds.some((id) => group.items.some((it) => it.id === id))" class="pcx-legend-now"><i aria-hidden="true" />你现在能拍</span>
      </p>
    </div>
  </section>
</template>

<script setup>
import { computed } from 'vue'
import { ChevronDown } from '@lucide/vue'
import { countDone, isFilled } from './model.js'

const props = defineProps({
  group: { type: Object, required: true },
  open: { type: Boolean, default: false },
  disabled: Boolean,
  selectedId: { type: String, default: '' },
  nowIds: { type: Array, default: () => [] }
})
defineEmits(['toggle', 'select'])

const TEXT = { staff: '站务整理', player: '玩家实拍', mine: '你拍的', missing: '还缺', pending: '你的图待核对', reshoot: '你的图需补拍' }
const done = computed(() => countDone(props.group.items))

// 只列实际存在的来源，数量为 0 的不显示
const legend = computed(() => [['player', '玩家实拍'], ['mine', '你拍的'], ['staff', '站务整理'], ['missing', '还缺']]
  .map(([state, label]) => ({
    state,
    label,
    count: props.group.items.filter((it) => (state === 'missing' ? !isFilled(it.state) : it.state === state)).length
  }))
  .filter((l) => l.count > 0))
</script>
