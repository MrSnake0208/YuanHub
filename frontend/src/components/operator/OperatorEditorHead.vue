<template>
  <div class="editor-head">
    <div class="editor-identity">
      <span class="editor-kicker">
        <span>正在编辑 {{ currentAccountName }} 的密探</span>
      </span>
      <div class="editor-title-line">
        <h3 :id="'operator-editor-title-' + editingId">
          {{ editingOp.name || editingOp.id }}
        </h3>
        <button v-if="isPhone" class="editor-favorite touch-target" type="button"
          :aria-label="(favoriteAgentIds.has(editingId) ? '取消特别关注' : '特别关注') + (editingOp.name || editingId)"
          :aria-pressed="favoriteAgentIds.has(editingId)" :aria-busy="favoriteBusyIds.has(editingId)"
          :disabled="favoriteLoading || favoriteBusyIds.has(editingId)" @click="emit('favorite', { id: editingId })">
          <Star :size="16" :fill="favoriteAgentIds.has(editingId) ? 'currentColor' : 'none'" aria-hidden="true" />
        </button>
        <div
          :id="'operator-editor-context-' + editingId"
          class="editor-identity-tags"
        >
          <span class="editor-identity-tag rarity"
            >稀有度 {{ editingOp.rarity }} 星</span
          >
          <span v-if="editingOp.prof" class="editor-identity-tag">
            <img
              v-if="profIcon(editingOp.prof)"
              :src="profIcon(editingOp.prof)"
              alt=""
              aria-hidden="true"
            />
            {{ editingOp.prof }}
          </span>
          <span
            v-if="firstSubProf(editingOp)"
            class="editor-identity-tag profession"
            >{{ firstSubProf(editingOp) }}</span
          >
        </div>
        <span v-if="isPhone" class="editor-kicker-account" aria-hidden="true">{{ currentAccountName }}</span>
      </div>
    </div>
    <div class="editor-head-stats">
      <div class="editor-head-values">
        <span
          class="editor-head-live"
          role="status"
          aria-live="polite"
          aria-atomic="true"
          >{{ announcedPanel }}</span
        >
        <label
          class="editor-head-stat"
          :class="{
            'is-manual':
              editForm.combatStats.manualAttack != null &&
              !combatAttackAutoVisible,
            'is-empty': calculatedCombatStats.attack == null,
          }"
        >
          <span class="editor-head-stat-meta"
            ><strong>攻击</strong><small>{{ combatAttackSource }}</small
            ><button
              v-if="
                calculatedCombatStats.automaticAttackAvailable &&
                editForm.combatStats.manualAttack != null
              "
              type="button"
              class="manual-restore"
              :aria-label="
                combatAttackAutoVisible
                  ? '恢复原手动攻击力校正'
                  : '切换到自动计算攻击力'
              "
              :title="
                combatAttackAutoVisible
                  ? '恢复原手动攻击力校正值'
                  : '切换到自动计算攻击力'
              "
              @click.prevent.stop="emit('toggle-automatic', 'attack')"
            >
              <RotateCcw
                v-if="combatAttackAutoVisible"
                :size="11"
                aria-hidden="true"
              /><Calculator
                v-else
                :size="11"
                aria-hidden="true"
              /></button
          ></span>
          <input
            :value="combatAttackInputValue"
            type="number"
            inputmode="numeric"
            min="0"
            :placeholder="inputFocus?.kind === 'attack' ? inputFocus.placeholder : editorCombatPlaceholder('attack', combatAttackDisplayLabel)"
            @focus="startCombatInput('attack', $event)" @blur="inputFocus = null"
            aria-label="校正攻击力，清空后按面板来源显示"
            title="直接输入校正值；清空后按面板来源显示"
            @input="emit('set-manual', 'manualAttack', $event)"
          />
        </label>
        <label
          class="editor-head-stat"
          :class="{
            'is-manual':
              editForm.combatStats.manualHp != null &&
              !combatHpAutoVisible,
            'is-empty': calculatedCombatStats.hp == null,
          }"
        >
          <span class="editor-head-stat-meta"
            ><strong>生命</strong><small>{{ combatHpSource }}</small
            ><button
              v-if="
                calculatedCombatStats.automaticHpAvailable &&
                editForm.combatStats.manualHp != null
              "
              type="button"
              class="manual-restore"
              :aria-label="
                combatHpAutoVisible
                  ? '恢复原手动生命力校正'
                  : '切换到自动计算生命力'
              "
              :title="
                combatHpAutoVisible
                  ? '恢复原手动生命力校正值'
                  : '切换到自动计算生命力'
              "
              @click.prevent.stop="emit('toggle-automatic', 'hp')"
            >
              <RotateCcw
                v-if="combatHpAutoVisible"
                :size="11"
                aria-hidden="true"
              /><Calculator
                v-else
                :size="11"
                aria-hidden="true"
              /></button
          ></span>
          <input
            :value="combatHpInputValue"
            type="number"
            inputmode="numeric"
            min="0"
            :placeholder="inputFocus?.kind === 'hp' ? inputFocus.placeholder : editorCombatPlaceholder('hp', combatHpDisplayLabel)"
            @focus="startCombatInput('hp', $event)" @blur="inputFocus = null"
            aria-label="校正生命力，清空后按面板来源显示"
            title="直接输入校正值；清空后按面板来源显示"
            @input="emit('set-manual', 'manualHp', $event)"
          />
        </label>
      </div>
      <div v-if="canUseAutomaticPanel" class="editor-panel-controls">
        <div v-if="!editorPanelUnsupported" class="editor-source-field">
          <span id="editor-source-title" class="editor-source-title">面板来源</span>
          <div v-memo="[editorPanelSource, autoOptionDisabled]" class="editor-source-segments" role="radiogroup" aria-labelledby="editor-source-title">
            <label v-for="option in editorPanelSourceOptions" :key="option.value" :class="{ on: editorPanelSource === option.value, disabled: option.disabled }">
              <input type="radio" name="editor-panel-source" :value="option.value" :checked="editorPanelSource === option.value" :disabled="option.disabled" @change="emit('set-source', option.value)" />
              <span>{{ option.label }}</span>
            </label>
          </div>
          <p class="editor-source-desc" :class="{ 'is-active': combatAttackAutoVisible || combatHpAutoVisible }">{{ editorPanelSourceDescription }}</p>
        </div>
        <details v-if="settledDifference" ref="comparison" class="editor-panel-comparison" @toggle="comparisonOpen = $event.currentTarget.open">
          <summary>录入值与自动结果有差异，查看对比</summary>
          <p>{{ comparisonOpen ? editorPanelDifference : settledDifference }}</p>
          <p>切换来源不会删除原值；星石尚未录全时可继续使用录入值。</p>
        </details>
        <div v-if="editorPanelHint" class="editor-head-stats-toolbar" :class="{ 'is-unsupported': editorPanelUnsupported }">
          <Info v-if="editorPanelUnsupported" :size="14" aria-hidden="true" />
          <span class="editor-head-stats-note">{{ editorPanelHint }}</span>
          <button v-if="panelPreviewState.status === 'failed'" type="button" class="btn small" @click="emit('retry-panel')">重试计算</button>
        </div>
      </div>
    </div>
    <button
      class="editor-close"
      type="button"
      aria-label="关闭编辑"
      title="关闭编辑"
      @click="emit('close')"
    >
      <X :size="19" aria-hidden="true" />
    </button>
    <div v-if="calculatedCombatStats.changedSinceObservation || editingObservedStatus === 'stale'" class="editor-panel-notice" role="status">
      <CircleAlert :size="20" aria-hidden="true" />
      <strong>面板待核对</strong>
      <span>养成信息已变化，原录入值仍保留；请按游戏内面板核对。</span>
    </div>
    <ContributionEntry v-if="contributionDetail" :operator="contributionDetail" :receipts="contributionReceipts" @open="emit('open-contribution', $event)" />
  </div>
