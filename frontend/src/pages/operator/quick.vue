<template>
  <div class="page-quick">
    <IslandSidebar />

    <main id="main-content" class="quick-main">
      <header class="page-header page-header--mobile-context">
        <div class="wrap">
          <router-link class="page-header-back" to="/operator"><ArrowLeft :size="16" aria-hidden="true" /> 返回密探名册</router-link>
          <h1 class="page-header-title">快捷录入</h1>
          <TutorialEntry v-if="TUTORIALS_ENABLED" task="operator-first-entry" class="page-header-mobile-actions" />
          <div class="quick-header-context">
            <DataAccountContextBar
              compact
              :accounts="accounts"
              :account-id="accountId"
              :game="gameFilter"
              :is-logged-in="auth.isLoggedIn"
              :loading="accountsLoading"
              :error="accountError"
              :before-switch="confirmQuickDiscard" :switch-disabled="busy" switch-disabled-reason="正在保存，请等待完成后再切换账号。"
            />
            <span class="quick-mode-context">当前模式：{{ supplementMode ? '快速补录' : '首次建档' }}</span>
          </div>
        </div>
      </header>

      <section class="quick-content">
        <div class="wrap">
          <!-- 重读养成会重建表单；工作区不使用滚动显现，避免返回修改后仍透明。 -->
          <OnboardingGuide v-if="TUTORIALS_ENABLED" :tasks="['operator-first-entry', 'today-first-data']" :target="tutorialTarget" />
          <!-- 未登录 / 未建账号 -->
          <div v-if="!auth.isLoggedIn" class="state err">
            请先登录后再使用快捷录入
            <router-link class="link" to="/login">去登录</router-link>
          </div>
          <template v-else-if="accountsLoading && !accounts.length && !accountError && !catalogError && !currentError">
            <p class="sr-only skeleton-status" role="status">正在加载快捷录入数据…</p>
            <QuickEntrySkeleton />
          </template>
          <div v-else-if="accountError" class="state err" role="alert">
            {{ accountError }}
            <button class="link" type="button" @click="loadAccounts().then(reloadCurrent)">重试读取账号</button>
          </div>
          <p v-else-if="accountsLoading" class="state" role="status">正在加载快捷录入数据…</p>
          <div v-else-if="!accounts.length" class="state err">
            尚未创建游戏账号，请先前往个人中心统一创建
            <router-link class="link" to="/user/profile#game-accounts">去创建</router-link>
          </div>
          <div v-else-if="!accountId" class="state err" role="alert">
            请先选择游戏账号
            <button class="link" type="button" @click="loadAccounts().then(reloadCurrent)">重试读取账号</button>
          </div>
          <div
            v-else-if="catalogError && !catalogOperators.length"
            class="state err"
          >
            {{ catalogError
            }}<button class="link" @click="loadCatalog">重试</button>
          </div>
          <template v-else-if="(catalogLoading && !backendCatalog || currentLoading) && !currentError && !catalogError">
            <p class="sr-only skeleton-status" role="status">{{ catalogLoading && !backendCatalog ? '正在加载快捷录入数据…' : '正在读取已有养成，以保留命盘和星石…' }}</p>
            <QuickEntrySkeleton />
          </template>
          <p v-else-if="currentLoading && !currentError" class="state" role="status">正在读取已有养成，以保留命盘和星石…</p>
          <p v-else-if="catalogLoading && !currentError" class="state" role="status">正在加载快捷录入数据…</p>
          <div v-else-if="currentError || !currentReady" class="state err" role="alert">
            <p v-if="pageSave.show && pageSave.ok">{{ pageSave.message }}</p>
            {{ currentError || "尚未读取当前账号的已有养成，暂不能保存" }}
            <button class="link" type="button" @click="reloadCurrent">重试读取养成</button>
          </div>

          <template v-else>
            <p class="quick-save-guidance">每页保存前确认修改内容；已保存的页面立即写入当前账号，取消后续录入不会撤销之前的保存。</p>
            <div class="entry-mode" role="group" aria-label="录入模式">
              <button class="btn" type="button" :aria-pressed="!supplementMode" :disabled="busy" @click="setMode('first')">首次建档</button>
              <button class="btn" type="button" :aria-pressed="supplementMode" :disabled="busy" @click="setMode('supplement')">快速补录</button>
            </div>
            <!-- 步骤条 -->
            <div class="stepper">
              <button
                v-for="s in steps"
                :key="s.key"
                type="button"
                class="step"
                :class="{
                  on: s.key === currentKey,
                  done: isStepDone(s.key),
                  locked: !isStepUnlocked(s.key),
                }"
                :disabled="completed || busy || !isStepUnlocked(s.key)"
                :title="
                  isStepUnlocked(s.key)
                    ? s.title
                    : '请先在上一步点击“下一步”解锁'
                "
                @click="goStep(s.key)"
              >
                <span class="step-no">{{ steps.indexOf(s) + 1 }}</span>
                <span class="step-txt"
                  >{{ s.nav
                  }}<small v-if="isStepDone(s.key)"
                    >{{ countOf(s.key) }} 位</small
                  ><small v-if="isStepDirty(s.key)" class="draft">未保存</small
                  ><small v-else-if="savedByKey[s.key]" class="saved"
                    >已存</small
                  ></span
                >
              </button>
            </div>
            <p v-if="!completed" class="step-help">{{ supplementMode ? '可直接选择任意星阶并搜索密探；切阶保留未保存选择，每阶单独保存。' : '后续星阶需在当前页点击「保存本页并下一步」解锁；本页未勾选密探时也可继续。' }}</p>
            <p class="quick-session-summary">本次已保存 <b>{{ sessionSavedCount }}</b> 位</p>

            <!-- 本页保存状态 -->
            <div
              v-if="pageSave.show"
              :role="pageSave.ok ? 'status' : 'alert'"
              class="page-save"
              :class="{ err: !pageSave.ok }"
            >
              <template v-if="pageSave.ok"><Check :size="16" aria-hidden="true" /> {{ pageSave.message }}</template>
              <template v-else
                >{{ pageSave.message
                }}<button
                  class="link"
                  type="button"
                  :disabled="busy"
                  @click="saveCurrentPage"
                >
                  重试
                </button></template
              >
            </div>
            <div
              v-else-if="savedByKey[currentKey]"
              class="page-save ok-static"
            >
              <Check v-if="!isStepDirty(currentKey)" :size="16" aria-hidden="true" /><span>{{ isStepDirty(currentKey) ? '本页有未保存修改，请核对预览后保存' : '本页已保存' }}</span>
            </div>

            <!-- 单页：勾选某星阶密探 + 批量修为/等级，逐页即存 -->
            <div v-if="completed" class="wiz-card quick-complete" role="status">
              <h2>快捷录入已完成</h2>
              <p>本次共保存 {{ sessionSavedCount }} 位密探到「{{ accountName }}」。</p>
              <p v-if="quickDirty">其他步骤仍有未保存选择；返回密探页前会再次确认。</p>
              <button class="btn primary" type="button" @click="goBack">返回密探页查看养成</button>
            </div>
            <div v-else class="wiz-card">
              <div class="wiz-head">
                <h2>{{ currentStep.title }}</h2>
                <p class="wiz-sub">
                  {{ currentStep.sub }}；本页的「等级 /
                  修为」{{ supplementMode && !overwriteGrowth ? '仅用于新密探；已有等级、修为保留。' : '会批量应用到已勾选的密探上。' }}保存前可核对修改预览。
                </p>
              </div>

              <!-- 批量设置条 -->
              <div v-if="TUTORIALS_ENABLED" ref="tutorialTarget" />
              <label v-if="supplementMode" class="supplement-option">
                <input v-model="overwriteGrowth" type="checkbox" :disabled="busy" />
                同时覆盖已有密探的等级、修为
              </label>
              <div class="batch-bar">
                <span class="batch-count"
                  >已勾选 <b>{{ checkedOfCurrent.length }}</b> 位</span
                >
                <div class="batch-fields">
                  <label class="bf">
                    <span>等级</span>
                    <input
                      name="level"
                      type="number"
                      v-model.number="pageForm.level"
                      min="0"
                      max="100"
                      :disabled="busy"
                      @focus="$event.target.select()"
                      @change="commitPageGrowth"
                    />
                    <i>/100</i>
                  </label>
                  <label class="bf">
                    <span>修为</span>
                    <input
                      name="elite"
                      type="number"
                      v-model.number="pageForm.elite"
                      min="0"
                      :max="maxEliteHint"
                      :disabled="busy"
                      @focus="$event.target.select()"
                      @change="commitPageGrowth"
                    />
                    <i>/{{ OPERATOR_ELITE_MAX }}</i>
                  </label>
                  <button class="mini" type="button" :disabled="busy" @click="applyPageGrowthPreset(100, 17)">
                    100级 / 修为17
                  </button>
                  <button class="mini" type="button" :disabled="busy" @click="applyPageGrowthPreset(90, 15)">
                    90级 / 修为15
                  </button>
                  <span v-if="growthSourceByKey[currentKey] === 'inherited'" class="elite-hint growth-source">
                    沿用最近设置，可单独修改
                  </span>
                </div>
                <span v-if="maxEliteHint" class="elite-hint"
                  >当前等级最高修为 {{ maxEliteHint }}</span
                >
                <span class="sp"></span>
                <button
                  class="mini"
                  type="button"
                  :disabled="busy || !blueCardCount"
                  @click="selectRarityPage(3)"
                >
                  蓝卡全选
                </button>
                <button
                  class="mini"
                  type="button"
                  :disabled="busy || !purpleCardCount"
                  @click="selectRarityPage(4)"
                >
                  紫卡全选
                </button>
                <button
                  class="mini"
                  type="button"
                  :disabled="busy"
                  @click="selectAllPage"
                >
                  全选本页
                </button>
                <button
                  class="mini"
                  type="button"
                  :disabled="busy"
                  @click="clearPage"
                >
                  清空本页
                </button>
              </div>

              <!-- 搜索 -->
              <details v-if="previewEntries.length" class="quick-preview" open>
                <summary>本阶待保存 {{ previewEntries.length }} 位 · {{ gameFilter }} · {{ accountName }}</summary>
                <p>按下列结果保存；已有命盘一、命盘二与已装备星石保留。</p>
                <p v-if="linkedOperatorNames.length">同时涉及 {{ linkedOperatorNames.join('、') }}：SP 与本体沿用等级、修为联动。</p>
                <ul tabindex="0" aria-label="密探修改前后预览"><li v-for="entry in previewEntries" :key="entry.id">{{ entryChangeText(entry) }}</li></ul>
              </details>
              <div class="op-search">
                <input
                  v-model.trim="search"
                  class="op-search-input"
                  type="search"
                  aria-label="搜索快捷录入密探名称、别名或 ID"
                  :disabled="busy"
                  placeholder="搜索名称 / 别名 / id"
                />
                <span class="op-search-count"
                  >本页 {{ pageOperators.length }} 位 · 已有数据
                  {{ hasDataOperators.length }} 位 · 目录
                  {{ catalogCount }} 位</span
                >
              </div>

              <!-- 品质 / 属性 / 职业筛选（随翻页重置） -->
              <div class="prof-filter">
                <div class="pf-row">
                  <span class="pf-label">品质</span>
                  <div class="mf-filter rarity-filter" role="group" aria-label="按品质筛选快捷录入密探">
                    <button
                      v-for="option in rarityOptions"
                      :key="option.value"
                      type="button"
                      :aria-pressed="rarityFilter === option.value"
                      :class="[option.value === 'all' ? '' : 'rarity-r' + option.value, { on: rarityFilter === option.value }]"
                      @click="rarityFilter = option.value"
                    >{{ option.label }}</button>
                  </div>
                </div>
                <div class="pf-row">
                  <span class="pf-label">属性</span>
                  <div class="mf-filter">
                    <button
                      :class="{ on: profFilter === 'all' }"
                      @click="profFilter = 'all'"
                    >
                      全部
                    </button>
                    <button
                      v-for="p in profOptions"
                      :key="p"
                      :class="{ on: profFilter === p }"
                      @click="profFilter = p"
                    >
                      {{ p }}
                    </button>
                  </div>
                </div>
                <div class="pf-row">
                  <span class="pf-label">职业</span>
                  <div class="mf-filter">
                    <button
                      :class="{ on: subProfFilter === 'all' }"
                      @click="subProfFilter = 'all'"
                    >
                      全部
                    </button>
                    <button
                      v-for="s in subProfOptions"
                      :key="s"
                      :class="{ on: subProfFilter === s }"
                      @click="subProfFilter = s"
                    >
                      {{ s }}
                    </button>
                  </div>
                </div>
              </div>

              <!-- 分组：无数据密探在前，已有数据的沉底并用分割线隔开 -->
              <template v-if="operatorGroups.length">
                <template v-for="(g, gi) in operatorGroups" :key="gi">
                  <div v-if="g.divider" class="op-divider">
                    <span>{{ g.label }}</span>
                  </div>
                  <ul class="op-list" :class="{ 'op-list-group': g.divider }">
                    <li v-for="op in g.items" :key="op.id" class="op-col">
                      <label class="op-card" :class="{ on: isChecked(op.id) }">
                        <input
                          type="checkbox"
                          class="op-check"
                          :checked="isChecked(op.id)"
                          :disabled="busy"
                          @change="toggleOperator(op.id, $event)"
                        />
                        <img
                          v-if="op.avatar"
                          class="op-avatar"
                          :src="avatarUrl(op.avatar)"
                          :alt="op.name"
                          loading="lazy"
                        />
                        <span v-else class="op-ph">{{ monogram(op) }}</span>
                        <span class="op-meta">
                          <span class="op-name">{{ op.name }}</span>
                          <span class="op-sub"
                            >{{ op.prof }} · {{ rarityLabelMap[op.rarity] || op.rarity + "星" }}</span
                          >
                        </span>
                      </label>
                    </li>
                  </ul>
                </template>
              </template>
              <div v-else class="state slim">
                没有匹配{{ filterSuffix }}的密探
              </div>

              <div class="wiz-actions">
                <button
                  class="btn ghost"
                  type="button"
                  v-if="!supplementMode"
                  :disabled="busy || stepIndex === 0"
                  @click="goStep(steps[stepIndex - 1].key)"
                >
                  上一步
                </button>
                <button
                  class="btn primary"
                  type="button"
                  :disabled="busy || !currentReady || (supplementMode && !checkedOfCurrent.length)"
                  @click="nextStep"
                >
                  {{
                    busy
                      ? "保存中…"
                      : supplementMode
                        ? "预览并保存本阶"
                        : isAwaken
                        ? "保存并完成"
                        : "保存本页并下一步"
                  }}
                </button>
              </div>
            </div>
          </template>
        </div>
      </section>

      <SiteFooter>
        <template #big>快捷录入<br /><span>首次建档 · 批量录入</span></template>
        <template #fine>
          <b>YuanHub</b> · 密探养成档案· 快捷录入<br />
          MaaYuan × 鸢BWiki × 辟雍学府 × YuanAssist 共同搭建<br />
          数据仅供参考，请以游戏内实际养成为准
        </template>
      </SiteFooter>
    </main>
  </div>
