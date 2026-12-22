<template>
  <div class="battle-panel-page" :inert="pickerOpen">
    <main id="main-content">
      <CompactToolHeader title="入战面板计算器" mobile-context>
        <template #description>代号鸢港服 · 普通关卡 · 第一回合首次操作前</template>
        <template #account><DataAccountContextBar compact :accounts="accounts" :account-id="account?.id || ''" :game="account?.game || ''" :is-logged-in="Boolean(userId)" :loading="accountsLoading" :error="accountError" :before-switch="leaveDraft" /></template>
        <template #help>从 1 号队长开始依次上阵，撤下密探后，后面的队员自动前移。点选站位可调整养成并查看试算数值。选择已招募密探会带入图鉴养成和已装备星石，可切换图鉴命盘。这里的修改只用于试算，不写回图鉴。点击方案名可管理配队；选择代号鸢账号后，配队会自动保存到云端，换设备登录同一账号可继续。</template>
      </CompactToolHeader>
      <div class="wrap bp-panel">
        <section class="bp-panel-bar" aria-label="配队方案与战场条件">
          <div ref="planAnchor" class="bp-panel-plan" @keydown.esc.stop="closePlan(true)">
            <button ref="planButton" type="button" class="bp-panel-plan-btn" :aria-expanded="planOpen"
              :aria-controls="planOpen ? 'bp-plan-pop' : undefined" @click="planOpen = !planOpen">
              <span class="bp-panel-plan-kicker">{{ cloud ? '云端方案' : '本机方案' }}</span>
              <strong>{{ savedDraft.title.trim() || '未命名配队' }}</strong>
              <ChevronDown :size="16" aria-hidden="true" />
            </button>
            <p class="bp-panel-meta" role="status">
              <template v-if="syncing"><LoaderCircle :size="12" class="bp-panel-spin" aria-hidden="true" />正在同步…</template>
              <template v-else-if="cloud">
                <Cloud :size="12" aria-hidden="true" />{{ cloudLoading ? '正在读取云端草稿…' : draftStatus || '修改后自动保存' }}
              </template>
              <template v-else>本机草稿 · {{ draftStatus || '登录并选择代号鸢账号后同步到云端' }}</template>
              <template v-if="accountLoaded && !sourceError"> · 图鉴 {{ accountEntries.length }} 名可带入</template>
            </p>
            <div v-if="planOpen" id="bp-plan-pop" class="bp-panel-plan-pop" role="region" aria-label="切换与管理方案">
              <label class="bp-panel-rename">方案名称<input v-model="savedDraft.title" maxlength="120" placeholder="给这套配队起个名字" :disabled="draftBusy || blocked" /></label>
              <div v-if="cloud" class="bp-panel-plan-list" role="group" aria-label="云端方案">
                <button v-for="item in draftList" :key="item.id" type="button" :aria-current="item.id === currentDraftId ? 'true' : undefined"
                  :disabled="draftBusy || blocked" @click="switchPlan(item.id)">
                  <span>{{ item.title.trim() || '未命名配队' }}</span><Check v-if="item.id === currentDraftId" :size="15" aria-hidden="true" />
                </button>
              </div>
              <div class="bp-panel-plan-actions">
                <button v-if="cloud" type="button" :disabled="draftBusy || blocked || draftsFull" @click="createDraft()"><FilePlus2 :size="14" aria-hidden="true" />新建</button>
                <button v-if="cloud" type="button" :disabled="draftBusy || blocked || draftsFull" @click="copyDraft"><Copy :size="14" aria-hidden="true" />复制</button>
                <button type="button" :disabled="draftBusy || blocked || (cloud && draftsFull)" @click="draftFile?.click()"><Upload :size="14" aria-hidden="true" />导入</button>
                <button type="button" @click="exportDraft"><Download :size="14" aria-hidden="true" />导出</button>
                <button v-if="cloud" type="button" class="is-danger" :disabled="draftBusy || blocked || !currentDraftId" @click="deleteDraft"><Trash2 :size="14" aria-hidden="true" />删除</button>
              </div>
              <p v-if="cloud || account?.game === '代号鸢'" class="bp-panel-hint bp-panel-plan-footer">
                <span v-if="cloud || (accountLoaded && !sourceError)">
                  <template v-if="cloud">{{ draftList.length }} / {{ draftLimit }} 套 · 仅本人可见{{ draftsFull ? ' · 已达上限' : '' }}</template>
                  <template v-if="account?.game === '代号鸢' && accountLoaded && !sourceError">{{ cloud ? ' · ' : '' }}图鉴 {{ accountEntries.length }} 名</template>
                </span>
                <button v-if="account?.game === '代号鸢'" type="button" class="bp-panel-link" :disabled="sourcePending" @click="readAccount">重新读取图鉴</button>
              </p>
            </div>
            <input ref="draftFile" type="file" accept=".json,application/json" hidden @change="importDraft" />
          </div>
          <fieldset v-if="catalog && !unsupportedDraft" class="bp-panel-conditions bp-panel-fieldset" :disabled="draftBusy || blocked" aria-label="战场条件">
            <div class="bp-panel-stepper">
              <span>敌方</span>
              <button type="button" aria-label="减少敌方人数" :disabled="enemyCount <= 1" @click="enemies = enemyCount - 1"><Minus :size="14" aria-hidden="true" /></button>
              <output aria-label="敌方人数">{{ enemyCount }}</output>
              <button type="button" aria-label="增加敌方人数" :disabled="enemyCount >= previewOptions.enemy_max" @click="enemies = enemyCount + 1"><Plus :size="14" aria-hidden="true" /></button>
            </div>
            <div v-if="showStarChoice" class="bp-panel-seg" role="group" aria-label="查看观星预测">
              <span>观星</span>
              <button v-for="(name, color) in colors" :key="color" type="button" :class="'is-' + color"
                :aria-label="name + '星预测'" :aria-pressed="viewColor === color" @click="starColor = color">{{ name }}</button>
            </div>
            <div v-if="counterOperator" class="bp-panel-stepper">
              <span>{{ counterOperator.counter_label }}</span>
              <button type="button" :aria-label="'减少' + counterOperator.counter_label + '层数'" :disabled="hanCount <= 0" @click="hanLayers = hanCount - 1"><Minus :size="14" aria-hidden="true" /></button>
              <output :aria-label="counterOperator.counter_label + '层数'">{{ hanCount }}</output>
              <button type="button" :aria-label="'增加' + counterOperator.counter_label + '层数'" :disabled="hanCount >= previewOptions.counter_max" @click="hanLayers = hanCount + 1"><Plus :size="14" aria-hidden="true" /></button>
            </div>
          </fieldset>
        </section>

        <div class="bp-panel-notices">
          <p v-if="accountsLoading" class="bp-panel-notice" role="status">正在读取游戏账号…</p>
          <p v-else-if="accountError" class="bp-panel-notice" role="alert"><CircleAlert :size="15" aria-hidden="true" />{{ accountError }} <button type="button" class="bp-panel-link" @click="loadAccounts">重试读取账号</button></p>
          <p v-else-if="account && account.game !== '代号鸢'" class="bp-panel-notice" role="status"><Info :size="15" aria-hidden="true" />当前为如鸢账号。此计算器使用代号鸢港服规则，请切换代号鸢账号带入图鉴数据。</p>
          <p v-else-if="accountLoading" class="bp-panel-notice" role="status">正在读取我的密探与已装备星石…</p>
          <p v-else-if="sourceError" class="bp-panel-notice" role="alert"><CircleAlert :size="15" aria-hidden="true" />{{ sourceError }} <button type="button" class="bp-panel-link" @click="readAccount">重试读取图鉴</button></p>
          <p v-if="accountCatalogError" class="bp-panel-notice" role="alert"><CircleAlert :size="15" aria-hidden="true" />{{ accountCatalogError }} <button type="button" class="bp-panel-link" @click="loadAccountCatalog">重试图鉴目录</button></p>
          <p v-if="saveError" class="bp-panel-notice" role="alert"><CircleAlert :size="15" aria-hidden="true" />{{ saveError }}</p>
          <p v-if="draftFileError" class="bp-panel-notice" role="alert"><CircleAlert :size="15" aria-hidden="true" />{{ draftFileError }}</p>
          <p v-if="importError" class="bp-panel-notice" role="alert"><CircleAlert :size="15" aria-hidden="true" />{{ importError }}</p>
          <div v-if="blocked" class="bp-panel-notice">
            <button type="button" class="bp-panel-btn" @click="exportStoredDraft">备份原存档</button>
            <button type="button" class="bp-panel-btn" @click="overwriteStoredDraft">确认覆盖本机缓存</button>
          </div>
          <div v-if="cloudError" class="bp-panel-notice" :class="{ 'bp-panel-alert': conflict }" role="alert">
            <p><CircleAlert :size="15" aria-hidden="true" />{{ cloudError }}</p>
            <div v-if="conflict">
              <button type="button" class="bp-panel-btn" :disabled="cloudMutating" @click="resolveConflict(true)">{{ missingCloudDraft ? '另存为云端草稿' : '保留本机修改' }}</button>
              <button type="button" class="bp-panel-btn" :disabled="cloudMutating" @click="useCloudDraft">{{ missingCloudDraft ? '放弃本机副本' : '使用云端版本' }}</button>
            </div>
            <button v-else type="button" class="bp-panel-link" :disabled="cloudLoading || syncing" @click="retryCloud">重试同步</button>
          </div>
          <p v-if="unsupportedDraft" class="bp-panel-notice" role="alert"><CircleAlert :size="15" aria-hidden="true" />这份草稿包含当前规则不支持的密探，原内容已保留。请导出备份或切换其他草稿。</p>
          <p v-else-if="loading" class="bp-panel-notice" role="status">正在读取入战规则…</p>
          <p v-else-if="catalogError" class="bp-panel-notice" role="alert"><CircleAlert :size="15" aria-hidden="true" />{{ catalogError }} <button type="button" class="bp-panel-link" @click="loadCatalog">重新读取</button></p>
          <p v-else-if="invalid" class="bp-panel-notice" role="status"><CircleAlert :size="15" aria-hidden="true" />{{ invalid.message }} <button type="button" class="bp-panel-link" :disabled="draftBusy || blocked" @click="goToInvalid">去填写</button></p>
          <p v-else-if="preview.status === 'failed'" class="bp-panel-notice" role="alert"><CircleAlert :size="15" aria-hidden="true" />{{ preview.error?.message || '试算失败' }} <button type="button" class="bp-panel-link" :disabled="draftBusy || blocked" @click="controller.retry()">重试</button></p>
          <p v-else-if="preview.status === 'loading'" class="sr-only" role="status">正在计算当前配队…</p>
        </div>

        <fieldset v-if="catalog && !loading && !unsupportedDraft" class="bp-panel-fieldset" :disabled="draftBusy || blocked" aria-label="当前配队草稿">
          <nav class="bp-panel-rail" aria-label="切换站位">
            <button v-for="(id, i) in editableSlots" :key="i" type="button" :aria-pressed="id ? active === i : undefined"
              :class="{ 'is-empty': !id, 'is-active': active === i }" :data-bp-slot="i"
              :aria-label="(i + 1) + ' 号位 · ' + (id ? byId.get(id).name : i === 0 ? '选队长' : '加队员')"
              :aria-describedby="id && !calculating ? 'bp-rail-stats-' + i : undefined"
              :aria-haspopup="id ? undefined : 'dialog'" @click="id ? active = i : openPicker(i, $event)">
              <span class="bp-panel-rail-face">
                <img v-if="id && portrait(id)" :src="portrait(id)" alt="" />
                <span v-else-if="id" aria-hidden="true">{{ byId.get(id).name.slice(0, 1) }}</span>
                <Plus v-else :size="20" aria-hidden="true" />
              </span>
              <strong>{{ id ? byId.get(id).name : i === 0 ? '选队长' : '加队员' }}</strong>
              <small v-if="id && resultRows.get(id)" :id="'bp-rail-stats-' + i">
                <span class="sr-only">生命 </span>{{ fmt(resultRows.get(id).current_hp) }}<br /><span class="sr-only">攻击 </span>{{ fmt(resultRows.get(id).attack) }}
              </small>
              <span v-else-if="id && calculating" class="bp-panel-rail-loading" aria-hidden="true"><span class="skeleton-fill"></span><span class="skeleton-fill"></span></span>
              <small v-else-if="id" :id="'bp-rail-stats-' + i">{{ issues.has(id) ? '补全后试算' : '—' }}</small>
            </button>
            <span v-for="n in 5 - editableSlots.length" :key="'empty-' + n" class="bp-panel-rail-ghost" aria-hidden="true"><span class="bp-panel-rail-face"></span><small>{{ editableSlots.length + n }}</small></span>
          </nav>

          <div class="bp-workbench">
            <section class="bp-workbench-team" aria-labelledby="bp-team-title">
              <div class="bp-workbench-team-head"><h2 id="bp-team-title">出战阵容</h2><small>首回合 · 首次操作前 · {{ slots.length }} / 5</small></div>
              <BattlePanelTeamRow v-for="(id, i) in slots" :key="id" :operator="byId.get(id)" :member="drafts[id]" :result="resultRows.get(id)"
                :pos="i + 1" :portrait="portrait(id)" :active="active === i" :calculating="calculating" :missing="issues.get(id)?.field"
                :energy="resultRows.has(id) ? energyLabel(resultRows.get(id)) : ''" @select="active = i" />
              <button v-if="slots.length < 5" type="button" class="bp-workbench-add" :class="{ 'is-active': !member }" aria-haspopup="dialog" @click="openPicker(slots.length, $event)">
                <Plus :size="18" aria-hidden="true" /><strong>{{ slots.length ? '加入 ' + (slots.length + 1) + ' 号位' : '选择 1 号位队长' }}</strong>
                <small>{{ slots.length ? '已招募密探会带入图鉴养成与星石' : '队长技生效，之后依次上阵' }}</small>
              </button>
              <div v-if="branch && (branch.shared_shield !== 0 || branch.notes.length)" class="bp-panel-summary" aria-label="全队">
                <p v-if="branch.shared_shield !== 0"><Shield :size="15" aria-hidden="true" />全队共享护盾 <strong>{{ fmt(branch.shared_shield) }}</strong></p>
                <details v-if="branch.notes.length">
                  <summary><Info :size="15" aria-hidden="true" />试算提示</summary>
                  <p class="bp-panel-hint">数值为当前条件下的预测。</p>
                  <ul><li v-for="note in branch.notes" :key="note">{{ note }}</li></ul>
                </details>
              </div>
            </section>

            <aside ref="editor" class="bp-workbench-editor" aria-label="编辑当前站位">
              <BattlePanelMember v-if="member" :key="member.id" :operator="byId.get(member.id)" :member="member" :catalog="catalog"
                :pos="active + 1" :team-size="slots.length" :portrait="portrait(member.id)" :result="resultRows.get(member.id)"
                :calculating="calculating" :missing="issues.get(member.id)?.field" :energy="resultRows.has(member.id) ? energyLabel(resultRows.get(member.id)) : ''"
                :saved-member="savedMember" :member-import="memberImport" :saved-disc-index="savedDiscIndex" :source-pending="sourcePending"
                @pick="openPicker(active, $event)" @swap="swap" @remove="choose(0)" @reimport="importMember(member.id)" @use-discs="useSavedDiscs"
                @accept-discs="memberImport.missing = []; memberImport.discIndex = null" />
              <button v-else type="button" class="bp-panel-empty" :data-bp-slot="active" aria-haspopup="dialog" @click="openPicker(active, $event)">
                <span class="bp-panel-empty-plus"><Plus :size="26" aria-hidden="true" /></span>
                <strong>{{ active === 0 ? '选择队长' : '加入 ' + (active + 1) + ' 号位' }}</strong>
                <small>{{ active === 0 ? '1 号位是队长，队长技生效' : '可从已招募密探带入养成' }}</small>
              </button>
            </aside>
          </div>

          <footer class="bp-panel-foot">
            <details><summary>从文件导入试算队伍</summary>
              <label>队伍文件（JSON）<input type="file" accept=".json,application/json" @change="readBook" /></label>
              <template v-if="cases.length">
                <label>配队<select v-model.number="caseIndex"><option v-for="(entry, i) in cases" :key="i" :value="i">{{ entry.title }}</option></select></label>
                <button type="button" class="bp-panel-btn" :disabled="cloud && draftsFull" @click="applyCase">{{ cloud ? '另存为云端草稿' : '载入这队' }}</button>
                <p>{{ cases[caseIndex].note }}</p>
              </template>
            </details>
          </footer>
        </fieldset>
      </div>
    </main>
    <Teleport to="body">
      <div v-if="pickerOpen" class="bp-panel-overlay" :style="pickerViewportStyle" v-on="pickerBackdrop">
        <section ref="pickerPanel" class="bp-panel-sheet" :class="{ 'is-short': pickerShortViewport }" role="dialog" aria-modal="true"
          aria-labelledby="bp-picker-title" tabindex="-1" @focusin="revealPickerFocus">
          <header>
            <h2 id="bp-picker-title" ref="pickerHeading" tabindex="-1">{{ pickerOperator ? '更换 ' + (pickerSlot + 1) + ' 号位（当前：' + pickerOperator.name + '）' : '为 ' + (pickerSlot + 1) + ' 号位选择密探' }}</h2>
            <button type="button" class="bp-panel-icon-btn" aria-label="关闭" @click="closePicker"><X :size="18" aria-hidden="true" /></button>
          </header>
          <BattleMemberPicker v-model:filters="pickerFilters" class="bp-picker" catalog-only :slot="pickerSlot" :agents="pickerAgents"
            :team="pickerTeam" :account-entries="accountEntries" :busy="sourcePending || draftBusy || blocked" @choose="chooseName" />
        </section>
      </div>
    </Teleport>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Check, ChevronDown, CircleAlert, Cloud, Copy, Download, FilePlus2, Info, LoaderCircle, Minus, Plus, Shield, Trash2, Upload, X } from '@lucide/vue'
