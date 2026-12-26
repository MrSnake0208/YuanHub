<template>
  <TaishanSheet
    v-slot="{ requestClose, setScrollBody }"
    labelledby="panel-sheet-title"
    :dirty="dirty"
    @close="emit('close')"
  >
    <header class="tsf-sheet-head">
      <div class="tsf-sheet-title-row">
        <button
          v-if="editingAgent && cameFromList"
          type="button"
          class="tsf-icon-btn touch-target"
          aria-label="返回密探列表"
          ref="backButton"
          @click="requestClose(closeOrBack)"
        >
          <ArrowLeft :size="18" aria-hidden="true" />
        </button>
        <div>
          <h2 id="panel-sheet-title" tabindex="-1">{{ editingAgent ? `${editingAgent.name} · ${editingAgent.needsPanel ? '补填面板' : '面板校准'}` : '面板数值校准' }}</h2>
          <p class="tsf-sheet-sub">
            <template v-if="editingAgent">
              手填只保存在本机浏览器，不改密探名册。
            </template>
            <template v-else>
              面板缺失或与游戏内数值有偏差时，可以手填后重排。手填只保存在本机浏览器，不改密探名册。
            </template>
          </p>
        </div>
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

    <!-- 单密探编辑视图 -->
    <template v-if="editingAgent">
      <div :ref="setScrollBody" class="tsf-sheet-body tsf-edit-body">
        <div class="tsf-edit-agent-bar">
          <TaishanAvatar :agent="editingAgent" :size="48" />
          <div class="tsf-edit-agent-meta">
            <div class="tsf-edit-agent-name">
              <strong>{{ editingAgent.name }}</strong>
              <span class="tsf-lv-chip">{{ levelLabel(editingAgent.level) }}</span>
              <span class="tsf-attr-tag">{{ editingAgent.prof.join('/') }}</span>
              <span class="tsf-job-text">{{ editingAgent.subProf.join('/') }}</span>
            </div>
            <p class="tsf-edit-agent-status">
              <span v-if="inLineup">已选为{{ battleName }}出战密探</span>
              <span v-else-if="currentAssignment">当前排在 {{ currentAssignment.stageName }} · {{ currentAssignment.condTitle }}</span>
              <span v-else>当前未上场（闲置）</span>
            </p>
          </div>
        </div>

        <div v-if="editingAgent.needsPanel || ['incomplete', 'quality', 'estimated'].includes(editingAgent.panelReason)" class="tsf-inline-notice">
          <Info :size="15" aria-hidden="true" />
          <div class="tsf-inline-notice-content">
            <span role="status">{{ retrying ? '正在重新计算面板…' : editingAgent.panelHint || '可手填缺少的攻击或生命。' }}</span>
            <button
              v-if="editingAgent.panelReason === 'failed'"
              type="button"
              class="tsf-text-btn"
              :disabled="retrying"
              @click="emit('retry')"
            >重试</button>
            <button
              v-else-if="editingAgent.panelReason === 'incomplete' || editingAgent.panelReason === 'estimated'"
              type="button"
              class="tsf-text-btn"
              @click="requestClose(goToOperator)"
            >{{ editingAgent.panelReason === 'estimated' ? '去密探页补录' : '去密探页补全' }}</button>
          </div>
        </div>

        <div class="tsf-stat-fields">
          <label class="tsf-stat-field">
            <span class="tsf-stat-label">
              <strong>攻击力</strong>
              <small>{{ rosterStatLabel(editingAgent, 'attack', editingAgent.autoAttack) }}</small>
            </span>
            <input
              v-model="atkInput"
              type="text"
              inputmode="numeric"
              pattern="[0-9]*"
              maxlength="6"
              placeholder="输入游戏内攻击面板"
              autocomplete="off"
              @input="atkInput = sanitizeDigits(atkInput)"
            >
          </label>

          <label class="tsf-stat-field">
            <span class="tsf-stat-label">
              <strong>生命值</strong>
              <small>{{ rosterStatLabel(editingAgent, 'hp', editingAgent.autoHp) }}</small>
            </span>
            <input
              v-model="hpInput"
              type="text"
              inputmode="numeric"
              pattern="[0-9]*"
              maxlength="6"
              placeholder="输入游戏内生命面板"
              autocomplete="off"
              @input="hpInput = sanitizeDigits(hpInput)"
            >
          </label>
        </div>

        <div class="tsf-edit-quick-row">
          <button
            type="button"
            class="tsf-switch-reserve-btn"
            :disabled="completedCharacters.has(characterIdOf(editingAgent))"
            @click="$emit('toggle-lineup', editingAgent.id)"
          >
            <Shield :size="15" aria-hidden="true" />
            <span>{{ completedCharacters.has(characterIdOf(editingAgent)) ? '已完成镇守，不能出战' : inLineup ? '移出下一场出战名单' : '下一场要出战' }}</span>
          </button>
        </div>
      </div>

      <footer class="tsf-sheet-foot">
        <button
          v-if="editingAgent.isManual"
          type="button"
          class="tsf-text-btn touch-target"
          @click="resetSingle"
        >
          <RotateCcw :size="14" aria-hidden="true" />
          恢复名册面板
        </button>
        <span v-else class="tsf-foot-hint">留空使用名册面板</span>
        <div class="tsf-sheet-actions">
          <button type="button" class="tsf-btn-ghost" @click="requestClose(closeOrBack)">{{ cameFromList ? '返回' : '取消' }}</button>
          <button type="button" class="tsf-btn-primary" @click="saveSingle">保存并重排</button>
        </div>
      </footer>
    </template>

    <!-- 密探列表视图（优先展示待补面板与已修改） -->
    <template v-else>
      <div class="tsf-sheet-toolbar">
        <label class="tsf-search">
          <Search :size="15" aria-hidden="true" />
          <input
            class="field-unstyled"
            v-model.trim="query"
            type="search"
            aria-label="搜索密探"
            placeholder="搜密探名，修改攻击或生命"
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

        <div class="tsf-filter-pills" role="group" aria-label="按面板状态筛选">
          <button
            type="button"
            class="tsf-pill touch-target"
            :aria-pressed="tab === 'all'"
            @click="tab = 'all'"
          >全部（{{ ownedBox.length }}）</button>
          <button
            type="button"
            class="tsf-pill touch-target"
            :aria-pressed="tab === 'missing'"
            @click="tab = 'missing'"
          >待补面板（{{ missingCount }}）</button>
          <button
            type="button"
            class="tsf-pill touch-target"
            :aria-pressed="tab === 'manual'"
            @click="tab = 'manual'"
          >已手改（{{ manualCount }}）</button>
        </div>
      </div>

      <div :ref="setScrollBody" class="tsf-sheet-body">
        <ul v-if="listAgents.length" class="tsf-panel-list">
          <li v-for="agent in listAgents" :key="agent.id">
            <button
              type="button"
              class="tsf-panel-row"
              :class="{ 'is-manual': agent.isManual }"
              :data-agent-id="agent.id"
              @click="openEditor(agent)"
            >
              <TaishanAvatar :agent="agent" :size="38" lazy />
              <span class="tsf-panel-main">
                <span class="tsf-panel-name">
                  <strong>{{ agent.name }}</strong>
                  <span class="tsf-pick-lv">{{ levelLabel(agent.level) }}</span>
                  <span v-if="agent.needsPanel" class="tsf-status-tag" :class="agent.panelReason === 'unsupported' ? 'is-unsupported' : 'is-unfilled'">
                    {{ panelStatusLabels[agent.panelReason] || '未填写' }}
                  </span>
                  <span v-else-if="agent.isManual" class="tsf-status-tag is-manual">已手改</span>
                  <span v-else-if="agent.panelReason === 'estimated'" class="tsf-status-tag">按未突破估算</span>
                </span>
                <span class="tsf-panel-stats">
                  <span>攻 <b v-if="agent.attack != null">{{ formatNum(agent.attack) }}</b><span v-else class="tsf-stat-unfilled">待填</span></span>
                  <span>血 <b v-if="agent.hp != null">{{ formatNum(agent.hp) }}</b><span v-else class="tsf-stat-unfilled">待填</span></span>
                </span>
              </span>
              <span class="tsf-panel-action">
                <span>{{ agent.needsPanel ? '去填' : '修改' }}</span>
                <ChevronRight :size="15" aria-hidden="true" />
              </span>
            </button>
          </li>
        </ul>
        <div v-else class="tsf-empty-inline">
          <SearchX :size="20" aria-hidden="true" />
          <p>{{ tab === 'missing' ? '没有需要补填的密探' : tab === 'manual' ? '还没有手动修改过任何密探' : '没有匹配的密探' }}</p>
        </div>
      </div>

      <footer class="tsf-sheet-foot">
        <button
          v-if="manualCount > 0"
          type="button"
          class="tsf-text-btn touch-target"
          @click="resetAll"
        >
          <RotateCcw :size="14" aria-hidden="true" />
          全部恢复名册面板
        </button>
        <span v-else class="tsf-foot-hint">点任意密探改攻击、生命</span>
        <button type="button" class="tsf-btn-primary" @click="requestClose()">完成</button>
      </footer>
    </template>
  </TaishanSheet>
