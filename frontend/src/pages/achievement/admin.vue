<template>
  <div class="page-achievement-admin">
    <IslandSidebar />
    <main id="main-content">
      <header class="page-header page-header--mobile-context page-header--keep-description">
        <div class="wrap">
          <router-link class="page-header-back" to="/manage" aria-label="返回管理工作台">返回管理工作台</router-link>
          <h1 class="page-header-title">成就目录管理</h1>
          <p class="page-header-description">导入或编辑成就，确认发布后玩家即可记录自己的完成状态。</p>
        </div>
      </header>
      <div class="wrap catalog-admin">
        <p v-if="!permitted" role="alert">需要成就目录管理权限。</p>
        <template v-else>
          <div v-if="error" ref="errorSummary" class="message error" role="alert" tabindex="-1">{{ error }}<a v-if="firstRewardError" :href="'#reward-item-' + firstRewardError.index" @click.prevent="openRewardError">检查「{{ firstRewardError.entry.name || '未命名成就' }}」奖励第 {{ firstRewardError.index + 1 }} 行</a></div>
          <p v-if="notice" class="message" role="status">{{ notice }}</p>
          <div class="catalog-workbar">
            <div class="game-segment" role="group" aria-label="选择目录游戏">
              <button v-for="name in games" :key="name" :aria-pressed="game === name" :disabled="busy" @click="switchGame(name)">{{ name }}</button>
            </div>
            <div class="catalog-status">
              <template v-if="data && draft">
                <strong :class="{ dirty }">{{ dirty ? '有未保存修改' : '草稿已保存' }} · {{ savedDraftMatchesPublished ? '与已发布一致' : '有待发布变更' }}</strong>
                <small>已发布 {{ publishedEntries.length }} · 草稿 {{ activeEntries.length }} · 修订 {{ data.revision }}</small>
              </template>
              <span v-if="busy" role="status">处理中…</span>
            </div>
            <div class="workbar-actions">
              <button :disabled="busy" @click="reload">重新读取</button>
              <fieldset v-if="data && draft" class="workbar-controls" :disabled="compatibilityIssues.length > 0">
                <router-link class="suggestions-link" to="/achievement/admin/suggestions">审核玩家投稿</router-link>
                <button :aria-expanded="showCategories" :disabled="busy || dirty" @click="showCategories = !showCategories">分类管理</button>
                <button :class="{ primary: !dirty }" :disabled="busy || dirty" @click="previewPublication()">预览发布</button>
                <button :class="{ primary: dirty }" :disabled="busy || !dirty" :title="dirty ? '新增、导入或发布前，请先保存草稿。' : undefined" @click="save">保存草稿</button>
              </fieldset>
            </div>
          </div>
          <template v-if="data && draft">
            <section v-if="compatibilityIssues.length" class="message error" role="alert">
              <p>旧目录含待核对资料，当前只读。请导出原始文档，核对旧奖励、扩展字段或小数口径后另行迁移；不会自动删除资料。</p>
              <details><summary>兼容问题 {{ compatibilityIssues.length }} 项</summary><p v-for="(issue, i) in compatibilityIssues" :key="i">{{ issue }}</p></details>
              <button :disabled="busy" @click="download('legacy')">导出旧目录原始文档</button>
            </section>
            <fieldset class="catalog-controls" :disabled="compatibilityIssues.length > 0">
            <div v-if="missingRewardEntryCount > 0" class="message error reward-warning" role="alert">
              <p>奖励字典缺少 {{ missingRewardEntryCount }} 条成就引用的物品，保存草稿会被拦截。请先上传当前游戏的奖励配置。</p>
              <button type="button" :disabled="busy" @click="settingsImport?.open()">上传奖励配置</button>
            </div>
            <section v-if="showCategories" class="panel" aria-labelledby="categories-title">
              <h2 id="categories-title">游戏分类</h2>
              <form class="category-add" @submit.prevent="addCategory">
                <label>新分类名称<input v-model.trim="categoryName" maxlength="100" :disabled="busy"></label>
                <button :disabled="busy || dirty || !categoryName">新增分类</button>
              </form>
              <div v-for="c in draft.categories" :key="c.category_id" class="category-row">
                <label>名称<input v-model="c.name" maxlength="100" :disabled="busy"></label>
                <label>顺序<input v-model.number="c.sort" type="number" step="1" :disabled="busy"></label>
                <label class="check"><input v-model="c.enabled" type="checkbox" :disabled="busy || categoryCount(c.category_id) > 0">启用</label>
                <small>{{ categoryCount(c.category_id) }} 条有效成就 · {{ c.category_id }}<span v-if="categoryCount(c.category_id)">；先迁移或退役成就才能停用</span></small>
              </div>
            </section>
            <div class="catalog-workspace" :class="{ editing: !!selected }">
              <section ref="listPanel" class="entry-list panel" aria-labelledby="list-title" tabindex="-1">
                <div class="entry-list-header">
                  <div class="entry-list-title">
                    <h2 id="list-title">成就列表 <small>{{ filtered.length }} 条</small></h2>
                    <button :disabled="busy || dirty || !draft.categories.some(c => c.enabled)" @click="addEntry">新增成就</button>
                  </div>
                  <label>搜索成就<input v-model="search" type="search" placeholder="名称或 ID"></label>
                  <div class="entry-filters">
                    <label>分类<select v-model="categoryFilter"><option value="">全部分类</option><option v-for="c in draft.categories" :key="c.category_id" :value="c.category_id">{{ c.name }}</option></select></label>
                    <label>编辑状态<select v-model="stateFilter"><option value="">全部</option><option value="add">新增</option><option value="update">已修改</option><option value="retired">已退役</option></select></label>
                  </div>
                </div>
                <div class="entry-items">
                  <p v-if="!filtered.length" class="hint">暂无符合条件的成就。先新增分类，再新增成就。</p>
                  <button v-for="e in pageEntries" :key="e.achievement_id" class="entry-row" :aria-pressed="selected === e.achievement_id" :disabled="busy" @click="selectEntry(e.achievement_id)">
                    <span class="entry-row-title"><strong :title="e.name || '未命名成就'">{{ e.name || '未命名成就' }}</strong><span v-if="pageEntryStates.get(e.achievement_id)" class="entry-state">{{ pageEntryStates.get(e.achievement_id) }}</span></span>
                    <small :title="categoryLabel(e.category_id) + ' · ' + (e.condition || '尚未填写完成条件')">{{ categoryLabel(e.category_id) }} · {{ e.condition || '尚未填写完成条件' }}</small>
                  </button>
                </div>
                <nav v-if="filtered.length" class="catalog-pagination" aria-label="成就列表分页">
                  <button :disabled="busy || page === 0" @click="page--">上一页</button>
                  <span role="status">第 {{ page + 1 }} / {{ pageCount }} 页 · 每页 {{ PAGE_SIZE }} 条</span>
                  <button :disabled="busy || page + 1 >= pageCount" @click="page++">下一页</button>
                </nav>
              </section>
              <section v-if="entry" ref="editor" class="entry-editor panel" aria-labelledby="editor-title" tabindex="-1">
                <button class="return-list" :disabled="busy" @click="closeEditor">返回列表</button>
                <h2 id="editor-title">{{ entry.name || '新增成就' }}</h2>
                <p class="version">{{ game }} · {{ entry.achievement_id }}<br>稳定 ID 由系统生成，发布后持续关联玩家记录。</p>
                <fieldset :disabled="busy">
                  <legend>基本资料</legend>
                  <div class="fields">
                    <AchievementBasicFields :candidate="entry" :categories="draft.categories.filter(c => c.enabled || c.category_id === entry.category_id)" />
                    <div class="full operator-picker" role="group" aria-labelledby="linked-operators-title">
                      <span id="linked-operators-title">关联密探（选填，可多选）</span>
                      <p class="hint">点击复选框即可多选，再次点击取消。</p>
                      <p role="status">已选 {{ selectedOperators.length }} 名{{ selectedOperators.length ? '' : '，暂未关联密探' }}</p>
                      <div v-if="selectedOperators.length" class="operator-picked" aria-label="已选密探">
                        <button v-for="operator in selectedOperators" :key="operator.id" type="button" :aria-label="'移除关联密探 ' + operator.name" @click="entry.operator_ids = entry.operator_ids.filter(id => id !== operator.id)">{{ operator.name }} · 移除</button>
                      </div>
                      <label>搜索密探<input v-model="operatorQuery" type="search" placeholder="输入姓名或别名"></label>
                      <div class="operator-options">
                        <label v-for="operator in filteredOperators" :key="operator.id" class="check operator-option">
                          <input v-model="entry.operator_ids" type="checkbox" :value="operator.id">
                          <span>{{ operator.name }}<small>{{ operator.games.join(' / ') }}</small></span>
                        </label>
                        <p v-if="!filteredOperators.length" class="hint">没有匹配的密探，请换个关键词。</p>
                      </div>
                    </div>
                    <p class="full">仅在全部关联密探支持的游戏中显示。代号鸢已发布条目符合条件后自动加入如鸢草稿，发布后可见。</p>
                    <label>原始显示顺序<input v-model.number="entry.sort" type="number" step="1"></label>
                    <label class="check full"><input type="checkbox" :checked="retired(entry)" @change="setRetired(entry.achievement_id, $event.target.checked)">退役（从玩家当前目录移出，保留全部个人记录）</label>
                  </div>
                </fieldset>
                <fieldset :disabled="busy">
                  <legend>完成信息与奖励</legend>
                  <label>完成条件（选填）<textarea v-model="entry.condition" rows="3" maxlength="4000"></textarea></label>
                  <label class="reward-state">奖励资料<select :value="rewardState" @change="setRewardState($event.target.value)"><option value="unknown">资料未补齐</option><option value="none">确认无奖励</option><option value="known">已知奖励</option></select></label>
                  <div v-for="(reward, i) in entry.rewards || []" :key="i" class="reward-editor-row">
                    <label>物品 {{ i + 1 }}<select :id="'reward-item-' + i" :value="reward.item_key" :aria-invalid="!!rewardError(i)" :aria-describedby="rewardError(i) ? 'reward-error-' + i : undefined" @change="setRewardItem(i, $event.target.value)"><option value="">请选择物品</option><option v-if="reward.item_key && !rewardItems.some(item => item.item_key === reward.item_key)" :value="reward.item_key">{{ reward.name || reward.item_key }}（不在当前奖励字典）</option><option v-for="item in rewardItems" :key="item.item_key" :value="item.item_key">{{ item.name }}</option></select></label>
                    <label>数量<input :value="reward.quantity" @input="reward.quantity = integerInput($event.target.value)" type="number" min="1" max="9007199254740991" step="1" inputmode="numeric" :aria-label="'奖励 ' + (i + 1) + ' 数量'" :aria-invalid="!!rewardError(i)" :aria-describedby="rewardError(i) ? 'reward-error-' + i : undefined"></label>
                    <button type="button" :aria-label="'删除奖励 ' + (i + 1)" @click="entry.rewards.splice(i, 1)">删除</button>
                    <p v-if="rewardError(i)" :id="'reward-error-' + i" class="error">{{ reward.item_key && !rewardItemKeys.has(reward.item_key) ? '物品不在奖励字典中' : rewardError(i) }}</p>
                  </div>
                  <button v-if="entry.rewards !== null" type="button" :disabled="(entry.rewards?.length || 0) >= rewardItems.length" @click="addReward">添加奖励</button>
                  <small v-if="entry.rewards !== null && !rewardItems.length" class="hint">奖励字典为空，请先上传当前游戏的奖励配置。</small>
                </fieldset>
                <fieldset :disabled="busy">
                  <legend>进度规则</legend>
                  <label>目标数量（留空则不提供数值进度）<input :value="entry.target" @input="entry.target = $event.target.value === '' ? null : integerInput($event.target.value)" type="number" min="1" max="1000000000000" step="1" inputmode="numeric"></label>
                  <label>联动来源<select v-model="entry.linked_metric"><option :value="null">无联动</option><option value="yuan_bond_variants">鸢报羁绊种数（尚未接入）</option></select></label>
                  <p class="hint">已发布目标仅可增加；从无目标补充目标会保留人工状态。羁绊联动仅支持目标 1、3、10、20、50、100、200，本阶段不提供自动进度。</p>
                </fieldset>
                <button class="primary editor-save" :disabled="busy || !dirty" @click="save">保存草稿</button>
              </section>
              <div v-else class="editor-placeholder panel">
                <p>从左侧选择成就开始维护</p>
                <p class="hint">玩家只会看到已发布目录；修改需保存草稿后再预览发布。</p>
              </div>
            </div>
            <AchievementSettingsImport ref="settingsImport" :game="game" :draft="draft" :busy="busy" :revision="data.revision" @apply="applySettings" />
            <details class="panel coverage">
              <summary>资料覆盖范围（选填）</summary>
              <p class="hint">发布时自动区分空目录和部分收录，无需手动填写；只有确认完整收录时才选择完整目录。</p>
              <div class="fields">
                <label>目录范围<select v-model="draft.data_status" :disabled="busy"><option value="empty">按目录内容自动确定</option><option value="partial">部分收录</option><option value="complete">完整收录（须人工确认）</option></select></label>
                <label>收录范围说明（选填）<textarea v-model="draft.coverage" rows="2" maxlength="2000" :disabled="busy"></textarea></label>
              </div>
            </details>
            <section v-if="publication" ref="publicationPanel" class="panel publication" aria-labelledby="publish-title" tabindex="-1">
              <h2 id="publish-title">{{ publication.restored_from ? '回滚预览' : '发布预览' }}</h2>
              <p>新增 {{ changeCount('add') }} · 修改 {{ changeCount('update') }} · 退役 / 移除 {{ changeCount('retire') }}</p>
              <p v-if="publication.restored_from">将 {{ publication.restored_from }} 发布为一个新版本。</p>
              <p v-if="publication.settings_changed">奖励字典、积分档位或筛选配置有变化，将随本次目录一起发布。</p>
              <details v-if="publication.changes.length"><summary>成就变更明细</summary><p v-for="c in publication.changes" :key="c.achievement_id">{{ changeLabels[c.kind] }} · {{ c.name }} · {{ c.achievement_id }}</p></details>
              <details v-if="publication.category_changes.length"><summary>分类变更 {{ publication.category_changes.length }} 项</summary><p v-for="(c, i) in publication.category_changes" :key="i">{{ c }}</p></details>
              <p>范围：{{ publicationRange }}</p>
              <div v-if="publication.errors.length" class="error" role="alert">
                <strong>请先修正以下问题：</strong>
                <p v-for="issue in publicationIssues" :key="issue.entry?.achievement_id || 'catalog'">
                  <button v-if="issue.entry && !publication.restored_from" :disabled="busy" :title="issue.entry.achievement_id" @click="selectEntry(issue.entry.achievement_id)">编辑「{{ issue.entry.name || issue.entry.achievement_id }}」</button>
                  <strong v-else-if="issue.entry">{{ issue.entry.name || issue.entry.achievement_id }}：</strong>
                  {{ issue.messages.join('；') }}
                </p>
              </div>
              <div v-if="publication.progress_changes.length"><strong>进度规则变更：</strong><p v-for="(issue, i) in publication.progress_changes" :key="i">{{ issue }}</p></div>
              <button class="primary" :disabled="busy || dirty || publication.errors.length > 0" @click="publish">确认{{ publication.restored_from ? '回滚并发布新版本' : '发布' }}</button>
              <button :disabled="busy" @click="publication = null">取消</button>
            </section>
            <details class="panel maintenance">
              <summary>批量导入、导出与发布历史</summary>
              <div class="maintenance-body">
                <div class="actions">
                  <button :disabled="busy" @click="download('published')">导出已发布目录</button>
                  <button :disabled="busy" @click="download('draft')">{{ dirty ? '导出本地未保存草稿' : '导出已保存草稿' }}</button>
                  <button :disabled="busy || dirty" @click="fileInput.click()">选择目录 JSON</button>
                  <input data-testid="catalog-import" ref="fileInput" class="file-input" type="file" accept=".json,application/json" @change="readFile">
                </div>
                <template v-if="importDocument">
                  <p>{{ importName }} · 只合入草稿，文件缺失条目不会删除现有资料；确认发布后玩家可见。</p>
                  <label>冲突处理<select v-model="importStrategy" :disabled="busy" @change="importPlan = null"><option value="keep">保留已有条目（默认）</option><option value="update">明确更新冲突条目</option></select></label>
                  <button :disabled="busy || dirty" @click="previewImport">预览导入</button>
                  <div v-if="importPlan" class="import-preview">
                    <p>新增 {{ importCount('add') }} · 冲突 {{ importCount('conflict') }} · 非法 {{ importCount('invalid') }} · 未匹配 {{ importCount('unmatched') }} · 无变化 {{ importCount('same') }}</p>
                    <p>非法条目阻止整批导入；未匹配 ID 将跳过。不会按名称自动合并。</p>
                    <details><summary>逐条核对</summary><p v-for="(item, i) in importPlan.items" :key="i">{{ item.achievement_id || '新建条目' }} · {{ item.message }}</p></details>
                    <button :disabled="busy || dirty || importCount('invalid') > 0" @click="confirmImport">确认导入草稿{{ importCount('unmatched') ? '并跳过未匹配项' : '' }}</button>
                  </div>
                </template>
                <h3>发布历史（保留最近 5 个旧版本）</h3>
                <p class="version">当前发布时间：{{ publishedAt }}<br>版本：{{ data.published.version }} · 发布者：{{ data.published.published_by }}</p>
                <label>历史版本<select v-model="restoreVersion" :disabled="busy"><option value="">选择历史版本</option><option v-for="h in data.history" :key="h.version" :value="h.version">{{ h.published_at }} · {{ h.version }} · {{ h.published_by }}</option></select></label>
                <p class="hint">回滚前须先导出并放弃未发布草稿；回滚也会核对进度兼容性，不覆盖他人修改。</p>
                <div class="actions"><button :disabled="busy || dirty || !restoreVersion" @click="previewPublication(restoreVersion)">对比并预览回滚</button><button :disabled="busy || dirty" @click="discard">放弃已保存草稿</button></div>
              </div>
            </details>
            </fieldset>
          </template>
        </template>
      </div>
    </main>
  </div>