</template>

<script setup>
import QuickEntrySkeleton from '@/components/skeleton/QuickEntrySkeleton.vue'
import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { ArrowLeft, Check } from '@lucide/vue'
import { TUTORIALS_ENABLED } from "../../config/features.js";
import { useAccountListUpdates } from '../../store/accountList.js'
import { publishOperatorCurrentRead } from '../../utils/operatorEvents.js'
import { matchesOperatorQuality } from "../../utils/operatorForms.js";
import { ref, reactive, computed, watch, onMounted, onBeforeUnmount } from "vue";
import { useRouter, useRoute } from "vue-router";
import IslandSidebar from "../../components/IslandSidebar.vue";
import TutorialEntry from "../../components/TutorialEntry.vue";
import OnboardingGuide from "../../components/OnboardingGuide.vue";
import SiteFooter from "../../components/SiteFooter.vue";
import DataAccountContextBar from "../../components/DataAccountContextBar.vue";
import "../../styles/page-header.css";
import {
  getOperatorCatalog,
  listOperatorAccounts,
  getOperatorCurrent,
  importOperator,
} from "../../api/operator.js";
import { avatarUrl } from "../../api/request.js";
import { auth } from "../../store/auth.js";
import { activeAccount } from "../../store/activeAccount.js";
import { dialog } from "../../utils/dialog.js";
import { useUnsavedChanges } from "../../utils/useUnsavedChanges.js";
import { quickDraftSignature } from "../../utils/quickDraft.js";
import { AGENT_CATALOG, AGENT_PROFS } from "../../data/inventory/catalog.js";
import {
  OPERATOR_RARITY_LABELS,
  OPERATOR_RARITY_OPTIONS,
  matchesProfSubFilter,
  subProfOptions as deriveSubProfOptions,
} from "../../utils/operatorFilters.js";
import { compareOperatorIdDesc } from "../../utils/operatorAdmin.js";
import {
  OPERATOR_LEVEL_MAX,
  OPERATOR_ELITE_MAX,
  getMaxEliteForLevel,
} from "../../utils/operatorGrowthRules.js";