</template>

<script setup>
import { computed, ref, shallowRef } from "vue";
import { Calculator, CircleAlert, Info, RotateCcw, Star, X } from "@lucide/vue";
import { operatorPanelHint } from "../../utils/operatorPanelRequest.js";
import ContributionEntry from "./contribution/ContributionEntry.vue";

const props = defineProps({ editorContext: { type: Object, required: true } });
const emit = defineEmits(["close", "favorite", "open-contribution", "retry-panel", "set-manual", "toggle-automatic", "set-source"]);
const {
  currentAccountName, editingId, editingOp, isPhone, favoriteAgentIds, favoriteBusyIds, favoriteLoading,
  profIcon, firstSubProf, contributionDetail, contributionReceipts,
  editForm, combatDisplayMode, calculatedCombatStats, combatAttackAutoVisible, combatHpAutoVisible,
  canUseAutomaticPanel, panelAutoFillEnabled, editorPanelResult, panelPreviewState, editingObservedStatus,
} = props.editorContext;

const editorPanelUnsupported = computed(() => editorPanelResult.value?.status === "unsupported");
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
const editorPanelSourceOptions = computed(() => [
  { value: "follow", label: "跟随账号" },
  { value: "manual", label: "手填·采集" },
  { value: "auto", label: "自动计算", disabled: autoOptionDisabled.value },
]);
const editorPanelSourceDescription = computed(() => ({
  follow: `按账号的自动补全设置显示，当前已${panelAutoFillEnabled.value ? "开启" : "关闭"}`,
  manual: "显示手动填写或采集的面板",
  auto: "显示根据养成数据计算的面板",
  mixed: "攻击和生命来源不同，选择一项可统一",
})[editorPanelSource.value]);
const editorPanelDifference = computed(() => {
  const result = calculatedCombatStats.value;
  if (!result.automaticResultAvailable) return "";
  const stats = editForm.value.combatStats;
  return [["攻击", stats.manualAttack ?? stats.attack, result.automaticAttack], ["生命", stats.manualHp ?? stats.hp, result.automaticHp]]
    .filter(([, saved, automatic]) => saved != null && saved !== automatic)
    .map(([label, saved, automatic]) => `${label}：录入 ${saved.toLocaleString('zh-CN')}，自动 ${automatic.toLocaleString('zh-CN')}`).join("；");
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
const comparison = ref(null);
const comparisonOpen = ref(false);
const panelAnnouncement = computed(() => `当前面板：攻击力 ${combatAttackDisplayLabel.value}，生命力 ${combatHpDisplayLabel.value}`);
const announcedPanel = computed(() => inputFocus.value?.announcement ?? panelAnnouncement.value);
const settledDifference = computed(() => inputFocus.value?.difference ?? editorPanelDifference.value);

function startCombatInput(kind, event) {
  comparisonOpen.value = Boolean(comparison.value?.open);
  inputFocus.value = {
    kind, placeholder: event.currentTarget.placeholder,
    announcement: panelAnnouncement.value, difference: editorPanelDifference.value,
  };
}

function editorCombatPlaceholder(kind, displayLabel) {
  const result = calculatedCombatStats.value;
  if (result[kind] != null) return displayLabel;
  const reference = kind === "attack" ? result.automaticAttack : result.automaticHp;
  return combatDisplayMode.value[kind] === "manual" && reference != null
    ? `参考 ${reference.toLocaleString("zh-CN")}`
    : "点击填写";
}

function selectedCombatSourceLabel(source) {
  return { manual: "手填面板", observed: "采集记录", calculated: "自动计算", missing: "尚未填写" }[source];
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
</script>

<style scoped src="./operatorEditorHeadBase.css"></style>
<style scoped>
.editor-panel-controls { display: grid; gap: 5px; min-width: 0; }
.editor-source-field { display: grid; gap: 5px; min-width: 0; }
.editor-source-title { color: var(--ink-60); font-size: 12px; font-weight: 700; }
.editor-source-segments {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 2px;
  padding: 3px;
  border: 1px solid color-mix(in srgb, var(--line) 70%, transparent);
  border-radius: 10px;
  background: color-mix(in srgb, var(--paper) 64%, var(--surface));
}
.editor-source-segments label { position: relative; display: grid; min-width: 0; }
.editor-source-segments input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; cursor: pointer; }
.editor-source-segments span { display: grid; place-items: center; min-height: 30px; border-radius: 7px; color: var(--ink-60); font-size: 12.5px; font-weight: 600; white-space: nowrap; }
.editor-source-segments label.on span { background: var(--surface); box-shadow: 0 1px 3px rgba(var(--theme-shadow-rgb, 73, 59, 44), .12); color: var(--ink); font-weight: 700; }
.editor-source-segments label.disabled span { opacity: .45; }
.editor-source-segments label.disabled input { cursor: not-allowed; }
.editor-source-segments input:focus-visible + span { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 1px; }
.editor-source-desc { display: flex; align-items: center; gap: 6px; margin: 0; color: var(--ink-60); font-size: 12px; line-height: 1.4; }
.editor-source-desc::before { flex: none; width: 5px; height: 5px; border-radius: 50%; background: var(--ink-35); content: ""; }
.editor-source-desc.is-active::before { background: var(--accent); }
.editor-head-stats-toolbar.is-unsupported {
  padding: 6px 10px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--paper);
  color: var(--ink-60);
}
.editor-head-stats-toolbar.is-unsupported svg { flex: none; }
.editor-panel-comparison :deep(summary:focus-visible) {
  outline: 2px solid var(--theme-focus, var(--tea));
  outline-offset: 2px;
}
.editor-panel-comparison {
  color: var(--ink);
  overflow-wrap: anywhere;
}
.editor-panel-comparison :deep(summary) { cursor: pointer; }
.editor-panel-comparison :deep(p) { margin: 0.35rem 0; }
.editor-head {
  border-bottom: 1.5px dashed var(--line);
  background: var(--surface);
}
.editor-kicker {
  color: var(--theme-accent-text, var(--accent-strong));
}
.editor-kicker-account {
  border-left: 1px solid var(--line);
  color: var(--ink-60);
}
.editor-head h3 {
  color: var(--ink);
}
.editor-identity-tag {
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--paper);
  color: var(--ink-60);
}
.editor-identity-tag.rarity {
  border-color: var(--yellow-deep);
  background: var(--yellow);
  color: var(--ink);
}
.editor-identity-tag.profession {
  background: transparent;
  color: var(--theme-strong-text, var(--tea));
}
.editor-identity-tag.stale {
  border-color: var(--theme-danger-line, rgba(166, 81, 74, 0.45));
  background: var(--theme-danger-wash, rgba(166, 81, 74, 0.12));
  color: var(--theme-danger-text, var(--rouge));
}
.editor-head-stats-note {
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--cream);
  color: var(--ink-35);
}
.editor-head-stats-note::before {
  border-radius: 50%;
  background: var(--accent);
  content: "";
}
.editor-head-stat {
  border: 1px solid var(--line);
  border-radius: 10px;
  background: linear-gradient(145deg, var(--cream), var(--paper));
  cursor: text;
  transition:
    border-color 0.2s,
    background-color 0.2s,
    box-shadow 0.2s;
}
.editor-head-stat::after {
  background: var(--theme-wash-strong, rgba(215, 137, 53, 0.3));
  content: "";
  transition: transform 0.2s;
}
.editor-head-stat:hover {
  border-color: var(--theme-line, rgba(215, 137, 53, 0.58));
}
.editor-head-stat:focus-within {
  border-color: var(--theme-focus, var(--accent));
  background: var(--cream);
  box-shadow: 0 0 0 2px rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.12);
}
.editor-head-stat-meta strong {
  color: var(--ink-60);
}
.editor-head-stat small {
  border-radius: 999px;
  background: var(--theme-wash, rgba(73, 59, 44, 0.07));
  color: var(--ink-35);
}
.editor-head-stat.is-manual small {
  background: var(--theme-wash, rgba(215, 137, 53, 0.13));
  color: var(--theme-accent-text, var(--accent-strong));
}
.manual-restore {
  border: 1px solid var(--theme-line, rgba(215, 137, 53, 0.38));
  border-radius: 50%;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  cursor: pointer;
}
.manual-restore:hover {
  border-color: var(--accent);
  background: var(--yellow);
}
.manual-restore:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 1px;
}
.editor-head-stat input {
  border: 0;
  outline: none;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  -moz-appearance: textfield;
}
.editor-head-stat input::placeholder {
  color: var(--theme-accent-text, var(--accent-strong));
  opacity: 1;
}
.editor-head-stat.is-empty:not(:hover, :focus-within) { border-style: dashed; }
.editor-head-stat.is-empty input::placeholder {
  color: var(--ink-60);
  font: 500 var(--fs-secondary) var(--font-b);
}
.editor-head-stat input:focus-visible {
  outline: none;
}
.editor-head-stat input::-webkit-outer-spin-button,
.editor-head-stat input::-webkit-inner-spin-button {
  -webkit-appearance: none;
}
.editor-close {
  border: 0;
  border-radius: 9px;
  background: transparent;
  color: var(--ink-60);
  cursor: pointer;
  transition:
    color 0.25s,
    background-color 0.25s;
}
.editor-close:hover {
  color: var(--theme-danger-text, var(--rouge));
  background: var(--theme-danger-wash, rgba(166, 81, 74, 0.08));
}
.editor-close:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}

