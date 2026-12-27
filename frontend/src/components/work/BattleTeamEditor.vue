<template>
  <section class="battle-team-editor" aria-label="配队编辑">
    <div ref="scroller" class="battle-table-scroll" :class="{ 'has-extended-team': extended }" :style="extended ? { '--slot-count': operators.length } : null" role="region" :aria-label="(extended ? `${operators.length} 位配队表` : '五人配队表') + (overflowing ? '，左右滑动查看' : '')" tabindex="0">
      <table class="battle-matrix battle-team-matrix">
        <caption class="sr-only">出战阵容，已选 {{ selectedCount }} / {{ operators.length }} 位。点击单元格编辑密探，空位可直接选人。</caption>
        <colgroup v-if="!isPhone && !extended" :style="{ '--battle-slot-count': operators.length, '--battle-filled-count': selectedCount }">
          <col class="battle-leading-column">
          <col v-for="(member, index) in operators" :key="index" class="battle-slot-column" :class="{ 'is-filled-slot': member.name }">
        </colgroup>
        <thead><tr><th scope="col">出战阵容</th><th v-for="(member, index) in operators" :key="index" scope="col" :class="{ selected: selectedSlot === index, 'is-empty-slot': !member.name }">
          <span class="battle-slot-number">{{ index + 1 }} 号位</span>
          <button type="button" class="battle-member-button" :aria-label="`编辑${index + 1}号位`" :aria-expanded="Boolean(detail) && slot === index" aria-haspopup="dialog" aria-controls="battle-member-detail" @click="open(index, member.name ? 'stats' : 'picker', $event)">
            <Plus v-if="!isPhone && !member.name" :size="18" class="battle-slot-plus" aria-hidden="true" />
            <span class="battle-slot-art"><img v-if="portrait(member)" :src="portrait(member)" alt=""><UserRound v-else :size="28" aria-hidden="true" /></span>
            <span><strong :title="extended ? member.name : undefined">{{ member.name || '选择密探' }}</strong><small>{{ member.name ? '编辑' : '点击选择' }}</small></span>
          </button>
        </th></tr></thead>
        <tbody>
          <tr v-for="[key, label] in BATTLE_STATS" :key="key"><th scope="row">{{ label }}</th><td v-for="(member, index) in operators" :key="index" :class="{ selected: detail && slot === index, 'is-empty-slot': !member.name }">
            <button type="button" class="battle-cell-button" :aria-label="`编辑${index + 1}号位${label}`" aria-haspopup="dialog"
              :aria-describedby="key === 'elite' && eliteOver(member) ? `battle-elite-over-${index}` : undefined" @click="open(index, 'stats', $event)">
              <span v-if="key === 'huaji'" :class="{ 'battle-cell-placeholder': !battleHuajiLabel(member.huaji) }">
                <span v-for="(part, partIndex) in huajiParts(member)" :key="partIndex" class="battle-huaji-part">{{ part }}</span>
              </span>
              <span v-else :class="{ 'battle-cell-placeholder': !member[key] }">{{ member[key] || (member.name ? '填写' : '—') }}</span>
              <Pencil v-if="member.name" :size="13" aria-hidden="true" />
            </button>
            <span v-if="key === 'elite' && eliteOver(member)" :id="`battle-elite-over-${index}`" class="battle-cell-error">超出等级上限 {{ eliteOver(member) }}</span>
          </td></tr>
          <tr><th scope="row">携带命盘</th><td v-for="(member, index) in operators" :key="index" :class="{ selected: detail === 'discs' && slot === index, 'is-empty-slot': !member.name }">
            <button type="button" class="battle-cell-button" aria-haspopup="dialog" :aria-label="`编辑${index + 1}号位携带命盘`" :aria-expanded="detail === 'discs' && slot === index" aria-controls="battle-member-detail" @click="open(index, 'discs', $event)">
              <span class="battle-disc-full" :class="{ 'battle-cell-placeholder': !member.discs }">{{ member.discs || (member.name ? '选择命盘' : '—') }}</span>
              <span class="battle-disc-short" aria-hidden="true">{{ discShort(member) || (member.name ? '选择' : '—') }}</span>
              <Pencil v-if="member.name" :size="13" aria-hidden="true" />
            </button>
            <span v-if="battleDiscError(member.discs)" class="battle-cell-error">命盘待修正</span>
          </td></tr>
          <tr v-for="kind in ['主星', '辅星']" :key="kind"><th scope="row">{{ kind }}</th><td v-for="(member, index) in operators" :key="index" :class="{ selected: detail === 'stars' && slot === index, 'is-empty-slot': !member.name }">
            <button type="button" class="battle-cell-button" aria-haspopup="dialog" :aria-label="`编辑${index + 1}号位${kind}`" :aria-expanded="detail === 'stars' && slot === index"
              :aria-describedby="starReviews[index]?.[kind] ? `battle-star-review-${index}-${kind}` : undefined" aria-controls="battle-member-detail" @click="open(index, 'stars', $event)">
              <span v-if="starLabels(member.stars, kind)" :title="battleStarSummary(member.stars, kind) || undefined">{{ starLabels(member.stars, kind) }}</span>
              <span v-else class="battle-cell-placeholder" :title="battleStarSummary(member.stars, kind) || undefined">{{ member.name ? '选择' : '—' }}</span>
              <Pencil v-if="member.name" :size="13" aria-hidden="true" />
            </button>
            <span v-if="starReviews[index]?.[kind]" :id="`battle-star-review-${index}-${kind}`" class="battle-cell-error"
              :title="starReviews[index][kind]">{{ starReviews[index].label }}</span>
          </td></tr>
          <tr v-if="operators.some(member => otherStars(member.stars))"><th scope="row">星石其他说明</th><td v-for="(member, index) in operators" :key="index" :class="{ 'is-empty-slot': !member.name }">
            <button type="button" class="battle-cell-button" aria-haspopup="dialog" :aria-label="`编辑${index + 1}号位星石说明`" @click="open(index, 'stars', $event)">
              <template v-if="otherStars(member.stars)">{{ otherStars(member.stars) }}</template><span v-else class="battle-empty-value">—</span>
            </button>
          </td></tr>
        </tbody>
      </table>
    </div>
    <p v-if="overflowing" class="battle-scroll-hint">左右滑动查看{{ extended ? `全部 ${operators.length} 位` : '五位' }}密探；点击数值编辑密探。</p>
    <div v-show="isPhone || !tabTools || extended" class="battle-round-toolbar">
      <Teleport defer :to="tabTools" :disabled="isPhone || !tabTools">
        <span v-if="!isPhone && tabTools">{{ selectedCount }}/{{ operators.length }} 已选</span>
        <button ref="addSlotButton" type="button" class="battle-add-slot" :disabled="operators.length >= BATTLE_MAX_TEAM_SLOTS" @click="addMemberSlot"><Plus :size="16" aria-hidden="true" />添加密探位</button>
        <button type="button" class="battle-preset-tool" :disabled="!selectedCount || Boolean(teamSaveError) || busy || presetsBusy" :title="teamSaveError || undefined" @click="savePreset()">存整队为方案</button>
        <button type="button" class="battle-preset-tool" aria-haspopup="dialog" :aria-expanded="presetOpen" :aria-controls="presetOpen ? 'battle-preset-library' : undefined" @click="openPresets">套用方案</button>
      </Teleport>
      <span v-if="extended">操作表只记录前 5 位</span>
    </div>
    <p v-if="!detail && !presetOpen && (teamSaveError || presetNotice)" class="battle-hint" role="status">{{ presetNotice }} {{ teamSaveError }}</p>
    <BattlePresetLibrary ref="presetPanel" v-model:open="presetOpen" :presets="presetRecords" :game="game" :catalog="catalog" :target="presetTargetLabel" :loading="presetsLoading" :error="presetError" :busy="busy || presetsBusy" :notice="presetNotice" @refresh="refreshPresets" @apply="applyPreset" @rename="renamePreset" @remove="removePreset" />
    <Teleport to="body">
      <div v-if="detail" class="agent-editor-mask" :style="viewportStyle" v-on="backdropClose">
        <section id="battle-member-detail" ref="panel" class="agent-editor is-battle" :class="{ 'is-picker': picking }"
          role="dialog" aria-modal="true" aria-labelledby="battle-member-dialog-title" tabindex="-1" @focusin="revealFocusedControl">
          <div class="battle-slot-bar">
            <div class="slot-stepper-bar" role="group" aria-label="切换槽位">
              <button type="button" class="top-icon-btn" :disabled="busy" :aria-label="`上一位：${slotLabel(slot - 1)}`" @click="step(-1)"><ChevronLeft :size="16" aria-hidden="true" /></button>
              <span class="slot-pill">{{ slot + 1 }} / {{ operators.length }} 号位</span>
              <button type="button" class="top-icon-btn" :disabled="busy" :aria-label="`下一位：${slotLabel(slot + 1)}`" @click="step(1)"><ChevronRight :size="16" aria-hidden="true" /></button>
            </div>
            <div class="topbar-actions">
              <button v-if="!picking" type="button" class="top-chip-btn" :disabled="busy" :aria-label="`更换${slot + 1}号位密探`" @click="open(slot, 'picker')">
                <Repeat2 :size="14" aria-hidden="true" />{{ isDesktop ? '更换' : '换人' }}
              </button>
              <button v-else-if="operator.name" type="button" class="top-chip-btn" :disabled="busy" @click="open(slot, returnSection)">
                <ChevronLeft :size="14" aria-hidden="true" />返回配置
              </button>
              <details v-if="!picking && !isDesktop" class="topbar-more" data-editor-popover @focusout="onMenuBlur">
                <summary class="top-icon-btn" aria-label="槽位更多操作"><Ellipsis :size="16" aria-hidden="true" /></summary>
                <div class="topbar-more-menu">
                  <button v-for="source in sources" :key="source.id" type="button" :disabled="busy" @click="importMember(source)">
                    <Download :size="14" aria-hidden="true" />带入{{ source.name }}
                  </button>
                  <button type="button" :disabled="cannotSave" @click="saveMember"><BookmarkPlus :size="14" aria-hidden="true" />存为练度方案</button>
                  <button type="button" class="danger" :disabled="busy" @click="removeSlot"><Trash2 :size="14" aria-hidden="true" />{{ removeLabel }}</button>
                </div>
              </details>
              <button v-if="picking || !isDesktop" type="button" class="top-icon-btn" aria-label="关闭密探编辑" @click="close"><X :size="18" aria-hidden="true" /></button>
            </div>
          </div>
          <div v-if="picking" class="picker-shell">
            <header class="picker-shell-head">
              <h2 id="battle-member-dialog-title" ref="heading" tabindex="-1">选择 {{ slot + 1 }} 号位密探</h2>
              <button v-if="isExtraSlot" type="button" class="link-btn danger-link" :disabled="busy" @click="removeMemberSlot">移除该位置</button>
            </header>
            <div ref="editorScroll" class="picker-shell-body page-battle-images battle-tool">
              <BattleMemberPicker :key="slot" v-model:filters="pickerFilters" :slot="slot" :agents="sortedAgents" :account-entries="accountEntries"
                :team="operators" :presets="presets" :busy="busy" @choose="choose" @pending-name="setPending" />
            </div>
          </div>
          <div v-else ref="editorScroll" class="agent-editor-scroll">
            <header class="agent-editor-hero">
              <div class="hero-portrait">
                <img v-if="portrait(operator)" :src="portrait(operator)" alt="" />
                <div v-else class="hero-portrait-fallback" aria-hidden="true"><span class="fallback-seal">自</span><b>{{ operator.name.slice(0, 1) }}</b></div>
              </div>
              <div class="hero-id">
                <p class="hero-account">{{ slot + 1 }} 号位 · {{ game }}</p>
                <div class="hero-name"><h2 id="battle-member-dialog-title" ref="heading" tabindex="-1">{{ operator.name }}</h2></div>
                <div class="agent-tags">
                  <template v-if="catalogAgent">
                    <span v-if="catalogAgent.rarity" class="agent-tag gold">{{ rarityLabels[catalogAgent.rarity] || catalogAgent.rarity + ' 星' }}</span>
                    <span v-if="profession" class="agent-tag"><img v-if="profIcon(profession)" :src="profIcon(profession)" alt="" />{{ profession }}</span>
                    <span v-if="job" class="agent-tag">{{ job }}</span>
                  </template>
                  <span v-else class="agent-tag">图鉴外自定义</span>
                </div>
              </div>
              <div class="hero-panel">
                <div class="stats">
                  <div v-for="[key, label] in panelStats" :key="key" class="stat-cell" :class="{ editing: editingStat === key }">
                    <div class="stat-head"><span class="stat-label">{{ label }}</span><span class="stat-src" :class="{ manual: statSource(key) === '手填' }">{{ statSource(key) }}</span></div>
                    <input v-if="editingStat === key" ref="statInput" :value="operator[key]" class="stat-input field-unstyled" type="text" inputmode="numeric"
                      maxlength="30" placeholder="未知可留空" :aria-label="label" @input="updateField(key, $event.target.value)"
                      @blur="editingStat = ''" @keydown.enter.prevent="$event.target.blur()" />
                    <button v-else type="button" class="stat-value" :aria-label="'编辑' + label + '，' + (operator[key] || '未知')" @click="editStat(key)">
                      <span :class="{ 'is-empty-val': !operator[key] }" :title="operator[key]">{{ formatStat(operator[key]) }}</span><Pencil :size="13" aria-hidden="true" />
                    </button>
                  </div>
                </div>
                <p v-if="operator.panelNote" class="battle-hero-note" :class="{ warn: operator.panelNote.includes('不会自动重算') }">
                  <Info :size="14" aria-hidden="true" /><span>{{ operator.panelNote }}</span>
                </p>
                <p v-if="presetSaveError || presetNotice" class="editor-review-note" role="status">{{ presetNotice }} {{ presetSaveError }}</p>
                <div v-if="isDesktop" class="hero-battle-actions">
                  <details v-if="sources.length" class="hero-import-menu" data-editor-popover @focusout="onMenuBlur">
                    <summary class="mini-chip"><Download :size="13" aria-hidden="true" />带入配置<ChevronDown :size="13" aria-hidden="true" /></summary>
                    <div class="hero-menu-list">
                      <button v-for="source in sources" :key="source.id" type="button" :disabled="busy" @click="importMember(source)">
                        <b>{{ source.name }}</b><small>{{ source.account ? '带入当前账号该密探的练度与配装' : '从练度方案库带入' }}</small>
                      </button>
                    </div>
                  </details>
                  <button type="button" class="mini-chip" :disabled="cannotSave" :title="presetSaveError || undefined" @click="saveMember"><BookmarkPlus :size="13" aria-hidden="true" />存方案</button>
                  <button type="button" class="link-btn danger-link" :disabled="busy" @click="removeSlot">{{ removeLabel }}</button>
                </div>
              </div>
            </header>
            <OperatorEditorNav :sections="sections" @jump="jumpToSection" />
            <div class="mods-wrap">
              <div :key="slot" class="mods">
                <BattleStatFields :operator="operator" :agent="catalogAgent" @change="updateField" />
                <BattleStarEditor :model-value="operator.stars" :slot="slot" :agent="starAgent" @update:model-value="updateField('stars', $event)" />
                <BattleDiscEditor :operator="operator" :operator-id="catalogAgent?.id || ''" :catalog="discTerms" @change="updateField">
                  <div v-if="operator.discLoadouts?.length" class="seg seg-combo-battle" role="group" aria-label="带入账号命盘组合">
                    <button v-for="(loadout, index) in operator.discLoadouts" :key="index" type="button"
                      :class="{ on: activeLoadout(operator) === index }" :aria-pressed="activeLoadout(operator) === index"
                      :title="loadout.discNames.join('、') || '未带命盘'" :aria-label="`带入命盘组合${index + 1}，${loadoutTitle(loadout, index)}，${loadout.discNames.join('、') || '未带命盘'}`"
                      @click="selectLoadout(index)">{{ loadoutTitle(loadout, index) }}</button>
                  </div>
                </BattleDiscEditor>
              </div>
            </div>
          </div>
          <footer class="ed-foot">
            <p class="foot-status" role="status"><span class="foot-dot" aria-hidden="true"></span>{{ cloud ? '修改即时生效，并自动同步到云端' : '修改即时生效，并自动保存到本机' }}</p>
            <button type="button" class="btn-save" @click="close">完成</button>
          </footer>
        </section>
      </div>
    </Teleport>
  </section>