const router = useRouter();
const route = useRoute();

// —— 星阶常量（与后端 OperatorService.MAX_STAR_LEVEL 对齐） ——
const MAX_STAR_LEVEL = 25;
const STAR_LEVEL_AWAKEN = 31;
const NODE_RANGE = [0, 1, 2, 3, 4, 5];

// —— 步骤定义 ——
const starSteps = [
  {
    key: "1",
    nav: "1星",
    title: "选择 1 星密探",
    sub: "勾选当前为「1 星」的密探（节点 0~5）。",
  },
  {
    key: "2",
    nav: "2星",
    title: "勾选 2 星密探",
    sub: "勾选当前为「2 星」的密探（节点 0~5）。",
  },
  {
    key: "3",
    nav: "3星",
    title: "勾选 3 星密探",
    sub: "勾选当前为「3 星」的密探（节点 0~5）。",
  },
  {
    key: "4",
    nav: "4星",
    title: "勾选 4 星密探",
    sub: "勾选当前为「4 星」的密探（节点 0~5）。",
  },
  {
    key: "5",
    nav: "5星",
    title: "勾选 5 星密探",
    sub: "勾选当前为「5 星」的密探（没有小节点）。",
  },
  {
    key: "awaken",
    nav: "觉醒",
    title: "勾选 觉醒 密探",
    sub: "勾选当前已「觉醒」的密探（仅一档）。",
  },
];
const steps = starSteps;

// —— 页面状态 ——
const mode = ref(route.query.mode === "supplement" ? "supplement" : "first");
const tutorialTarget = ref(null);
const supplementMode = computed(() => mode.value === "supplement");
const overwriteGrowth = ref(false);
const stepIndex = ref(0);
const maxUnlockedStep = ref(0);
const search = ref("");
const rarityFilter = ref("all");
const profFilter = ref("all");
const subProfFilter = ref("all");
const rarityOptions = OPERATOR_RARITY_OPTIONS;
const rarityLabelMap = OPERATOR_RARITY_LABELS;
const profOptions = AGENT_PROFS;
const subProfOptions = computed(function () {
  return deriveSubProfOptions(catalogOperators.value);
});
const accounts = ref([]);
useAccountListUpdates(next => { accounts.value = next })
// 当前选中账号由 activeAccount store 记忆并持久化（跨页面导航 / 刷新不丢）
const accountId = computed({
  get: function () {
    return activeAccount.id;
  },
  set: function (v) {
    activeAccount.set(v);
  },
});
const gameFilter = computed({
  get: function () {
    return activeAccount.gameFor(accountId.value);
  },
  set: function (v) {
    activeAccount.setGame(v, accountId.value);
  },
});
const accountsLoading = ref(false);
const accountError = ref("");
const catalogLoading = ref(false);
const catalogError = ref("");
const catalogVersion = ref("");
const backendCatalog = ref(null);
const currentEntries = ref([]);
const currentLoading = ref(false);
const currentError = ref("");
const currentLoadedContext = ref("");
const importing = ref(false);
const advancing = ref(false);
const selectionPending = ref(false);
const busy = computed(() => importing.value || advancing.value || selectionPending.value);
const sessionSavedCount = ref(0);
const sessionSavedIds = new Set();
const completed = ref(false);
// 每页是否已保存过（用于步骤条“已存”标记 + 返回已保存页时的提示）
const savedByKey = reactive({});
// 本页最近一次保存结果（成功 / 失败提示）
const pageSave = reactive({ show: false, ok: false, message: "" });
let currentLoadToken = 0;
let accountLoadToken = 0;
let contextSequence = 0;
let disposed = false;
let initialized = false;
let pendingSubmission = null;
const contextDrafts = new Map();
const inactiveDraftDirty = ref(false);
const contextKey = computed(() => auth.isLoggedIn && accountId.value
  ? JSON.stringify([auth.userInfo?.id || "", accountId.value, gameFilter.value]) : "");
const currentReady = computed(() => !!contextKey.value &&
  currentLoadedContext.value === contextKey.value && !currentLoading.value && !currentError.value);
function isCurrentContext(sequence) {
  return !disposed && sequence === contextSequence;
}

// 每页：勾选集合 + 批量表单（等级 / 修为；节点不显示，默认 0）
const checkedByKey = reactive({
  1: [],
  2: [],
  3: [],
  4: [],
  5: [],
  awaken: [],
});
const formByKey = reactive({});
const growthSourceByKey = reactive({});
const latestGrowth = ref(null);
starSteps.forEach(function (s) {
  formByKey[s.key] = { elite: 1, level: 1, node: 0 };
  if (!checkedByKey[s.key]) checkedByKey[s.key] = [];
});
const draftBaselineByKey = reactive({});
starSteps.forEach(s => { draftBaselineByKey[s.key] = quickDraftSignature([], null); });
const quickDirty = computed(() => inactiveDraftDirty.value || starSteps.some(s => isStepDirty(s.key)));
const confirmQuickDiscard = useUnsavedChanges(quickDirty, "快捷录入草稿");
function draftSignature(key) {
  const signature = quickDraftSignature(checkedByKey[key], formByKey[key]);
  return checkedByKey[key]?.length && supplementMode.value
    ? JSON.stringify([signature, overwriteGrowth.value]) : signature;
}
function isStepDirty(key) {
  return draftSignature(key) !== draftBaselineByKey[key];
}

// —— 派生状态 ——
const currentStep = computed(function () {
  return steps[stepIndex.value];
});
const currentKey = computed(function () {
  return currentStep.value.key;
});
const isAwaken = computed(function () {
  return currentKey.value === "awaken";
});
const checkedOfCurrent = computed(function () {
  return checkedByKey[currentKey.value] || [];
});
const pageForm = computed(function () {
  return formByKey[currentKey.value] || { elite: 1, level: 1, node: 0 };
});

// —— 目录归一化（与密探页一致） ——
function normalizeOperator(op) {
  const rawSub = op.subProf || op.sub_prof || "";
  return {
    id: op.operatorId || op.operator_id || op.id || "",
    name: op.name || "",
    alias: op.alias || "",
    rarity: op.rarity != null ? op.rarity : 3,
    prof: Array.isArray(op.prof) ? op.prof.join("、") : op.prof || "未知",
    subProf: Array.isArray(rawSub) ? rawSub : rawSub ? [rawSub] : [],
    games: op.games || op.games_list || [],
    discs: op.discs || op.discs_list || [],
    starStones: op.starStones || op.star_stones || [],
    spOf: op.spOf || op.sp_of || "",
    avatar: op.avatar || "",
  };
}