@media (min-width: 1200px), (max-width: 1199px) {
  .editor-head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(250px, 0.9fr) auto;
    align-items: center;
    gap: 16px;
    flex: 0 0 auto;
    padding: 18px 28px 15px;
  }
  .editor-identity {
    min-width: 0;
    grid-column: 1;
    grid-row: 1;
  }
  .editor-kicker {
    display: flex;
    min-width: 0;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 8px;
    margin-bottom: 5px;
    font-size: 10px;
    font-weight: 900;
    letter-spacing: 0;
    text-transform: uppercase;
  }
  .editor-kicker-account {
    max-width: 190px;
    overflow: hidden;
    padding-left: 8px;
    text-overflow: ellipsis;
    text-transform: none;
    white-space: nowrap;
  }
  .editor-title-line {
    display: flex;
    min-width: 0;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px 12px;
  }
  .editor-head h3 {
    font-family: var(--font-s);
    font-size: 26px;
    font-weight: 900;
    letter-spacing: 0;
    line-height: 1.2;
  }
  .editor-identity-tags {
    display: flex;
    min-width: 0;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }
  .editor-identity-tag {
    display: inline-flex;
    min-height: 24px;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    font-size: 10.5px;
    font-weight: 800;
    line-height: 1.3;
    white-space: nowrap;
  }
  .editor-identity-tag img {
    width: 16px;
    height: 16px;
    object-fit: contain;
  }
  .editor-head-stats {
    display: flex;
    min-width: 0;
    grid-column: 2;
    grid-row: 1;
    flex-direction: column;
    gap: 7px;
  }
  .editor-head-stats-toolbar {
    display: flex;
    min-width: 0;
    align-items: center;
    justify-content: flex-end;
    gap: 7px;
  }
  .editor-head-stats-note {
    display: inline-flex;
    min-width: 0;
    align-items: center;
    gap: 5px;
    padding: 3px 7px;
    font-size: 9px;
    font-weight: 700;
    line-height: 1.35;
    text-align: right;
  }
  .editor-head-stats-note::before {
    width: 5px;
    height: 5px;
    flex: 0 0 auto;
  }
  .editor-head-values {
    position: relative;
    display: grid;
    min-width: 0;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 7px;
  }
  .editor-head-live {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
  }
  .editor-head-stat {
    position: relative;
    display: grid;
    min-width: 0;
    min-height: 66px;
    grid-template-rows: auto minmax(30px, auto);
    gap: 3px;
    padding: 8px 10px 7px;
    overflow: hidden;
  }
  .editor-head-stat::after {
    position: absolute;
    right: 10px;
    bottom: 6px;
    left: 10px;
    height: 1px;
    transform: scaleX(0);
    transform-origin: right;
  }
  .editor-head-stat:focus-within::after {
    transform: scaleX(1);
    transform-origin: left;
  }
  .editor-head-stat-meta {
    display: flex;
    min-width: 0;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    line-height: 1.2;
    white-space: nowrap;
  }
  .editor-head-stat-meta strong {
    font-size: 10.5px;
    font-weight: 900;
  }
  .editor-head-stat small {
    max-width: 72px;
    overflow: hidden;
    padding: 2px 5px;
    font-size: 8px;
    font-weight: 800;
    text-overflow: ellipsis;
  }
  .manual-restore {
    display: inline-grid;
    width: 19px;
    height: 19px;
    flex: 0 0 auto;
    place-items: center;
    padding: 0;
  }
  .editor-head-stat input {
    --input-font-size: 23px;
    width: 100%;
    min-width: 0;
    min-height: 32px;
    padding: 1px 0 2px;
    font: 900 var(--input-font-size)/1 var(--font-d);
    letter-spacing: 0;
    text-align: center;
  }
  .editor-close {
    display: grid;
    width: var(--control-h-lg);
    height: var(--control-h-lg);
    grid-column: 3;
    grid-row: 1;
    place-items: center;
  }
}