</template>

<script setup>
import '@/components/operator/editor/operatorEditor.css'
import OperatorEditorNav from '@/pages/operator/OperatorEditorNav.vue'
import { profIcon } from '@/components/operator/editor/profIcon.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { BookmarkPlus, ChevronDown, ChevronLeft, ChevronRight, Download, Ellipsis, Info, Pencil, Plus, Repeat2, Trash2, UserRound, X } from '@lucide/vue'
import { resolveOperatorPortrait } from '../../utils/operatorPortrait.js'
import { compareCatalogOrder, subProfList, tokens } from '../../utils/operatorFilters.js'
import { getOperator, operatorAgents, operatorIdByName } from '../../store/operatorCatalog.js'
import { agentMatchesGame } from '../../data/inventory/agentManifest.js'
import { findBattleCatalogOperator } from '../../utils/battleAccountSnapshot.js'
import { BATTLE_MAX_TEAM_SLOTS, BATTLE_STARTER_SLOTS, BATTLE_STATS, battleOperatorId, createBattleOperator, battleDiscError, battleDiscNames, battleDiscTerms, battleHuajiLabel, battleStarStones, sameBattleOperator } from '../../utils/battleImages.js'
import { battleStarConflicts, battleStarSummary } from '../../utils/battleEditor.js'
import { dialog } from '../../utils/dialog.js'
import { useHorizontalOverflow } from '../../composables/useHorizontalOverflow.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import BattleMemberPicker from './BattleMemberPicker.vue'
import BattlePresetLibrary from './BattlePresetLibrary.vue'
import BattleDiscEditor from './BattleDiscEditor.vue'
import BattleStarEditor from './BattleStarEditor.vue'
import BattleStatFields from './BattleStatFields.vue'
import { OPERATOR_ELITE_MAX, OPERATOR_LEVEL_MAX, getMaxEliteForLevel } from '../../utils/operatorGrowthRules.js'
const props = defineProps({ operators: { type: Array, required: true }, game: { type: String, default: '如鸢' }, catalog: { type: Array, default: () => operatorAgents.value }, accountEntries: { type: Array, default: () => [] }, cloud: { type: Boolean, default: false }, tabTools: String, title: String, presetLibrary: { type: Object, required: true } })
const emit = defineEmits(['update:operators', 'pending-name'])
const { isPhone, isDesktop } = useViewportTier()
const huajiParts = member => (battleHuajiLabel(member.huaji) || (member.name ? '选择' : '—')).split(/\s*·\s*/)
const sortedAgents = computed(() => {
  const owned = new Set(props.accountEntries.map(entry => entry.id))
  return props.catalog
    .filter(agent => agentMatchesGame(agent, props.game))
    .sort((a, b) => Number(owned.has(b.id)) - Number(owned.has(a.id)) || compareCatalogOrder(a, b))
})
const slot = ref(0), selectedSlot = ref(-1), detail = ref(''), returnSection = ref('stats'), heading = ref(null), busy = ref(false), namePending = ref(false)
const defaultPickerFilters = () => ({ recruit: 'all', rarity: 'all', prof: 'all', subProf: 'all' })
const pickerFilters = ref(defaultPickerFilters())
const scroller = ref(null), addSlotButton = ref(null), overflowing = useHorizontalOverflow(scroller)
const operator = computed(() => props.operators[slot.value])
const selectedCount = computed(() => props.operators.filter(member => member.name).length)
const extended = computed(() => props.operators.length > BATTLE_STARTER_SLOTS)
const isExtraSlot = computed(() => slot.value >= BATTLE_STARTER_SLOTS)
const sections = [{ id: 'level', label: '等级修为' }, { id: 'huaji', label: '化极' }, { id: 'stars', label: '星石' }, { id: 'discs', label: '命盘' }]
const panel = ref(null), editorScroll = ref(null), dialogOpen = computed(() => Boolean(detail.value))
const picking = computed(() => detail.value === 'picker')
const { viewportStyle, revealFocusedControl } = useModalViewport(dialogOpen, editorScroll, editorScroll, {
  skipReveal: target => !target.matches('input, select, textarea'),
})
function closeMenu() {
  const menu = panel.value?.querySelector('[data-editor-popover][open]')
  if (!menu) return false
  menu.open = false
  menu.querySelector('summary').focus({ preventScroll: true })
  return true
}
function onMenuBlur(event) {
  if (event.relatedTarget && !event.currentTarget.contains(event.relatedTarget)) event.currentTarget.open = false
}
useModalFocus(dialogOpen, panel, { initialFocus: () => heading.value, onEscape: () => closeMenu() || close(), preventScroll: true })
watch(dialogOpen, (isOpen, _, onCleanup) => {
  if (!isOpen) { pickerFilters.value = defaultPickerFilters(); return }
  const previous = document.body.style.overflow
  document.body.style.overflow = 'hidden'
  onCleanup(() => { document.body.style.overflow = previous })
}, { immediate: true })
const catalogAgent = computed(() => sortedAgents.value.find(agent => agent.id === operator.value.id || agent.name === operator.value.name) || null)
const rarityLabels = { 5: '金卡', 4: '紫卡', 3: '蓝卡' }
const profession = computed(() => tokens(catalogAgent.value?.prof)[0])
const job = computed(() => catalogAgent.value && subProfList(catalogAgent.value)[0])
const panelStats = [['attack', '攻击'], ['hp', '生命']]
const editingStat = ref(''), statInput = ref([])
function statSource(key) {
  if (!operator.value[key]) return '未知'
  if (operator.value.panelNote?.startsWith('导入时')) return '账号带入'
  return operator.value.panelNote ? '待核对' : '手填'
}
const formatStat = value => !value ? '点击填写' : /^\d+$/.test(value) ? value.replace(/\B(?=(\d{3})+(?!\d))/g, ',') : value
async function editStat(key) {
  editingStat.value = key
  await nextTick()
  statInput.value[0]?.focus()
  statInput.value[0]?.select()
}
const discTerms = computed(() => catalogAgent.value?.discs || [])
function starAgentOf(member) {
  const matches = agent => member.id ? agent.id === member.id : agent.name === member.name
  const localId = member.id || operatorIdByName(member.name)
  const local = (localId && getOperator(localId)) || null, remote = sortedAgents.value.find(matches)
  if (!local && !remote) return null
  return { ...local, ...remote, prof: remote?.prof || local?.prof, subProf: remote?.subProf || remote?.sub_prof || local?.subProf }
}
const starAgent = computed(() => starAgentOf(operator.value))
const starReviews = computed(() => props.operators.map(member => {
  if (!member.name || !member.stars) return null
  const agent = starAgentOf(member)
  const issues = battleStarConflicts(member.stars, agent)
  return {
    主星: issues.filter(issue => issue.startsWith('主星')).join('；'),
    辅星: issues.filter(issue => issue.startsWith('辅星')).join('；'),
    label: agent ? '佩戴待核对' : '无法核验',
  }
}))
const savedMember = computed(() => props.accountEntries.find(entry => entry.id === operator.value.id))
const {
  records: presetRecords, loading: presetsLoading, busy: presetsBusy, error: presetError, scope: presetScope,
  saveDisabledReason: presetSaveError, refresh: refreshPresets, save: storePreset, remove: deletePreset,
} = props.presetLibrary
const presetOpen = ref(false), presetPanel = ref(null), presetNotice = ref('')
const presets = computed(() => presetError.value ? [] : presetRecords.value.filter(preset => preset.game === props.game))
const teamSaveError = computed(() => selectedCount.value > BATTLE_MAX_TEAM_SLOTS ? '每个方案最多保存 10 位密探。' : presetSaveError.value)
const memberSources = computed(() => presets.value.flatMap(preset => {
  const member = preset.members.find(candidate => sameBattleOperator(candidate, operator.value) || sameBattleOperator(operator.value, candidate))
  return member ? [{ id: preset.id, name: preset.name, member }] : []
}))
const sources = computed(() => savedMember.value
  ? [{ id: 'account', name: '账号档案', member: savedMember.value, account: true }, ...memberSources.value]
  : memberSources.value)