import CompactToolHeader from '../../components/CompactToolHeader.vue'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import BattleMemberPicker from '../../components/work/BattleMemberPicker.vue'
import BattlePanelMember from './BattlePanelMember.vue'
import BattlePanelTeamRow from './BattlePanelTeamRow.vue'
import { formatBattlePanelNumber as fmt } from './BattlePanelResultDetails.vue'
import { getBattlePanelCatalog, previewBattlePanel } from '../../api/operator.js'
import { createOperatorPanelRequest } from '../../utils/operatorPanelRequest.js'
import { getOperator, operatorIdByName } from '../../store/operatorCatalog.js'
import { resolveOperatorPortrait } from '../../utils/operatorPortrait.js'
import { compareCatalogOrder } from '../../utils/operatorFilters.js'
import { useBattleAccountSource } from '../../composables/useBattleAccountSource.js'
import { battlePanelAccountEntries, battlePanelStarWearReason } from '../../utils/battlePanelAccount.js'
import { useBattleDraft } from '../../composables/useBattleDraft.js'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useModalViewport } from '../../composables/useModalViewport.js'
import { battlePanelDraftModel, createBattlePanelDraft } from '../../utils/battlePanelDraft.js'
import { activeAccount } from '../../store/activeAccount.js'
import { dialog } from '../../utils/dialog.js'
import { downloadBlob } from '../../utils/downloadFile.js'