@media (max-width: 1199px) {
@media (max-width: 640px) {
  .editor-head {
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 10px;
    padding: calc(14px + env(safe-area-inset-top)) 16px 12px;
  }
  .editor-head-stats {
    grid-column: 1 / -1;
    grid-row: 2;
    gap: 6px;
  }
  .editor-head-stats-note {
    max-width: 100%;
    white-space: normal;
  }
  .editor-head-stat {
    min-height: 72px;
    padding: 8px 10px;
  }
  .editor-head-stat input {
    --input-font-size: 22px;
    min-height: var(--control-h);
    font-size: var(--input-font-size);
    font-weight: 400;
  }
  .editor-close {
    grid-column: 2;
    grid-row: 1;
  }
}

@media (max-width: 420px) {
  .editor-head {
    grid-template-columns: minmax(0, 1fr) 44px;
    padding-inline: 12px;
  }
  .editor-head h3 {
    font-size: 22px;
  }
}
}

@media (max-width: 767px) {

  .editor-favorite {
    display: inline-grid;
    width: 28px;
    height: 28px;
    place-items: center;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--accent-strong);
    cursor: pointer;
  }
  .editor-favorite:disabled { opacity: .55; cursor: wait; }
}

@media (min-width: 641px) {
  .editor-workspace .editor-head { flex: none; grid-template-columns: minmax(0, .9fr) minmax(0, 1.6fr) 28px; gap: 14px; padding: 14px 24px 10px; border-bottom: 0; background: var(--surface); }
  .editor-workspace .editor-head-stats { display: grid; grid-template-columns: minmax(0, 1fr); align-items: center; gap: 10px; }
  .editor-workspace .editor-source-segments span { min-height: 32px; }
  .editor-workspace .editor-head-stats-toolbar { justify-content: start; flex-wrap: wrap; }
  .editor-workspace .editor-head-stats-note { text-align: left; padding: 0; }
  .editor-workspace .editor-panel-comparison { font-size: 12px; }
  .editor-panel-notice { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 10px; grid-column: 1 / -1; padding: 10px 12px; border: 1px solid var(--yellow-deep); border-radius: 8px; background: var(--cream); color: var(--theme-accent-text, var(--accent-strong)); font-size: 12px; line-height: 1.6; }
  .editor-panel-notice strong { font-size: 14px; }
  .editor-panel-notice span { flex: 1 1 280px; color: var(--theme-strong-text, var(--tea)); }
  .editor-panel-notice svg { flex: none; }
  .editor-workspace .editor-kicker { font-size: 12px; overflow-wrap: anywhere; }
  .editor-workspace .editor-head h3 { font-size: 32px; }
  .editor-workspace .editor-identity-tag { font-size: 12px; }
  .editor-workspace .editor-close { width: 32px; height: 32px; align-self: start; }
  .editor-workspace .editor-head-stat { min-height: 58px; padding: 6px 10px; gap: 0; background: var(--cream); }
  .editor-workspace .editor-head-stat-meta strong { font-size: 13px; }
  .editor-workspace .editor-head-stat small { max-width: none; font-size: 10px; color: var(--ink-60); }
  .editor-workspace .editor-head-stats-note { border: 0; border-radius: 0; font-size: 11px; background: transparent; color: var(--ink-60); }
  .editor-workspace .editor-head-stats-note::before { display: none; }
}
@media (min-width: 641px) and (max-width: 900px) {
  .editor-workspace .editor-head { grid-template-columns: minmax(0, .85fr) minmax(0, 1.15fr) 28px; gap: 10px; }
}