const cannotSave = computed(() => busy.value || presetsBusy.value || Boolean(presetSaveError.value))
const removeLabel = computed(() => isExtraSlot.value ? '移除该位置' : '清空槽位')
function saveMember() { closeMenu(); savePreset(operator.value) }
function removeSlot() { closeMenu(); return isExtraSlot.value ? removeMemberSlot() : clearMember() }
const presetTarget = computed(() => props.operators[selectedSlot.value] ? selectedSlot.value : props.operators.findIndex(member => !member.name))
const presetTargetLabel = computed(() => presetTarget.value < 0 ? '' : `${presetTarget.value + 1} 号位`)
watch([presetScope, () => props.game], () => { presetOpen.value = false; presetNotice.value = ''; selectedSlot.value = -1 }, { flush: 'sync' })
// 手机表格列宽有限，命盘用图鉴简称逐行显示；完整名称仍在桌面表格与编辑弹窗中。
const discShort = member => battleDiscTerms(member.discs, sortedAgents.value.find(agent => agent.id === member.id || agent.name === member.name)?.discs || []).map(term => term.label).join('\n')
const portrait = member => {
  const id = member.id || battleOperatorId(member.name)
  return resolveOperatorPortrait(id, props.catalog.find(agent => agent.id === id))
}
const wrapSlot = index => (index + props.operators.length) % props.operators.length
const slotLabel = index => { const position = wrapSlot(index), member = props.operators[position]; return `${position + 1}号位${member.name ? ` · ${member.name}` : ''}` }
// 组合名多为“命盘1”这类序号，与“组合 1”重复；只有作者自定义的名称才替换标题。
const loadoutTitle = (loadout, index) => (loadout.name && !/^命盘\s*\d+$/.test(loadout.name) ? loadout.name : `组合 ${index + 1}`)
// 仅当实际携带命盘与所记组合一致时才视为选中；手动增删后不再误显示为某个组合。
function activeLoadout(member) {
  const loadout = member.discLoadouts?.[member.discIndex]
  return loadout && battleDiscNames(member.discs).join('\n') === battleDiscNames(loadout.discNames.join('\n')).join('\n') ? member.discIndex : -1
}
// 表格只显示“星名+等级”（如 天府40），按槽位 1→3 排列；无法解析的同类行原样附在后面，完整描述留在 title 与编辑弹窗。
function starLabels(value, kind) {
  const stones = battleStarStones(value)
  const labels = (kind === '主星' ? stones.main : stones.support).filter(Boolean).map(stone => stone.label)
  return [...labels, ...stones.other.filter(line => line.startsWith(kind))].join('\n')
}
const otherStars = value => String(value || '').split('\n').filter(line => !/^\s*(主星|辅星)/.test(line)).join('\n')
let alive = true, opener, pickOnly = false
onBeforeUnmount(() => { alive = false })
async function open(index, section, event) {
  const member = props.operators[index]
  if (!member?.name && !(section === 'discs' && battleDiscError(member?.discs))) section = 'picker'
  const trigger = event?.currentTarget
  if ((slot.value !== index || detail.value !== section) && !await discardPendingName()) return
  if (!alive) return
  const wasOpen = Boolean(detail.value)
  if (!wasOpen) { opener = trigger; pickOnly = false }
  closeMenu()
  editingStat.value = ''
  slot.value = index; selectedSlot.value = index; detail.value = section
  if (section !== 'picker') { returnSection.value = section; pickOnly = false }
  await nextTick()
  // 首次打开由弹窗焦点管理负责；弹窗内切换分区或槽位时把焦点移回标题，方便读屏确认位置。
  if (wasOpen) heading.value?.focus({ preventScroll: true })
  if (section === 'stars' || section === 'discs') jumpToSection(section)
  else if (editorScroll.value) editorScroll.value.scrollTop = 0
  return true
}
function jumpToSection(id) {
  const target = panel.value?.querySelector('#operator-editor-' + id)
  if (!target) return
  target.focus({ preventScroll: true })
  if (!isDesktop.value || target.getBoundingClientRect().top >= editorScroll.value.getBoundingClientRect().bottom) {
    const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
    target.scrollIntoView({ block: 'start', behavior: reduced ? 'instant' : 'smooth' })
  }
}
// 操作表只选人；主动进入其它配置分区后，由 open 恢复常规编辑流程。
async function pickMember(index, trigger) {
  if (await open(index, 'picker', { currentTarget: trigger })) { opener = trigger; pickOnly = true }
}
async function addMemberSlot() {
  const index = props.operators.length
  if (index >= BATTLE_MAX_TEAM_SLOTS) return
  emit('update:operators', [...props.operators, createBattleOperator()])
  await nextTick()
  if (!alive) return
  scroller.value.scrollLeft = scroller.value.scrollWidth
  const trigger = addSlotButton.value.disabled ? scroller.value.querySelector('thead th:last-child .battle-member-button') : addSlotButton.value
  await open(index, 'picker', { currentTarget: trigger })
}
function step(offset) {
  const index = wrapSlot(slot.value + offset), member = props.operators[index]
  const section = !member.name ? 'picker' : detail.value === 'picker' ? 'stats' : detail.value
  open(index, section)
}
function setPending(value) { namePending.value = value; emit('pending-name', value) }
async function discardPendingName() {
  if (!namePending.value) return true
  return alive && await dialog.confirm({ title: '放弃未确认的名称？', message: '自定义名称还没有带入阵容，继续将丢弃这次输入。', confirmText: '放弃输入', cancelText: '继续填写' })
}
async function close() {
  if ((namePending.value && !await discardPendingName()) || !alive) return
  detail.value = ''; pickOnly = false
  // Safari 点击按钮不会聚焦它，弹窗焦点栈记录不到触发者；在其恢复之后再显式回到表格中的触发按钮。
  await nextTick()
  if (opener?.isConnected) opener.focus({ preventScroll: true })
}
const positiveInteger = value => (/^\d+$/.test(String(value ?? '').trim()) && Number(value) >= 1 ? Number(value) : null)
function eliteLimit(member) {
  const level = positiveInteger(member.level)
  return level && level <= OPERATOR_LEVEL_MAX ? getMaxEliteForLevel(level) : OPERATOR_ELITE_MAX
}
// 先填修为后降低等级时不自动改写修为，与弹窗一样只提示超限，返回该等级的修为上限。
function eliteOver(member) {
  const elite = positiveInteger(member.elite), limit = eliteLimit(member)
  return elite != null && elite > limit ? limit : 0
}
function markPanelEdited(member) {
  if (member.panelNote) member.panelNote = '本攻略已手动调整练度或配装，请核对生命与攻击；不会自动重算。'
}
function updateField(field, value) { operator.value[field] = value; markPanelEdited(operator.value) }
function replaceMember(index, member) {
  emit('update:operators', props.operators.map((previous, position) => position === index ? member : previous))
}
async function setMember(index, next) {
  const previous = props.operators[index], signature = JSON.stringify(previous), current = presetContext()
  if (previous.name && !await dialog.confirm({ title: '更换密探或配装？', message: '该槽位的练度、命盘（携带／必须／禁用）和星石将替换，已记录的槽位动作保留。不会修改账号档案。', confirmText: '替换槽位' })) return false
  if (!current() || props.operators[index] !== previous || JSON.stringify(previous) !== signature) return false
  replaceMember(index, next)
  return true
}
async function moveMember(index, from, presetMember) {
  const previous = props.operators[index], member = props.operators[from], signature = JSON.stringify([previous, member]), current = presetContext()
  const swap = index >= BATTLE_STARTER_SLOTS || from >= BATTLE_STARTER_SLOTS
  const displaced = previous.name ? `${index + 1}号位原来的 ${previous.name} 将移出阵容。` : ''
  const move = swap
    ? { title: `互换${from + 1}号位与${index + 1}号位？`, message: `${member.name} 将换到 ${index + 1} 号位，双方练度、命盘与星石一并互换。`, confirmText: '互换号位' }
    : { title: `把${member.name}移到${index + 1}号位？`, message: `${member.name} 连同练度、命盘、星石从 ${from + 1} 号位移到 ${index + 1} 号位，${from + 1} 号位将清空。${displaced}`, confirmText: `移到${index + 1}号位` }
  const message = move.message + (presetMember ? '移入后将套用方案的练度、命盘和星石。' : '') + '两个号位已记录的动作都保留在原号位。'
  if (!await dialog.confirm({ ...move, message })) return false
  if (!current() || props.operators[index] !== previous || props.operators[from] !== member || JSON.stringify([previous, member]) !== signature) return false
  const team = [...props.operators]
  team[index] = presetMember || member; team[from] = swap ? previous : createBattleOperator()
  emit('update:operators', team)
  return true
}
async function choose(name) {
  if (busy.value || !name.trim()) return
  const index = slot.value
  const found = findBattleCatalogOperator(props.catalog, name, props.game)
  const selected = found || { name: name.trim() }
  if (sameBattleOperator(props.operators[index], selected)) {
    if (found) props.operators[index].name = found.name
    setPending(false); await (pickOnly ? close() : open(index, 'stats')); return
  }
  const from = props.operators.findIndex((member, position) => position !== index && sameBattleOperator(member, selected))
  const saved = props.accountEntries.find(entry => entry.id === found?.id)
  busy.value = true
  try {
    let updated
    if (from >= 0) updated = await moveMember(index, from)
    else {
      const next = saved ? JSON.parse(JSON.stringify(saved)) : createBattleOperator(found?.name || name.trim(), found?.id || '')
      updated = await setMember(index, next)
    }
    if (updated && slot.value === index) { setPending(false); await (pickOnly ? close() : open(index, 'stats')) }
  } finally { busy.value = false }
}
async function importMember({ member, account }) {
  closeMenu()
  if (!member || busy.value) return
  const next = account ? JSON.parse(JSON.stringify(member)) : copyPresetMember(member)
  busy.value = true
  try { await setMember(slot.value, next) } finally { busy.value = false }
}