function isSpOperator(op) {
  return !!(
    op &&
    (op.spOf || op.sp_of || /sp$/i.test(String(op.id || "")))
  );
}

const catalogOperators = computed(function () {
  if (backendCatalog.value !== null)
    return backendCatalog.value.map(normalizeOperator);
  return AGENT_CATALOG.map(function (e) {
    return {
      id: e.id,
      name: e.name,
      alias: "",
      rarity: e.rarity || 3,
      prof: e.prof || "未知",
      subProf: e.subProf || "",
      games: ["如鸢", "代号鸢"],
      discs: [],
      starStones: [],
      avatar: "",
    };
  });
});

const catalogMap = computed(function () {
  const m = {};
  catalogOperators.value.forEach(function (op) {
    m[op.id] = op;
  });
  return m;
});

const catalogCount = computed(function () {
  return catalogOperators.value.filter(function (op) {
    return matchesGame(op, gameFilter.value);
  }).length;
});

function matchesGame(item, game) {
  if (game === "all") return true;
  const games = item && (item.games || []);
  if (!games || games.length === 0) return true;
  return games.indexOf(game) !== -1;
}

const pageOperators = computed(function () {
  const q = search.value.toLowerCase();
  return catalogOperators.value
    .filter(function (op) {
      return matchesGame(op, gameFilter.value);
    })
    .filter(function (op) {
      return !isAwaken.value || !isSpOperator(op);
    })
    .filter(function (op) {
      return matchesOperatorQuality(op, rarityFilter.value);
    })
    .filter(function (op) {
      return matchesProfSubFilter(op, profFilter.value, subProfFilter.value);
    })
    .filter(function (op) {
      if (!q) return true;
      const hay = [op.name, op.alias, op.id, op.prof, op.subProf]
        .filter(Boolean)
        .join(" ")
        .toLowerCase();
      return hay.indexOf(q) !== -1;
    })
    .sort(compareOperatorIdDesc);
});

const blueCardCount = computed(function () {
  return pageOperators.value.filter(function (op) {
    return Number(op.rarity) === 3;
  }).length;
});

const purpleCardCount = computed(function () {
  return pageOperators.value.filter(function (op) {
    return Number(op.rarity) === 4;
  }).length;
});

// 筛选条件摘要（用于空态提示）
const filterSuffix = computed(function () {
  const parts = [];
  if (search.value) parts.push("「" + search.value + "」");
  parts.push("版本「" + gameFilter.value + "」");
  if (rarityFilter.value !== "all")
    parts.push("品质「" + (rarityLabelMap[rarityFilter.value] || rarityFilter.value) + "」");
  if (profFilter.value !== "all")
    parts.push("属性「" + profFilter.value + "」");
  if (subProfFilter.value !== "all")
    parts.push("职业「" + subProfFilter.value + "」");
  return parts.length ? parts.join(" · ") : "";
});

// 分组：无数据密探放前面；已有数据的沉底，用分割线隔开（仍跟随搜索 / 版本筛选）
const noDataOperators = computed(function () {
  return pageOperators.value.filter(function (op) {
    return !hasExistingData(op.id);
  });
});
const hasDataOperators = computed(function () {
  return pageOperators.value.filter(function (op) {
    return hasExistingData(op.id);
  });
});
const operatorGroups = computed(function () {
  const groups = [];
  if (noDataOperators.value.length)
    groups.push({ divider: false, items: noDataOperators.value });
  if (hasDataOperators.value.length)
    groups.push({
      divider: true,
      label: "已有养成数据 · " + hasDataOperators.value.length + " 位",
      items: hasDataOperators.value,
    });
  return groups;
});

// —— 当前养成（用于“已有”标记 + 保留命盘/星石） ——
function normalizeEntry(e) {
  e = e || {};
  return {
    huaji: e.huaji || null,
    elite: e.elite != null ? e.elite : 0,
    starLevel:
      e.starLevel != null
        ? e.starLevel
        : e.star_level != null
          ? e.star_level
          : 0,
    level: e.level != null ? e.level : 0,
    discs: e.discs || [],
    starStones: e.starStones || e.star_stones || [],
  };
}

const currentMap = computed(function () {
  const m = {};
  currentEntries.value.forEach(function (e) {
    m[e.id] = e;
  });
  return m;
});

function starLabelOf(v, op) {
  const n = Number(v) || 0;
  if (n <= 0) return "";
  if (isSpOperator(op)) return n + "星";
  if (n === STAR_LEVEL_AWAKEN) return "觉醒";
  if (n >= 25 && n <= 30) return "5星";
  if (n >= 1 && n <= 24) return (Math.floor((n - 1) / 6) + 1) + "星 · " + ((n - 1) % 6) + "节点";
  return "";
}

// —— 勾选辅助 ——
function isChecked(id) {
  return (checkedByKey[currentKey.value] || []).indexOf(id) !== -1;
}

function isStepDone(key) {
  return (checkedByKey[key] || []).length > 0;
}

function isStepUnlocked(key) {
  const idx = steps.findIndex(function (s) {
    return s.key === key;
  });
  return idx !== -1 && (supplementMode.value || idx <= maxUnlockedStep.value);
}

function countOf(key) {
  return (checkedByKey[key] || []).length;
}

function stepLabel(key) {
  const step = starSteps.find(function (s) {
    return s.key === key;
  });
  return step ? step.nav : key;
}

function previousStepFor(id, keepKey) {
  for (const s of starSteps) {
    if (s.key === keepKey) continue;
    if ((checkedByKey[s.key] || []).indexOf(id) !== -1) return s.key;
  }
  return "";
}

async function confirmOverwrite(names, fromKey, toKey) {
  if (!names.length) return true;
  const shown = names.slice(0, 5).join("、");
  const suffix = names.length > 5 ? "等 " + names.length + " 位密探" : "";
  return await dialog.confirm({
    title: "调整勾选",
    message:
      (names.length === 1 ? names[0] : shown + suffix) +
      "已在" +
      stepLabel(fromKey) +
      "选择，是否覆盖到" +
      stepLabel(toKey) +
      "？",
  });
}

function hasExistingData(id) {
  const entry = currentMap.value[id];
  return (
    !!entry &&
    (Number(entry.level) > 0 ||
      Number(entry.elite) > 0 ||
      Number(entry.starLevel) > 0 ||
      (Array.isArray(entry.discs) && entry.discs.length > 0) ||
      (Array.isArray(entry.starStones) && entry.starStones.length > 0))
  );
}

function removeFromOtherSteps(ids, keepKey) {
  const idSet = new Set(ids);
  starSteps.forEach(function (s) {
    if (s.key === keepKey) return;
    checkedByKey[s.key] = (checkedByKey[s.key] || []).filter(function (id) {
      return !idSet.has(id);
    });
  });
}

async function toggleOperator(id, event) {
  const checkbox = event && event.target;
  if (busy.value || !currentReady.value) {
    if (checkbox) checkbox.checked = isChecked(id);
    return;
  }
  const sequence = contextSequence;
  const key = currentKey.value;
  const selected = checkbox?.checked;
  if (checkbox) checkbox.checked = isChecked(id);
  if (selected) await selectPageIds([id]);
  else checkedByKey[key] = checkedByKey[key].filter(item => item !== id);
  if (isCurrentContext(sequence) && checkbox) checkbox.checked = isChecked(id);
}