</template>

<script setup>
import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { getOperatorCatalog } from '../../api/operator.js'
import { downloadJson } from '../../utils/downloadFile.js'
import AchievementSettingsImport from './AchievementSettingsImport.vue'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { onBeforeRouteLeave, useRoute } from 'vue-router'
import '../../styles/page-header.css'
import { PAGE_SIZE, rewardValidationError } from './rules.js'
import AchievementBasicFields from '../../components/achievement/AchievementBasicFields.vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import { auth } from '../../store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '../../utils/authPermissions.js'
import { achievementCatalogCommand, exportAchievementCatalog, getAchievementCatalogAdmin } from '../../api/achievementCatalogAdmin.js'

const route = useRoute()
const operators = ref([]), operatorQuery = ref('')
const page = ref(0)
const games = ['代号鸢', '如鸢']
const changeLabels = { add: '新增', update: '修改', retire: '退役 / 移除' }
const game = ref(games.includes(route.query.game) ? route.query.game : games[0]), data = ref(null), draft = ref(null), selected = ref('')
const busy = ref(false), error = ref(''), notice = ref(''), search = ref(''), categoryFilter = ref(''), stateFilter = ref('')
const showCategories = ref(false), categoryName = ref(''), publication = ref(null), restoreVersion = ref('')
const importDocument = ref(null), importPlan = ref(null), importStrategy = ref('keep'), importName = ref('')
const fileInput = ref(null), errorSummary = ref(null), editor = ref(null), publicationPanel = ref(null), listPanel = ref(null)
const settingsImport = ref(null)
const identity = computed(() => String(auth.userInfo?.id || ''))
const permitted = computed(() => !!identity.value && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.ACHIEVEMENT_CATALOG_WRITE))
function applySettings(settings) {
  Object.assign(draft.value, settings)
  publication.value = null
  notice.value = '奖励配置已应用到本地草稿，尚未保存或发布。'
}
const dirty = computed(() => !!data.value && JSON.stringify(draft.value) !== JSON.stringify(data.value.draft))
const entry = computed(() => draft.value?.entries.find(e => e.achievement_id === selected.value))
const selectedOperators = computed(() => (entry.value?.operator_ids || []).map(id => ({
  id, name: operators.value.find(operator => operator.id === id)?.name || id,
})))
const filteredOperators = computed(() => {
  const query = operatorQuery.value.trim().toLocaleLowerCase()
  return operators.value.filter(operator => `${operator.name} ${operator.alias || ''}`.toLocaleLowerCase().includes(query))
})
watch(selected, () => { operatorQuery.value = '' })
const activeEntries = computed(() => draft.value?.entries.filter(e => !retired(e)) || [])
const publishedEntries = computed(() => data.value?.published.content.entries.filter(e => !data.value.published.content.retired_ids.includes(e.achievement_id)) || [])
const savedDraftMatchesPublished = computed(() => !!data.value && ['entries', 'retired_ids', 'categories', 'reward_items', 'point_tracks', 'reward_filter_keys'].every(key =>
  JSON.stringify(data.value.published.content[key]) === JSON.stringify(data.value.draft[key])
))
const publishedAt = computed(() => {
  const value = data.value?.published.published_at
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString('zh-CN', { hour12: false })
})
const historyContent = computed(() => data.value?.history.find(h => h.version === publication.value?.restored_from)?.content)
const previewContent = computed(() => publication.value?.restored_from ? historyContent.value : draft.value)
const publicationRange = computed(() => {
  const value = previewContent.value
  if (!value?.entries.some(e => !value.retired_ids.includes(e.achievement_id))) return '空目录'
  return value.data_status === 'complete' ? '完整收录' : '部分收录'
})
const publicationIssues = computed(() => {
  const content = previewContent.value
  const entries = new Map((content?.entries || []).map(e => [e.achievement_id, e]))
  const groups = new Map()
  for (const message of publication.value?.errors || []) {
    const separator = message.indexOf('：')
    const entry = separator >= 0 ? entries.get(message.slice(0, separator)) : null
    const key = entry?.achievement_id || 'catalog'
    if (!groups.has(key)) groups.set(key, { entry, messages: [] })
    groups.get(key).messages.push(entry ? message.slice(separator + 1) : message)
  }
  return [...groups.values()]
})
const compatibilityIssues = computed(() => data.value?.compatibility_issues || [])
const rewardItems = computed(() => (draft.value?.reward_items || data.value?.reward_items || []).filter(item => item.games.includes(game.value)))
const rewardItemKeys = computed(() => new Set(rewardItems.value.map(item => item.item_key)))
const missingRewardEntryCount = computed(() => (draft.value?.entries || []).filter(entry =>
  (entry.rewards || []).some(reward => reward.item_key && !rewardItemKeys.value.has(reward.item_key))
).length)
const rewardState = computed(() => entry.value?.rewards == null ? 'unknown' : entry.value.rewards.length ? 'known' : 'none')
const firstRewardError = computed(() => {
  for (const entry of draft.value?.entries || []) {
    const index = (entry.rewards || []).findIndex((reward, i, rewards) => rewardValidationError(reward, i, rewards, rewardItems.value, game.value))
    if (index >= 0) return { entry, index }
  }
  return null
})
const publishedById = computed(() => new Map(publishedEntries.value.map(entry => [entry.achievement_id, entry])))
const categoryOrder = computed(() => new Map([...(draft.value?.categories || [])].sort((a, b) => a.sort - b.sort).map((c, i) => [c.category_id, i])))
const filtered = computed(() => (draft.value?.entries || []).filter(e => {
  if (categoryFilter.value && e.category_id !== categoryFilter.value) return false
  if (search.value && ![e.name, e.achievement_id].join(' ').toLowerCase().includes(search.value.toLowerCase())) return false
  const old = publishedById.value.get(e.achievement_id)
  const status = stateFilter.value
  if (status === 'retired') return retired(e)
  if (status && retired(e)) return false
  if (status === 'add') return !old
  if (status === 'update') return !!old && JSON.stringify(old) !== JSON.stringify(e)
  return true
}).sort((a, b) => (categoryOrder.value.get(a.category_id) ?? 100) - (categoryOrder.value.get(b.category_id) ?? 100) || a.sort - b.sort || a.achievement_id.localeCompare(b.achievement_id)))
const pageCount = computed(() => Math.max(1, Math.ceil(filtered.value.length / PAGE_SIZE)))
const pageEntries = computed(() => filtered.value.slice(page.value * PAGE_SIZE, (page.value + 1) * PAGE_SIZE))
const pageEntryStates = computed(() => new Map(pageEntries.value.map(entry => {
  const published = publishedById.value.get(entry.achievement_id)
  const state = retired(entry) ? '已退役' : !published ? '新增' : JSON.stringify(published) !== JSON.stringify(entry) ? '已修改' : ''
  return [entry.achievement_id, state]
})))
watch([search, categoryFilter, stateFilter], () => { page.value = 0 })
watch(pageCount, count => { page.value = Math.min(page.value, count - 1) })
const clone = value => JSON.parse(JSON.stringify(value))
let generation = 0
function retired(e) { return draft.value?.retired_ids.includes(e.achievement_id) }
function categoryLabel(id) { return draft.value?.categories.find(c => c.category_id === id)?.name || id }
function categoryCount(id) { return activeEntries.value.filter(e => e.category_id === id).length }
function changeCount(kind) { return publication.value?.changes.filter(c => c.kind === kind).length || 0 }
function importCount(outcome) { return importPlan.value?.items.filter(i => i.outcome === outcome).length || 0 }
function accept(value) {
  data.value = value; draft.value = clone(value.draft); publication.value = null; importPlan.value = null
  if (!value.draft.entries.some(e => e.achievement_id === selected.value)) selected.value = ''
}
async function run(action, message = '') {
  if (busy.value || !permitted.value) return null
  const turn = generation, user = identity.value, targetGame = game.value
  busy.value = true; error.value = ''; notice.value = ''
  try {
    const result = await action(targetGame, user)
    if (turn !== generation || user !== identity.value) return null
    if (message) notice.value = message
    return result
  } catch (e) {
    if (turn === generation) { error.value = e.message; await nextTick(); errorSummary.value?.focus() }
    return null
  } finally { if (turn === generation) busy.value = false }
}
const beginOperators = useCatalogUpdates('operator', value => { operators.value = value.operators })
async function load() {
  if (!permitted.value || busy.value) return
  const acceptOperators = beginOperators(() => permitted.value)
  const result = await run(async (game, user) => {
    const [catalog, operatorCatalog] = await Promise.all([getAchievementCatalogAdmin(game, user), getOperatorCatalog()])
    return { catalog, operators: operatorCatalog.operators }
  })
  if (result) {
    acceptOperators({ operators: result.operators })
    accept(result.catalog)
    if (typeof route.query.entry === 'string' && result.catalog.draft.entries.some(e => e.achievement_id === route.query.entry)) await selectEntry(route.query.entry)
  }
}
async function reload() {
  if (dirty.value && !window.confirm('重新读取会放弃当前未保存修改，继续？')) return
  await load()
}
async function switchGame(value) {
  if (value === game.value || busy.value) return
  if (dirty.value && !window.confirm('切换游戏会放弃未保存修改，继续？')) return
  game.value = value; reset(); await load()
}
function reset() {
  generation++; busy.value = false; data.value = null; draft.value = null; selected.value = ''; publication.value = null
  importDocument.value = null; importPlan.value = null; restoreVersion.value = ''; error.value = ''; notice.value = ''
  page.value = 0; search.value = ''; categoryFilter.value = ''; stateFilter.value = ''; categoryName.value = ''; showCategories.value = false
}
async function command(action, fields = {}, message = '') {
  const revision = data.value.revision
  const result = await run((g, u) => achievementCatalogCommand(g, u, action, revision, fields), message)
  return result
}
async function save() {
  if (firstRewardError.value) { error.value = '请修正奖励物品与数量后再保存。'; await nextTick(); errorSummary.value?.focus(); return }
  const value = await command('draft', { catalog: clone(draft.value) }, '草稿已保存，尚未发布。')
  if (value) accept(value)
}
async function closeEditor() { selected.value = ''; await nextTick(); listPanel.value?.focus() }
async function selectEntry(id) { selected.value = id; await nextTick(); editor.value?.focus() }
async function addEntry() {
  const category = draft.value.categories.find(c => c.enabled && (!categoryFilter.value || c.category_id === categoryFilter.value)) || draft.value.categories.find(c => c.enabled)
  const value = await command('entries', { category_id: category.category_id }, '已新建成就草稿。')
  if (value) { accept(value); search.value = ''; stateFilter.value = ''; categoryFilter.value = ''; await selectEntry(value.draft.entries.at(-1).achievement_id) }
}
async function addCategory() {
  const value = await command('categories', { name: categoryName.value }, '分类已加入草稿。')
  if (value) { accept(value); categoryName.value = '' }
}
function setRetired(id, value) { draft.value.retired_ids = value ? [...new Set([...draft.value.retired_ids, id])] : draft.value.retired_ids.filter(i => i !== id) }
function integerInput(value) { return /^\d+$/.test(value) ? Number(value) : value }
function setRewardState(value) {
  if (value === 'unknown') entry.value.rewards = null
  else if (value === 'none') entry.value.rewards = []
  else if (!entry.value.rewards?.length) entry.value.rewards = [{ item_key: '', name: '', quantity: 1 }]
}
function addReward() { (entry.value.rewards ||= []).push({ item_key: '', name: '', quantity: 1 }) }
function setRewardItem(index, key) {
  const item = rewardItems.value.find(item => item.item_key === key)
  Object.assign(entry.value.rewards[index], { item_key: key, name: item?.name || '' })
}
function rewardError(index) { return rewardValidationError(entry.value.rewards[index], index, entry.value.rewards, rewardItems.value, game.value) }
async function openRewardError() {
  const issue = firstRewardError.value
  if (!issue) return
  await selectEntry(issue.entry.achievement_id)
  document.getElementById('reward-item-' + issue.index)?.focus()
}
async function previewPublication(restore = null) {
  const result = await command('preview', restore ? { restore_version: restore } : {})
  if (result) { publication.value = result; await nextTick(); publicationPanel.value?.focus() }
}
async function publish() {
  const preview = publication.value
  const value = await command('publish', preview.restored_from ? { restore_version: preview.restored_from } : {}, '目录已发布，玩家下次刷新即可获取。')
  if (value) { accept(value); restoreVersion.value = '' }
}
async function discard() {
  if (!window.confirm('放弃已保存草稿并恢复当前发布目录？请先导出需要保留的资料。')) return
  const value = await command('discard', {}, '草稿已恢复为当前发布版本。')
  if (value) { accept(value); selected.value = '' }
}
async function readFile(event) {
  const file = event.target.files?.[0], turn = generation
  event.target.value = ''
  if (!file) return
  importPlan.value = null; importDocument.value = null
  if (file.size > 2 * 1024 * 1024) { error.value = '目录文件最多2MiB'; return }
  try {
    const document = JSON.parse(await file.text())
    if (turn !== generation) return
    importDocument.value = document; importName.value = file.name
  } catch (_) { if (turn === generation) error.value = '文件不是有效 JSON' }
}
async function previewImport() {
  const result = await command('import-preview', { document: importDocument.value, strategy: importStrategy.value })
  if (result) importPlan.value = result
}
async function confirmImport() {
  const value = await command('import-confirm', { document: importDocument.value, strategy: importStrategy.value, preview_token: importPlan.value.preview_token }, '成就已导入草稿，可预览并确认发布。')
  if (value) { accept(value); importDocument.value = null }
}
async function download(scope) {
  const targetGame = game.value
  const local = scope === 'draft' && dirty.value
  const value = local
    ? { format: 'yuanhub-achievement-catalog', schema_version: 1, catalog: clone(draft.value) }
    : await run((g, u) => exportAchievementCatalog(g, u, scope))
  if (!value) return
  if (local) notice.value = '已导出本地未保存草稿，可保留文件后重新读取核对冲突。'
  downloadJson(value, `成就目录-${targetGame}-${scope}.json`)
}
watch(draft, () => { publication.value = null; importPlan.value = null }, { deep: true, flush: 'sync' })
watch([identity, permitted], () => { reset(); if (permitted.value) load() }, { immediate: true })
function beforeUnload(event) { if (dirty.value) { event.preventDefault(); event.returnValue = '' } }
window.addEventListener('beforeunload', beforeUnload)
onBeforeRouteLeave(() => !busy.value && (!dirty.value || window.confirm('离开会放弃未保存修改，继续？')))
onBeforeUnmount(() => { generation++; window.removeEventListener('beforeunload', beforeUnload) })
</script>

<style scoped src="./catalogAdminShared.css"></style>
<style scoped src="./catalogAdminDesktop.css"></style>
<style scoped src="./catalogAdminMobile.css"></style>