function presetContext() {
  const scope = presetScope.value, game = props.game
  return () => alive && scope === presetScope.value && game === props.game
}

function openPresets(event) {
  if (busy.value) return
  event.currentTarget.focus({ preventScroll: true })
  presetNotice.value = ''
  presetOpen.value = true
  if (!presetsBusy.value) void refreshPresets()
}

function promptPresetName(title, value, selectValue = true) {
  return dialog.prompt({ title, value, message: '方案名称必填。', inputLabel: '方案名称', requireInput: true, selectValue, maxLength: 120, confirmText: '保存' })
}

async function savePreset(member) {
  if (busy.value || presetsBusy.value || presetSaveError.value) return
  const selected = member ? [member] : props.operators.filter(item => item.name.trim())
  if (!selected.length || selected.length > BATTLE_MAX_TEAM_SLOTS) return
  const members = JSON.parse(JSON.stringify(selected)), game = props.game, current = presetContext()
  busy.value = true; presetNotice.value = ''
  try {
    let name = member
      ? await promptPresetName('存为练度方案', `${member.name} · `, false)
      : await promptPresetName('存整队为方案', props.title?.trim() || '未命名方案')
    while (name && current()) {
      if (presetSaveError.value) throw new Error(presetSaveError.value)
      const existing = presets.value.find(preset => preset.name === name)
      let overwrite = null
      if (existing) {
        const { value } = await dialog.choose({
          title: '已有同名方案', message: `“${name}”已存在。请选择覆盖原配置或保留两份。`,
          choices: [{ label: '覆盖', value: 'overwrite' }, { label: '另存为新方案', value: 'new', description: '为新方案名称添加序号' }],
        })
        if (!value || !current()) return
        if (value === 'overwrite') overwrite = existing
        else {
          const base = name
          for (let number = 2; presets.value.some(preset => preset.name === name); number++) {
            const suffix = `（${number}）`
            name = base.slice(0, 120 - suffix.length) + suffix
          }
        }
      }
      try { await storePreset({ name, game, members }, overwrite) } catch (reason) {
        if (reason?.code === 'battle_preset_name_conflict' && presets.value.some(preset => preset.name === name)) continue
        throw reason
      }
      if (current()) presetNotice.value = `已保存“${name}”。`
      return
    }
  } catch (reason) {
    if (current()) await dialog.alert({ title: '未保存练度方案', message: reason?.message || '保存失败，请重试。' })
  } finally { busy.value = false }
}