async function selectPageIds(ids, batch = false) {
  if (busy.value || !currentReady.value) return;
  const sequence = contextSequence;
  const key = currentKey.value;
  const cur = checkedByKey[key] || [];
  let toAdd = ids.filter(id => !cur.includes(id));
  const conflicts = toAdd.filter(id => previousStepFor(id, key));
  selectionPending.value = true;
  try {
    if (conflicts.length) {
      if (batch) {
        const names = conflicts.slice(0, 5).map(id => catalogMap.value[id]?.name || id).join('、');
        const { value } = await dialog.choose({
          title: '批量调整勾选',
          message: '有 ' + conflicts.length + ' 位密探已在其他星阶勾选（' + names + (conflicts.length > 5 ? '等' : '') + '）。关闭弹窗将取消本次全选。',
          choices: [
            { value: 'skip', label: '跳过全部已选', description: '保留原星阶勾选，仅选中剩余未分配密探。' },
            { value: 'overwrite', label: '覆盖全部', description: '将这些密探统一移到' + stepLabel(key) + '，同时选中其余密探。', tone: 'danger' },
          ],
        });
        if (!isCurrentContext(sequence) || !value) return;
        if (value === 'skip') toAdd = toAdd.filter(id => !conflicts.includes(id));
      } else {
        const id = conflicts[0];
        const ok = await confirmOverwrite([catalogMap.value[id]?.name || id], previousStepFor(id, key), key);
        if (!isCurrentContext(sequence) || !ok) return;
      }
    }
    if (!isCurrentContext(sequence) || !toAdd.length) return;
    removeFromOtherSteps(toAdd, key);
    checkedByKey[key] = Array.from(new Set(cur.concat(toAdd)));
  } finally {
    if (isCurrentContext(sequence)) selectionPending.value = false;
  }
}

async function selectRarityPage(rarity) {
  const ids = pageOperators.value
    .filter(function (op) {
      return Number(op.rarity) === Number(rarity);
    })
    .map(function (op) {
      return op.id;
    });
  await selectPageIds(ids, true);
}

async function selectAllPage() {
  const ids = pageOperators.value.map(function (op) {
    return op.id;
  });
  await selectPageIds(ids, true);
}

async function clearPage() {
  if (busy.value || !currentReady.value) return;
  const sequence = contextSequence;
  const key = currentKey.value;
  const ids = pageOperators.value.map(op => op.id);
  const selectedCount = checkedByKey[key].filter(id => ids.includes(id)).length;
  if (!selectedCount) return;
  selectionPending.value = true;
  try {
    const confirmed = await dialog.confirm({
      title: '清空本页选择？',
      message: '将取消当前筛选下 ' + selectedCount + ' 位密探的勾选。',
      type: 'danger', confirmText: '确认清空', cancelText: '保留选择',
    });
    if (confirmed && isCurrentContext(sequence)) checkedByKey[key] = checkedByKey[key].filter(id => !ids.includes(id));
  } finally {
    if (isCurrentContext(sequence)) selectionPending.value = false;
  }
}

const maxEliteHint = computed(function () {
  const f = pageForm.value;
  if (!f) return "";
  return getMaxEliteForLevel(f.level);
});

function clampInt(v, max) {
  return Math.max(0, Math.min(max, Math.trunc(Number(v) || 0)));
}

function commitPageGrowth() {
  const key = currentKey.value;
  const f = formByKey[key];
  f.level = clampInt(f.level, OPERATOR_LEVEL_MAX);
  f.elite = clampInt(f.elite, getMaxEliteForLevel(f.level));
  f.node = clampInt(f.node, NODE_RANGE[NODE_RANGE.length - 1]);
  growthSourceByKey[key] = "edited";
  latestGrowth.value = { level: f.level, elite: f.elite };
}

function applyPageGrowthPreset(level, elite) {
  Object.assign(pageForm.value, { level, elite });
  commitPageGrowth();
}

function starLabelForStep(s, node) {
  if (s.key === "awaken") return "觉醒";
  if (Number(s.key) === 5) return "5 星";
  return Number(s.key) + " 星 · " + (node == null ? 0 : node) + "节点";
}

// —— 组装某页待导入条目（保留已有命盘 / 星石） ——
function buildPageEntries(key) {
  const ids = checkedByKey[key] || [];
  const f = formByKey[key] || { elite: 1, level: 1, node: 0 };
  return ids
    .map(function (id) {
      const op = catalogMap.value[id];
      if (!op) return null;
      const existing = currentMap.value[id] || {};
      const keepGrowth = supplementMode.value && !overwriteGrowth.value && !!currentMap.value[id];
      const level = keepGrowth ? existing.level : clampInt(f.level, OPERATOR_LEVEL_MAX);
      const elite = keepGrowth ? existing.elite : Math.min(
        clampInt(f.elite, OPERATOR_ELITE_MAX),
        getMaxEliteForLevel(level),
      );
      const isSp = isSpOperator(op);
      if ((isSp && key === "awaken") || (!isSp && Number(op.rarity) === 3 && ["5", "awaken"].includes(key))) return null;
      const starLevel = isSp
        ? clampInt(Number(key), 5)
        : key === "awaken"
          ? STAR_LEVEL_AWAKEN
          : Number(key) === 5 ? 25 : 6 * (Number(key) - 1) + (f.node == null ? 0 : f.node) + 1;
      return {
        starKey: key,
        starLabel: isSp ? key + "星" : starLabelForStep({ key: key }, f.node),
        id: id,
        name: op.name || id,
        elite: elite,
        starLevel: starLevel,
        level: level,
        keepGrowth,
        discs: existing.discs || [],
        starStones: existing.starStones || [],
        rarity: op.rarity,
        prof: op.prof ? op.prof.split("、") : [],
        subProf: Array.isArray(op.subProf)
          ? op.subProf
          : op.subProf
            ? op.subProf.split("、")
            : [],
        games: op.games || [],
      };
    })
    .filter(Boolean);
}

const saveGame = computed(function () {
  return gameFilter.value;
});

const accountName = computed(function () {
  const hit = accounts.value.find(function (a) {
    return a.id === accountId.value;
  });
  return (hit && hit.name) || "";
});
const previewEntries = computed(() => currentReady.value ? buildPageEntries(currentKey.value) : []);
const linkedOperatorNames = computed(() => {
  const selected = new Set(previewEntries.value.map(entry => entry.id));
  const linked = new Set();
  for (const entry of previewEntries.value) {
    const baseId = catalogMap.value[entry.id]?.spOf;
    if (baseId && !selected.has(baseId)) linked.add(baseId);
    for (const op of catalogOperators.value) {
      if (op.spOf === entry.id && !selected.has(op.id)) linked.add(op.id);
    }
  }
  return [...linked].map(id => catalogMap.value[id]?.name || id);
});
function entryChangeText(entry) {
  const old = currentMap.value[entry.id];
  const before = old
    ? "Lv" + old.level + " / 修为" + old.elite + " / " + (starLabelOf(old.starLevel, catalogMap.value[entry.id]) || "未拥有")
    : "未建档";
  return entry.name + "：" + before + " → Lv" + entry.level + " / 修为" + entry.elite + " / " + entry.starLabel;
}

function saveGrowthSummary(entries) {
  const groups = new Map();
  let defaultCount = 0;
  for (const entry of entries) {
    const label = entry.keepGrowth ? "保留已有等级" : `Lv${entry.level} / 修为${entry.elite}`;
    groups.set(label, (groups.get(label) || 0) + 1);
    if (!entry.keepGrowth && entry.level === 1 && entry.elite === 1) defaultCount += 1;
  }
  const summary = entries.length === 1
    ? entryChangeText(entries[0])
    : `将保存 ${entries.length} 位密探：${[...groups].map(([label, count]) => `${label} ×${count}`).join("，")}`;
  return defaultCount
    ? `${summary}\n其中 ${defaultCount} 位仍为默认 Lv1 / 修为1，确认无误再保存。`
    : summary;
}

// —— 导航 ——
function enterStep(index) {
  if (index === stepIndex.value) return;
  const key = steps[index].key;
  // 已勾选或已保存的页面不再被后续设置改写，避免返回时等级悄悄变化。
  if (latestGrowth.value && growthSourceByKey[key] !== "edited" && !savedByKey[key] && !checkedByKey[key]?.length) {
    Object.assign(formByKey[key], latestGrowth.value);
    growthSourceByKey[key] = "inherited";
  }
  stepIndex.value = index;
}

function goStep(key) {
  const idx = steps.findIndex(function (s) {
    return s.key === key;
  });
  if (busy.value || idx === -1 || (!supplementMode.value && idx > maxUnlockedStep.value)) return;
  enterStep(idx);
  if (!supplementMode.value) resetFilters();
  pageSave.show = false;
}

