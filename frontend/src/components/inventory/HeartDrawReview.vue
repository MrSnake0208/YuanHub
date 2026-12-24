<template>
  <div class="hm-slot" :aria-busy="busy">
    <div v-if="before.duplicates != null" class="hm-card" :class="{ 'is-ghost': done }" :inert="done">
      <div class="hm-head">
        <span class="hm-title"><TriangleAlert :size="14" class="hm-ico" aria-hidden="true" />可能少记了 {{ guess.best - before.duplicates }} 次</span>
        <span class="hm-anchor sh-num"><i v-if="comparison[0].judge" class="hm-tick-key" aria-hidden="true" />{{ anchor }}</span>
      </div>
      <div class="hm-compare sh-num">
        <template v-for="(item, index) in comparison" :key="index">
          <span v-if="index" class="hm-arrow" aria-hidden="true">→</span>
          <div class="hm-side" :class="index ? 'is-suggest' : 'is-now'">
            <div class="hm-side-top">
              <span class="hm-side-k">{{ index ? '建议' : '现在' }} {{ item.count + 1 }} 次</span>
              <span v-if="item.judge" class="hm-tag" :class="'is-' + item.judge.tone">{{ item.judge.verdict }}</span>
            </div>
            <strong class="hm-side-pace">{{ item.pace }}</strong>
            <PaceBar v-if="item.judge" :judge="item.judge" />
            <span class="hm-side-eta"><template v-if="before.target.gap && item.daysPerPiece">升星 </template><component :is="index ? 'b' : 'span'">{{ date(item) }}</component></span>
          </div>
        </template>
      </div>
      <div class="hm-actions">
        <button type="button" class="sh-btn-primary hm-btn-main" :disabled="busy" @click="emit('pick', guess.best)">改成抽到 {{ guess.best + 1 }} 次</button>
        <button type="button" class="sh-btn-ghost hm-btn-sub" :disabled="busy" @click="emit('pick', before.duplicates)">没漏，就是 {{ before.duplicates + 1 }} 次</button>
        <button type="button" class="sh-btn-text hm-btn-other" :disabled="busy" aria-haspopup="dialog" @click="emit('edit', $event.currentTarget)">其他次数</button>
      </div>
    </div>
    <div v-else class="hm-blank" :class="{ 'is-ghost': done }" :inert="done">
      <div class="hm-head">
        <span class="hm-title">招募没有记录，抽到过几次？</span>
        <span v-if="guess.anchor && guess.near[0].judge" class="hm-anchor sh-num">竖线：{{ guess.anchor }}</span>
      </div>
      <div class="hm-blank-opts sh-num">
        <button v-for="item in blankOptions" :key="item.count" type="button" class="hm-blank-opt"
          :class="{ 'is-best': item.count === guess.best }" :disabled="busy" @click="emit('pick', item.count)">
          <span class="hm-blank-top">
            <strong>{{ item.count + 1 }} 次</strong>
            <span v-if="item.judge" class="hm-tag" :class="'is-' + item.judge.tone">{{ item.judge.verdict }}</span>
          </span>
          <span class="hm-blank-pace">{{ item.pace }}</span>
          <PaceBar v-if="item.judge" :judge="item.judge" compact />
        </button>
      </div>
      <div class="hm-blank-foot">
        <button type="button" class="sh-btn-text" :disabled="busy" aria-haspopup="dialog" @click="emit('edit', $event.currentTarget)">其他次数</button>
        <button type="button" class="sh-btn-text" :disabled="busy" aria-haspopup="dialog" @click="emit('batch', $event.currentTarget)">打开一次核对清单 →</button>
      </div>
    </div>
    <div v-if="done" class="hm-done" role="status">
      <div class="hm-done-main">
        <span class="hm-done-badge">
          <Check :size="14" aria-hidden="true" />
          <strong v-if="undone">已撤销，恢复抽到 {{ count + 1 }} 次</strong>
          <strong v-else-if="kept">已确认抽到 {{ count + 1 }} 次（没漏）</strong>
          <strong v-else>已改成抽到 {{ count + 1 }} 次</strong>
        </span>
        <p class="hm-done-desc sh-num">
          <template v-if="kept">继续按 {{ saved.pace }} 估算，有新记录再核对。</template>
          <template v-else>
            速度 <template v-if="before.duplicates != null">{{ comparison[0].pace }} → </template><b>{{ saved.pace }}</b>
            · 升星 <template v-if="before.duplicates != null"><span>{{ date(comparison[0]) }}</span> → </template><b>{{ date(saved) }}</b>
          </template>
        </p>
      </div>
      <button v-if="!undone" type="button" class="sh-btn-ghost hm-undo-btn touch-target" :disabled="busy" @click="emit('undo')">
        <RotateCcw :size="13" aria-hidden="true" />撤销
      </button>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { Check, RotateCcw, TriangleAlert } from '@lucide/vue'