async function renamePreset(preset) {
  if (busy.value || presetsBusy.value) return
  const current = presetContext()
  busy.value = true; presetNotice.value = ''
  try {
    const name = await promptPresetName('重命名练度方案', preset.name)
    if (!current() || !name || name === preset.name) return
    await storePreset({ ...preset, name }, preset)
    if (current()) presetNotice.value = `已重命名为“${name}”。`
  } catch (reason) {
    if (current()) await dialog.alert({ title: '未重命名练度方案', message: reason?.message || '重命名失败，请重试。' })
  } finally { busy.value = false }
}

async function removePreset(preset) {
  if (busy.value || presetsBusy.value) return
  const current = presetContext()
  busy.value = true; presetNotice.value = ''
  try {
    if (!await dialog.confirm({ title: '删除练度方案？', message: `“${preset.name}”删除后无法恢复，已套用到攻略的配置会保留。`, type: 'danger', confirmText: '删除方案' }) || !current()) return
    await deletePreset(preset)
    if (current()) { presetNotice.value = `已删除“${preset.name}”。`; presetPanel.value?.focusHeading() }
  } catch (reason) {
    if (current()) await dialog.alert({ title: '未删除练度方案', message: reason?.message || '删除失败，请重试。' })
  } finally { busy.value = false }
}

