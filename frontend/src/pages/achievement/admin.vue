<template>
  <div class="page-achievement-admin">
    <main id="main-content" class="adm-catalog adm-main adm-main-workspace" :class="{ 'adm-show-detail': mobileDetail }">
      <div class="adm-wrap">
        <AdminPageHeader title="成就目录管理">
          <template v-if="data && draft" #context>
            草稿 <b>{{ activeEntries.length }}</b><span class="adm-context-sep">·</span>已发布 <b>{{ publishedEntries.length }}</b><span class="adm-context-sep">·</span>{{ savedDraftMatchesPublished ? '与已发布一致' : '有待发布变更' }}
          </template>
          <template v-if="permitted" #actions>
            <button class="adm-icon touch-target" type="button" aria-label="重新读取" title="重新读取" :disabled="busy" @click="reload">
              <RefreshCw :size="16" :class="{ 'adm-spin': loading }" aria-hidden="true" />
            </button>
            <div ref="menuAnchor" class="adm-pop-anchor" @focusout="onMenuFocusOut" @keydown.esc.stop.prevent="closeMenu(true)">
              <button ref="menuTrigger" class="adm-icon touch-target" type="button" aria-label="成就目录更多操作" title="更多操作" :aria-expanded="showMenu" aria-controls="adm-ach-menu" :disabled="busy" @click="toggleMenu">
                <Ellipsis :size="16" aria-hidden="true" />
              </button>
              <div v-show="showMenu" id="adm-ach-menu" class="adm-pop">
                <RouterLink class="adm-pop-link" to="/achievement/admin/suggestions" @click="closeMenu(true)"><ListChecks :size="16" aria-hidden="true" />审核投稿</RouterLink>
                <template v-if="data && draft">
                  <button type="button" :disabled="readOnly || !!conflict" @click="openDialog('categories')"><ListTree :size="16" aria-hidden="true" />分类管理</button>
                  <button type="button" :disabled="readOnly || !!conflict" @click="openDialog('settings')"><Upload :size="16" aria-hidden="true" />奖励字典与积分配置</button>
                  <button type="button" :disabled="readOnly || !!conflict" @click="openDialog('coverage')"><Layers :size="16" aria-hidden="true" />资料覆盖范围</button>
                  <button type="button" :disabled="readOnly || dirty || !!conflict" @click="openDialog('import')"><FileUp :size="16" aria-hidden="true" />导入目录 JSON</button>
                  <button v-if="readOnly" type="button" @click="exportFromMenu('legacy')"><FileDown :size="16" aria-hidden="true" />导出旧目录原始文档</button>
                  <button :disabled="readOnly" type="button" @click="exportFromMenu('published')"><FileDown :size="16" aria-hidden="true" />导出已发布目录</button>
                  <button :disabled="readOnly" type="button" @click="exportFromMenu('draft')"><FileDown :size="16" aria-hidden="true" />{{ dirty ? '导出本地未保存草稿' : '导出已保存草稿' }}</button>
                  <button type="button" :disabled="readOnly || dirty || !!conflict" @click="previewPublication()"><FileCheck :size="16" aria-hidden="true" />预览发布</button>
                  <button type="button" :disabled="readOnly" @click="openDialog('history')"><History :size="16" aria-hidden="true" />发布历史与回滚</button>
                </template>
              </div>
            </div>
            <button ref="newTrigger" class="adm-btn adm-btn-primary touch-target" type="button" aria-label="新增成就" :disabled="busy || readOnly || !!conflict || !data?.draft.categories.some(c => c.enabled)" @click="addEntry">
              <Plus :size="16" aria-hidden="true" /><span class="adm-btn-label">新增成就</span>
            </button>
          </template>
        </AdminPageHeader>

        <p v-if="!permitted" class="adm-alert" role="alert">需要成就目录管理权限。</p>
        <template v-else>
          <div class="adm-toolbar adm-ach-toolbar">
            <div class="adm-seg" role="group" aria-label="选择目录游戏">
              <button v-for="name in games" :key="name" type="button" :aria-pressed="game === name" :disabled="busy" @click="switchGame(name)">{{ name }}</button>
            </div>
            <label class="adm-search"><Search :size="16" aria-hidden="true" /><input v-model="search" type="search" placeholder="搜索名称或成就 ID" aria-label="搜索名称或成就 ID" :disabled="!draft || readOnly"></label>
            <div class="adm-ach-filters">
              <select v-model="categoryFilter" class="adm-select" aria-label="分类" :disabled="!draft || readOnly"><option value="">全部分类</option><option v-for="c in draft?.categories || []" :key="c.category_id" :value="c.category_id">{{ c.name }}</option></select>
              <select v-model="stateFilter" class="adm-select" aria-label="编辑状态" :disabled="!draft || readOnly"><option value="">全部状态</option><option value="add">新增</option><option value="update">已修改</option><option value="retired">已退役</option></select>
            </div>
            <span class="adm-count" aria-live="polite">显示 <b>{{ draft ? filtered.length : '—' }}</b> / 共 {{ draft?.entries.length ?? '—' }}</span>
          </div>

          <section v-if="readOnly" class="adm-alert adm-ach-banner" role="alert">
            <TriangleAlert :size="16" aria-hidden="true" />
            <div>
              <p>旧目录含待核对资料，当前只读。请导出原始文档，核对旧奖励、扩展字段或小数口径后另行迁移；不会自动删除资料。</p>
              <details><summary>兼容问题 {{ compatibilityIssues.length }} 项</summary><p v-for="(issue, i) in compatibilityIssues" :key="i">{{ issue }}</p></details>
            </div>
            <button class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="download('legacy')">导出旧目录原始文档</button>
          </section>

          <div v-if="error && !activeDialog" ref="errorSummary" class="adm-alert adm-ach-banner" role="alert" tabindex="-1">
            <TriangleAlert :size="16" aria-hidden="true" />
            <span>{{ error }}<a v-if="firstRewardError" :href="'#reward-item-' + firstRewardError.index" @click.prevent="openRewardError">检查「{{ firstRewardError.entry.name || '未命名成就' }}」奖励第 {{ firstRewardError.index + 1 }} 行</a></span>
            <button v-if="!draft" class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="reload">重试</button>
          </div>

          <div class="adm-split">
            <section class="adm-pane adm-pane-list" aria-label="成就列表">
              <div ref="listPanel" class="adm-pane-body" tabindex="-1">
                <p v-if="loading && !draft" class="adm-sr-only" role="status">正在读取成就目录…</p>
                <ul v-if="loading && !draft" class="adm-catalog-list" aria-hidden="true">
                  <li v-for="n in 10" :key="n" class="adm-catalog-row adm-return-target adm-catalog-skeleton"><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /><i class="skeleton-fill skeleton-line" /></li>
                </ul>
                <div v-else-if="!filtered.length" class="adm-empty">
                  <SearchX :size="28" aria-hidden="true" />
                  <strong>{{ !draft ? '目录暂不可用' : hasFilters ? '没有符合条件的成就' : '目录中暂无成就' }}</strong>
                  <button v-if="hasFilters" class="adm-btn adm-btn-sm" type="button" @click="clearFilters">清除筛选</button>
                  <span v-else-if="draft && !readOnly && !draft.categories.some(c => c.enabled)">请先在更多操作中添加并启用分类。</span>
                </div>
                <ul v-else class="adm-catalog-list">
                  <li v-for="e in pageEntries" :key="e.achievement_id">
                    <button class="adm-catalog-row adm-return-target" type="button" :data-achievement-id="e.achievement_id" :aria-pressed="selected === e.achievement_id" :disabled="busy || readOnly" @click="selectEntry(e.achievement_id)">
                      <span class="adm-catalog-title">
                        <strong class="adm-trunc" :title="e.name || '未命名成就'">{{ e.name || '未命名成就' }}</strong>
                        <span v-if="pageEntryStates.get(e.achievement_id)" class="adm-badge" :class="{ 'adm-badge-info': !retired(e) }">{{ pageEntryStates.get(e.achievement_id) }}</span>
                        <span v-if="selected === e.achievement_id && entryDirty" class="adm-dirty-dot" role="img" aria-label="有未保存修改" />
                      </span>
                      <span class="adm-catalog-meta adm-catalog-path">
                        <span class="adm-catalog-game">{{ game }}</span><span class="adm-trunc" :title="[categoryLabel(e.category_id), e.condition].filter(Boolean).join(' · ')">{{ [categoryLabel(e.category_id), e.condition].filter(Boolean).join(' · ') }}</span>
                        <span v-if="e.sort" class="adm-catalog-order" title="排序值">#{{ e.sort }}</span>
                      </span>
                      <span class="adm-mono adm-trunc adm-catalog-id" :title="e.achievement_id">{{ e.achievement_id }}</span>
                    </button>
                  </li>
                </ul>
              </div>
              <nav v-if="filtered.length > PAGE_SIZE" class="adm-pane-foot adm-pagination" aria-label="成就列表分页">
                <button class="adm-btn adm-btn-sm" type="button" :disabled="busy || readOnly || page === 0" @click="page--">上一页</button>
                <span role="status">第 {{ page + 1 }} / {{ pageCount }} 页</span>
                <button class="adm-btn adm-btn-sm" type="button" :disabled="busy || readOnly || page + 1 >= pageCount" @click="page++">下一页</button>
              </nav>
            </section>

            <section class="adm-pane adm-pane-detail" aria-label="成就编辑">
              <button ref="backTrigger" class="adm-back" type="button" :disabled="busy" @click="closeEditor"><ArrowLeft :size="18" aria-hidden="true" />返回列表</button>
              <div v-if="entry" class="adm-pane-head">
                <div class="adm-ach-heading">
                  <h2><span class="adm-trunc" :title="entry.name">{{ entry.name || '未命名成就' }}</span><span class="adm-badge" :class="{ 'adm-badge-info': !retired(entry) }">{{ retired(entry) ? '已退役' : publishedById.has(entry.achievement_id) ? '已发布' : '草稿' }}</span></h2>
                  <p class="adm-pane-sub">{{ [game, categoryLabel(entry.category_id)].filter(Boolean).join(' · ') }}</p>
                  <p class="adm-mono">{{ entry.achievement_id }}</p>
                </div>
                <div class="adm-pane-tools">
                  <button class="adm-btn adm-btn-sm touch-target" :class="{ 'adm-btn-quiet': !retired(entry) }" type="button" :disabled="busy || readOnly || !!conflict" @click="setRetired(entry.achievement_id, !retired(entry))">{{ retired(entry) ? '恢复' : '退役' }}</button>
                </div>
              </div>
              <div ref="editor" class="adm-pane-body" tabindex="-1">
                <div v-if="conflict" class="adm-alert adm-ach-editor-alert" role="alert">
                  <TriangleAlert :size="16" aria-hidden="true" />
                  <span>你的草稿基于 r{{ data.revision }}；{{ conflict.latest ? '服务器为 r' + conflict.latest.revision : '服务器版本待读取' }}。{{ conflict.latest ? '无法安全合并，请先导出本地草稿，再放弃修改并核对差异。' : '本地修改未丢失。' }}</span>
                  <button class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="reloadAfterConflict">读取最新</button>
                  <button v-if="dirty" class="adm-btn adm-btn-sm" type="button" :disabled="busy" @click="download('draft')">导出本地草稿</button>
                </div>
                <div v-if="missingRewardEntryCount > 0 && !readOnly" class="adm-alert adm-ach-editor-alert" role="alert">
                  <span>奖励字典缺少 {{ missingRewardEntryCount }} 条成就引用的物品，保存草稿会被拦截。请先上传当前游戏的奖励配置。</span>
                  <button class="adm-btn adm-btn-sm" type="button" :disabled="busy || !!conflict" @click="openDialog('settings')">上传奖励配置</button>
                </div>
                <div v-if="loading && !draft" class="adm-editor-skeleton" aria-hidden="true">
                  <i class="skeleton-fill skeleton-title" /><i v-for="n in 6" :key="n" class="skeleton-fill skeleton-control" />
                </div>
                <form v-else-if="entry" class="adm-form adm-ach-fields" :class="{ 'adm-form-busy': saving }" novalidate @submit.prevent="save">
                  <fieldset class="adm-fieldset" :disabled="busy || readOnly || !!conflict">
                    <legend>基础与分类</legend>
                    <div class="adm-grid-2">
                      <AchievementBasicFields :candidate="entry" :categories="draft.categories.filter(c => c.enabled || c.category_id === entry.category_id)" />
                      <label>原始显示顺序<input v-model.number="entry.sort" type="number" step="1"></label>
                      <p class="adm-ach-full adm-ach-hint">退役会从玩家当前目录移出，保留全部个人记录。</p>
                    </div>
                  </fieldset>
                  <fieldset class="adm-fieldset" :disabled="busy || readOnly || !!conflict">
                    <legend>完成信息与奖励</legend>
                    <label>完成条件（选填）<textarea v-model="entry.condition" rows="3" maxlength="4000"></textarea></label>
                    <label class="adm-ach-reward-state">奖励资料<select :value="rewardState" @change="setRewardState($event.target.value)"><option value="unknown">资料未补齐</option><option value="none">确认无奖励</option><option value="known">已知奖励</option></select></label>
                    <div v-for="(reward, i) in entry.rewards || []" :key="i" class="adm-ach-reward-row">
                      <label>物品 {{ i + 1 }}<select :id="'reward-item-' + i" :value="reward.item_key" :aria-invalid="!!rewardError(i)" :aria-describedby="rewardError(i) ? 'reward-error-' + i : undefined" @change="setRewardItem(i, $event.target.value)"><option value="">请选择物品</option><option v-if="reward.item_key && !rewardItems.some(item => item.item_key === reward.item_key)" :value="reward.item_key">{{ reward.name || reward.item_key }}（不在当前奖励字典）</option><option v-for="item in rewardItems" :key="item.item_key" :value="item.item_key">{{ item.name }}</option></select></label>
                      <label>数量<input :value="reward.quantity" @input="reward.quantity = integerInput($event.target.value)" type="number" min="1" max="9007199254740991" step="1" inputmode="numeric" :aria-label="'奖励 ' + (i + 1) + ' 数量'" :aria-invalid="!!rewardError(i)" :aria-describedby="rewardError(i) ? 'reward-error-' + i : undefined"></label>
                      <button class="adm-btn adm-btn-sm" type="button" :aria-label="'删除奖励 ' + (i + 1)" @click="entry.rewards.splice(i, 1)">删除</button>
                      <p v-if="rewardError(i)" :id="'reward-error-' + i" class="adm-ach-field-error">{{ reward.item_key && !rewardItemKeys.has(reward.item_key) ? '物品不在奖励字典中' : rewardError(i) }}</p>
                    </div>
                    <button class="adm-btn adm-btn-sm adm-ach-inline" v-if="entry.rewards !== null" type="button" :disabled="(entry.rewards?.length || 0) >= rewardItems.length" @click="addReward">添加奖励</button>
                    <small v-if="entry.rewards !== null && !rewardItems.length" class="adm-ach-hint">奖励字典为空，请先上传当前游戏的奖励配置。</small>
                  </fieldset>
                  <fieldset class="adm-fieldset" :disabled="busy || readOnly || !!conflict">
                    <legend>关联密探</legend>
                    <div class="adm-ach-operator" role="group" aria-label="关联密探（选填，可多选）">
                      <p role="status">已选 {{ selectedOperators.length }} 名{{ selectedOperators.length ? '' : '，暂未关联密探' }}</p>
                      <div v-if="selectedOperators.length" class="adm-ach-operator-picked" aria-label="已选密探">
                        <button class="adm-btn adm-btn-sm" v-for="operator in selectedOperators" :key="operator.id" type="button" :aria-label="'移除关联密探 ' + operator.name" @click="entry.operator_ids = entry.operator_ids.filter(id => id !== operator.id)">{{ operator.name }} · 移除</button>
                      </div>
                      <label>搜索密探<input v-model="operatorQuery" type="search" placeholder="输入姓名或别名"></label>
                      <div class="adm-ach-operator-options">
                        <label v-for="operator in filteredOperators" :key="operator.id" class="adm-ach-check adm-ach-operator-option">
                          <input v-model="entry.operator_ids" type="checkbox" :value="operator.id">
                          <span>{{ operator.name }}<small>{{ operator.games.join(' / ') }}</small></span>
                        </label>
                        <p v-if="!filteredOperators.length" class="adm-ach-hint">没有匹配的密探，请换个关键词。</p>
                      </div>
                    </div>
                    <p class="adm-ach-full adm-ach-hint">仅在全部关联密探支持的游戏中显示。代号鸢已发布条目符合条件后自动加入如鸢草稿，发布后可见。</p>
                  </fieldset>
                  <fieldset class="adm-fieldset" :disabled="busy || readOnly || !!conflict">
                    <legend>进度规则</legend>
                    <label>目标数量（留空则不提供数值进度）<input :value="entry.target" @input="entry.target = $event.target.value === '' ? null : integerInput($event.target.value)" type="number" min="1" max="1000000000000" step="1" inputmode="numeric"></label>
                    <label>联动来源<select v-model="entry.linked_metric"><option :value="null">无联动</option><option value="yuan_bond_variants">鸢报羁绊种数（尚未接入）</option></select></label>
                    <p class="adm-ach-hint">已发布目标仅可增加；从无目标补充目标会保留人工状态。羁绊联动仅支持目标 1、3、10、20、50、100、200，本阶段不提供自动进度。</p>
                  </fieldset>
                  <p class="adm-ach-hint">成就 ID 由系统生成，发布后持续关联玩家记录。</p>
                </form>
                <div v-else class="adm-empty">
                  <MousePointerClick :size="28" aria-hidden="true" />
                  <strong>{{ !draft ? '等待读取成就目录' : !draft.entries.length ? '目录中暂无成就' : filtered.length ? '从左侧选择一条成就' : '没有符合条件的成就' }}</strong>
                </div>
              </div>
              <footer v-if="data && !readOnly" class="adm-pane-foot">
                <span class="adm-save-state" :class="{ 'adm-save-state-dirty': dirty && !saving }" role="status">
                  {{ saving ? '正在保存…' : dirty ? '有未保存修改' : data.revision > 0 ? 'r' + data.revision + ' · 已保存' : '已保存' }}
                </span>
                <button v-if="dirty || conflict" class="adm-btn touch-target" type="button" :disabled="busy" @click="discardChanges">放弃修改</button>
                <button class="adm-btn adm-btn-primary touch-target" type="button" :disabled="busy || !!conflict || !dirty" :aria-label="saving ? '正在保存' : undefined" @click="save">
                  <LoaderCircle v-if="saving" :size="16" class="adm-btn-spinner adm-spin" aria-hidden="true" /><span :class="{ 'adm-btn-saving-label': saving }">保存草稿</span>
                </button>
              </footer>
            </section>
          </div>
        </template>
      </div>
      <Teleport to="body">
        <div v-if="data && draft" v-show="activeDialog" class="adm-mask" :class="{ 'adm-mask-short': shortViewport }" :style="viewportStyle">
          <section ref="dialogPanel" class="adm-dialog adm-ach-dialog" role="dialog" aria-modal="true" aria-labelledby="adm-ach-dialog-title" tabindex="-1" @focusin="revealFocusedControl">
            <header class="adm-dialog-head">
              <h2 id="adm-ach-dialog-title">{{ activeDialog === 'publication' && publication?.restored_from ? '回滚预览' : dialogTitles[activeDialog] }}</h2>
              <button class="adm-icon adm-btn-quiet touch-target" type="button" title="关闭" aria-label="关闭" :disabled="busy" @click="closeDialog"><X :size="18" aria-hidden="true" /></button>
            </header>
            <div ref="dialogBody" class="adm-dialog-body adm-ach-dialog-body">
              <div v-if="error && activeDialog" ref="dialogErrorSummary" class="adm-alert" role="alert" tabindex="-1">{{ error }}</div>
              <section v-if="activeDialog === 'categories'" class="adm-ach-dialog-stack">
                <form class="adm-ach-category-add" @submit.prevent="addCategory">
                  <label class="adm-field"><span>新分类名称</span><input v-model.trim="categoryName" maxlength="100" :disabled="busy"></label>
                  <button class="adm-btn" :disabled="busy || !!conflict || dirty || !categoryName">新增分类</button>
                </form>
                <fieldset :disabled="busy || !!conflict" class="adm-fieldset">
                  <div v-for="c in draft.categories" :key="c.category_id" class="adm-ach-category-row">
                    <label class="adm-field"><span>名称</span><input v-model="c.name" maxlength="100"></label>
                    <label class="adm-field"><span>顺序</span><input v-model.number="c.sort" type="number" step="1"></label>
                    <label class="adm-ach-check"><input v-model="c.enabled" type="checkbox" :disabled="categoryCount(c.category_id) > 0">启用</label>
                    <small class="adm-ach-hint">{{ categoryCount(c.category_id) }} 条有效成就 · {{ c.category_id }}<span v-if="categoryCount(c.category_id)">；先迁移或退役成就才能停用</span></small>
                  </div>
                </fieldset>
              </section>
              <AchievementSettingsImport v-show="activeDialog === 'settings'" :game="game" :draft="draft" :busy="busy || !!conflict" :revision="data.revision" @apply="applySettings" />
              <section v-if="activeDialog === 'coverage'" class="adm-ach-dialog-stack">
                <p class="adm-ach-hint">发布时自动区分空目录和部分收录，无需手动填写；只有确认完整收录时才选择完整目录。</p>
                <label class="adm-field"><span>目录范围</span><select v-model="draft.data_status" :disabled="busy"><option value="empty">按目录内容自动确定</option><option value="partial">部分收录</option><option value="complete">完整收录（须人工确认）</option></select></label>
                <label class="adm-field"><span>收录范围说明（选填）</span><textarea v-model="draft.coverage" rows="2" maxlength="2000" :disabled="busy"></textarea></label>
              </section>
              <section v-if="activeDialog === 'import'" class="adm-ach-dialog-stack">
                <button class="adm-btn adm-ach-inline" type="button" :disabled="busy || dirty || !!conflict" @click="fileInput.click()"><FileUp :size="16" aria-hidden="true" />选择目录 JSON</button>
                <input data-testid="catalog-import" ref="fileInput" hidden type="file" accept=".json,application/json" @change="readFile">
                <template v-if="importDocument">
                  <p>{{ importName }} · 只合入草稿，文件缺失条目不会删除现有资料；确认发布后玩家可见。</p>
                  <label class="adm-field"><span>冲突处理</span><select v-model="importStrategy" :disabled="busy" @change="importPlan = null"><option value="keep">保留已有条目（默认）</option><option value="update">明确更新冲突条目</option></select></label>
                  <button class="adm-btn adm-ach-inline" type="button" :disabled="busy || dirty || !!conflict" @click="previewImport">预览导入</button>
                  <template v-if="importPlan">
                    <dl class="adm-ach-import-stats" aria-live="polite">
                      <div v-for="[outcome, label] in importOutcomes" :key="outcome"><dt>{{ label }}</dt><dd>{{ importCount(outcome) }}</dd></div>
                    </dl>
                    <p class="adm-ach-hint">非法条目阻止整批导入；未匹配 ID 将跳过。不会按名称自动合并。</p>
                    <details class="adm-ach-disclosure"><summary>逐条核对</summary><p v-for="(item, i) in importPlan.items" :key="i">{{ item.achievement_id || '新建条目' }} · {{ item.message }}</p></details>
                  </template>
                </template>
              </section>
              <section v-if="activeDialog === 'history'" class="adm-ach-dialog-stack">
                <p class="adm-ach-hint">保留最近 5 个旧版本。回滚也会核对进度兼容性，不覆盖他人修改。</p>
                <p>当前发布时间：{{ publishedAt }}<br>版本：{{ data.published.version }} · 发布者：{{ data.published.published_by }}</p>
                <label class="adm-field"><span>历史版本</span><select v-model="restoreVersion" :disabled="busy"><option value="">选择历史版本</option><option v-for="h in data.history" :key="h.version" :value="h.version">{{ h.published_at }} · {{ h.version }} · {{ h.published_by }}</option></select></label>
                <p class="adm-ach-hint">回滚前须先导出并放弃未发布草稿。</p>
                <div class="adm-ach-inline-actions">
                  <button class="adm-btn" type="button" :disabled="busy || dirty || !!conflict" @click="discard">放弃已保存草稿</button>
                  <button class="adm-btn" type="button" :disabled="busy || dirty || !!conflict || !restoreVersion" @click="previewPublication(restoreVersion)">对比并预览回滚</button>
                </div>
              </section>
              <section v-if="activeDialog === 'publication' && publication" class="adm-ach-dialog-stack">
                <p>新增 {{ changeCount('add') }} · 修改 {{ changeCount('update') }} · 退役 / 移除 {{ changeCount('retire') }}</p>
                <p v-if="publication.restored_from">将 {{ publication.restored_from }} 发布为一个新版本。</p>
                <p v-if="publication.settings_changed">奖励字典、积分档位或筛选配置有变化，将随本次目录一起发布。</p>
                <details v-if="publication.changes.length" class="adm-ach-disclosure"><summary>成就变更明细</summary><p v-for="c in publication.changes" :key="c.achievement_id">{{ changeLabels[c.kind] }} · {{ c.name }} · {{ c.achievement_id }}</p></details>
                <details v-if="publication.category_changes.length" class="adm-ach-disclosure"><summary>分类变更 {{ publication.category_changes.length }} 项</summary><p v-for="(c, i) in publication.category_changes" :key="i">{{ c }}</p></details>
                <p>范围：{{ publicationRange }}</p>
                <div v-if="publication.errors.length" class="adm-ach-field-error" role="alert">
                  <strong>请先修正以下问题：</strong>
                  <p v-for="issue in publicationIssues" :key="issue.entry?.achievement_id || 'catalog'">
                    <button v-if="issue.entry && !publication.restored_from" class="adm-btn adm-btn-sm" type="button" :disabled="busy" :title="issue.entry.achievement_id" @click="editPublicationIssue(issue.entry.achievement_id)">编辑「{{ issue.entry.name || issue.entry.achievement_id }}」</button>
                    <strong v-else-if="issue.entry">{{ issue.entry.name || issue.entry.achievement_id }}：</strong>
                    {{ issue.messages.join('；') }}
                  </p>
                </div>
                <div v-if="publication.progress_changes.length"><strong>进度规则变更：</strong><p v-for="(issue, i) in publication.progress_changes" :key="i">{{ issue }}</p></div>
              </section>
            </div>
            <footer v-if="activeDialog === 'import' || activeDialog === 'publication'" class="adm-dialog-foot">
              <button class="adm-btn" type="button" :disabled="busy" @click="closeDialog">取消</button>
              <button v-if="activeDialog === 'import'" class="adm-btn adm-btn-primary" type="button" :disabled="busy || dirty || !!conflict || !importPlan || importCount('invalid') > 0" @click="confirmImport">确认导入草稿{{ importCount('unmatched') ? '并跳过未匹配项' : '' }}</button>
              <button v-else class="adm-btn adm-btn-primary" type="button" :disabled="busy || dirty || !!conflict || !publication || publication.errors.length > 0" @click="publish">确认{{ publication?.restored_from ? '回滚并发布新版本' : '发布' }}</button>
            </footer>
            <footer v-else-if="activeDialog !== 'history'" class="adm-dialog-foot">
              <button class="adm-btn" type="button" :disabled="busy" @click="closeDialog">返回目录</button>
            </footer>
          </section>
        </div>
      </Teleport>
      <p v-if="notice" class="adm-notice" role="status">{{ notice }}</p>
    </main>
  </div>
