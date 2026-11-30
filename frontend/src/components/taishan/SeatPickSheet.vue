<template>
  <TaishanSheet v-slot="{ requestClose, setScrollBody }" labelledby="seat-pick-title" @close="emit('close')">
    <header class="tsf-sheet-head">
      <div>
        <h2 id="seat-pick-title">{{ title }}</h2>
        <p class="tsf-sheet-sub">{{ thresholds }}。选中的密探会固定镇守这个位置，其余位置自动补齐。</p>
      </div>
      <button class="tsf-icon-btn touch-target" type="button" aria-label="关闭" @click="requestClose()">
        <X :size="18" aria-hidden="true" />
      </button>
    </header>

    <div class="tsf-seat-current">
      <template v-if="seat.agent">
        <TaishanAvatar class="tsf-seat-current-av" :agent="seat.agent" :size="44" />
        <div class="tsf-seat-current-info">
          <span class="tsf-seat-current-name">
            <strong>{{ seat.agent.name }}</strong>
            <span class="tsf-seat-state" :class="{ 'is-pinned': seat.pinned, 'is-unmet': seat.unmet }">
              {{ seat.unmet ? '已指定 · 未达标' : seat.pinned ? '已指定' : '自动排' }}
            </span>
          </span>
          <small>{{ seat.primaryStat }}</small>
        </div>
        <div class="tsf-seat-current-actions">
          <button v-if="seat.pinned" type="button" class="tsf-mini-btn touch-target" @click="emit('auto')">交给自动排</button>
          <button type="button" class="tsf-mini-btn touch-target" @click="emit('edit-panel')">面板校准</button>
        </div>
      </template>
      <template v-else>
        <div class="tsf-seat-current-info">
          <span class="tsf-seat-current-name"><strong>空缺</strong></span>
          <small v-if="seat.suggestion?.kind === 'missing-panel'">补面板</small>
          <small v-else-if="seat.suggestion?.agent">推 {{ seat.suggestion.agent.name }}</small>
          <small v-else>暂无候选</small>
        </div>
        <button v-if="seat.suggestion" type="button" class="tsf-mini-btn touch-target" @click="emit('show-suggestion')">
          {{ seat.suggestion.kind === 'missing-panel' ? '填数值' : '查看建议' }}
        </button>
      </template>
    </div>

    <div class="tsf-sheet-toolbar">
      <label class="tsf-search">
        <Search :size="15" aria-hidden="true" />
        <input v-model.trim="query" type="search" aria-label="搜索密探" placeholder="搜密探名" autocomplete="off">
      </label>
    </div>

    <div :ref="setScrollBody" class="tsf-sheet-body tsf-seat-pick-body">
      <section v-for="section in sections" :key="section.title" class="tsf-pick-section">
        <h3 class="tsf-pick-heading"><span>{{ section.title }}</span><small>{{ section.items.length }} 位</small></h3>
        <ul class="tsf-pick-grid">
          <li v-for="candidate in section.items" :key="candidate.agent.id">
            <button
              type="button"
              class="tsf-pick-card"
              :class="{ 'is-picked': candidate.here }"
              :aria-current="candidate.here || undefined"
              :aria-disabled="candidate.here || undefined"
              @click="!candidate.here && emit('pick', candidate.agent)"
            >
              <TaishanAvatar class="tsf-pick-av" :agent="candidate.agent" :size="38" lazy />
              <span class="tsf-pick-info">
                <span class="tsf-pick-name">
                  <strong>{{ candidate.agent.name }}</strong>
                  <span class="tsf-pick-lv">{{ candidate.stat }}</span>
                </span>
                <span class="tsf-pick-meta">
                  <span v-if="candidate.agent.prof.length" class="tsf-attr-tag" :class="{ 'is-final': candidate.final }">
                    {{ candidate.agent.prof.join('/') }}
                  </span>
                  <span v-if="candidate.deficits.length" class="tsf-pick-unmet">{{ deficitText(candidate.deficits) }}</span>
                  <span
                    v-if="candidate.where"
                    class="tsf-pick-where"
                    :class="{ 'is-here': candidate.here, 'is-pinned': candidate.pinned }"
                  >{{ candidate.where }}</span>
                </span>
              </span>
            </button>
          </li>
        </ul>
      </section>
      <div v-if="!sections.length" class="tsf-empty-inline">
        <SearchX :size="20" aria-hidden="true" />
        <p>{{ query ? `没有找到符合「${query}」的密探` : '暂无可指定的密探' }}</p>
      </div>
      <p class="tsf-pick-foot">本场出战名单里的密探不会出现在这里。选择已在别处镇守的密探后，原位置会重新排布。</p>
    </div>
  </TaishanSheet>
</template>

<script setup>
import { computed, ref } from 'vue'
import { Search, SearchX, X } from '@lucide/vue'
import { matchesOperatorSearch } from '../../utils/operatorFilters.js'
import { formatNum } from '../../utils/taishanPlanner.js'
import TaishanAvatar from './TaishanAvatar.vue'
import TaishanSheet from './TaishanSheet.vue'

const props = defineProps({
  seat: { type: Object, required: true },
  title: { type: String, required: true },
  candidates: { type: Array, required: true },
})
const emit = defineEmits(['close', 'pick', 'auto', 'edit-panel', 'show-suggestion'])
const query = ref('')
const thresholds = computed(() => {
  const { level, attack, hp } = props.seat.requirement
  return [level && `等级≥${level}`, attack && `攻击≥${formatNum(attack)}`, hp && `生命≥${formatNum(hp)}`]
    .filter(Boolean).join(' · ') || '无等级和数值门槛'
})
const sections = computed(() => {
  const candidates = props.candidates.filter(({ agent }) => matchesOperatorSearch(agent, query.value))
  return [
    { title: '满足条件', items: candidates.filter(candidate => !candidate.deficits.length) },
    { title: '未达标（仍可指定）', items: candidates.filter(candidate => candidate.deficits.length) },
  ].filter(section => section.items.length)
})

function deficitText(deficits) {
  return [...new Set(deficits.map(({ field, current, target }) => {
    if (current == null) return field === 'level' ? '等级待补录' : '面板读不到'
    const gap = formatNum(target - current)
    if (field === 'level') return `差 ${gap} 级`
    return `${field === 'attack' ? '攻' : '血'}差 ${gap}`
  }))].join(' · ')
}
</script>