@media (min-width: 1200px) {
  .editor-workspace .editor-head-stats { grid-template-columns: minmax(0, 1fr) minmax(0, 1.4fr); gap: 12px; }
  .editor-workspace .editor-panel-controls { grid-area: 1 / 1; }
  .editor-workspace .editor-head-values { grid-area: 1 / 2; }
}

@media (min-width: 1440px) {
  .editor-workspace.is-column-editor .editor-head { max-height: 45%; overflow-y: auto; }
}

@media (max-width: 640px) {
  .editor-workspace .editor-head-stats-toolbar { justify-content: start; flex-wrap: wrap; }
  .editor-workspace .editor-panel-comparison { font-size: 12px; }
  .editor-panel-notice { display: grid; grid-template-columns: 20px minmax(0, 1fr); gap: 4px 8px; grid-column: 1 / -1; padding: 8px 10px; border: 1px solid var(--yellow-deep); border-radius: 8px; background: var(--cream); color: var(--theme-accent-text, var(--accent-strong)); font-size: 12px; line-height: 1.5; }
  .editor-panel-notice span { grid-column: 2; color: var(--theme-strong-text, var(--tea)); }
  .editor-workspace .editor-head-stats-note { padding: 0; border: 0; border-radius: 0; background: transparent; font-size: 12px; font-weight: 400; color: var(--ink-60); }
  .editor-workspace .editor-head-stats-note::before { display: none; }
  .editor-workspace .editor-panel-comparison { font-weight: 400; }
}