</template>

<script setup>
import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { getOperatorCatalog } from '../../api/operator.js'
import { downloadJson } from '../../utils/downloadFile.js'
import AchievementSettingsImport from './AchievementSettingsImport.vue'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave, useRoute } from 'vue-router'
import { ArrowLeft, Ellipsis, FileCheck, FileDown, FileUp, History, Layers, ListChecks, ListTree, LoaderCircle, MousePointerClick, Plus, RefreshCw, Search, SearchX, TriangleAlert, Upload, X } from '@lucide/vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import { useBodyScrollLock } from '@/composables/useBodyScrollLock.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { dialog } from '@/utils/dialog.js'
import { PAGE_SIZE, rewardValidationError } from './rules.js'
import AchievementBasicFields from '../../components/achievement/AchievementBasicFields.vue'
import { auth } from '../../store/auth.js'
import { ADMIN_PERMISSIONS, hasPermission } from '../../utils/authPermissions.js'
import { achievementCatalogCommand, exportAchievementCatalog, getAchievementCatalogAdmin } from '../../api/achievementCatalogAdmin.js'

const route = useRoute()
const { isPhone } = useViewportTier()
const operators = ref([]), operatorQuery = ref('')
const page = ref(0)
const games = ['代号鸢', '如鸢']
const changeLabels = { add: '新增', update: '修改', retire: '退役 / 移除' }
const importOutcomes = [['add', '新增'], ['conflict', '冲突'], ['invalid', '非法'], ['unmatched', '未匹配'], ['same', '无变化']]
const dialogTitles = { categories: '分类管理', settings: '奖励字典与积分配置', coverage: '资料覆盖范围', import: '导入目录 JSON', history: '发布历史与回滚', publication: '发布预览' }
const game = ref(games.includes(route.query.game) ? route.query.game : games[0]), data = ref(null), draft = ref(null), selected = ref('')
const busy = ref(false), error = ref(''), notice = ref(''), search = ref(''), categoryFilter = ref(''), stateFilter = ref('')
const loading = ref(false), saving = ref(false), conflict = ref(null)
const categoryName = ref(''), publication = ref(null), restoreVersion = ref('')
const importDocument = ref(null), importPlan = ref(null), importStrategy = ref('keep'), importName = ref('')
const fileInput = ref(null), errorSummary = ref(null), dialogErrorSummary = ref(null), editor = ref(null), listPanel = ref(null)
const mobileDetail = ref(false), backTrigger = ref(null), newTrigger = ref(null)
let listScrollY = 0, backRow = '', confirming = false
const showMenu = ref(false), menuAnchor = ref(null), menuTrigger = ref(null)
const activeDialog = ref(''), dialogPanel = ref(null), dialogBody = ref(null)
const dialogVisible = computed(() => !!activeDialog.value)
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(dialogVisible, dialogBody, dialogPanel)
useBodyScrollLock(dialogVisible)
useModalFocus(() => dialogVisible.value, dialogPanel, { initialFocus: () => dialogPanel.value?.querySelector('header button'), onEscape: closeDialog, preventRestoreScroll: true })
const identity = computed(() => String(auth.userInfo?.id || ''))
const permitted = computed(() => !!identity.value && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.ACHIEVEMENT_CATALOG_WRITE))
function applySettings(settings) {
  Object.assign(draft.value, settings)
  publication.value = null
  notice.value = '奖励配置已应用到本地草稿，尚未保存或发布。'
}
const dirty = computed(() => !!data.value && JSON.stringify(draft.value) !== JSON.stringify(data.value.draft))
const entry = computed(() => draft.value?.entries.find(e => e.achievement_id === selected.value))
const entryDirty = computed(() => entry.value && (
  !same(entry.value, data.value.draft.entries.find(e => e.achievement_id === selected.value)) ||
  retired(entry.value) !== data.value.draft.retired_ids.includes(selected.value)
))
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
const readOnly = computed(() => compatibilityIssues.value.length > 0)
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
const categoryOrder = computed(() => new Map([...(data.value?.draft.categories || [])].sort((a, b) => a.sort - b.sort).map((c, i) => [c.category_id, i])))
const savedEntriesById = computed(() => new Map(data.value?.draft.entries.map(e => [e.achievement_id, e])))
const savedSort = e => savedEntriesById.value.get(e.achievement_id)?.sort ?? e.sort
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
}).sort((a, b) => (categoryOrder.value.get(savedEntriesById.value.get(a.achievement_id)?.category_id) ?? 100) -
  (categoryOrder.value.get(savedEntriesById.value.get(b.achievement_id)?.category_id) ?? 100) || savedSort(a) - savedSort(b) || a.achievement_id.localeCompare(b.achievement_id)))
