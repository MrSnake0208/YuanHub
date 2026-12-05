<template>
  <TaishanSheet
    v-slot="{ requestClose, setScrollBody }"
    labelledby="reserve-sheet-title"
    :dirty="dirty"
    @close="emit('close')"
  >
    <header class="tsf-sheet-head">
      <div>
        <h2 id="reserve-sheet-title">{{ battleName }}出战</h2>
        <p class="tsf-sheet-sub">
          <template v-if="battleAllow.length">只允许{{ battleAllow.join('、') }}属性出战。 </template>
          已完成镇守的人不能出战，其他关卡会重新排。
        </p>
        <p v-if="finalPreview" class="tsf-sheet-sub">按当前面板，最终战镇守可排 {{ finalPreview.filledTotal }}/{{ finalPreview.totalSeats }} 人。</p>
      </div>
      <button
        class="tsf-icon-btn touch-target"
        type="button"
        aria-label="关闭"
        @click="requestClose()"
      >
        <X :size="18" aria-hidden="true" />
      </button>
    </header>

    <div class="tsf-sheet-toolbar">
      <label class="tsf-search">
        <Search :size="15" aria-hidden="true" />
        <input
          v-model.trim="query"
          type="search"
          aria-label="搜索密探"
          placeholder="搜密探名、属性或职业"
          autocomplete="off"
        >
        <button
          v-if="query"
          type="button"
          class="tsf-clear-btn touch-target"
          aria-label="清空搜索"
          @click="query = ''"
        >
          <X :size="14" aria-hidden="true" />
        </button>
      </label>

      <div v-if="battleAllow.length" class="tsf-filter-pills" role="group" aria-label="按属性筛选">
        <button
          type="button"
          class="tsf-pill touch-target"
          :aria-pressed="attrFilter === 'all'"
          @click="attrFilter = 'all'"
        >全部（{{ battleAllow.join('/') }}优先）</button>
        <button
          type="button"
          class="tsf-pill touch-target"
          :aria-pressed="attrFilter === 'priority'"
          @click="attrFilter = 'priority'"
        >仅看 {{ battleAllow.join('·') }}（{{ priorityCount }}）</button>
        <button
          type="button"
          class="tsf-pill touch-target"
          :aria-pressed="attrFilter === 'other'"
          @click="attrFilter = 'other'"
        >其他属性</button>
      </div>

      <div v-if="draftAgents.length" class="tsf-selected-strip" aria-label="已选出战密探">
        <span class="tsf-selected-count">已选 {{ draftAgents.length }}</span>
        <div class="tsf-selected-list">
          <button
            v-for="agent in draftAgents"
            :key="agent.id"
            type="button"
            class="tsf-selected-tag"
            :aria-label="`移出 ${agent.name}`"
            @click="toggle(agent.id)"
          >
            <TaishanAvatar :agent="agent" :size="18" />
            <span>{{ agent.name }}</span>
            <X :size="12" aria-hidden="true" />
          </button>
        </div>
        <button
          type="button"
          class="tsf-text-btn touch-target"
          @click="clearAll"
        >清空</button>
      </div>
    </div>

    <div :ref="setScrollBody" class="tsf-sheet-body">
      <template v-if="sections.length">
        <section v-for="sec in sections" :key="sec.key" class="tsf-pick-section">
          <h3 v-if="sec.title" class="tsf-pick-heading">
            <span>{{ sec.title }}</span>
            <small>{{ sec.items.length }} 位</small>
          </h3>
          <ul class="tsf-pick-grid">
            <li v-for="agent in sec.items" :key="agent.id">
              <button
                type="button"
                class="tsf-pick-card"
                :class="{ 'is-picked': draftSet.has(agent.id) }"
                :disabled="completedCharacters.has(characterIdOf(agent))"
                :aria-pressed="draftSet.has(agent.id)"
                @click="toggle(agent.id)"
              >
                <TaishanAvatar class="tsf-pick-av" :agent="agent" :size="38" lazy />
                <span class="tsf-pick-info">
                  <span class="tsf-pick-name">
                    <strong>{{ agent.name }}</strong>
                    <span class="tsf-pick-lv">{{ levelLabel(agent.level) }}</span>
                  </span>
                  <span class="tsf-pick-meta">
                    <span
                      class="tsf-attr-tag"
                      :class="{ 'is-final': isBattleAllowed(agent) }"
                    >{{ agent.prof.join('/') }}</span>
                    <span>{{ agent.subProf.join('/') }}</span>
                    <span v-if="completedCharacters.has(characterIdOf(agent))" class="tsf-in-stage">镇守已完成</span>
                    <span
                      v-else-if="!draftSet.has(agent.id) && previewPlan.assignedMap.has(agent.id)"
                      class="tsf-in-stage"
                    >{{ previewPlan.assignedMap.get(agent.id).stageName.slice(1) }}</span>
                  </span>
                </span>
                <span class="tsf-check-box" aria-hidden="true">
                  <Check v-if="draftSet.has(agent.id)" :size="13" :stroke-width="3" />
                </span>
              </button>
            </li>
          </ul>
        </section>
      </template>
      <div v-else class="tsf-empty-inline">
        <SearchX :size="20" aria-hidden="true" />
        <p>{{ query ? `没有找到符合「${query}」的密探` : '没有符合当前筛选的密探' }}</p>
      </div>
    </div>

    <footer class="tsf-sheet-foot">
      <div class="tsf-preview-impact" aria-live="polite">
        <span class="tsf-impact-badge" :class="previewGaps ? 'is-gap' : 'is-ok'">
          {{ !previewPlan.totalSeats ? '当前无需镇守' : previewGaps ? `镇守还差 ${previewGaps} 格` : '已通关关卡可排满' }}
        </span>
        <span v-if="previewPlan.totalSeats" class="tsf-impact-num">{{ previewPlan.filledTotal }} / {{ previewPlan.totalSeats }}</span>
      </div>
      <div class="tsf-sheet-actions">
        <button type="button" class="tsf-btn-ghost" @click="requestClose()">取消</button>
        <button type="button" class="tsf-btn-primary" @click="confirm">
          确定出战（{{ draftIds.length }} 人）
        </button>
      </div>
    </footer>
  </TaishanSheet>
