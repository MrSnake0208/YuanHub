<template>
  <TaishanSheet
    v-slot="{ requestClose, setScrollBody }"
    labelledby="reserve-sheet-title"
    :dirty="dirty"
    @close="emit('close')"
  >
    <header class="tsf-sheet-head">
      <div>
        <h2 id="reserve-sheet-title">最终战保留密探</h2>
        <p class="tsf-sheet-sub">
          <template v-if="rule.finalAllow">
            {{ rule.note }}，已将 <strong>{{ rule.finalAllow.join('、') }}</strong> 属性置顶。
          </template>
          <template v-else>
            {{ rule.note }}。
          </template>
        </p>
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

      <div v-if="rule.finalAllow" class="tsf-filter-pills" role="group" aria-label="按属性筛选">
        <button
          type="button"
          class="tsf-pill touch-target"
          :aria-pressed="attrFilter === 'all'"
          @click="attrFilter = 'all'"
        >全部（{{ rule.finalAllow.join('/') }}优先）</button>
        <button
          type="button"
          class="tsf-pill touch-target"
          :aria-pressed="attrFilter === 'priority'"
          @click="attrFilter = 'priority'"
        >仅看 {{ rule.finalAllow.join('·') }}（{{ priorityCount }}）</button>
        <button
          type="button"
          class="tsf-pill touch-target"
          :aria-pressed="attrFilter === 'other'"
          @click="attrFilter = 'other'"
        >其他属性</button>
      </div>

      <div v-if="draftAgents.length" class="tsf-selected-strip" aria-label="当前已保留">
        <span class="tsf-selected-count">已留 {{ draftAgents.length }}</span>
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
                      :class="{ 'is-final': isFinalAllowed(agent) }"
                    >{{ agent.prof.join('/') }}</span>
                    <span>{{ agent.subProf.join('/') }}</span>
                    <span
                      v-if="!draftSet.has(agent.id) && previewPlan.assignedMap.has(agent.id)"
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
        <span class="tsf-impact-badge" :class="previewPlan.isFull ? 'is-ok' : 'is-gap'">
          {{ previewPlan.isFull ? '仍可排满' : `会缺 ${previewPlan.missingTotal} 席` }}
        </span>
        <span class="tsf-impact-num">{{ previewPlan.filledTotal }} / {{ previewPlan.totalSeats }}</span>
      </div>
      <div class="tsf-sheet-actions">
        <button type="button" class="tsf-btn-ghost" @click="requestClose()">取消</button>
        <button type="button" class="tsf-btn-primary" @click="confirm">
          确定保留（{{ draftIds.length }} 人）
        </button>
      </div>
    </footer>
  </TaishanSheet>
</template>

<script setup>
import { computed, ref } from 'vue'
import { Check, Search, SearchX, X } from '@lucide/vue'
import { matchesOperatorSearch } from '../../utils/operatorFilters.js'
import { canJoinFinal, levelLabel, solveGarrison } from '../../utils/taishanPlanner.js'
import TaishanAvatar from './TaishanAvatar.vue'
import TaishanSheet from './TaishanSheet.vue'

const props = defineProps({
  rule: { type: Object, required: true },
  box: { type: Array, required: true },
  reservedIds: { type: Array, required: true },
})
const emit = defineEmits(['close', 'apply'])
const query = ref('')
const attrFilter = ref('all')
const draftSet = ref(new Set(props.reservedIds))
const draftIds = computed(() => [...draftSet.value])
const dirty = computed(() => draftSet.value.size !== props.reservedIds.length ||
  props.reservedIds.some(id => !draftSet.value.has(id)))
const draftAgents = computed(() => {
  const byId = new Map(props.box.map(agent => [agent.id, agent]))
  return draftIds.value.map(id => byId.get(id)).filter(Boolean)
})

const isFinalAllowed = agent => canJoinFinal(props.rule, agent)
const priorityCount = computed(() => props.box.filter(isFinalAllowed).length)
const previewPlan = computed(() => solveGarrison(props.rule, props.box, draftIds.value, { includeSuggestions: false }))
const sections = computed(() => {
  const list = props.box
    .filter(agent => matchesOperatorSearch(agent, query.value))
    .sort((a, b) => Number(draftSet.value.has(b.id)) - Number(draftSet.value.has(a.id)) ||
      (b.level ?? 0) - (a.level ?? 0) || (b.attack ?? 0) - (a.attack ?? 0))
  if (!props.rule.finalAllow) return list.length ? [{ key: 'all', title: '', items: list }] : []
  const priority = list.filter(isFinalAllowed)
  const other = list.filter(agent => !isFinalAllowed(agent))
  if (attrFilter.value !== 'all') {
    const items = attrFilter.value === 'priority' ? priority : other
    return items.length ? [{ key: attrFilter.value, title: '', items }] : []
  }
  return [
    { key: 'priority', title: `最终战可出战 · ${props.rule.finalAllow.join(' / ')}属性`, items: priority },
    { key: 'other', title: '其他属性（通常用于镇守）', items: other },
  ].filter(section => section.items.length)
})

function toggle(id) {
  if (draftSet.value.has(id)) draftSet.value.delete(id)
  else draftSet.value.add(id)
}

function clearAll() {
  draftSet.value.clear()
}

function confirm() {
  emit('apply', draftIds.value)
}
</script>
