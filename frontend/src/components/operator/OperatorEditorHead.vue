<template>
  <header class="agent-editor-hero">
    <div class="hero-portrait"><OperatorImage portrait :operator-id="editingId" :src="portrait" :position-y="12" /></div>
    <div class="hero-id">
      <p class="hero-account">{{ currentAccountName }}</p>
      <div class="hero-name">
        <h2 :id="'operator-editor-title-' + editingId">{{ editingOp.name || editingId }}</h2>
        <button type="button" class="fav-btn" :class="{ on: favoriteAgentIds.has(editingId) }"
          :aria-label="(favoriteAgentIds.has(editingId) ? '取消特别关注' : '特别关注') + (editingOp.name || editingId)"
          :aria-pressed="favoriteAgentIds.has(editingId)" :aria-busy="favoriteBusyIds.has(editingId)"
          :disabled="favoriteLoading || favoriteBusyIds.has(editingId)" @click="emit('favorite', { id: editingId })">
          <Star :size="18" :fill="favoriteAgentIds.has(editingId) ? 'currentColor' : 'none'" aria-hidden="true" />
        </button>
      </div>
      <div :id="'operator-editor-context-' + editingId" class="agent-tags">
        <span class="agent-tag gold">{{ rarityLabels[editingOp.rarity] ?? `${editingOp.rarity ?? ''} 星` }}</span>
        <span v-if="editingOp.prof" class="agent-tag"><img v-if="profIcon(editingOp.prof)" :src="profIcon(editingOp.prof)" alt="" />{{ editingOp.prof }}</span>
        <span v-if="firstSubProf(editingOp)" class="agent-tag">{{ firstSubProf(editingOp) }}</span>
        <label class="own-switch" :class="{ off: !editForm.owned }">
          <input class="field-unstyled" type="checkbox" role="switch" aria-label="已拥有" :checked="editForm.owned" :disabled="savingEdit" @change="emit('set-owned', $event.target.checked)" />
          <span class="own-track" aria-hidden="true"></span>{{ editForm.owned ? '已拥有' : '未拥有' }}
        </label>
      </div>
    </div>

    <div class="hero-panel" :inert="!editForm.owned || undefined" :aria-hidden="!editForm.owned || undefined">
      <span class="stat-live" role="status" aria-atomic="true">{{ announcedPanel }}</span>
      <div class="stats">
        <div v-for="stat in stats" :key="stat.key" class="stat-cell" :class="{ editing: inputFocus?.kind === stat.key }">
          <div class="stat-head">
            <span class="stat-label">{{ stat.label }}</span>
            <span class="stat-src" :class="{ manual: stat.source === '手填' }">{{ stat.source }}</span>
            <button v-if="stat.available && editForm.combatStats[stat.field] != null" type="button" class="stat-auto"
              :aria-label="stat.automatic ? '恢复' + stat.label + '的手填值' : '把' + stat.label + '切到自动计算'"
              @click="emit('toggle-automatic', stat.key)">
              <RotateCcw v-if="stat.automatic" :size="14" aria-hidden="true" /><Calculator v-else :size="14" aria-hidden="true" />
            </button>
          </div>
          <input v-if="inputFocus?.kind === stat.key" ref="activeStat" :value="stat.value" class="stat-input" type="number" inputmode="numeric" min="0"
            :placeholder="editorCombatPlaceholder(stat.key, stat.display)" :aria-label="stat.label + '校正值'"
            @input="emit('set-manual', stat.field, $event)" @blur="inputFocus = null" @keydown.enter.prevent="$event.target.blur()" />
          <button v-else type="button" class="stat-value" :aria-label="'填写' + stat.label + '校正值'" @click="editStat(stat)">
            <span>{{ editorCombatPlaceholder(stat.key, stat.display) }}</span><Pencil :size="13" aria-hidden="true" />
          </button>
        </div>
      </div>
      <div class="src-row">
        <button v-if="editorPanelUnsupported" type="button" class="src-btn" disabled>面板来源 <b>手填</b></button>
        <details v-else ref="sourceMenu" class="source-select" data-editor-popover :open="editForm.owned ? undefined : false"
          @focusout="!$event.currentTarget.contains($event.relatedTarget) && ($event.currentTarget.open = false)"
          @keydown.esc.stop="sourceMenu.open = false; sourceMenu.querySelector('summary').focus()">
          <summary class="src-btn">
            <SlidersHorizontal :size="14" aria-hidden="true" />面板来源 <b>{{ sourceLabel }}</b>
            <em v-if="settledDifference">有差异</em><ChevronDown :size="14" aria-hidden="true" />
          </summary>
          <div class="source-menu">
            <button v-for="option in editorPanelSourceOptions" :key="option.value" type="button" :class="{ on: editorPanelSource === option.value }"
              :aria-pressed="editorPanelSource === option.value" :disabled="option.disabled" @click="selectSource(option.value)">
              <span>{{ option.label }}<small>{{ option.desc }}</small></span><Check v-if="editorPanelSource === option.value" :size="16" aria-hidden="true" />
            </button>
            <p v-if="settledDifference" class="menu-diff">{{ settledDifference }}。切换来源不会删除录入值。</p>
            <p v-if="editorPanelHint" class="menu-diff">{{ editorPanelHint }}</p>
            <button v-if="panelPreviewState.status === 'failed'" type="button" @click="emit('retry-panel')">重试计算</button>
          </div>
        </details>
        <span v-if="editorPanelUnsupported" class="src-hint">暂不支持自动计算，点数字直接填写</span>
        <span v-else-if="panelPreviewState.status === 'failed'" class="src-hint" role="status">自动计算失败，可打开来源菜单重试</span>
      </div>
      <p v-if="calculatedCombatStats.changedSinceObservation || editingObservedStatus === 'stale' || breakthroughPending" class="hero-warn" role="status">
        <span><CircleAlert :size="15" aria-hidden="true" />养成变了，面板待核对</span>
        <small v-if="breakthroughPending">星石突破保存后更新自动面板</small>
        <button v-else-if="calculatedCombatStats.automaticResultAvailable" type="button" class="hero-auto" @click="emit('set-source', 'auto')">用自动值</button>
      </p>
    </div>
  </header>