const pageCount = computed(() => Math.max(1, Math.ceil(filtered.value.length / PAGE_SIZE)))
const pageEntries = computed(() => filtered.value.slice(page.value * PAGE_SIZE, (page.value + 1) * PAGE_SIZE))
const pageEntryStates = computed(() => new Map(pageEntries.value.map(entry => {
  const published = publishedById.value.get(entry.achievement_id)
  const state = retired(entry) ? '已退役' : !published ? '新增' : JSON.stringify(published) !== JSON.stringify(entry) ? '已修改' : ''
  return [entry.achievement_id, state]
})))
const hasFilters = computed(() => !!(search.value || categoryFilter.value || stateFilter.value))
function clearFilters() { search.value = ''; categoryFilter.value = ''; stateFilter.value = '' }
watch([search, categoryFilter, stateFilter], () => {
  page.value = 0
  if (!dirty.value && !conflict.value && !filtered.value.some(e => e.achievement_id === selected.value)) chooseDefault()
})
watch(page, () => {
  if (listPanel.value) listPanel.value.scrollTop = 0
  if (isPhone.value && !mobileDetail.value) window.scrollTo({ top: 0, behavior: 'instant' })
})
watch(pageCount, count => { page.value = Math.min(page.value, count - 1) })
const clone = value => JSON.parse(JSON.stringify(value))
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
let generation = 0
function retired(e) { return draft.value?.retired_ids.includes(e.achievement_id) }
function categoryLabel(id) {
  const label = draft.value?.categories.find(c => c.category_id === id)?.name || id
  return label === '无' ? '' : label
}
function categoryCount(id) { return activeEntries.value.filter(e => e.category_id === id).length }
function changeCount(kind) { return publication.value?.changes.filter(c => c.kind === kind).length || 0 }
function importCount(outcome) { return importPlan.value?.items.filter(i => i.outcome === outcome).length || 0 }
function accept(value) {
  data.value = value; draft.value = clone(value.draft); publication.value = null; importPlan.value = null
  conflict.value = null
  if (readOnly.value || !value.draft.entries.some(e => e.achievement_id === selected.value)) {
    mobileDetail.value = false
    chooseDefault()
  }
}
function chooseDefault() {
  selected.value = readOnly.value ? '' : filtered.value[0]?.achievement_id || ''
}
async function showError(message) {
  error.value = message
  await nextTick()
  const summary = activeDialog.value ? dialogErrorSummary.value : errorSummary.value
  summary?.focus()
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
    if (turn === generation) {
      // This API also returns the conflict code for stale import previews and rollback preconditions.
      if (e.code === 'achievement_catalog_conflict' && /目录已被其他管理员修改|目录版本冲突|旧目录需要离线核对/.test(e.message)) {
        conflict.value = {}
        activeDialog.value = ''
        if (isPhone.value && !mobileDetail.value) await showDetail(selected.value)
      }
      await showError(e.message)
    }
    return null
  } finally { if (turn === generation) busy.value = false }
}
const beginOperators = useCatalogUpdates('operator', value => { operators.value = value.operators })
async function load() {
  if (!permitted.value || busy.value) return
  const acceptOperators = beginOperators(() => permitted.value)
  const turn = generation
  loading.value = true
  const result = await run(async (game, user) => {
    const [catalog, operatorCatalog] = await Promise.all([getAchievementCatalogAdmin(game, user), getOperatorCatalog()])
    return { catalog, operators: operatorCatalog.operators }
  })
  if (turn === generation) loading.value = false
  if (result) {
    acceptOperators({ operators: result.operators })
    accept(result.catalog)
    if (!readOnly.value && typeof route.query.entry === 'string' && filtered.value.some(e => e.achievement_id === route.query.entry)) {
      await revealEntry(route.query.entry)
    }
  }
}
async function reload() {
  if (conflict.value) return reloadAfterConflict()
  if (!(await canDiscard('重新读取会放弃当前未保存修改。'))) return
  await load()
}
async function switchGame(value) {
  if (value === game.value || busy.value) return
  if (!(await canDiscard('切换游戏会放弃未保存修改。'))) return
  game.value = value; reset(); await load()
}
function reset() {
  generation++; busy.value = false; loading.value = false; saving.value = false; data.value = null; draft.value = null; selected.value = ''; publication.value = null
  mobileDetail.value = false; activeDialog.value = ''; showMenu.value = false; conflict.value = null
  importDocument.value = null; importPlan.value = null; restoreVersion.value = ''; error.value = ''; notice.value = ''
  page.value = 0; clearFilters(); categoryName.value = ''
}
async function command(action, fields = {}, message = '') {
  const revision = data.value.revision
  const result = await run((g, u) => achievementCatalogCommand(g, u, action, revision, fields), message)
  return result
}
async function save() {
  if (busy.value || !dirty.value || readOnly.value || conflict.value) return
  if (firstRewardError.value) { await showError('请修正奖励物品与数量后再保存。'); return }
  const validSort = value => Number.isInteger(value) && value >= -2147483648 && value <= 2147483647
  const category = draft.value.categories.find(c => c.sort !== undefined && !validSort(c.sort))
  if (category) return showError(`分类「${category.name || '未命名分类'}」的顺序须为 -2147483648 到 2147483647 之间的整数。`)
  const achievement = draft.value.entries.find(e => !validSort(e.sort))
  if (achievement) return showError(`成就「${achievement.name || '未命名成就'}」的原始显示顺序须为 -2147483648 到 2147483647 之间的整数。`)
  const turn = generation
  saving.value = true
  const value = await command('draft', { catalog: clone(draft.value) }, '草稿已保存，尚未发布。')
  if (turn === generation) saving.value = false
  if (value) accept(value)
}
async function canDiscard(message) {
  if (busy.value || confirming) return false
  if (!dirty.value) return true
  confirming = true
  const turn = generation
  try {
    return await dialog.confirm({ title: '放弃成就目录修改？', message, confirmText: '放弃修改', cancelText: '继续编辑' }) && turn === generation
  } finally { confirming = false }
}
async function discardChanges() {
  if (busy.value) return
  if (conflict.value) {
    if (!conflict.value.latest) return reloadAfterConflict(true)
    accept(conflict.value.latest)
  } else {
    draft.value = clone(data.value.draft)
    if (!entry.value) chooseDefault()
  }
  error.value = ''; notice.value = ''
}
function mergeDraft(base, local, server) {
  const result = clone(server)
  for (const key of Object.keys(base)) {
    if (same(base[key], local[key]) || same(local[key], server[key])) continue
    const idKey = key === 'entries' ? 'achievement_id' : key === 'categories' ? 'category_id' : null
    if (!idKey) {
      if (!same(base[key], server[key])) return null
      result[key] = clone(local[key])
      continue
    }
    // IDs are issued by the server. Never bring back a deleted row or overwrite a concurrent edit.
    const baseById = new Map(base[key].map(row => [row[idKey], row]))
    const serverIndex = new Map(server[key].map((row, i) => [row[idKey], i]))
    for (const row of local[key]) {
      const previous = baseById.get(row[idKey])
      if (same(previous, row)) continue
      const index = serverIndex.get(row[idKey])
      const current = server[key][index]
      if (!current || (!same(previous, current) && !same(row, current))) return null
      result[key][index] = clone(row)
    }
  }
  return result
}
async function reloadAfterConflict(discardLocal = false) {
  const latest = await run((g, u) => getAchievementCatalogAdmin(g, u))
  if (!latest) return
  const merged = !dirty.value || discardLocal ? latest.draft : !latest.compatibility_issues?.length && mergeDraft(data.value.draft, draft.value, latest.draft)
  if (!merged) { conflict.value = { latest }; return }
  accept(latest)
  draft.value = clone(merged)
  notice.value = dirty.value ? '已读取最新目录，本地修改仍在草稿中。' : '已读取最新目录。'
}
async function closeEditor() {
  if (!(await canDiscard('返回列表会放弃当前未保存修改。'))) return
  if (dirty.value && !conflict.value) await discardChanges()
  if (dirty.value && conflict.value) {
    await discardChanges()
    if (dirty.value) return
  }
  mobileDetail.value = false
  await nextTick()
  window.scrollTo({ top: listScrollY, behavior: 'instant' })
  const row = backRow && listPanel.value?.querySelector(`[data-achievement-id="${CSS.escape(backRow)}"]`)
  const target = row || newTrigger.value || listPanel.value
  target?.focus({ preventScroll: true })
}
async function showDetail(id) {
  if (!isPhone.value || mobileDetail.value) return
  listScrollY = window.scrollY
  backRow = id
  mobileDetail.value = true
  await nextTick()
  window.scrollTo({ top: 0, behavior: 'instant' })
  backTrigger.value?.focus({ preventScroll: true })
}
async function selectEntry(id) {
  if (busy.value || readOnly.value) return
  if (selected.value !== id) {
    if (!(await canDiscard('切换成就会放弃当前未保存修改。'))) return
    if (dirty.value || conflict.value) await discardChanges()
    if (dirty.value || conflict.value) return
    selected.value = id
    error.value = ''
    if (editor.value) editor.value.scrollTop = 0
  }
  await showDetail(id)
}
async function revealEntry(id) {
  if (editor.value) editor.value.scrollTop = 0
  const index = filtered.value.findIndex(e => e.achievement_id === id)
  if (index >= 0) page.value = Math.floor(index / PAGE_SIZE)
  selected.value = id
  await nextTick()
  const row = listPanel.value?.querySelector(`[data-achievement-id="${CSS.escape(id)}"]`)
  await showDetail(id)
  if (isPhone.value) backRow = id
  else row?.scrollIntoView({ block: 'nearest', behavior: 'instant' })
  if (!isPhone.value) editor.value?.focus({ preventScroll: true })
}
async function addEntry() {
  if (!(await canDiscard('新增成就会放弃当前未保存修改。'))) return
  const categories = data.value.draft.categories
  const category = categories.find(c => c.enabled && c.category_id === categoryFilter.value) || categories.find(c => c.enabled)
  const value = await command('entries', { category_id: category.category_id }, '已新建成就草稿。')
  if (value) { accept(value); clearFilters(); await revealEntry(value.draft.entries.at(-1).achievement_id) }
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
  if (activeDialog.value) activeDialog.value = ''
  if (!filtered.value.some(e => e.achievement_id === issue.entry.achievement_id)) clearFilters()
  await revealEntry(issue.entry.achievement_id)
  document.getElementById('reward-item-' + issue.index)?.focus()
}
async function previewPublication(restore = null) {
  closeMenu(true)
  const result = await command('preview', restore ? { restore_version: restore } : {})
  if (result) { publication.value = result; openDialog('publication') }
}
async function publish() {
  const preview = publication.value
  const value = await command('publish', preview.restored_from ? { restore_version: preview.restored_from } : {}, '目录已发布，玩家下次刷新即可获取。')
  if (value) { accept(value); restoreVersion.value = ''; closeDialog() }
}
async function discard() {
  if (!(await dialog.confirm({ title: '放弃已保存草稿？', message: '草稿将恢复为当前已发布目录。请先导出需要保留的资料。', confirmText: '放弃已保存草稿' }))) return
  const value = await command('discard', {}, '草稿已恢复为当前发布版本。')
  if (value) { accept(value); chooseDefault() }
}
async function readFile(event) {
  const file = event.target.files?.[0], turn = generation
  event.target.value = ''
  if (!file) return
  importPlan.value = null; importDocument.value = null; error.value = ''
  if (file.size > 2 * 1024 * 1024) { await showError('目录文件最多2MiB'); return }
  try {
    const document = JSON.parse(await file.text())
    if (turn !== generation) return
    importDocument.value = document; importName.value = file.name
  } catch (_) { if (turn === generation) await showError('文件不是有效 JSON') }
}
async function previewImport() {
  const result = await command('import-preview', { document: importDocument.value, strategy: importStrategy.value })
  if (result) importPlan.value = result
}
async function confirmImport() {
  const value = await command('import-confirm', { document: importDocument.value, strategy: importStrategy.value, preview_token: importPlan.value.preview_token }, '成就已导入草稿，可预览并确认发布。')
  if (value) { accept(value); importDocument.value = null; closeDialog() }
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
async function toggleMenu() {
  if (showMenu.value) return closeMenu()
  showMenu.value = true
  await nextTick()
  menuAnchor.value?.querySelector('.adm-pop a, .adm-pop button:not(:disabled)')?.focus()
}
function closeMenu(restore = false) {
  if (!showMenu.value) return
  showMenu.value = false
  if (restore) menuTrigger.value?.focus()
}
function onMenuFocusOut(event) {
  if (!menuAnchor.value?.contains(event.relatedTarget)) closeMenu()
}
function onOutsidePointer(event) {
  if (!menuAnchor.value?.contains(event.target)) closeMenu()
}
function exportFromMenu(scope) {
  closeMenu(true)
  return download(scope)
}
function openDialog(name) {
  closeMenu(true)
  error.value = ''
  activeDialog.value = name
  if (dialogBody.value) dialogBody.value.scrollTop = 0
}
async function closeDialog() {
  if (busy.value) return
  const editingCatalog = ['categories', 'settings', 'coverage'].includes(activeDialog.value)
  activeDialog.value = ''
  if (editingCatalog && dirty.value) await showDetail(selected.value)
}
async function editPublicationIssue(id) {
  activeDialog.value = ''
  if (!filtered.value.some(e => e.achievement_id === id)) clearFilters()
  await revealEntry(id)
}
watch(draft, () => { publication.value = null; importPlan.value = null }, { deep: true, flush: 'sync' })
watch([identity, permitted], () => { reset(); if (permitted.value) load() }, { immediate: true })
function beforeUnload(event) { if (dirty.value) { event.preventDefault(); event.returnValue = '' } }
window.addEventListener('beforeunload', beforeUnload)
onBeforeRouteLeave(() => canDiscard('离开会放弃当前未保存修改。'))
onMounted(() => document.addEventListener('pointerdown', onOutsidePointer))
onBeforeUnmount(() => {
  generation++
  document.removeEventListener('pointerdown', onOutsidePointer)
  window.removeEventListener('beforeunload', beforeUnload)
})
</script>

<style scoped src="./catalogAdminShared.css"></style>
<style scoped src="./catalogAdminMobile.css"></style>