import { shortPace } from '../../data/inventory/duplicateEstimate.js'
import { estimateDate } from '../../data/inventory/heartPickup.js'
import PaceBar from './PaceBar.vue'

const props = defineProps({ before: Object, guess: Object, today: String, count: Number, busy: Boolean, done: Boolean, undone: Boolean })
const emit = defineEmits(['pick', 'undo', 'edit', 'batch'])
const comparison = computed(() => [props.guess.option(props.before.duplicates), props.guess.near.at(-1)])
const blankOptions = computed(() => [...props.guess.near].reverse())
const kept = computed(() => props.count === props.before.duplicates)
const saved = computed(() => props.guess.option(props.count))
const date = item => estimateDate(props.before, item, props.today)
const anchor = computed(() => {
  const { days, gained } = props.before.recent
  return '最近 ' + days + ' 天实际' + (gained ? ' ' + shortPace(days / gained) : '没捡到')
})
</script>

<style scoped>
.hm-slot { display: grid; grid-template-columns: minmax(0, 1fr); margin-top: 10px; }
.hm-slot > * { grid-area: 1 / 1; }
.hm-card { display: flex; flex-direction: column; gap: 9px; padding: 10px 12px; border: 1px solid color-mix(in srgb, var(--rouge) 32%, var(--line)); border-inline-start: 3px solid var(--theme-danger-text, var(--rouge)); border-radius: 10px; background: var(--surface); }
.is-ghost { visibility: hidden; pointer-events: none; }
.hm-head { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
.hm-title { display: inline-flex; align-items: center; gap: 5px; font-size: 13.5px; font-weight: 800; color: var(--ink); }
.hm-ico { color: var(--theme-danger-text, var(--rouge)); }
.hm-anchor { display: inline-flex; align-items: center; gap: 5px; color: var(--ink-60); font-size: 12px; font-weight: 600; }
.hm-tick-key { display: inline-block; width: 2px; height: 11px; border-radius: 1px; background: var(--ink); flex: none; }
.hm-compare { display: grid; grid-template-columns: minmax(0, 1fr) 18px minmax(0, 1fr); align-items: stretch; gap: 6px; }
.hm-side { display: flex; flex-direction: column; gap: 3px; min-width: 0; padding: 8px 10px; border: 1px solid var(--line); border-radius: 9px; background: var(--cream); }
.hm-side.is-suggest { border-color: var(--accent); background: color-mix(in srgb, var(--yellow) 36%, var(--surface)); }
.hm-side-top { flex-wrap: wrap; display: flex; align-items: center; justify-content: space-between; gap: 4px; }
.hm-side-k { font-size: 12px; font-weight: 700; color: var(--ink-60); white-space: nowrap; }
.hm-side.is-suggest .hm-side-k { color: var(--ink); }
.hm-side-pace { font-size: 15px; font-weight: 900; line-height: 1.25; color: var(--ink); white-space: nowrap; }
.hm-side.is-now .hm-side-pace { color: var(--theme-danger-text, var(--rouge)); }
.hm-side-eta { color: var(--ink-60); font-size: 12px; white-space: nowrap; }
.hm-side-eta b { color: var(--ink); font-weight: 800; }
.hm-arrow { display: grid; place-items: center; color: var(--ink-35); font-size: 14px; font-weight: 800; }
.hm-tag { padding: 1px 6px; border-radius: 5px; font-size: 11px; font-weight: 800; line-height: 1.3; white-space: nowrap; }
.hm-tag.is-danger { background: color-mix(in srgb, var(--rouge) 14%, var(--surface)); color: var(--theme-danger-text, var(--rouge)); }
.hm-tag.is-warn { background: color-mix(in srgb, var(--accent) 16%, var(--surface)); color: var(--theme-accent-text, var(--accent-strong)); }
.hm-tag.is-good { background: color-mix(in srgb, var(--yellow) 68%, var(--surface)); color: var(--ink); }
.hm-tag.is-muted { background: color-mix(in srgb, var(--ink) 8%, var(--surface)); color: var(--ink-60); }
.hm-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.hm-actions button, .hm-blank-foot button { position: relative; }
.hm-actions button::after, .hm-blank-foot button::after { content: ''; position: absolute; inset: -3px 0; }
.hm-btn-main { height: 32px; padding: 0 13px; font-size: 12.5px; }
.hm-btn-sub { height: 32px; padding: 0 10px; font-size: 12.5px; }
.hm-btn-other { margin-left: auto; font-size: 12px; }

/* 原位已处理确认层 */
.hm-done { contain: size; overflow: auto; display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 12px 14px; border: 1px solid var(--line); border-inline-start: 3px solid var(--tea); border-radius: 10px; background: var(--surface); }
.hm-done-main { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
.hm-done-badge { display: inline-flex; align-items: center; gap: 6px; color: var(--ink); font-size: 14px; }
.hm-done-badge svg { color: var(--theme-accent-text, var(--accent-strong)); }
.hm-done-desc { margin: 0; color: var(--ink-60); font-size: 12.5px; line-height: 1.5; }
.hm-done-desc span { white-space: nowrap; }
.hm-done-desc b { color: var(--ink); white-space: nowrap; }
.hm-undo-btn { flex: none; height: 32px; padding: 0 11px; }

/* 缺记录直选块 */
.hm-blank { display: flex; flex-direction: column; gap: 8px; padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
.hm-blank-opts { display: grid; grid-template-columns: repeat(auto-fit, minmax(96px, 1fr)); gap: 6px; }
.hm-blank-opt { position: relative; display: flex; flex-direction: column; gap: 2px; padding: 7px 8px; border: 1px solid var(--line); border-radius: 8px; background: var(--cream); color: var(--ink); text-align: left; cursor: pointer; }
.hm-blank-opt::after { content: ''; position: absolute; inset: -3px -2px; }
.hm-blank-opt.is-best { border-color: var(--accent); background: color-mix(in srgb, var(--yellow) 36%, var(--surface)); }
.hm-blank-top { width: 100%; flex-wrap: wrap; display: flex; align-items: center; justify-content: space-between; gap: 4px; font-size: 13px; }
.hm-blank-pace { font-size: 12px; color: var(--ink-60); white-space: nowrap; }
.hm-blank-foot { display: flex; align-items: center; justify-content: space-between; gap: 8px; }

@media (max-width: 767px) {
  .hm-card { padding: 10px; }
  .hm-compare { grid-template-columns: minmax(0, 1fr) 14px minmax(0, 1fr); gap: 4px; }
  .hm-side { padding: 7px 8px; }
  .hm-side-pace { font-size: 14px; }
  .hm-actions { gap: 6px; }
  .hm-btn-other { margin-left: 0; }
  .hm-done { gap: 8px; padding: 10px 12px; flex-direction: column; align-items: flex-start; justify-content: safe center; }
  .hm-blank-opts { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
</style>