const catalog = ref(null), catalogError = ref(''), loading = ref(true)
const previewOptions = computed(() => catalog.value?.preview_options)
const { userId, account, accounts, accountsLoading, accountError, loadAccounts, catalog: accountCatalog,
  catalogError: accountCatalogError, loadCatalog: loadAccountCatalog, snapshot,
  loading: accountLoading, loaded: accountLoaded, error: accountReadError, readAccount } = useBattleAccountSource({ includePanels: false })
const sourceAccountId = computed(() => userId.value ? activeAccount.id : '')
const accountGame = computed(() => account.value?.game || '')
const { draft: savedDraft, key: draftKey, dirty, status: draftStatus, saveError, blocked, replace, overwrite,
  cloud, drafts: draftList, draftLimit, currentId: currentDraftId, cloudLoading, cloudError, cloudUnavailable,
  conflict, missingCloudDraft, syncing, cloudMutating, flush, switchTo: switchDraft, create: createDraft, remove, resolveConflict, retryCloud } = useBattleDraft(userId, sourceAccountId, accountGame, {
  ...battlePanelDraftModel,
  create: () => createBattlePanelDraft(previewOptions.value?.counter_default),
})
const field = name => computed({ get: () => savedDraft.value.workspace[name], set: value => { savedDraft.value.workspace[name] = value } })
const slots = field('slots'), drafts = field('drafts'), imported = field('imported'), active = field('active')
const planOpen = ref(false), planAnchor = ref(null), planButton = ref(null)
const pickerSlot = ref(null), pickerPanel = ref(null), pickerHeading = ref(null), editor = ref(null)
const pickerOpen = computed(() => pickerSlot.value !== null)
const pickerBackdrop = useBackdropClose(closePicker)
const { viewportStyle: pickerViewportStyle, shortViewport: pickerShortViewport, revealFocusedControl: revealPickerFocus } =
  useModalViewport(pickerOpen, pickerPanel, pickerPanel)