const copyPresetMember = member => ({ ...JSON.parse(JSON.stringify(member)), panelNote: '' })
async function applyPreset(preset) {
  if (busy.value || presetsBusy.value || preset.game !== props.game) return
  const team = props.operators, current = presetContext()
  const members = preset.members.map(copyPresetMember)
  busy.value = true; presetNotice.value = ''
  try {
    if (members.length === 1) {
      const index = presetTarget.value
      if (index < 0) {
        await dialog.alert({ title: '请选择槽位', message: '当前配队没有空槽位。请打开要替换的密探槽位，再套用单人方案。' })
        return
      }
      const from = team.findIndex((member, position) => position !== index && (sameBattleOperator(member, members[0]) || sameBattleOperator(members[0], member)))
      const applied = from >= 0 ? await moveMember(index, from, members[0]) : await setMember(index, members[0])
      if (!applied || !current()) return
      selectedSlot.value = index
    } else {
      const signature = JSON.stringify(team)
      const padding = members.length < BATTLE_STARTER_SLOTS ? '不足 5 位时，剩余位置清空。' : ''
      if (!await dialog.confirm({ title: '套用整队方案？', message: `“${preset.name}”中的 ${members.length} 位密探及其配置将替换当前配队。${padding}已记录的动作保留在原号位。`, confirmText: '替换配队' })) return
      if (!current() || props.operators !== team || JSON.stringify(team) !== signature) return
      while (members.length < BATTLE_STARTER_SLOTS) members.push(createBattleOperator())
      emit('update:operators', members)
      selectedSlot.value = -1
    }
    presetOpen.value = false
    presetNotice.value = `已套用“${preset.name}”。`
  } finally { busy.value = false }
}
async function clearMember() {
  const index = slot.value, member = operator.value, signature = JSON.stringify(member)
  if (!await dialog.confirm({ title: `清空${index + 1}号位？`, message: '本槽位的密探、练度与配装将清空；已记录的槽位动作保留，重新选人后才能生成操作图。', type: 'danger', confirmText: '清空槽位' })) return
  if (!alive || operator.value !== member || JSON.stringify(member) !== signature) return
  replaceMember(index, createBattleOperator()); setPending(false); await close()
}
async function removeMemberSlot() {
  if (!isExtraSlot.value || busy.value) return
  const index = slot.value, team = props.operators, member = operator.value, signature = JSON.stringify(member)
  busy.value = true
  try {
    if (member.name) {
      const pending = namePending.value ? '尚未确认的名称也将丢弃。' : ''
      if (!await dialog.confirm({ title: `移除${index + 1}号位？`, message: `${member.name} 连同练度、命盘和星石将从配队移除，后面的扩展位依次前移。${pending}`, type: 'danger', confirmText: '移除该位置' })) return
    } else if (namePending.value && !await discardPendingName()) return
    if (!alive || slot.value !== index || props.operators !== team || JSON.stringify(member) !== signature) return
    setPending(false); opener = addSlotButton.value
    selectedSlot.value = -1
    emit('update:operators', team.filter((_, position) => position !== index))
    await close()
  } finally { busy.value = false }
}
async function selectLoadout(index) {
  const member = operator.value, signature = JSON.stringify(member), game = props.game
  const active = activeLoadout(member)
  if (index === active) return
  // 必须命盘只能是携带项：不在新组合里的必须要求随之取消；组合中被标为禁用的词条改为携带。
  const names = battleDiscNames(member.discLoadouts[index].discNames.join('\n'))
  const dropped = battleDiscNames(member.requiredDiscs).filter(name => !names.includes(name))
  const unforbid = battleDiscNames(member.forbiddenDiscs).filter(name => names.includes(name))
  const notes = [dropped.length && `必须要求「${dropped.join('、')}」不在该组合中，将一并取消`, unforbid.length && `「${unforbid.join('、')}」将取消禁用标记`].filter(Boolean)
  if (!await dialog.confirm({ title: '带入命盘组合？', message: `仅替换本攻略的携带命盘${notes.length ? '；' + notes.join('；') : '，其余必须／禁用要求保留'}。`, confirmText: '带入组合' })) return
  if (!alive || props.game !== game || operator.value !== member || JSON.stringify(member) !== signature) return
  member.discIndex = index; member.discs = names.join('\n')
  member.requiredDiscs = battleDiscNames(member.requiredDiscs).filter(name => names.includes(name)).join('\n')
  member.forbiddenDiscs = battleDiscNames(member.forbiddenDiscs).filter(name => !names.includes(name)).join('\n')
  markPanelEdited(member)
}
function revealDiscError() {
  const index = props.operators.findIndex(member => battleDiscError(member.discs))
  if (index >= 0) open(index, 'discs')
}
defineExpose({ revealDiscError, pickMember })
const backdropClose = useBackdropClose(close, { busy })
</script>

<style scoped src="../operator/operatorEditorHeadBase.css"></style>