</template>

<script setup>
import { computed, nextTick, onScopeDispose, ref, watch } from 'vue'
import { ArrowLeft, ChevronRight, Info, RotateCcw, Search, SearchX, Shield, X } from '@lucide/vue'
import { useRouter } from 'vue-router'
import { dialog } from '../../utils/dialog.js'
import { automaticPanelSourceLabel } from '../../utils/operatorCombatStats.js'
import { matchesOperatorSearch } from '../../utils/operatorFilters.js'
import { characterIdOf, formatNum, levelLabel } from '../../utils/taishanPlanner.js'
import TaishanAvatar from './TaishanAvatar.vue'
import TaishanSheet from './TaishanSheet.vue'

const props = defineProps({
  box: { type: Array, required: true },
  missingIds: { type: Set, required: true },
  initialAgentId: { type: String, default: null },
  lineupIds: { type: Array, required: true },
  battleName: { type: String, required: true },
  assignedMap: { type: Map, required: true },
  completedCharacters: { type: Set, default: () => new Set() },
  retrying: Boolean,
})
const emit = defineEmits(['close', 'retry', 'save', 'reset', 'reset-all', 'toggle-lineup'])
const router = useRouter()
const panelStatusLabels = {
  incomplete: '缺养成信息',
  quality: '含非橙色星石',
  unsupported: '暂不支持自动计算',
  failed: '计算失败',
}
const query = ref('')
const tab = ref(!props.initialAgentId && props.missingIds.size ? 'missing' : 'all')
const editingId = ref(props.initialAgentId)
const cameFromList = !props.initialAgentId
const atkInput = ref('')
const hpInput = ref('')
const backButton = ref(null)
let active = true
onScopeDispose(() => { active = false })