useBodyScrollLock(pickerOpen)
watch(pickerOpen, (open, _, onCleanup) => {
  if (!open) return
  const navigation = document.querySelectorAll('#app > :is(.island, .mobile-shell):not([inert])')
  navigation.forEach(el => { el.inert = true })
  onCleanup(() => navigation.forEach(el => { el.inert = false }))
})
useModalFocus(pickerOpen, pickerPanel, {
  initialFocus: () => pickerHeading.value,
  onEscape: closePicker,
  preventScroll: true,
  preventRestoreScroll: true,
})
const draftFile = ref(null), draftFileError = ref('')
let alive = true
const draftBusy = computed(() => accountsLoading.value || cloudLoading.value || cloudUnavailable.value || cloudMutating.value)
const draftsFull = computed(() => draftList.value.length >= draftLimit.value)
const accountData = computed(() => {
  if (!snapshot.value || !catalog.value) return { entries: [], error: '' }
  try { return { entries: battlePanelAccountEntries({ ...snapshot.value, catalog: accountCatalog.value }, catalog.value), error: '' } }
  catch (error) { return { entries: [], error: error.message } }
})
const accountEntries = computed(() => accountData.value.entries)
const sourceError = computed(() => accountReadError.value || accountData.value.error)
const sourcePending = computed(() => accountsLoading.value || accountLoading.value)
const pickerFilters = ref({ recruit: 'all', rarity: 'all', prof: 'all', subProf: 'all' })
const editableSlots = computed(() => slots.value.length < 5 ? [...slots.value, null] : slots.value)
const enemies = field('enemies'), starColor = field('starColor'), hanLayers = field('hanLayers')
const enemyCount = computed(() => Math.min(previewOptions.value?.enemy_max ?? 1, Math.max(1, Math.trunc(Number(enemies.value)) || 1)))
const hanCount = computed(() => Math.min(previewOptions.value?.counter_max ?? 0, Math.max(0, Math.trunc(Number(hanLayers.value)) || 0)))
const viewColor = computed(() => starColor.value === 'all' ? 'blue' : starColor.value)
const preview = ref({ status: 'idle' }), cases = ref([]), caseIndex = ref(0), importError = ref('')
const colors = { blue: '蓝', purple: '紫', orange: '橙' }
const byId = computed(() => new Map(catalog.value?.operators.map(op => [op.id, op])))
const starsById = computed(() => new Map(catalog.value?.stones.map(stone => [stone.id, stone])))
const showStarChoice = computed(() => slots.value.some(id => byId.value.get(id)?.stargazing))
const counterOperator = computed(() => slots.value.map(id => byId.value.get(id))
  .find(op => op?.counter_min_stage != null && drafts.value[op.id]?.star >= op.counter_min_stage))