</template>

<script setup>
import { computed, nextTick, ref, shallowRef } from "vue";
import { Calculator, Check, ChevronDown, CircleAlert, Pencil, RotateCcw, SlidersHorizontal, Star } from "@lucide/vue";
import { automaticPanelSourceLabel } from "../../utils/operatorCombatStats.js";
import { operatorPanelHint } from "../../utils/operatorPanelRequest.js";
import OperatorImage from '@/components/operator/OperatorImage.vue'
import { resolveOperatorPortrait } from "../../utils/operatorPortrait.js";

const props = defineProps({ editorContext: { type: Object, required: true } });
const emit = defineEmits(["favorite", "retry-panel", "set-manual", "toggle-automatic", "set-source", "set-owned"]);
const {
  currentAccountName, editingId, editingOp, favoriteAgentIds, favoriteBusyIds, favoriteLoading,
  profIcon, firstSubProf, savingEdit, breakthroughPending,
  editForm, combatDisplayMode, calculatedCombatStats, combatAttackAutoVisible, combatHpAutoVisible,
  canUseAutomaticPanel, panelAutoFillEnabled, editorPanelResult, panelPreviewState, editingObservedStatus,
} = props.editorContext;

const rarityLabels = { 5: '金卡', 4: '紫卡', 3: '蓝卡' };
const editorPanelUnsupported = computed(() => {
  const result = editorPanelResult.value;
  if (!canUseAutomaticPanel.value) return true;
  if (!editForm.value.owned && result?.reason === "not_owned") return false;
  return result?.status === "unsupported";
});
const editorPanelHint = computed(() => {
  if (!canUseAutomaticPanel.value) return "";
  const result = editorPanelResult.value;
  if (result?.status === 'unsupported' && result.reason !== 'not_owned') return '暂不支持自动计算，可在顶部手动填写';
  return operatorPanelHint(result, panelPreviewState.value.status);
});

const editorPanelSource = computed(() => {
  const { attack, hp } = combatDisplayMode.value;
  return attack === hp ? attack || "follow" : "mixed";
});