@media (max-width: 767px) {
  .editor-source-title { display: none; }
  .editor-workspace .editor-head {
    grid-template-columns: minmax(0, 1fr) 28px;
    gap: 6px 8px;
    padding: calc(8px + env(safe-area-inset-top)) max(12px, env(safe-area-inset-right)) 6px max(12px, env(safe-area-inset-left));
    border-bottom: 0;
    background: var(--surface);
  }
  .editor-workspace .editor-kicker,
  .editor-workspace .editor-identity-tag.rarity {
    position: absolute;
    width: 1px;
    height: 1px;
    min-height: 0;
    padding: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .editor-workspace .editor-title-line { min-height: 34px; flex-wrap: nowrap; gap: 5px; }
  .editor-workspace .editor-head h3 { flex: none; margin: 0; font: 900 25px/1.2 var(--font-s); }
  .editor-workspace .editor-identity-tags { flex: none; flex-wrap: nowrap; gap: 4px; }
  .editor-workspace .editor-identity-tag { min-height: 22px; padding: 2px 5px; }
  .editor-workspace .editor-kicker-account {
    min-width: 0;
    max-width: none;
    margin-inline-start: auto;
    padding: 0;
    border: 0;
    color: var(--ink-35);
    font-size: var(--fs-caption);
    text-align: right;
  }
  .editor-workspace .editor-close {
    position: relative;
    grid-area: 1 / 2;
    width: 28px;
    height: 28px;
    padding: 0;
  }
  .editor-workspace .editor-close::after {
    position: absolute;
    inset: -8px;
    content: '';
  }
  .editor-workspace .editor-head-stats { display: grid; grid-area: 2 / 1 / 3 / -1; gap: 6px; }
  .editor-workspace .editor-head-values { gap: 6px; }
  .editor-workspace .editor-head-stat {
    box-sizing: border-box;
    grid-template-columns: minmax(0, auto) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    align-items: center;
    height: var(--control-h);
    min-height: var(--control-h);
    padding: 0 7px;
    gap: 4px;
    overflow: visible;
    background: var(--cream);
  }
  .editor-workspace .editor-head-stat::before {
    position: absolute;
    inset: 50% 0 auto;
    height: 44px;
    transform: translateY(-50%);
    content: '';
  }
  .editor-workspace .editor-head-stat-meta { position: relative; justify-content: start; gap: 4px; }
  .editor-workspace .editor-head-stat input {
    position: relative;
    min-height: 0;
    --input-font-size: var(--fs-secondary);
    font-size: var(--input-font-size);
    text-align: right;
  }
  .editor-workspace .editor-head-stat input:focus { --input-font-size: 16px; }
  .editor-workspace .editor-head-stat.is-empty input::placeholder { color: var(--ink-60); font: 500 var(--fs-secondary) var(--font-b); }
  .editor-workspace .editor-head-stat small { font-size: var(--fs-badge); color: var(--ink-60); }
  .editor-workspace .editor-head-stat.is-empty small { display: none; }
}
</style>
<style scoped src="./operatorEditorHeadMobileOverrides.css"></style>
<style scoped>
.rarity { color: var(--theme-accent-text, var(--yellow-deep)); font-size: 9px; letter-spacing: 0; white-space: nowrap; }
@media (max-width: 640px) {
  .rarity { display: none; }
}
</style>