const pickerOperator = computed(() => byId.value.get(slots.value[pickerSlot.value]))
const unsupportedDraft = computed(() => catalog.value && slots.value.some(id => !byId.value.has(id)))
const pickerAgents = computed(() => (catalog.value?.operators || []).map(op => {
  const entry = accountCatalog.value.find(agent => agent.name === op.name || agent.alias === op.name) || getOperator(operatorIdByName(op.name))
  return { ...entry, id: entry?.id || String(op.id), name: op.name,
    prof: (Array.isArray(entry?.prof) ? entry.prof[0] : entry?.prof) || op.element_label,
    subProf: entry?.subProf || entry?.sub_prof || op.profession_label }
}).sort((a, b) => Number(accountEntries.value.some(entry => entry.id === b.id)) - Number(accountEntries.value.some(entry => entry.id === a.id)) || compareCatalogOrder(a, b)))
const pickerTeam = computed(() => slots.value.map(id => ({ name: byId.value.get(id)?.name })))
const member = computed(() => drafts.value[slots.value[active.value]])
const savedMember = computed(() => accountEntries.value.find(entry => entry.ruleId === member.value?.id))
const memberImport = computed(() => imported.value[member.value?.id])
const savedDiscIndex = computed(() => {
  const discs = member.value?.discs, loadouts = savedMember.value?.discLoadouts
  if (!discs || !loadouts) return -1
  const matches = loadout => loadout.discs.length === discs.length && loadout.discs.every(id => discs.includes(id))
  const index = memberImport.value?.discIndex
  return loadouts[index] && matches(loadouts[index]) ? index : loadouts.findIndex(matches)
})
const members = computed(() => slots.value.map((id, i) => ({ ...drafts.value[id], pos: i + 1 })))
const body = computed(() => ({ enemies: enemyCount.value, star_color: 'all', han_layers: hanCount.value, members: members.value }))
const issues = computed(() => {
  const found = new Map()
  for (const m of members.value) {
    const issue = memberIssue(m)
    if (issue) found.set(m.id, { field: issue[0], message: byId.value.get(m.id)?.name + '：' + issue[1], pos: m.pos - 1 })
  }
  return found
})
const invalid = computed(() => issues.value.values().next().value)
function memberIssue(m) {
  if (!Number.isInteger(m.level) || m.level < 1 || m.level > 100) return ['level', '等级须为 1 至 100 的整数。']
  if (m.breakthrough == null) return ['breakthrough', '请选择等级突破次数。']
  if (!Number.isInteger(m.potential)) return ['potential', '请确认图鉴中未记录的修为。']
  if (!Number.isInteger(m.star)) return ['star', '请确认化极。']
  if (typeof m.awakened !== 'boolean') return ['awakened', '请确认是否觉醒。']
  if (Object.values(m.oddities).some(value => !Number.isInteger(value))) return ['oddities', '请补全奇闻数值。']
  if (imported.value[m.id]?.missing.length) return ['discs', '请核对未能对应的图鉴命盘词条。']
  for (const stone of m.stones) {
    const name = starsById.value.get(stone.id)?.name
    const reason = battlePanelStarWearReason(name, byId.value.get(m.id))
    if (reason) return ['stones', `「${name}」：${reason}。请更换或卸下后试算。`]
  }
  if (m.stones.some(s => !s.id || s.breakthrough == null || !s.level)) return ['stones', '请补全星石与突破次数。']
  if (m.base_override && Object.values(m.base_override).some(v => !Number.isInteger(v))) return ['base', '请补全战斗基础四项。']
}
const key = computed(() => JSON.stringify([draftKey.value, body.value]))
const result = computed(() => preview.value.status === 'ready' && preview.value.key === key.value ? preview.value.result : null)
const branch = computed(() => result.value?.find(r => r.branch === viewColor.value) || result.value?.[0])
const resultRows = computed(() => new Map(branch.value?.members.map(row => [row.id, row])))
const calculating = computed(() => preview.value.status === 'loading')
const controller = createOperatorPanelRequest({ request: previewBattlePanel, publish: state => { preview.value = state } })
watch([catalog, key, invalid, unsupportedDraft, draftBusy], () => controller.update(catalog.value && members.value.length && !invalid.value && !unsupportedDraft.value && !draftBusy.value ? { key: key.value, input: JSON.parse(JSON.stringify(body.value)) } : null), { immediate: true, flush: 'sync' })
watch(userId, () => { cases.value = []; importError.value = ''; draftFileError.value = '' })
watch(draftKey, () => {
  closePicker()
  closePlan(planAnchor.value?.contains(document.activeElement))
  pickerFilters.value = { recruit: 'all', rarity: 'all', prof: 'all', subProf: 'all' }
}, { flush: 'sync' })
watch([catalog, savedDraft, cloudLoading], () => {
  if (!catalog.value || cloudLoading.value || savedDraft.value.rules_version) return
  if (hanLayers.value == null && !slots.value.length) hanLayers.value = previewOptions.value.counter_default
  savedDraft.value.rules_version = catalog.value.version
})
onBeforeUnmount(controller.dispose)
onMounted(loadCatalog)
async function loadCatalog() {
  loading.value = true; catalogError.value = ''
  try {
    const data = await getBattlePanelCatalog()
    if (!data?.preview_options || !Array.isArray(data.base_fields) || !data.oddity_fields) {
      throw new Error('当前环境的入战服务尚未更新。')
    }
    catalog.value = data
  } catch (e) { catalogError.value = e.message || '读取规则失败' }
  finally { loading.value = false }
}
function fresh(id) {
  return { id, level: 1, breakthrough: 0, potential: 1, star: byId.value.get(id).stages[0], awakened: false, oddities: {}, discs: [], stones: [], base_override: null, energy_cap: null, entry_energy: previewOptions.value.entry_energy_default }
}
function openPicker(pos, event) {
  if (draftBusy.value || blocked.value) return
  closePlan(false)
  event.currentTarget.focus({ preventScroll: true })
  pickerSlot.value = pos
}
function closePicker() { pickerSlot.value = null }
function closePlan(restoreFocus) {
  if (!planOpen.value) return
  planOpen.value = false
  if (restoreFocus) nextTick(() => planButton.value?.focus({ preventScroll: true }))
}
function dismissPlan(event) {
  if (!dialog._state?.visible && !planAnchor.value?.contains(event.target)) closePlan(false)
}
async function switchPlan(id) {
  if (await switchDraft(id)) closePlan(true)
}
async function goToInvalid() {
  if (!invalid.value) return
  active.value = invalid.value.pos
  await nextTick()
  const target = editor.value?.querySelector('[aria-invalid="true"], [data-bp-missing]')
  const fold = target?.closest('details')
  if (fold) fold.open = true
  if (target) target.focus()
  else editor.value?.scrollIntoView({ block: 'nearest' })
}
function choose(id) {
  if (draftBusy.value || blocked.value || (id && (!byId.value.has(id) || sourcePending.value))) return
  const next = slots.value.slice()
  const pos = id ? pickerSlot.value : active.value
  if (pos === null) return
  let nextActive = pos
  if (id) {
    if (!drafts.value[id]) { if (!importMember(id)) drafts.value[id] = fresh(id) }
    const from = next.indexOf(id)
    if (from >= 0 && from !== pos) {
      if (next[pos]) [next[from], next[pos]] = [next[pos], id]
      else { next.splice(from, 1); next.push(id); nextActive = next.length - 1 }
    } else next[pos] = id
  } else {
    next.splice(pos, 1)
    nextActive = Math.min(pos, Math.max(0, next.length - 1))
  }
  slots.value = next
  active.value = nextActive
  closePicker()
  nextTick(() => {
    const targets = document.querySelectorAll(`.battle-panel-page [data-bp-slot="${nextActive}"]`)
    Array.from(targets).find(target => target.getClientRects().length)?.focus()
  })
}
function importMember(id) {
  const saved = accountEntries.value.find(entry => entry.ruleId === id)
  if (!saved) return false
  drafts.value[id] = JSON.parse(JSON.stringify(saved.member))
  imported.value[id] = { training: true, discIndex: 0, missing: [...saved.discLoadouts[0].missing], notes: [...saved.notes] }
  return true
}
function useSavedDiscs(index) {
  const loadout = savedMember.value?.discLoadouts[index]
  if (!loadout) return
  member.value.discs = [...loadout.discs]
  imported.value[member.value.id] = { training: memberImport.value?.training || false, notes: memberImport.value?.notes || [], discIndex: index, missing: [...loadout.missing] }
}
function chooseName(name) {
  const op = catalog.value.operators.find(op => op.name === name)
  if (op) choose(op.id)
}
function swap(i) {
  const j = active.value
  const next = slots.value.slice()
  ;[next[i], next[j]] = [next[j], next[i]]
  slots.value = next; active.value = i
}
function portrait(id) {
  const entry = pickerAgents.value.find(agent => agent.name === byId.value.get(id)?.name)
  return entry ? resolveOperatorPortrait(entry.id, entry) : ''
}
const signed = n => (n > 0 ? '+' : '') + n
function energyLabel(row) {
  if (row.energy != null) return row.energy + ' / ' + row.energy_cap
  const op = byId.value.get(row.id)
  return op?.energy_cost === 0 ? op.energy_hint || '使用特殊资源' : '增量 ' + signed(row.energy_gain) + '，上限待填'
}
async function readBook(event) {
  const file = event.target.files[0]
  const importScope = draftKey.value
  event.target.value = ''
  if (!file) return
  importError.value = ''
  try {
    if (file.size > 1_000_000) throw new Error()
    const text = await file.text()
    if (!alive || draftKey.value !== importScope) return
    const book = JSON.parse(text)
    if (book.format !== 'yuanhub-battle-cases-v1' || !Array.isArray(book.cases) || !book.cases.length || book.cases.length > 100) throw new Error()
    const playable = [], skipped = []
    for (const c of book.cases) {
      const list = c?.input?.members
      if (typeof c.title !== 'string' || !Array.isArray(list) || list.length < 1 || list.length > 5 ||
        new Set(list.map(m => m.pos)).size !== list.length || new Set(list.map(m => m.id)).size !== list.length ||
        list.some(m => !byId.value.has(m.id) || !Number.isInteger(m.pos) || m.pos < 1 || m.pos > 5 ||
          !Array.isArray(m.discs) || !Array.isArray(m.stones) || m.stones.some(s => !s || typeof s !== 'object') ||
          !m.oddities || typeof m.oddities !== 'object')) throw new Error()
      if (list.every(m => m.pos <= list.length)) playable.push(c)
      else skipped.push(c.title)
    }
    if (skipped.length) importError.value = '已跳过站位不连续的预设：' + skipped.join('、') + '。请使用连续站位版。'
    cases.value = playable; caseIndex.value = 0
  } catch { if (draftKey.value === importScope) importError.value = '文件格式或队伍不符，请选择本计算器的试算队伍 JSON。' }
}
async function applyCase() {
  const entry = cases.value[caseIndex.value], input = JSON.parse(JSON.stringify(entry.input)), value = createBattlePanelDraft()
  value.title = entry.title.slice(0, 120); value.rules_version = catalog.value.version
  value.workspace.slots = input.members.sort((a, b) => a.pos - b.pos).map(m => {
    value.workspace.drafts[m.id] = { ...fresh(m.id), ...m }
    return m.id
  })
  value.workspace.enemies = input.enemies ?? 1; value.workspace.starColor = input.star_color ?? 'all'; value.workspace.hanLayers = input.han_layers ?? previewOptions.value.counter_default
  if (cloud.value) await createDraft(value)
  else replace(value)
  closePicker()
}
function copyDraft() { void createDraft({ ...JSON.parse(JSON.stringify(savedDraft.value)), title: (savedDraft.value.title + '（副本）').slice(0, 120) }) }
async function deleteDraft() {
  const id = currentDraftId.value, context = draftKey.value
  if (await dialog.confirm({ title: '删除这份配队草稿？', message: `将删除“${savedDraft.value.title || '未命名配队'}”，不会影响图鉴养成或其他草稿。`, type: 'danger', confirmText: '删除草稿' }) && alive && context === draftKey.value) await remove(id)
}
async function useCloudDraft() {
  const context = draftKey.value
  if (await dialog.confirm({ title: '使用云端版本？', message: '当前本机未同步修改会被替换，请先导出备份。', confirmText: '使用云端版本' }) && alive && context === draftKey.value) await resolveConflict(false)
}
async function importDraft(event) {
  const file = event.target.files[0], context = draftKey.value
  event.target.value = ''; draftFileError.value = ''
  if (!file) return
  try {
    if (file.size > 1024 * 1024) throw new Error('草稿文件不能超过 1 MB。')
    const raw = await file.text()
    if (!alive || context !== draftKey.value) return
    const value = JSON.parse(raw)?.format === 'yuanhub-battle-panel-draft-cache' ? battlePanelDraftModel.decodeCache(raw).draft : battlePanelDraftModel.decode(raw)
    if (cloud.value) await createDraft(value)
    else if (!slots.value.length || await dialog.confirm({ title: '替换本机草稿？', message: '当前本机草稿将被导入内容替换，请先导出备份。', confirmText: '替换草稿' })) {
      if (alive && context === draftKey.value) replace(value)
    }
  } catch (error) { if (alive && context === draftKey.value) draftFileError.value = error.message || '草稿导入失败，原内容已保留。' }
}
function exportDraft() {
  try { downloadBlob(new Blob([battlePanelDraftModel.encode(savedDraft.value)], { type: 'application/json' }), '入战配队草稿.json') }
  catch (error) { draftFileError.value = error.message || '导出失败，请重试。' }
}
function exportStoredDraft() {
  try {
    const storageKey = cloud.value ? battlePanelDraftModel.cacheKey(userId.value, sourceAccountId.value) : battlePanelDraftModel.localKey(userId.value, sourceAccountId.value)
    const raw = localStorage.getItem(storageKey)
    if (raw) downloadBlob(new Blob([raw], { type: 'application/json' }), '入战配队原存档.json')
  } catch { draftFileError.value = '无法读取本机原存档，请检查浏览器存储权限。' }
}
async function overwriteStoredDraft() {
  const context = draftKey.value
  if (await dialog.confirm({ title: '覆盖本机缓存？', message: '请先备份原存档。确认后用当前内容替换本机缓存，原缓存无法撤销。', confirmText: '覆盖缓存', type: 'danger' }) && alive && context === draftKey.value) overwrite()
}
async function leaveDraft() { return await flush() || !dirty.value || dialog.confirm({ title: '仍有未保存内容', message: '本机和云端尚未完成保存，请先导出备份。', confirmText: '仍然离开', cancelText: '继续编辑' }) }
function beforeUnload(event) { if (dirty.value) { event.preventDefault(); event.returnValue = '' } }
function flushHidden() { if (document.visibilityState === 'hidden') void flush() }
// 首次导航在 Router 的应用上下文内挂载页面，离页保护由路由记录直接调用。
defineOptions({ beforeRouteLeave() { return this.leaveDraft() } })
defineExpose({ leaveDraft })
onMounted(() => {
  window.addEventListener('beforeunload', beforeUnload)
  window.addEventListener('online', retryCloud)
  document.addEventListener('visibilitychange', flushHidden)
  document.addEventListener('pointerdown', dismissPlan)
})
onBeforeUnmount(() => {
  alive = false
  window.removeEventListener('beforeunload', beforeUnload)
  window.removeEventListener('online', retryCloud)
  document.removeEventListener('visibilitychange', flushHidden)
  document.removeEventListener('pointerdown', dismissPlan)
})
</script>

<style src="./battlePanel.css"></style>