function resetFilters() {
  search.value = "";
  rarityFilter.value = "all";
  profFilter.value = "all";
  subProfFilter.value = "all";
}

function setMode(value) {
  if (busy.value) return;
  mode.value = value;
  completed.value = false;
  if (value === "first") enterStep(Math.min(stepIndex.value, maxUnlockedStep.value));
  pendingSubmission = null;
  pageSave.show = false;
}

// 「保存本页并下一步」：先保存当前页，成功后再翻页；觉醒页由用户确认结果后离开。
async function nextStep() {
  if (busy.value) return;
  const sequence = contextSequence;
  const index = stepIndex.value;
  advancing.value = true;
  try {
    const ok = await saveCurrentPage();
    if (!ok || !isCurrentContext(sequence) || supplementMode.value) return;
    if (index >= steps.length - 1) {
      completed.value = true;
      return;
    }
    maxUnlockedStep.value = Math.max(maxUnlockedStep.value, index + 1);
    enterStep(index + 1);
    resetFilters();
  } finally {
    if (isCurrentContext(sequence)) advancing.value = false;
  }
}

// —— 数据加载 ——
const beginOperators = useCatalogUpdates('operator', data => {
  backendCatalog.value =
    data && Array.isArray(data.operators) ? data.operators : null;
  catalogVersion.value = (data && data.catalog_version) || "";
})

async function loadCatalog() {
  const acceptOperators = beginOperators()
  catalogLoading.value = true;
  catalogError.value = "";
  try {
    const data = await getOperatorCatalog();
    if (disposed) return;
    acceptOperators(data)
  } catch (err) {
    if (disposed) return;
    backendCatalog.value = null;
    catalogError.value = humanErr(err, "图鉴加载失败，当前显示本地兜底目录");
  } finally {
    if (!disposed) catalogLoading.value = false;
  }
}

async function loadAccounts() {
  const token = ++accountLoadToken;
  const userId = auth.userInfo?.id;
  const requestedAccountId = accountId.value;
  const valid = () => !disposed && token === accountLoadToken && auth.isLoggedIn && auth.userInfo?.id === userId;
  if (!auth.isLoggedIn) {
    accounts.value = [];
    return;
  }
  accountsLoading.value = true;
  accountError.value = "";
  try {
    const list = await listOperatorAccounts();
    if (!valid()) return;
    accounts.value = Array.isArray(list) ? list : [];
    activeAccount.syncAccounts(accounts.value);
    // 优先级：入口携带的 ?account= > activeAccount 记住的账号 > 第一个
    const queryId = !initialized && accountId.value === requestedAccountId ? route.query.account : null;
    const rememberedId = accounts.value.some(function (a) {
      return a.id === activeAccount.id;
    })
      ? activeAccount.id
      : "";
    const candidate =
      queryId &&
      accounts.value.some(function (a) {
        return a.id === queryId;
      })
        ? queryId
        : rememberedId || (accounts.value.length ? accounts.value[0].id : "");
    if (accountId.value !== candidate) accountId.value = candidate;
  } catch (err) {
    if (!valid()) return;
    accountError.value = humanErr(err, "子账号加载失败");
  } finally {
    if (valid()) accountsLoading.value = false;
  }
}

async function reloadCurrent() {
  const loadToken = ++currentLoadToken;
  const sequence = contextSequence;
  const requestedContext = contextKey.value;
  const valid = () => isCurrentContext(sequence) && loadToken === currentLoadToken && contextKey.value === requestedContext;
  currentLoadedContext.value = "";
  currentError.value = "";
  currentEntries.value = [];
  currentLoading.value = false;
  if (!requestedContext) return false;
  const requestedAccountId = accountId.value;
  const requestedGame = gameFilter.value;
  const ownerId = auth.userInfo?.id;
  currentLoading.value = true;
  try {
    const data = await getOperatorCurrent({
      accountId: requestedAccountId,
      game: requestedGame,
    });
    if (!valid()) return false;
    const list = Array.isArray(data) ? data : data ? [data] : [];
    const combined = {};
    list.forEach(function (doc) {
      const entriesObj = doc && doc.entries ? doc.entries : {};
      Object.keys(entriesObj).forEach(function (id) {
        combined[id] = normalizeEntry(entriesObj[id]);
      });
    });
    currentEntries.value = Object.keys(combined).map(function (id) {
      return Object.assign({ id: id }, combined[id]);
    });
    currentLoadedContext.value = requestedContext;
    publishOperatorCurrentRead({ ownerId, accountId: requestedAccountId, game: requestedGame, data });
    return true;
  } catch (err) {
    if (valid()) currentError.value = humanErr(err, "已有养成加载失败，暂不能保存；请重试以保护命盘和星石");
    return false;
  } finally {
    if (valid()) currentLoading.value = false;
  }
}

function buildSubmissionDocument(entries, account, game) {
  const now = new Date().toISOString();
  return {
    format: "myshare-operator-exchange",
    version: 2,
    exported_at: now,
    catalog_version: catalogVersion.value || "",
    producer: { platform: "yuanhub", version: "1" },
    accounts: [{ id: account.id, name: account.name }],
    records: [
      {
        account_id: account.id,
        record_id:
          "yuanhub:quick:" +
          Date.now() +
          ":" +
          Math.random().toString(16).slice(2, 8),
        record_type: "operator_snapshot",
        game: game,
        effective_at: now,
        snapshot_scope: "listed",
        entries: entries.map(function (e) {
          return {
            id: e.id,
            name: e.name || undefined,
            alias: undefined,
            rarity: e.rarity,
            prof: e.prof,
            subProf: e.subProf,
            games: e.games,
            elite: e.elite,
            starLevel: e.starLevel,
            level: e.level,
            discs: e.discs,
            starStones: e.starStones,
          };
        }),
      },
    ],
  };
}

// —— 逐页保存：一页一导入（一页即存，不再攒到最后一次导入） ——
async function saveCurrentPage() {
  if (importing.value || selectionPending.value || !currentReady.value) return false;
  if (!auth.isLoggedIn) {
    router.push("/login");
    return false;
  }
  if (!accountId.value) {
    pageSave.show = true;
    pageSave.ok = false;
    pageSave.message = "请先选择游戏账号；尚未创建时，请前往「账号与连接码」。";
    return false;
  }
  const key = currentKey.value;
  let entries = buildPageEntries(key);
  if (!entries.length) {
    // 本页未勾选：不导入，直接放行（不计入已保存）
    return true;
  }
  const account = accounts.value.find(function (a) {
    return a.id === accountId.value;
  });
  if (!account || accountError.value || accountsLoading.value) return false;
  const sequence = contextSequence;
  const game = saveGame.value;
  const signature = draftSignature(key);
  const fingerprint = JSON.stringify([contextKey.value, key, mode.value, signature]);
  let doc;
  importing.value = true;
  try {
    if (pendingSubmission?.fingerprint === fingerprint) {
      // 网络结果不确定时重放已确认的完整请求，不生成新的幂等 ID。
      doc = pendingSubmission.doc;
      entries = pendingSubmission.entries;
    } else {
      if (!(await reloadCurrent()) || !isCurrentContext(sequence)) return false;
      entries = buildPageEntries(key);
      if (!entries.length) return false;
      doc = buildSubmissionDocument(entries, account, game);
      const confirmed = await dialog.confirm({
        title: "确认保存本页",
        message: "目标账号：" + game + " · " + account.name + "\n" +
          saveGrowthSummary(entries) +
          "\n保留已有命盘一、命盘二和已装备星石。" +
          (linkedOperatorNames.value.length ? "\n同时涉及 " + linkedOperatorNames.value.slice(0, 3).join('、') +
            (linkedOperatorNames.value.length > 3 ? "等 " + linkedOperatorNames.value.length + " 位" : "") + "：SP 与本体联动等级、修为。" : "") +
          (supplementMode.value && !overwriteGrowth.value ? "\n已有等级、修为保留；新密探使用本页设置。" : "\n等级、修为和星阶将按上述结果覆盖。"),
        confirmText: "确认保存", cancelText: "返回修改",
      });
      if (!confirmed || !isCurrentContext(sequence) || !currentReady.value || signature !== draftSignature(key)) return false;
      pendingSubmission = { fingerprint, doc, entries };
    }
    const result = await importOperator(doc);
    if (!isCurrentContext(sequence)) return false;
    if (Number(result?.superseded) > 0 ||
        Number(result?.accepted || 0) + Number(result?.duplicates || 0) !== doc.records.length) {
      pendingSubmission = null;
      pageSave.show = true;
      pageSave.ok = false;
      pageSave.message = "本次记录未应用到当前档案，草稿已保留；请核对最新数据后重新保存。";
      await reloadCurrent();
      return false;
    }
    pendingSubmission = null;
    draftBaselineByKey[key] = signature;
    entries.forEach(entry => sessionSavedIds.add(entry.id));
    sessionSavedCount.value = sessionSavedIds.size;
    savedByKey[key] = true;
    pageSave.show = true;
    pageSave.ok = true;
    pageSave.message =
      "「" + stepLabel(key) + "」本页已保存 " +
      entries.length +
      " 位到「" +
      account.name +
      "」" +
      " · 版本「" + game + "」" +
      (result.warnings?.length ? "；提示：" + result.warnings.join("；") : "");
    // 重新拉取当前养成数据，让「已有数据」分组与“已有”标记即时更新
    await reloadCurrent();
    return true;
  } catch (err) {
    if (!isCurrentContext(sequence)) return false;
    pageSave.show = true;
    pageSave.ok = false;
    pageSave.message =
      "「" + stepLabel(key) + "」保存失败：" + humanErr(err, "导入失败");
    return false;
  } finally {
    if (isCurrentContext(sequence)) importing.value = false;
  }
}