const ownedBox = computed(() => props.box)
const missingCount = computed(() => props.missingIds.size)
const manualCount = computed(() => ownedBox.value.filter(agent => agent.isManual).length)
const editingAgent = computed(() => ownedBox.value.find(agent => agent.id === editingId.value))
const inLineup = computed(() => props.lineupIds.includes(editingId.value))
const currentAssignment = computed(() => props.assignedMap.get(editingId.value))
const dirty = computed(() => !!editingAgent.value && (
  atkInput.value !== inputValue(editingAgent.value.attack) || hpInput.value !== inputValue(editingAgent.value.hp)
))
const listAgents = computed(() => ownedBox.value
  .filter(agent => (tab.value !== 'missing' || props.missingIds.has(agent.id)) &&
    (tab.value !== 'manual' || agent.isManual) && matchesOperatorSearch(agent, query.value))
  .sort((a, b) => Number(b.needsPanel) - Number(a.needsPanel) ||
    Number(b.isManual) - Number(a.isManual) || (b.level ?? 0) - (a.level ?? 0)))

const inputValue = value => value == null ? '' : String(value)
const sanitizeDigits = value => value.replace(/\D/g, '').slice(0, 6)

watch(editingAgent, (agent, previous) => {
  if (agent?.id !== previous?.id || atkInput.value === inputValue(previous?.attack)) {
    atkInput.value = inputValue(agent?.attack)
  }
  if (agent?.id !== previous?.id || hpInput.value === inputValue(previous?.hp)) {
    hpInput.value = inputValue(agent?.hp)
  }
}, { immediate: true })

function rosterStatLabel(agent, kind, value) {
  if (value == null) return agent.panelReason === 'unsupported' ? panelStatusLabels.unsupported : '未填写'
  const source = agent[kind + 'Source'] === 'calculated' ? automaticPanelSourceLabel(agent.assumedFields) : '名册面板'
  return `${source}：${formatNum(value)}`
}

function openEditor(agent) {
  editingId.value = agent.id
  nextTick(() => backButton.value?.focus())
}

function goToOperator() {
  void router.push({ name: 'operator', query: { tab: 'current', focus: editingId.value } })
}

function closeOrBack() {
  if (!cameFromList) {
    emit('close')
    return
  }
  const previousId = editingId.value
  editingId.value = null
  nextTick(() => {
    if (!active) return
    const target = document.querySelector(`.tsf-panel-row[data-agent-id="${CSS.escape(previousId)}"]`) ||
      document.getElementById('panel-sheet-title')
    target?.focus({ preventScroll: true })
  })
}

function manualValue(input, effective, saved) {
  if (input === inputValue(effective)) return saved
  return input === '' ? null : Number(input)
}

function saveSingle() {
  const agent = editingAgent.value
  emit('save', {
    id: agent.id,
    attack: manualValue(atkInput.value, agent.attack, agent.manualAttack),
    hp: manualValue(hpInput.value, agent.hp, agent.manualHp),
  })
  closeOrBack()
}

function resetSingle() {
  emit('reset', editingId.value)
  closeOrBack()
}

async function resetAll() {
  const confirmed = await dialog.confirm({
    title: '将所有密探恢复为名册面板？',
    message: '当前账号在此浏览器手填的攻击和生命数值将被清除。',
    confirmText: '全部恢复',
    cancelText: '取消',
  })
  if (confirmed && active) {
    emit('reset-all')
    tab.value = 'all'
  }
}
</script>