const autoOptionDisabled = computed(() => !calculatedCombatStats.value.automaticResultAvailable && editorPanelSource.value !== "auto");
const estimated = computed(() => calculatedCombatStats.value.assumedFields.length > 0);
const editorPanelSourceOptions = computed(() => [
  { value: "follow", label: "跟随账号", desc: `按账号的自动补全设置显示，当前已${panelAutoFillEnabled.value ? "开启" : "关闭"}` },
  { value: "manual", label: "手填·采集", desc: "显示手动填写或采集的面板" },
  { value: "auto", label: automaticPanelSourceLabel(calculatedCombatStats.value.assumedFields), desc: "根据当前养成数据计算", disabled: autoOptionDisabled.value },
]);
const sourceLabel = computed(() => {
  if (editorPanelUnsupported.value) return "手填";
  if (combatAttackSource.value !== combatHpSource.value || editorPanelSource.value === "mixed") return "混合";
  if (estimated.value && combatAttackAutoVisible.value && combatHpAutoVisible.value) return "按未突破估算";
  return editorPanelSourceOptions.value.find(option => option.value === editorPanelSource.value)?.label;
});
const editorPanelDifference = computed(() => {
  const result = calculatedCombatStats.value;
  if (!result.automaticResultAvailable) return "";
  const stats = editForm.value.combatStats;
  return [["攻击", stats.manualAttack ?? stats.attack, result.automaticAttack], ["生命", stats.manualHp ?? stats.hp, result.automaticHp]]
    .filter(([, saved, automatic]) => saved != null && saved !== automatic)
    .map(([label, saved, automatic]) => `${label}：录入 ${saved.toLocaleString('zh-CN')}，${estimated.value ? "估算" : "自动"} ${automatic.toLocaleString('zh-CN')}`).join("；");
});

const combatAttackDisplayLabel = computed(function () {
  return combatAttackAutoVisible.value
    ? calculatedCombatStats.value.automaticAttackLabel
    : calculatedCombatStats.value.attackLabel;
});

const combatHpDisplayLabel = computed(function () {
  return combatHpAutoVisible.value
    ? calculatedCombatStats.value.automaticHpLabel
    : calculatedCombatStats.value.hpLabel;
});

const inputFocus = shallowRef(null);
const panelAnnouncement = computed(() => `当前面板：攻击力 ${combatAttackDisplayLabel.value}，生命力 ${combatHpDisplayLabel.value}`);
const announcedPanel = computed(() => inputFocus.value?.announcement ?? panelAnnouncement.value);
const settledDifference = computed(() => inputFocus.value?.difference ?? editorPanelDifference.value);

function startCombatInput(kind) {
  inputFocus.value = {
    kind,
    announcement: panelAnnouncement.value, difference: editorPanelDifference.value,
  };
}

function editorCombatPlaceholder(kind, displayLabel) {
  const result = calculatedCombatStats.value;
  if (!editForm.value.owned || result[kind] != null) return displayLabel;
  const reference = kind === "attack" ? result.automaticAttack : result.automaticHp;
  return combatDisplayMode.value[kind] === "manual" && reference != null
    ? `${estimated.value ? "估算" : "参考"} ${reference.toLocaleString("zh-CN")}`
    : "点击填写";
}

function selectedCombatSourceLabel(source) {
  return { manual: "手填", observed: "采集", calculated: estimated.value ? "估算" : "自动", missing: "未填" }[source];
}
const combatAttackSource = computed(() => selectedCombatSourceLabel(calculatedCombatStats.value.attackSource));
const combatHpSource = computed(() => selectedCombatSourceLabel(calculatedCombatStats.value.hpSource));

const combatAttackInputValue = computed(function () {
  if (combatAttackAutoVisible.value) return "";
  return editForm.value.combatStats &&
    editForm.value.combatStats.manualAttack != null
    ? editForm.value.combatStats.manualAttack
    : "";
});

const combatHpInputValue = computed(function () {
  if (combatHpAutoVisible.value) return "";
  return editForm.value.combatStats &&
    editForm.value.combatStats.manualHp != null
    ? editForm.value.combatStats.manualHp
    : "";
});
const portrait = computed(() => resolveOperatorPortrait(editingId.value, editingOp.value));
const stats = computed(() => [
  { key: "attack", field: "manualAttack", label: "攻击", display: combatAttackDisplayLabel.value, value: combatAttackInputValue.value, source: combatAttackSource.value, automatic: combatAttackAutoVisible.value, available: calculatedCombatStats.value.automaticAttackAvailable },
  { key: "hp", field: "manualHp", label: "生命", display: combatHpDisplayLabel.value, value: combatHpInputValue.value, source: combatHpSource.value, automatic: combatHpAutoVisible.value, available: calculatedCombatStats.value.automaticHpAvailable },
]);
const activeStat = ref([]);
const sourceMenu = ref(null);
function editStat(stat) {
  startCombatInput(stat.key);
  nextTick(() => {
    const input = activeStat.value[0];
    input?.focus({ preventScroll: true });
    input?.select();
  });
}
function selectSource(source) {
  emit('set-source', source);
  sourceMenu.value.open = false;
  sourceMenu.value.querySelector('summary').focus();
}
</script>

<style scoped src="./operatorEditorHeadBase.css"></style>