function goBack() {
  router.push("/operator");
}

function monogram(e) {
  const s = String(e.name || e.id || "?");
  return Array.from(s)[0] || "?";
}

function humanErr(err, fallback) {
  fallback = fallback || "操作失败，请刷新后重试；仍失败时请反馈。";
  if (!err) return fallback;
  const msg = err.message;
  if (/Failed to fetch|NetworkError|fetch/i.test(msg))
    return "网络异常，请稍后重试";
  if (["schema_validation_failed", "invalid_training_workspace", "invalid_combat_stats"].includes(err.code)) {
    const detail = err.payload?.error ?? err.payload?.data?.error;
    const fieldPath = detail?.fieldPath ?? detail?.field_path;
    const field = typeof fieldPath === "string" ? fieldPath.split(".").pop().toLowerCase() : "";
    if (field === "level") return "等级超出允许范围，请刷新后核对";
    if (field === "elite") return "修为超出当前等级允许的上限，请刷新后核对";
  }
  return typeof msg === "string" && /[一-鿿]/.test(msg) ? msg : fallback;
}

function captureDraft() {
  return {
    checked: JSON.parse(JSON.stringify(checkedByKey)),
    forms: JSON.parse(JSON.stringify(formByKey)),
    growthSources: { ...growthSourceByKey }, latestGrowth: latestGrowth.value,
    baselines: { ...draftBaselineByKey }, saved: { ...savedByKey },
    index: stepIndex.value, unlocked: maxUnlockedStep.value, completed: completed.value,
    ids: [...sessionSavedIds], mode: mode.value, overwrite: overwriteGrowth.value,
    search: search.value, rarity: rarityFilter.value, prof: profFilter.value, subProf: subProfFilter.value,
    submission: pendingSubmission,
  };
}

function restoreDraft(draft) {
  for (const step of steps) {
    checkedByKey[step.key] = draft?.checked[step.key] || [];
    formByKey[step.key] = draft?.forms[step.key] || { elite: 1, level: 1, node: 0 };
    growthSourceByKey[step.key] = draft?.growthSources?.[step.key];
    draftBaselineByKey[step.key] = draft?.baselines[step.key] || quickDraftSignature([], null);
    savedByKey[step.key] = draft?.saved[step.key] || false;
  }
  latestGrowth.value = draft?.latestGrowth ?? null;
  stepIndex.value = draft?.index || 0;
  maxUnlockedStep.value = draft?.unlocked || 0;
  completed.value = draft?.completed || false;
  sessionSavedIds.clear();
  draft?.ids.forEach(id => sessionSavedIds.add(id));
  sessionSavedCount.value = sessionSavedIds.size;
  mode.value = draft?.mode || (route.query.mode === "supplement" ? "supplement" : "first");
  overwriteGrowth.value = draft?.overwrite || false;
  search.value = draft?.search || "";
  rarityFilter.value = draft?.rarity || "all";
  profFilter.value = draft?.prof || "all";
  subProfFilter.value = draft?.subProf || "all";
  pendingSubmission = draft?.submission || null;
}

function storedDraftIsDirty(draft) {
  return steps.some(step => {
    const raw = quickDraftSignature(draft.checked[step.key], draft.forms[step.key]);
    const signature = draft.mode === 'supplement' && draft.checked[step.key]?.length
      ? JSON.stringify([raw, draft.overwrite]) : raw;
    return signature !== draft.baselines[step.key];
  });
}

watch(
  () => [auth.isLoggedIn, auth.userInfo?.id, accountId.value, gameFilter.value],
  (next, previous) => {
    const previousKey = previous[0] && previous[2] ? JSON.stringify([previous[1] || "", previous[2], previous[3]]) : "";
    const userChanged = next[0] !== previous[0] || next[1] !== previous[1];
    if (userChanged) contextDrafts.clear();
    else if (previousKey) contextDrafts.set(previousKey, captureDraft());
    contextSequence += 1;
    currentLoadToken += 1;
    currentLoadedContext.value = "";
    currentEntries.value = [];
    currentError.value = "";
    currentLoading.value = false;
    importing.value = advancing.value = selectionPending.value = false;
    pageSave.show = false;
    const draft = contextDrafts.get(contextKey.value);
    contextDrafts.delete(contextKey.value);
    inactiveDraftDirty.value = [...contextDrafts.values()].some(storedDraftIsDirty);
    restoreDraft(draft);
    if (userChanged) {
      accountLoadToken += 1;
      accounts.value = [];
      accountsLoading.value = false;
      accountError.value = "";
      if (initialized && next[0]) {
        const token = accountLoadToken + 1;
        void loadAccounts().then(() => {
          if (!disposed && token === accountLoadToken && auth.isLoggedIn && auth.userInfo?.id === next[1]) void reloadCurrent();
        });
      }
    } else if (initialized && !accountsLoading.value) void reloadCurrent();
  },
  { flush: "sync" },
);

onMounted(async function () {
  const token = accountLoadToken + 1;
  await Promise.all([loadCatalog(), loadAccounts()]);
  if (disposed) return;
  initialized = true;
  if (auth.isLoggedIn && token !== accountLoadToken) await loadAccounts();
  if (disposed) return;
  await reloadCurrent();
});
onBeforeUnmount(() => {
  disposed = true;
  contextSequence += 1;
  currentLoadToken += 1;
  accountLoadToken += 1;
  contextDrafts.clear();
  pendingSubmission = null;
});
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
/* —— 复用全局 CSS 变量（不新增色值），对齐密探页版式 —— */
.quick-mode-context { color: var(--ink-60); }
.quick-save-guidance { color: var(--ink-60); }
.quick-main button:focus-visible, .quick-main input:focus-visible, .quick-main summary:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
.quick-session-summary { color: var(--ink-60); }
.entry-mode .btn { border: 1px solid var(--line); background: var(--surface); color: var(--theme-strong-text, var(--tea)); }
.entry-mode .btn[aria-pressed="true"] { background: var(--tea); color: var(--on-strong); }
.supplement-option { color: var(--ink); }
.quick-preview { border: 1px solid var(--line); border-radius: 12px; }
.quick-preview summary { cursor: pointer; }
.quick-preview p { color: var(--ink-60); }