</template>

<script setup>
import { computed, ref } from 'vue'
import { Check, Search, SearchX, X } from '@lucide/vue'
import { matchesOperatorSearch } from '../../utils/operatorFilters.js'
import { canJoinBattle, characterIdOf, levelLabel, solveGarrison } from '../../utils/taishanPlanner.js'
import { allocateStageStars, starChoices } from '../../utils/taishanStars.js'
import TaishanAvatar from './TaishanAvatar.vue'
import TaishanSheet from './TaishanSheet.vue'

const props = defineProps({
  rule: { type: Object, required: true },
  box: { type: Array, required: true },
  battleName: { type: String, required: true },
  clearedStages: { type: Number, required: true },
  actualGarrison: { type: Object, required: true },
  completed: { type: Object, default: () => ({}) },
  completedCharacters: { type: Set, default: () => new Set() },
  recordedAgent: Function,
  starData: { type: Object, default: null },
  finalPreview: { type: Object, default: null },
  pins: { type: Object, default: () => ({}) },
  lineupIds: { type: Array, required: true },
})
const emit = defineEmits(['close', 'apply'])
const query = ref('')
const attrFilter = ref('all')
const initialIds = new Set(props.lineupIds)
const draftSet = ref(new Set(props.lineupIds))
const draftIds = computed(() => [...draftSet.value])
const dirty = computed(() => draftSet.value.size !== props.lineupIds.length ||
  props.lineupIds.some(id => !draftSet.value.has(id)))
const byId = computed(() => new Map(props.box.map(agent => [agent.id, agent])))
const draftAgents = computed(() => draftIds.value.map(id => byId.value.get(id)).filter(Boolean))

const battleAllow = computed(() => props.rule.battleAllow ?? [])
const isBattleAllowed = agent => canJoinBattle(props.rule, agent)
const priorityCount = computed(() => props.box.filter(isBattleAllowed).length)
const previewPlan = computed(() => solveGarrison(props.rule, props.box, draftIds.value, {
  clearedStages: props.clearedStages, actualGarrison: props.actualGarrison, pins: props.pins, includeSuggestions: false,
  completed: props.completed, recordedAgent: props.recordedAgent,
  borrowOptions: (agent, requirement) => starChoices(props.starData, agent, requirement),
}))
const previewGaps = computed(() => previewPlan.value.missingTotal + previewPlan.value.stages.reduce((count, stage) => {
  const allocation = allocateStageStars(stage, props.starData)
  return count + stage.conditions.flatMap(condition => condition.seats)
    .filter(seat => seat.unmet && !allocation.has(seat.key)).length
}, 0))
const sections = computed(() => {
  const list = props.box
    .filter(agent => matchesOperatorSearch(agent, query.value))
    .sort((a, b) => Number(initialIds.has(b.id)) - Number(initialIds.has(a.id)) ||
      (b.level ?? 0) - (a.level ?? 0) || (b.attack ?? 0) - (a.attack ?? 0))
  if (!battleAllow.value.length) return list.length ? [{ key: 'all', title: '', items: list }] : []
  const priority = list.filter(isBattleAllowed)
  const other = list.filter(agent => !isBattleAllowed(agent))
  if (attrFilter.value !== 'all') {
    const items = attrFilter.value === 'priority' ? priority : other
    return items.length ? [{ key: attrFilter.value, title: '', items }] : []
  }
  return [
    { key: 'priority', title: `可出战 · ${battleAllow.value.join(' / ')}属性`, items: priority },
    { key: 'other', title: '其他属性（通常用于镇守）', items: other },
  ].filter(section => section.items.length)
})

function toggle(id) {
  if (draftSet.value.has(id)) draftSet.value.delete(id)
  else {
    const agent = byId.value.get(id)
    if (!agent || props.completedCharacters.has(characterIdOf(agent))) return
    const character = characterIdOf(agent)
    for (const member of draftAgents.value) {
      if (characterIdOf(member) === character) draftSet.value.delete(member.id)
    }
    draftSet.value.add(id)
  }
}

function clearAll() {
  draftSet.value.clear()
}

function confirm() {
  emit('apply', draftIds.value)
}
</script>