/* ---- 步骤条 ---- */
.stepper {
  border: 0;
  border-radius: 0;
  background: transparent;
  scrollbar-color: var(--line) transparent;
}
.step {
  border: 1.5px solid var(--line);
  background: var(--surface);
  color: var(--ink-60);
  border-radius: 14px;
  cursor: pointer;
  transition: all 0.3s var(--ease);
}
.step:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.step.locked {
  background: var(--paper);
  border-style: dashed;
}
.step-help {
  color: var(--ink-60);
}
.step .step-no {
  border-radius: 50%;
  background: var(--paper);
  border: 1.5px solid var(--line);
  color: var(--ink-60);
}
.step .step-txt small {
  color: var(--ink-35);
}
.step .step-txt small.saved {
  color: var(--theme-accent-text, var(--accent-strong));
}
.step.done {
  border-color: var(--yellow-deep);
  background: var(--yellow);
}
.step.done .step-no {
  border-color: var(--yellow-deep);
  background: var(--surface);
}
.step.on {
  background: var(--tea);
  border-color: var(--tea);
  color: var(--on-strong);
}
.step.on .step-no {
  background: var(--theme-wash-strong, rgba(255, 255, 255, 0.16));
  border-color: var(--theme-line, rgba(255, 255, 255, 0.35));
  color: var(--on-strong);
}
.step.on .step-txt small {
  color: rgba(255, 248, 236, 0.8);
}
.step:not(.on):hover {
  border-color: var(--accent);
  color: var(--ink);
}

/* ---- 向导卡片 ---- */
.wiz-card {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 24px;
}
.wiz-head {
  border-bottom: 1.5px dashed var(--line);
}
.wiz-head h2, .quick-complete h2 {
  color: var(--ink);
}
.wiz-sub {
  color: var(--ink-60);
}

/* ---- 本页保存状态 ---- */
.page-save {
  border-radius: 12px;
  background: var(--theme-wash, rgba(215, 137, 53, 0.14));
  border: 1.5px solid var(--theme-line, rgba(215, 137, 53, 0.45));
  color: var(--ink);
}
.page-save.ok-static {
  background: var(--paper);
  border: 1.5px solid var(--line);
  color: var(--ink-60);
}
.page-save.err {
  background: var(--theme-danger-wash, rgba(166, 81, 74, 0.14));
  border: 1.5px solid var(--theme-danger-line, rgba(166, 81, 74, 0.4));
  color: var(--theme-danger-text, var(--rouge));
}
.page-save .link {
  background: none;
  border: none;
  color: var(--theme-accent-text, var(--accent-strong));
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 3px;
}
.page-save .link:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

/* ---- 批量设置条 ---- */
.batch-bar {
  background: var(--paper);
  border: 1.5px solid var(--line);
  border-radius: 14px;
}
.batch-count {
  color: var(--ink);
}
.batch-count b {
  color: var(--theme-accent-text, var(--accent-strong));
}
.bf {
  color: var(--ink-60);
  background: var(--surface);
  border: 1.5px solid var(--line);
  border-radius: 10px;
}
.bf input {
  border: none;
  background: transparent;
  color: var(--ink);
  outline: none;
  -moz-appearance: textfield;
}
.bf input::-webkit-outer-spin-button,
.bf input::-webkit-inner-spin-button {
  -webkit-appearance: none;
}
.bf i {
  color: var(--ink-35);
}
.elite-hint {
  color: var(--ink-35);
}
.growth-source {
  flex-basis: 100%;
  color: var(--ink-60);
}
.mini {
  border: 1.5px solid var(--line);
  background: var(--surface);
  color: var(--ink-60);
  border-radius: 999px;
  cursor: pointer;
  transition: all 0.25s;
}
.mini:hover:not(:disabled) {
  border-color: var(--ink);
  color: var(--ink);
}
.mini:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

/* ---- 搜索 ---- */
.op-search-input {
  border: 1.5px solid var(--line);
  border-radius: 10px;
  color: var(--ink);
  background: var(--paper);
  outline: none;
  transition: border-color 0.3s;
}
.op-search-input:focus {
  border-color: var(--theme-focus, var(--accent));
}
.op-search-count {
  color: var(--ink-35);
}

/* ---- 属性 / 职业 筛选行 ---- */
.prof-filter {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 14px;
}
.pf-label {
  color: var(--ink);
}
.mf-filter {
  background: var(--theme-wash, rgba(73, 59, 44, 0.06));
  border-radius: 10px;
}
.mf-filter button {
  border: none;
  background: transparent;
  border-radius: 7px;
  cursor: pointer;
  color: var(--ink-60);
  transition: all 0.3s var(--ease);
}
.mf-filter button.on {
  background: var(--surface);
  color: var(--theme-accent-text, var(--accent-strong));
  box-shadow: 0 1px 4px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16);
}
.rarity-filter button.rarity-r3.on {
  background: color-mix(in srgb, var(--theme-info-bg, #99b5cf) 34%, var(--surface));
  color: var(--theme-info-text, #47647d);
}
.rarity-filter button.rarity-r4.on {
  background: color-mix(in srgb, var(--theme-purple-bg, #8672b2) 25%, var(--surface));
  color: var(--theme-purple-text, #62508b);
}
.rarity-filter button.rarity-r5.on {
  background: color-mix(in srgb, var(--yellow) 62%, var(--surface));
  color: var(--theme-accent-text, var(--accent-strong));
}
.mf-filter button:hover:not(.on) {
  color: var(--ink);
}

/* ---- 密探勾选卡片 ---- */
.op-card {
  border: 1.5px solid var(--line);
  background: var(--paper);
  border-radius: 12px;
  cursor: pointer;
  transition: all 0.25s;
}
.op-card:hover {
  border-color: var(--accent);
  box-shadow: 0 10px 22px -14px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.3);
}
.op-card.on {
  background: var(--yellow);
  border-color: var(--yellow-deep);
}
.op-check {
  accent-color: var(--accent-strong);
  cursor: pointer;
}
.op-ph {
  border-radius: 10px;
  background: var(--surface);
  border: 1.5px solid var(--line);
  color: var(--ink-35);
}
.op-avatar {
  border-radius: 10px;
  background: var(--surface);
  border: 1.5px solid var(--line);
}
.op-card.on .op-ph {
  border-color: var(--yellow-deep);
  color: var(--ink);
}
.op-card.on .op-avatar {
  border-color: var(--yellow-deep);
}
.op-name {
  color: var(--ink);
}
.op-sub {
  color: var(--ink-60);
}

/* ---- 分割线：已有数据的密探与无数据区隔开 ---- */
.op-divider::before,
.op-divider::after {
  content: "";
  background: repeating-linear-gradient(
    90deg,
    var(--line) 0 6px,
    transparent 6px 12px
  );
}
.op-divider span {
  color: var(--ink-60);
  background: var(--paper);
  border: 1.5px solid var(--line);
  border-radius: 999px;
}

/* ---- 底部操作 ---- */
.btn {
  border-radius: 12px;
  cursor: pointer;
  transition: all 0.35s var(--ease);
  border: none;
}
.btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.btn.ghost {
  background: var(--paper);
  border: 1.5px solid var(--line);
  color: var(--ink);
}
.btn.ghost:hover:not(:disabled) {
  background: var(--cream);
  color: var(--ink);
}
.btn.primary {
  background: var(--tea);
  color: var(--on-strong);
}
.btn.primary:hover:not(:disabled) {
  background: var(--accent);
  color: #fff;
}

.state {
  background: var(--surface);
  border: 1.5px dashed var(--line);
  border-radius: 20px;
  color: var(--ink-35);
}
.state.err {
  color: var(--ink-60);
}
.state .link {
  background: none;
  border: none;
  color: var(--theme-accent-text, var(--accent));
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 3px;
}
.state.slim {
  border-radius: 14px;
}
</style>
<style scoped src="./operatorQuickDesktop.css"></style>
<style scoped src="./operatorQuickMobile.css"></style>
