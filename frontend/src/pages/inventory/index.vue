<template>
  <InventoryLayout>
      <CompactToolHeader mobile-context :help-in-actions="isPhone" class="inventory-header" title="库存" help-page-key="inventory">
        <template #account>
          <DataAccountContextBar compact :accounts="accounts" :account-id="accountId" :game="agentGameFilter"
            :is-logged-in="auth.isLoggedIn" :loading="accountsLoading" :error="accountError" :before-switch="beforeAccountSwitch"
            :switch-disabled="accountSwitchBusy" switch-disabled-reason="正在保存或确认入账，请处理完成后再切换账号。" />
        </template>
        <template v-if="!isPhone" #primary-actions>
          <div class="inventory-actions">
            <button type="button" class="btn primary reward-entry" :disabled="rewardEntryDisabled || rewardImportBusy || dailyBusy || mailboxBusy"
              aria-haspopup="dialog" aria-controls="reward-entry-panel" :aria-expanded="!!rewardEntryWorkspace?.mode"
              @click="openRewardEntry('manual', $event.currentTarget)"><Plus :size="16" aria-hidden="true" />记一笔</button>
            <button v-if="activeTab === 'manifest'" type="button" class="btn ghost inventory-entry" :disabled="stockEntryDisabled" @click="openStockEntry"><Pencil :size="16" aria-hidden="true" />更新数量</button>
          </div>
        </template>
        <template #actions="{ toggleHelp, helpOpen, helpId }">
          <button v-if="isPhone" type="button" class="btn primary reward-entry" :disabled="rewardEntryDisabled || rewardImportBusy || dailyBusy || mailboxBusy"
            aria-haspopup="dialog" aria-controls="reward-entry-panel" :aria-expanded="!!rewardEntryWorkspace?.mode"
            @click="openRewardEntry('manual', $event.currentTarget)"><Plus :size="16" aria-hidden="true" />记一笔</button>
          <button v-else type="button" class="act-btn archive-toggle" :disabled="inventoryExchangeDisabled" aria-label="导入/导出" title="导入/导出" aria-haspopup="dialog" @click="openInventoryExchange">
            <Archive :size="15" aria-hidden="true" /><span class="archive-toggle-label">导入/导出</span>
          </button>
          <details class="tool-more">
            <summary aria-label="更多页面操作"><span v-if="isPhone" class="sr-only">更多</span><template v-else>更多</template></summary>
            <div class="tool-more-content" :class="{ 'more-menu': isPhone }" @click.capture="$event.currentTarget.parentElement.open = false; $event.currentTarget.parentElement.querySelector('summary').focus()">
              <template v-if="isPhone">
                <button type="button" :disabled="inventoryExchangeDisabled" aria-label="导入/导出" title="导入/导出" aria-haspopup="dialog" @click="openInventoryExchange">
                  <Archive :size="16" aria-hidden="true" />导入 / 导出
                </button>
                <button type="button" :aria-expanded="helpOpen" :aria-controls="helpId" @click="toggleHelp">
                  <CircleHelp :size="16" aria-hidden="true" />帮助
                </button>
              </template>
              <button v-if="activeTab !== 'manifest'" type="button" :class="{ 'act-btn': !isPhone }" :disabled="stockActionBlocked" @click="openMailboxReserve">
                <Mail v-if="isPhone" :size="16" aria-hidden="true" />邮件储备
              </button>
              <p v-if="isPhone" aria-label="库存目录信息">
                道具 {{ itemCatalogCount }} 种 · 心纸 {{ agentCatalogReady ? agentGameCatalogCount : '—' }} 种<br />
                目录更新 <time :datetime="CATALOG_VERSION">{{ CATALOG_VERSION }}</time>
              </p>
              <div v-else-if="activeTab === 'manifest'" class="tool-summary" aria-label="库存目录信息">
                <span>道具 <b>{{ itemCatalogCount }}</b> 种</span><span>心纸 <b>{{ agentCatalogReady ? agentGameCatalogCount : '—' }}</b> 种</span>
                <span>目录更新 <time :datetime="CATALOG_VERSION">{{ CATALOG_VERSION }}</time></span>
              </div>
            </div>
          </details>
        </template>
      </CompactToolHeader>

      <section>
        <div class="wrap" :class="{ 'skeleton-space': activeTab === 'manifest' && showStockSkeleton }">
          <ToolTaskPrompt v-if="!editingStock && inventoryPrompt && (activeTab === 'manifest' || !inventoryAccountReady || !!error)"
            class="inventory-task-prompt" v-bind="inventoryPrompt"
            @primary="inventoryPrompt.error ? retryInventoryRead() : openStockEntry()" />
          <p v-else-if="accountsLoading" class="sr-only skeleton-status" role="status">正在读取游戏账号</p>

          <div v-if="inventoryAccountReady || accountsLoading" v-show="activeTab === 'manifest'"
            class="inventory-quickbar" :inert="accountsLoading">
            <RewardEntryWorkspace ref="dailyRewards" :key="'daily:' + (auth.userInfo?.id || '')" compact-daily
              :account-id="inventoryAccountReady ? accountId : ''" :account-name="currentAccountName" :game="agentGameFilter"
              :disabled="rewardEntryDisabled || rewardImportBusy || mailboxBusy || !!rewardEntryWorkspace?.mode"
              @busy="dailyBusy = $event" @imported="onRewardImported" @manage-mailbox="openMailboxReserve" />
            <MailboxReserve ref="mailboxReserve" :account-id="inventoryAccountReady ? accountId : ''" :user-id="String(auth.userInfo?.id || '')"
              :disabled="rewardEntryDisabled || rewardImportBusy || dailyBusy || !!rewardEntryWorkspace?.mode"
              @busy="mailboxBusy = $event" @recorded="onRewardImported" @saved="onMailboxSaved" />
          </div>

          <RewardEntryWorkspace ref="rewardEntryWorkspace" :key="auth.userInfo?.id || ''" compact
            :accounts="accounts" :before-account-switch="beforeAccountSwitch" :account-switch-busy="accountSwitchBusy"
            :account-id="accountId" :account-name="currentAccountName" :game="agentGameFilter"
            :disabled="rewardEntryDisabled || dailyBusy || mailboxBusy" :resource-busy="drawResourceLocked" :before-close="confirmDrawDraft"
            @busy="rewardImportBusy = $event" @imported="onRewardImported"
            @snapshot-saved="recordsWorkspace?.finishSnapBackfill()">
            <template #actions />
            <template #resource-entry="{ operation }">
              <DrawResourceEntry ref="drawResourceEntry" embedded :operation="operation" :account-id="accountId"
                :user-id="String(auth.userInfo?.id || '')" :game="agentGameFilter" :disabled="drawResourceDisabled"
                @busy="drawResourceLocked = $event" @recorded="onRewardImported" />
            </template>
          </RewardEntryWorkspace>

          <DataExchangeDialog v-model:open="showArchive" v-model:tab="inventoryExchangeTab" :account-name="currentAccountName" :game="agentGameFilter" :busy="importing || exporting" :backdrop-busy="readingImportFile" :before-close="beforeCloseInventoryExchange" @close="discardInventoryImport">
            <template #import>
              <input ref="inventoryImportFile" type="file" hidden accept=".json,application/json" :disabled="inventoryImportInputDisabled" @change="onFilePick" />
              <BackupImportPanel feature="库存" :account-name="currentAccountName" :filename="importFilename || (inventoryFileSummary ? '粘贴的备份内容' : '')"
                :source-name="inventoryFileSummary?.sourceName" :target-label="inventoryFileSummary?.targetLabel"
                :sources="inventoryImportSources" :disabled="inventoryImportInputDisabled" :done="inventoryImportSuccess"
                :done-title="inventoryFileSummary?.targetLabel ? '已导入到文件指定的账号' : ''"
                @choose="inventoryImportFile.value = ''; inventoryImportFile.click()" @again="restartInventoryImport">
                <template #intro>
                  <div class="backup-import-actions">
                    <button class="backup-import-text" type="button" :disabled="stockEntryDisabled || inventoryExchangeConfirmingClose" @click="followInventoryImportGuide()">手动盘点</button>
                    <router-link v-if="syncAllowed" :to="maayuanSyncRoute" custom v-slot="{ href, navigate }">
                      <a class="backup-import-text" :href="href" :aria-disabled="importing || inventoryExchangeConfirmingClose" @click.prevent="followInventoryImportGuide(navigate)">用 MaaYuan 同步</a>
                    </router-link>
                  </div>
                </template>
                <template v-if="inventoryFileSummary && !importResult">
                  <BackupImportSummary :counts="[['库存快照', inventoryFileSummary.snapshots], ['奖励流水', inventoryFileSummary.rewards]]">确认导入后才会写入，请核对目标账号和记录数量。</BackupImportSummary>
                  <p id="inventory-import-tip" class="backup-import-warning">完整库存快照可能覆盖已有数量，请先备份。</p>
                  <BackupImportDetails v-if="inventoryFileSummary.accounts.length">
                    <ul><li v-for="(account, index) in inventoryFileSummary.accounts" :key="index">{{ account }}</li></ul>
                  </BackupImportDetails>
                </template>
                <p v-if="readingImportFile" role="status">正在核对备份…</p>
                <div v-if="importError" class="backup-import-actions">
                  <p id="inventory-import-error" class="import-error" role="alert">{{ importError }}</p>
                  <button v-if="inventoryFileRetry && !inventoryFileSummary" class="backup-import-text" type="button" :disabled="inventoryImportInputDisabled" @click="readBackupFile(...inventoryFileRetry)">重试</button>
                </div>
                <ImportMoreOptions summary="其他导入方式" :open="importPasteActive || undefined" @toggle="importPasteActive && ($event.currentTarget.open = true)">
                  <textarea id="inventory-import-json" v-model="importText" :disabled="inventoryImportInputDisabled" aria-label="库存备份内容"
                    :aria-invalid="!!importError" :aria-describedby="importError ? 'inventory-import-error' : undefined"
                    autocomplete="off" placeholder="也可以把备份文件内容粘贴到这里" @input="onInventoryPasteInput"></textarea>
                  <button v-if="importText.trim() && !inventoryFileSummary && !importFilename" type="button" class="btn ghost" :disabled="inventoryImportInputDisabled" @click="previewInventoryPaste">核对内容</button>
                  <button class="btn ghost" type="button" :disabled="inventoryImportInputDisabled" aria-describedby="inventory-import-example-tip" @click="fillExample">{{ loadingExample ? "加载中…" : "示例导入" }}</button>
                  <p id="inventory-import-example-tip">请勿将示例导入实际库存，确认后会写入账号数据。</p>
                </ImportMoreOptions>
              </BackupImportPanel>
            </template>
            <template #import-footer><button v-if="inventoryFileSummary && !importResult" class="btn primary" type="button" :disabled="!auth.isLoggedIn || editingStock || inventoryImportInputDisabled" @click="doImport">{{ importing ? '导入中…' : '确认导入 ' + inventoryFileSummary.count + ' 条' }}</button></template>
            <template #export>
              <BackupExportPanel title="库存备份" contents="库存数量和全部奖励流水" :notice="exportNotice">
                <ImportMoreOptions v-if="accounts.length >= 2" summary="更多下载方式">
                  <button class="btn ghost" type="button" :disabled="inventoryExportDisabled" @click="doExport(true)">下载全部账号备份（{{ accounts.length }} 个账号）</button>
                </ImportMoreOptions>
              </BackupExportPanel>
            </template>
            <template #export-footer><button class="btn primary" type="button" :disabled="inventoryExportDisabled" @click="doExport()">{{ importing || exporting ? '正在处理…' : '下载备份' }}</button></template>
          </DataExchangeDialog>

          <InventoryWorkspaceTabs
            :active-tab="activeTab" :is-phone="isPhone" @select="setTab"
          />

          <!-- 追踪目录（YuanHub 当前支持的追踪范围，登录后叠加云端库存） -->
          <div
            id="inventory-panel-manifest"
            role="tabpanel"
            aria-labelledby="inventory-tab-manifest"
            tabindex="0"
            v-show="activeTab === 'manifest'"
            ref="manifestPanel"
            class="panel"
          >
            <div class="manifest-toolbar" :class="{ 'phone-toolbar': phoneManifest }">
              <div
                class="type-switch manifest-type-switch"
                role="group"
                aria-label="库存类型"
              >
                <button
                  :disabled="editingStock"
                  :aria-pressed="entityType === 'item'"
                  :class="{ on: entityType === 'item' }"
                  aria-label="切换到背包道具"
                  @click="setEntityType('item')"
                >
                  <span class="manifest-type-label-full">背包道具</span>
                  <span class="manifest-type-label-compact" aria-hidden="true">道具</span>
                </button>
                <button
                  :disabled="editingStock"
                  :aria-pressed="entityType === 'agent'"
                  :class="{ on: entityType === 'agent' }"
                  aria-label="切换到密探心纸"
                  @click="setEntityType('agent')"
                >
                  <span class="manifest-type-label-full">密探心纸</span>
                  <span class="manifest-type-label-compact" aria-hidden="true">心纸</span>
                </button>
                <span class="sp"></span>
              </div>
              <button v-if="phoneManifest && activeTab === 'manifest'" ref="phoneStockEntry" type="button" class="inventory-entry" :disabled="stockEntryDisabled" @click="openStockEntry">
                <Pencil :size="14" aria-hidden="true" />更新数量
              </button>
              <div class="manifest-bar">
                <span class="manifest-bar-divider" aria-hidden="true"></span>
                <div v-if="entityType === 'agent'" class="manifest-bar-summary">
                  <div class="mf-stats">
                    <div class="mf-stat">
                      <b class="mf-num">{{ favoriteLoaded ? agentVersionFavoriteCount : "—" }}</b
                      ><span class="mf-k">特别关注</span>
                    </div>
                  </div>
                </div>
                <span class="manifest-bar-spacer" aria-hidden="true"></span>
                <div v-if="entityType === 'item'" class="manifest-item-tools">
                  <Search v-if="phoneManifest" :size="15" aria-hidden="true" />
                  <input
                    id="manifest-search"
                    v-model.trim="manifestSearch"
                    :disabled="editingStock"
                    name="manifest-search"
                    class="mf-search"
                    type="search"
                    aria-label="搜索库存名称或 ID"
                    :placeholder="phoneManifest ? '搜索道具' : '搜索道具名称 / ID'"
                  />
                  <div class="mf-filter">
                    <button
                      :disabled="editingStock"
                      :aria-pressed="manifestFilter === 'all'"
                      :class="{ on: manifestFilter === 'all' }"
                      @click="manifestFilter = 'all'"
                    >
                      全部
                    </button>
                    <button
                      :disabled="editingStock"
                      :aria-pressed="manifestFilter === 'owned'"
                      :class="{ on: manifestFilter === 'owned' }"
                      @click="manifestFilter = 'owned'"
                    >
                      已持有
                    </button>
                    <button
                      :disabled="editingStock"
                      :aria-pressed="manifestFilter === 'missing'"
                      :class="{ on: manifestFilter === 'missing' }"
                      @click="manifestFilter = 'missing'"
                    >
                      未持有
                    </button>
                  </div>
                </div>
                <div v-if="inventoryAccountReady || accountsLoading" class="inventory-freshness" :class="{ 'is-reading': !error && stockReading }" aria-label="当前库存类型的完整盘点时间" role="status">
                  <span class="freshness-label" :class="{ 'sr-only': phoneManifest }">最近完整盘点</span>
                  <span v-if="error">读取失败</span>
                  <span v-else-if="stockReading">读取中…</span>
                  <time v-else-if="currentFullBaselineAt" :datetime="currentFullBaselineAt"
                    :title="phoneManifest ? fmtTime(currentFullBaselineAt) : undefined"
                    :aria-label="phoneManifest ? fmtTime(currentFullBaselineAt) : undefined">{{ phoneManifest ? baselineAge(currentFullBaselineAt) : fmtTime(currentFullBaselineAt) }}</time>
                  <span v-else-if="phoneManifest">未盘点<span v-if="inventorySetupNeeded && entityType === 'item'" class="sr-only">，— 表示数量未知</span></span>
                  <span v-else>{{ inventorySetupNeeded && entityType === 'item' ? '未盘点，— 表示数量未知' : '尚无完整盘点' }}</span>
                </div>
                <span v-if="error" class="mf-sync-error" role="status"
                  >库存未能读取：{{ error }}。{{ currentEntries.length ? '下方保留上次读取内容，请重试确认最新库存。' : '当前按 0 显示，不代表实际库存；请重试读取。' }}</span
                >
              </div>
            </div>

            <div
              v-if="editingStock || stockSaveNotice"
              class="manifest-intro"
              :class="{ 'is-editing': editingStock }"
            >
              <aside
                class="manifest-scope"
                :class="{ 'is-editing': editingStock }"
              >
                <Pencil v-if="editingStock" :size="16" aria-hidden="true" />
                <Info v-else :size="16" aria-hidden="true" />
                <p v-if="editingStock">
                  正在编辑「{{ currentAccountName }}」的{{
                    stockEditScopeName
                      ? "「" + stockEditScopeName + "」库存"
                      : entityType === "agent"
                        ? "心纸库存"
                        : "道具库存"
                  }}
                  · 已修改
                  <b>{{ stockChangedCount }}</b> 项
                </p>
                <div v-if="editingStock" class="manifest-edit-actions">
                  <label v-if="needsFullStockConfirmation" class="stock-baseline-confirmation">
                    <input
                      v-model="stockBaselineConfirmed"
                      type="checkbox"
                      :disabled="stockInputsLocked"
                    />
                    <span>我已核对全部{{ entityType === 'agent' ? '心纸' : '道具' }}库存，未填写项按 0 计；确认建立完整盘点基准</span>
                  </label>
                  <button
                    type="button"
                    :disabled="savingStock"
                    @click="requestCancelStockEdit"
                  >
                    <X :size="14" />取消
                  </button>
                  <button
                    type="button"
                    class="primary"
                    :disabled="!canSaveStock"
                    @click="saveStockEdit"
                  >
                    <Save :size="14" />{{
                      savingStock ? "保存中…" : pendingStockDocument ? "原样重试盘点" : stockChangedCount ? "保存库存" : "确认盘点"
                    }}
                  </button>
                </div>
                <span
                  v-if="stockSaveNotice && !editingStock"
                  class="stock-save-notice"
                  role="status"
                  aria-live="polite"
                  >{{ stockSaveNotice }}</span
                >
              </aside>
            </div>

            <div
              v-if="entityType === 'agent'"
              class="agent-controls"
              :class="{
                'is-editing': editingStock,
                'is-collapsed': agentControlsCollapsed,
              }"
              aria-label="密探清单工具"
            >
              <button
                type="button"
                class="agent-controls-toggle"
                :aria-expanded="!agentControlsCollapsed"
                :aria-label="agentControlsToggleLabel"
                :data-tooltip="agentControlsToggleLabel"
                @click="agentControlsCollapsed = !agentControlsCollapsed"
              >
                <ChevronLeft
                  v-if="editingStock && agentControlsCollapsed"
                  :size="17"
                  aria-hidden="true"
                />
                <ChevronRight
                  v-else-if="editingStock"
                  :size="17"
                  aria-hidden="true"
                />
                <ChevronDown
                  v-else-if="agentControlsCollapsed"
                  :size="17"
                  aria-hidden="true"
                />
                <ChevronUp v-else :size="17" aria-hidden="true" />
                <span>{{ agentControlsToggleLabel }}</span>
              </button>
              <label class="agent-control-search">
                <Search :size="15" aria-hidden="true" />
                <span class="sr-only">搜索密探</span>
                <input
                  :id="editingStock ? 'agent-editor-search' : 'agent-search'"
                  v-model.trim="manifestSearch"
                  :name="editingStock ? 'agent-editor-search' : 'agent-search'"
                  type="search"
                  placeholder="搜索名称 / 属性 / 职业"
                />
              </label>
              <details
                ref="agentFilterPanel"
                class="agent-filter-panel"
                @toggle="positionAgentFilterMenu"
              >
                <summary>
                  <ListFilter :size="15" aria-hidden="true" />筛选<span
                    v-if="agentFacetCount"
                    >{{ agentFacetCount }}</span
                  >
                </summary>
                <div class="agent-filter-menu">
                  <div class="agent-filter-menu-head">
                    <strong>筛选条件</strong>
                    <label
                      class="agent-gold-filter"
                      :class="{ selected: agentRarityFilters.length === 1 && agentRarityFilters[0] === '5' }"
                    >
                      <input
                        type="checkbox"
                        :checked="agentRarityFilters.length === 1 && agentRarityFilters[0] === '5'"
                        @change="agentRarityFilters = $event.target.checked ? ['5'] : []"
                      />只选金色 / 绝密
                    </label>
                    <button
                      v-if="agentFacetCount"
                      type="button"
                      @click="clearAgentFacetFilters"
                    >
                      清空
                    </button>
                  </div>
                  <div class="agent-filter-group" role="group" aria-label="库存">
                    <span class="agent-filter-group-title" aria-hidden="true">库存</span>
                    <div class="agent-filter-options">
                      <label
                        v-for="option in AGENT_STATUS_OPTIONS"
                        :key="option.id"
                        :class="{ selected: agentStatusFilters.includes(option.id) }"
                        ><input
                          v-model="agentStatusFilters"
                          type="checkbox"
                          :value="option.id"
                        />{{ option.label }}</label
                      >
                    </div>
                  </div>
                  <div class="agent-filter-group" role="group" aria-label="品质">
                    <span class="agent-filter-group-title" aria-hidden="true">品质</span>
                    <div class="agent-filter-options">
                      <label
                        v-for="rarity in AGENT_RARITIES"
                        :key="rarity"
                        :class="{ selected: agentRarityFilters.includes(String(rarity)) }"
                        ><input
                          v-model="agentRarityFilters"
                          type="checkbox"
                          :value="String(rarity)"
                        />{{ OPERATOR_RARITY_LABELS[rarity] }}</label
                      >
                    </div>
                  </div>
                  <div class="agent-filter-group" role="group" aria-label="属性">
                    <span class="agent-filter-group-title" aria-hidden="true">属性</span>
                    <div class="agent-filter-options">
                      <label
                        v-for="prof in AGENT_PROFS"
                        :key="prof"
                        :class="{ selected: agentProfFilters.includes(prof) }"
                        ><input
                          v-model="agentProfFilters"
                          type="checkbox"
                          :value="prof"
                        />{{ prof }}</label
                      >
                    </div>
                  </div>
                  <div class="agent-filter-group" role="group" aria-label="职业">
                    <span class="agent-filter-group-title" aria-hidden="true">职业</span>
                    <div class="agent-filter-options">
                      <label
                        v-for="prof in agentSubProfs"
                        :key="prof"
                        :class="{ selected: agentSubProfFilters.includes(prof) }"
                        ><input
                          v-model="agentSubProfFilters"
                          type="checkbox"
                          :value="prof"
                        />{{ prof }}</label
                      >
                    </div>
                  </div>
                </div>
              </details>
              <div
                class="agent-favorite-mode"
                role="group"
                aria-label="关注显示方式"
              >
                <button
                  v-for="mode in AGENT_FAVORITE_MODES"
                  :key="mode.id"
                  type="button"
                  :class="{ on: agentFavoriteMode === mode.id }"
                  :aria-pressed="agentFavoriteMode === mode.id"
                  :disabled="
                    (mode.id === 'priority' && agentSort === 'backpack') ||
                    (mode.id === 'only' &&
                      (!auth.isLoggedIn || !accountId || favoriteLoading))
                  "
                  :title="mode.id === 'priority' && agentSort === 'backpack' ? '背包顺序保持固定排列，不置顶关注密探' : undefined"
                  @click="agentFavoriteMode = mode.id"
                >
                  {{ mode.label }}
                </button>
              </div>
              <div class="agent-sort-row">
                <details class="agent-menu-control agent-sort-control">
                  <summary :aria-label="'排序方式：' + agentSortLabel">
                    <ArrowDownUp :size="15" aria-hidden="true" />
                    <span>{{ agentSortLabel }}</span>
                    <ChevronDown :size="15" aria-hidden="true" />
                  </summary>
                  <div
                    class="agent-menu-options"
                    role="listbox"
                    aria-label="排序方式"
                  >
                    <button
                      v-for="option in AGENT_SORT_OPTIONS"
                      :key="option.id"
                      type="button"
                      role="option"
                      :aria-selected="agentSort === option.id"
                      :class="{ selected: agentSort === option.id }"
                      @click="chooseAgentMenuValue($event, 'sort', option.id)"
                    >
                      <span>{{ option.label }}</span>
                      <Check
                        v-if="agentSort === option.id"
                        :size="14"
                        aria-hidden="true"
                      />
                    </button>
                  </div>
                </details>
                <button
                  type="button"
                  class="agent-sort-direction"
                  :class="{ asc: agentSortDirection === 'asc' }"
                  :aria-label="agentSortDirectionButtonLabel"
                  :data-tooltip="agentSortDirectionButtonLabel"
                  @click="toggleAgentSortDirection"
                >
                  <ArrowDown :size="16" aria-hidden="true" />
                  <span class="agent-sort-direction-label">{{ agentSortDirection === 'asc' ? '升序' : '降序' }}</span>
                </button>
                <details
                  v-if="!editingStock"
                  class="agent-menu-control agent-group-control"
                >
                  <summary :aria-label="'分组方式：' + agentGroupLabel">
                    <Layers3 :size="15" aria-hidden="true" />
                    <span>{{ agentGroupLabel }}</span>
                    <ChevronDown :size="15" aria-hidden="true" />
                  </summary>
                  <div
                    class="agent-menu-options"
                    role="listbox"
                    aria-label="分组方式"
                  >
                    <button
                      v-for="option in AGENT_GROUP_OPTIONS"
                      :key="option.id"
                      type="button"
                      role="option"
                      :aria-selected="agentGroupBy === option.id"
                      :class="{ selected: agentGroupBy === option.id }"
                      @click="chooseAgentMenuValue($event, 'group', option.id)"
                    >
                      <span>{{ option.label }}</span>
                      <Check
                        v-if="agentGroupBy === option.id"
                        :size="14"
                        aria-hidden="true"
                      />
                    </button>
                  </div>
                </details>
              </div>
              <button
                v-if="agentFiltersActive"
                type="button"
                class="agent-reset"
                @click="resetAgentFilters"
              >
                <X :size="14" aria-hidden="true" />清除
              </button>
              <span v-if="agentCatalogReady && !stockReading && !error && !accountError" class="agent-result" role="status"
                >显示
                {{
                  editingStock
                    ? visibleStockEditorEntries.length
                    : manifestEntries.length
                }}
                / {{ agentGameCatalogCount }} · {{ agentGameFilter }}</span
              >
              <span
                v-if="favoriteLoading"
                class="agent-sync-state"
                role="status"
                >正在同步关注…</span
              >
              <span
                v-else-if="favoriteError"
                class="agent-sync-state is-error"
                role="status"
              >
                {{ favoriteError }}
                <button v-if="!favoriteLoaded" type="button" class="link" @click="loadAgentFavorites()">重试同步</button>
              </span>
            </div>

            <div v-if="entityType === 'agent' && agentCatalogError" class="inventory-inline-state is-error" role="alert">
              {{ agentCatalogError }}，暂不能查看或编辑心纸。
              <button type="button" class="link" @click="loadAgentCatalog">重试同步</button>
            </div>
            <p v-if="showStockSkeleton" class="sr-only skeleton-status" role="status">正在加载追踪目录…</p>
            <OperatorSkeleton v-if="showStockSkeleton && entityType === 'agent'" class="inventory-skeleton" />
            <div v-else-if="entityType === 'agent' && (agentCatalogError || error || accountError)" class="state slim">{{ agentCatalogError ? '密探目录不可用' : '心纸库存不可用' }}</div>
            <div v-else-if="(stockReading && !showStockSkeleton) || (entityType === 'agent' && !agentCatalogReady)" class="state" role="status">正在加载追踪目录…</div>
            <div
              v-else-if="editingStock"
              class="backpack stock-editor"
              :class="{ 'is-agent-editor': entityType === 'agent' }"
            >
              <p
                v-if="stockDraftError || stockEditError"
                class="stock-edit-error"
              >
                {{ stockDraftError || stockEditError }}
              </p>
              <div v-if="showBirdFoodOrder" class="stock-edit-order">
                <span aria-hidden="true">排列</span>
                <div class="type-switch" role="group" aria-label="鸟食排列顺序">
                  <button
                    v-for="preset in BIRD_FOOD_ORDER_PRESETS"
                    :key="preset.id"
                    type="button"
                    :class="{ on: birdFoodOrder === preset.id }"
                    :aria-pressed="birdFoodOrder === preset.id"
                    @click="setBirdFoodOrder(preset.id)"
                  >
                    {{ preset.label }}
                  </button>
                </div>
              </div>
              <div
                v-if="visibleStockEditorEntries.length === 0"
                class="state slim"
              >
                当前筛选下没有密探
              </div>
              <ul class="slot-grid stock-edit-grid">
                <li
                  v-for="e in visibleStockEditorEntries"
                  :key="e.id"
                  class="slot stock-edit-slot"
                  :class="{ 'is-changed': isValidStockCount(stockDraft[e.id]) && (stockOriginal[e.id] === '' || Number(stockDraft[e.id]) !== Number(stockOriginal[e.id] || 0)) }"
                >
                  <div
                    class="slot-ic"
                    :class="{ 'is-agent': entityType === 'agent' }"
                  >
                    <div class="slot-ph">
                      <span class="ph-seal">图</span>
                      <span class="ph-mono">{{ monogram(e) }}</span>
                    </div>
                    <img
                      class="slot-img xinzhi-icon"
                      :data-rarity="xinzhiRarity(e.id, agentRarityById.get(e.id) ?? e.rarity)"
                      v-batch-image="iconSrc(e)"
                      :alt="e.name || e.id"
                      width="96"
                      height="96"
                      @load="onXinzhiLoad"
                      @error="onImgError"
                    />
                  </div>
                  <InventoryItemName :entry="e" />
                  <span v-if="isValidStockCount(stockDraft[e.id]) && (stockOriginal[e.id] === '' || Number(stockDraft[e.id]) !== Number(stockOriginal[e.id] || 0))" class="stock-changed-mark" aria-label="已修改">已改</span>
                  <span
                    v-if="entityType === 'agent'"
                    class="slot-tag star"
                    :class="'s' + e.rarity"
                    >{{ e.rarity }}星 · {{ e.prof }} · {{ e.subProf }}</span
                  >
                  <div
                    class="stock-stepper"
                    :class="{ invalid: !isBlankManualStock(e.id) && !isValidStockCount(stockDraft[e.id]) }"
                  >
                    <button
                      type="button"
                      :disabled="
                        stockInputsLocked ||
                        !isValidStockCount(stockDraft[e.id]) ||
                        Number(stockDraft[e.id]) <= 0
                      "
                      :aria-label="'减少' + (e.name || e.id) + '库存'"
                      @click="adjustStockCount(e.id, -1)"
                    >
                      <Minus :size="16" />
                    </button>
                    <input
                      v-model="stockDraft[e.id]"
                      :placeholder="entityType === 'item' && MANUAL_ITEM_IDS.has(e.id) ? '未填写' : undefined"
                      :title="entityType === 'item' && MANUAL_ITEM_IDS.has(e.id) ? '手动记录；留空保留原值，填 0 表示没有' : undefined"
                      class="stock-count-input"
                      :type="e.id === 'baijinbi' ? 'text' : 'number'"
                      inputmode="numeric"
                      min="0"
                      max="2147483647"
                      step="1"
                      :disabled="stockInputsLocked"
                      :aria-label="(e.name || e.id) + '当前库存'"
                      @focus="$event.target.select()"
                    />
                    <button
                      type="button"
                      :disabled="
                        stockInputsLocked ||
                        (!isValidStockCount(stockDraft[e.id]) && !isBlankManualStock(e.id)) ||
                        Number(stockDraft[e.id]) >= 2147483647
                      "
                      :aria-label="'增加' + (e.name || e.id) + '库存'"
                      @click="adjustStockCount(e.id, 1)"
                    >
                      <Plus :size="16" />
                    </button>
                  </div>
                </li>
              </ul>
            </div>
            <div
              v-else
              class="backpack"
              :inert="showStockSkeleton"
              :aria-hidden="showStockSkeleton"
              :class="{
                'manifest-items': entityType === 'item',
                'manifest-agents': entityType === 'agent',
              }"
            >
              <div v-if="manifestEntries.length === 0" class="state slim">
                {{
                  entityType === "agent"
                    ? agentEmptyMessage
                    : "没有匹配「" + manifestSearch + "」的对象"
                }}
                <button
                  v-if="entityType === 'agent' && agentFavoriteMode === 'only'"
                  type="button"
                  class="link"
                  @click="agentFavoriteMode = 'all'"
                >
                  查看全部
                </button>
              </div>
              <div v-else-if="entityType === 'item'" class="item-sections">
                <section
                  v-for="section in manifestCategorySections"
                  :key="section.id"
                  class="item-section"
                  :class="{ 'is-item-shelves': section.subsectionLayout === 'shelves' }"
                >
                  <div class="section-head" :class="{ 'sr-only': isPhone }">
                    <h2>{{ section.name }}</h2>
                    <span>{{ section.entries.length }} 种</span>
                  </div>
                  <ul
                    v-if="!section.subsections || section.primaryEntries.length"
                    class="slot-grid"
                  >
                    <li
                      v-for="e in section.subsections
                        ? section.primaryEntries
                        : section.entries"
                      :key="e.id"
                      class="slot"
                      :class="{ 'is-missing': !e.owned }"
                    >
                      <div class="slot-ic">
                        <div class="slot-ph">
                          <span class="ph-seal">图</span
                          ><span class="ph-mono">{{ monogram(e) }}</span>
                        </div>
                        <img
                          class="slot-img xinzhi-icon"
                          v-batch-image="iconSrc(e)"
                          :alt="e.name || e.id"
                          width="96"
                          height="96"
                          @load="onXinzhiLoad"
                          @error="onImgError"
                        />
                      </div>
                      <InventoryItemName :entry="e" />
                      <span class="slot-count" :class="{ zero: !e.owned }">{{
                        inventorySetupNeeded || e.known === false ? '—' : fmtCount(e.count)
                      }}</span>
                    </li>
                  </ul>
                  <template
                    v-if="section.subsections && section.subsections.length"
                  >
                    <div
                      class="subsection-columns"
                      :class="{
                        'subsection-rows': section.subsectionLayout === 'rows',
                        'subsection-shelves':
                          section.subsectionLayout === 'shelves',
                      }"
                    >
                      <div
                        v-for="subcategory in section.subsections"
                        :key="subcategory.id"
                        class="item-subsection"
                        :class="{
                          'is-divination-stone':
                            subcategory.id === 'divination-stone',
                          'is-cultivation': subcategory.id === 'cultivation',
                        }"
                      >
                        <div class="subsection-head">
                          <h3>{{ subcategory.name }}</h3>
                          <span>{{ subcategory.entries.length }} 种</span>
                          <button
                            type="button"
                            class="subsection-edit"
                            :disabled="!inventoryAccountReady || loading || !!error || currentLoadedContext !== stockContext"
                            :aria-label="'编辑' + subcategory.name + '的库存'"
                            :data-tooltip="
                              '编辑「' + subcategory.name + '」的库存'
                            "
                            @click="startSubsectionStockEdit(subcategory)"
                          >
                            <Pencil :size="14" aria-hidden="true" />
                            <span class="subsection-edit-label">编辑</span>
                          </button>
                          <div v-if="!isPhone && subcategory.id === 'draw-resources'" class="resource-summary">
                            <p class="resource-equivalent is-fuchuan">
                              <span>{{ itemName("fuchuan") }}</span>
                              <strong>约<b>{{ inventorySetupNeeded ? '—' : fmtCount(resourceSummary.fuchuanPity) }}</b>个保底</strong>
                            </p>
                            <p class="resource-equivalent is-tianji">
                              <span>{{ itemName("tianjifuchuan") }}</span>
                              <strong>约<b>{{ inventorySetupNeeded ? '—' : fmtCount(resourceSummary.tianjiPity) }}</b>个保底</strong>
                            </p>
                            <p class="resource-equivalent is-baijinbi">
                              <span>{{ itemName("baijinbi") }}</span>
                              <strong>约<b>{{ inventorySetupNeeded ? '—' : fmtCount(resourceSummary.baijinbiDraws) }}</b>抽</strong>
                            </p>
                          </div>
                          <div v-else-if="!isPhone && subcategory.id === 'bird-food-pack'" class="resource-summary">
                            <p class="resource-equivalent is-zhuyu">
                              <span>{{ itemName("zhuyu") }}折合</span>
                              <strong><b>{{ inventorySetupNeeded ? '—' : fmtCount(resourceSummary.zhuyuWhiteCoin) }}</b>{{ itemName("baijinbi") }}</strong>
                            </p>
                          </div>
                        </div>
                        <div
                          v-if="subcategory.subgroups"
                          class="cultivation-groups"
                        >
                          <div
                            v-for="group in subcategory.subgroups"
                            :key="group.id"
                            class="cultivation-group"
                          >
                            <div v-if="group.name" class="cultivation-group-head">
                              <h4>{{ group.name }}</h4>
                              <span>{{ group.entries.length }} 种</span>
                            </div>
                            <ul class="slot-grid">
                              <li
                                v-for="e in group.entries"
                                :key="e.id"
                                class="slot"
                                :class="{ 'is-missing': !e.owned }"
                              >
                                <div class="slot-ic">
                                  <div class="slot-ph">
                                    <span class="ph-seal">图</span
                                    ><span class="ph-mono">{{
                                      monogram(e)
                                    }}</span>
                                  </div>
                                  <img
                                    class="slot-img xinzhi-icon"
                                    v-batch-image="iconSrc(e)"
                                    :alt="e.name || e.id"
                                    width="96"
                                    height="96"
                                    @load="onXinzhiLoad"
                                    @error="onImgError"
                                  />
                                  <span v-if="section.subsectionLayout === 'shelves'" class="slot-count" :class="{ zero: !e.owned }">{{ inventorySetupNeeded || e.known === false ? '—' : fmtCount(e.count) }}</span>
                                </div>
                                <InventoryItemName :entry="e" />
                                <span
                                  v-if="section.subsectionLayout !== 'shelves'"
                                  class="slot-count"
                                  :class="{ zero: !e.owned }"
                                  >{{ inventorySetupNeeded || e.known === false ? '—' : fmtCount(e.count) }}</span
                                >
                              </li>
                            </ul>
                          </div>
                        </div>
                        <ul v-else class="slot-grid">
                          <li
                            v-for="e in subcategory.entries"
                            :key="e.id"
                            class="slot"
                            :class="{ 'is-missing': !e.owned }"
                          >
                            <div class="slot-ic">
                              <div class="slot-ph">
                                <span class="ph-seal">图</span
                                ><span class="ph-mono">{{ monogram(e) }}</span>
                              </div>
                              <img
                                class="slot-img xinzhi-icon"
                                v-batch-image="iconSrc(e)"
                                :alt="e.name || e.id"
                                width="96"
                                height="96"
                                @load="onXinzhiLoad"
                                @error="onImgError"
                              />
                              <span v-if="section.subsectionLayout === 'shelves'" class="slot-count" :class="{ zero: !e.owned }">{{ inventorySetupNeeded || e.known === false ? '—' : fmtCount(e.count) }}</span>
                            </div>
                            <InventoryItemName :entry="e" />
                            <small v-if="isPhone && phoneEquivalents[e.id]" class="slot-equiv">{{ inventorySetupNeeded ? '—' : phoneEquivalents[e.id] }}</small>
                            <span v-if="section.subsectionLayout !== 'shelves'" class="slot-count" :class="{ zero: !e.owned }">{{ inventorySetupNeeded || e.known === false ? '—' : fmtCount(e.count) }}</span>
                          </li>
                        </ul>
                      </div>
                    </div>
                  </template>
                </section>
              </div>
              <div v-else class="agent-directory">
                <p class="agent-favorite-help">点心纸卡片右上角的星标，可特别关注密探。</p>
                <section
                  v-for="group in agentGroups"
                  :key="group.id"
                  class="agent-group"
                >
                  <div v-if="group.label" class="agent-group-head">
                    <h2>{{ group.label }}</h2>
                    <span>{{ group.entries.length }} 位</span>
                  </div>
                  <ul class="slot-grid agent-slot-grid">
                    <template v-for="(e, index) in group.entries" :key="e.id">
                      <li
                        v-if="isAgentFavoriteBoundary(group.entries, index)"
                        class="agent-favorite-divider"
                        role="separator"
                        aria-label="其他密探"
                      ></li>
                      <li
                        class="slot agent-card"
                        :class="{
                          'is-missing': !e.owned,
                          'is-favorite': favoriteAgentIds.has(e.id),
                        }"
                      >
                        <div class="slot-ic is-agent">
                          <div class="slot-ph">
                            <span class="ph-seal">图</span>
                            <span class="ph-mono">{{ monogram(e) }}</span>
                          </div>
                          <img
                            class="slot-img xinzhi-icon"
                            :data-rarity="xinzhiRarity(e.id, agentRarityById.get(e.id) ?? e.rarity)"
                            v-batch-image="iconSrc(e)"
                            :alt="e.name || e.id"
                            width="96"
                            height="96"
                            @load="onXinzhiLoad"
                            @error="onImgError"
                          />
                          <button
                            type="button"
                            class="agent-favorite-btn"
                            :class="{
                              on: favoriteAgentIds.has(e.id),
                              busy: favoriteBusyIds.has(e.id),
                            }"
                            :aria-label="
                              favoriteAgentIds.has(e.id)
                                ? '取消特别关注' + (e.name || e.id)
                                : '特别关注' + (e.name || e.id)
                            "
                            :aria-pressed="favoriteAgentIds.has(e.id)"
                            :aria-busy="favoriteBusyIds.has(e.id)"
                            :disabled="
                              favoriteBusyIds.has(e.id) ||
                              favoriteLoading ||
                              !auth.isLoggedIn ||
                              !accountId
                            "
                            :data-tooltip="
                              favoriteAgentIds.has(e.id)
                                ? '取消特别关注'
                                : '特别关注'
                            "
                            @click="toggleAgentFavorite(e)"
                          >
                            <Star
                              :size="15"
                              :fill="
                                favoriteAgentIds.has(e.id)
                                  ? 'currentColor'
                                  : 'none'
                              "
                              aria-hidden="true"
                            />
                          </button>
                          <span
                            class="slot-count"
                            :class="{ zero: !e.owned }"
                            >{{ fmtCount(e.count) }}</span
                          >
                        </div>
                        <InventoryItemName :entry="e" />
                      </li>
                    </template>
                  </ul>
                </section>
              </div>
            </div>
          </div>

          <div id="inventory-panel-acquired" role="tabpanel" aria-labelledby="inventory-tab-acquired"
            tabindex="0" v-show="activeTab === 'acquired'" class="panel" :aria-busy="acquiredLoading">
            <InventoryStatsWorkspace v-if="activeTab === 'acquired'" :key="stockContext"
              v-model:ledger="reportBook" :books="reportBooks" :periods="rangePresets"
              :period-id="rangePreset" :from-date="rangeFrom" :to-date="rangeTo"
              :records="acquiredAllRecords" :favorites="favoriteAgentIds" :favorites-error="favoriteError"
              :load-mailbox="loadMailboxReport" :read-mailbox="readMailboxReport" :mailbox-revision="mailboxReportRevision"
              :load-agent-records="loadAgentRecords"
              :loading="acquiredLoading" :error="statsError" :change-count="onHeartPaperChange"
              :save-heart-count="saveHeartCount" :heart-saves="heartSaves"
              :pickup-version="pickupVersion" @count-hearts="openHeartStock" @update-operator="openOperatorEntry"
              :account-id="accountId" :game="agentGameFilter"
              :record-disabled="rewardEntryDisabled || rewardImportBusy || dailyBusy || mailboxBusy"
              @select-period="applyRangePreset" @select-range="applyCustomRange"
              @jump-history="openHistoryFromStats" @open-record="openRewardEntry('manual', $event)"
              @retry="loadAcquired()" @retry-favorites="loadAgentFavorites()" />
          </div>

          <div id="inventory-panel-records" role="tabpanel" aria-labelledby="inventory-tab-records"
            tabindex="0" v-show="activeTab === 'records'" class="panel">
            <InventoryRecordsWorkspace v-if="inventoryAccountReady" :key="stockContext" ref="recordsWorkspace"
              :account-id="accountId" :user-id="String(auth.userInfo?.id || '')"
              :active="activeTab === 'records'" :busy-id="recordsBusyId" :action-error="recordsActionError"
              :deleted="deletedRecordNotices" :mutation-disabled="stockActionBlocked"
              :report-disabled="rewardEntryDisabled || rewardImportBusy || dailyBusy || mailboxBusy"
              :backfill-disabled="rewardEntryDisabled"
              @delete="onDeleteRecord" @restore="onRestoreRecord"
              @save-counts="onSaveRewardCounts" @clear-error="recordsActionError = ''"
              @backfill="(draft, trigger) => rewardEntryWorkspace?.openSnapshotBackfill(draft, trigger)"
              @open-report="openRewardEntry('report', $event)" @upgrade-undone="refreshUpgradeInventory" />
          </div>
        </div>
      </section>

      <template #footer>
        <SiteFooter>
          <template #big>广陵库房<br /><span>清点 · 归档 · 溯源</span></template>
          <template #fine>
            <b>YuanHub</b> · 库存与奖励台账<br />
            数据仅供参考，请以游戏内实际库存为准
          </template>
        </SiteFooter>
      </template>
  </InventoryLayout>
</template>

<script setup>
import { useStartupReady } from '../../utils/startupFeedback.js'
import { allowsToolSync } from '../../config/toolAccess.js'
import OperatorSkeleton from "@/components/operator/OperatorSkeleton.vue";
import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { xinzhiRarity } from "../../utils/xinzhiRarity.js";
import { downloadJson } from '../../utils/downloadFile.js';
import { usePendingBackupRestore } from '../../utils/pendingBackupRestore.js';
import { backupDownloadNotice, backupFilename, FULL_BACKUP_MAX_BYTES, unwrapFullBackup } from "../../utils/backupFile.js";
import BackupExportPanel from "../../components/BackupExportPanel.vue";
import BackupImportPanel from "../../components/BackupImportPanel.vue";
import BackupImportSummary from "../../components/BackupImportSummary.vue";
import BackupImportDetails from "../../components/BackupImportDetails.vue";
import { useAccountListUpdates } from '../../store/accountList.js'
import { usePersistedTab } from "../../utils/persistedTab.js";
import { batchImageDirective as vBatchImage } from "../../utils/batchImage.js";
import { onXinzhiLoad, fallbackXinzhiIcon } from "../../api/images.js";
import { xinzhiIconUrl } from "../../store/operatorCatalog.js";
import { ref, computed, nextTick, watch, onMounted, onBeforeUnmount, shallowRef, shallowReactive } from "vue";
import { useViewportTier } from "../../composables/useViewportTier.js";
import { useRoute, useRouter } from "vue-router";
import { useUnsavedChanges } from "../../utils/useUnsavedChanges.js";
import {
  Archive,
  ArrowDown,
  ArrowDownUp,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  CircleAlert,
  CircleHelp,
  Info,
  KeyRound,
  Layers3,
  ListFilter,
  Mail,
  Minus,
  PackageOpen,
  Pencil,
  Plus,
  RefreshCw,
  Save,
  Search,
  Star,
  Upload,
  Users,
  X,
} from "@lucide/vue";
import CompactToolHeader from "../../components/CompactToolHeader.vue";
import ToolTaskPrompt from "../../components/ToolTaskPrompt.vue";
import { usePageHelpLink } from "../../composables/usePageHelpLink.js";
import DataAccountContextBar from "../../components/DataAccountContextBar.vue";
import DataExchangeDialog from "../../components/DataExchangeDialog.vue";
import ImportMoreOptions from "../../components/ImportMoreOptions.vue";
import InventoryStatsWorkspace from "../../components/inventory/InventoryStatsWorkspace.vue";
import "../../components/inventory/inventoryLedger.css";
import InventoryItemName from "../../components/inventory/InventoryItemName.vue";
import InventoryRecordsWorkspace from '../../components/inventory/InventoryRecordsWorkspace.vue';
import { ledgerOpeningAt } from "../../components/inventory/inventoryLedger.js";
import { classifyStockReceipt, validateCurrentStock } from "../../components/inventory/stockReceipt.js";
import { loadMailboxResourceReport } from "../../api/mailboxReserve.js";
import { DRAW_RESOURCES } from "../../data/inventory/resourceBalance.js";
import MailboxReserve from "../../components/inventory/MailboxReserve.vue";
import RewardEntryWorkspace from "../../components/inventory/RewardEntryWorkspace.vue";
import DrawResourceEntry from "../../components/inventory/DrawResourceEntry.vue";
import InventoryLayout from "../../components/inventory/InventoryLayout.vue";
import InventoryWorkspaceTabs from "../../components/inventory/InventoryWorkspaceTabs.vue";
import SiteFooter from "../../components/SiteFooter.vue";
import {
  getCurrent,
  readInventoryMailbox,
  exportInventory,
  importInventory,
  listRecords,
  deleteRecord,
  restoreRecord,
  changeRewardCounts,
  changeHeartPaperCount,
  listAccounts,
} from "../../api/inventory.js";
import { fallbackItemIcon, getItem, itemIconUrl, itemMatchesQuery, itemName, useItemCatalog } from "../../store/itemCatalog.js";
import { getOperatorCatalog } from "../../api/operator.js";
import { OPERATOR_RARITY_LABELS } from "../../utils/operatorFilters.js";
import { auth } from "../../store/auth.js";
import { dialog } from "../../utils/dialog.js";
import {
  hasLiveAccountEvents,
  captureInventoryToastFavorites,
  clearInventoryToastFavorites,
  subscribeAccountEvents,
} from "../../store/accountEvents.js";
import { isFavoritesChange, useOperatorFavorites } from "../../composables/useOperatorFavorites.js";
import { activeAccount } from "../../store/activeAccount.js";
import { CATALOG_VERSION, AGENT_PROFS } from "../../data/inventory/catalog.js";
import {
  agentMatchesGame,
  buildAgentGroups,
  filterAgentEntries,
  isHiddenAgent,
  normalizeOperatorCatalog,
  sortAgentEntries,
  visibleAgentEntries,
} from "../../data/inventory/agentManifest.js";
import {
  BIRD_FOOD_ORDER_PRESETS,
  FRONTEND_HIDDEN_ITEM_IDS,
  buildItemCategorySections,
  resourceEquivalents,
  sortItemsByGameOrder,
  sortStockEditItems,
  visibleInventoryItems,
} from "../../data/inventory/itemSections.js";
import {
  buildManualStockSnapshot,
  nextManualSnapshotTime,
  preserveHiddenStockEntries,
} from "../../data/inventory/manualStock.js";
import { MANUAL_ITEM_IDS } from "../../data/inventory/manualItems.js";
import {
  validateInventoryExchangeDocument,
} from "../../data/inventory/exchange.js";
import {
  addCalendarDays,
  businessDate,
  dateInZone,
  businessDayStartIso,
  BUSINESS_TIMEZONE,
  nextBusinessDayStartIso,
} from "../../utils/businessDay.js";

const { isPhone } = useViewportTier();
const initialQuery = useRoute()?.query;
const openRecentHarvest = initialQuery?.tab === "acquired" && initialQuery.book === "base" && initialQuery.range === "7d";
const activeTab = usePersistedTab(
  "inventory-tabs",
  "manifest",
  ["manifest", "acquired", "records"],
);
if (openRecentHarvest) activeTab.value = "acquired";
const manifestPanel = ref(null);
const phoneStockEntry = ref(null);
let manifestResizeObserver;
const entityType = ref("item");
const manifestSearch = ref("");
const manifestFilter = ref("all");
const agentFavoriteMode = ref("priority");
const agentFilterPanel = ref(null);
const agentControlsDefaultCollapsed = ref(false);
const agentControlsChoice = ref(null);
const agentControlsCollapsed = computed({
  get: () => agentControlsChoice.value ?? agentControlsDefaultCollapsed.value,
  set: value => { agentControlsChoice.value = value; },
});
const agentStatusFilters = ref([]);
const agentRarityFilters = ref([]);
const agentProfFilters = ref([]);
const agentSubProfFilters = ref([]);
const operatorCatalog = ref([]);
const agentCatalogReady = ref(false);
const agentCatalogLoading = ref(false);
const agentCatalogError = ref("");
const agentGroupBy = ref("none");
const agentSort = ref("latest");
const agentSortDirection = ref("desc");
const agentControlsCollapsedBeforeEdit = ref(undefined);
const AGENT_SORT_OPTIONS = [
  { id: "latest", label: "实装顺序" },
  { id: "backpack", label: "背包顺序" },
  { id: "count", label: "心纸数量" },
  { id: "name", label: "名称" },
];
const AGENT_GROUP_OPTIONS = [
  { id: "none", label: "不分组" },
  { id: "prof", label: "按属性" },
  { id: "subProf", label: "按职业" },
];
const agentSortLabel = computed(function () {
  return (
    AGENT_SORT_OPTIONS.find(function (option) {
      return option.id === agentSort.value;
    })?.label || "实装顺序"
  );
});
const agentGroupLabel = computed(function () {
  return (
    AGENT_GROUP_OPTIONS.find(function (option) {
      return option.id === agentGroupBy.value;
    })?.label || "不分组"
  );
});
const AGENT_FAVORITE_MODES = [
  { id: "all", label: "默认" },
  { id: "priority", label: "关注优先" },
  { id: "only", label: "只看关注" },
];
const agentControlsToggleLabel = computed(function () {
  if (editingStock.value && agentControlsCollapsed.value) return "筛选";
  return agentControlsCollapsed.value ? "展开" : "收起";
});
const AGENT_STATUS_OPTIONS = [
  { id: "owned", label: "有库存" },
  { id: "missing", label: "无库存" },
];
const AGENT_RARITIES = [5, 4, 3];
const agentRarityById = computed(function () {
  return new Map(
    operatorCatalog.value.map(function (agent) {
      return [agent.id, Number(agent.rarity)];
    }),
  );
});
const loading = ref(false);
const error = ref("");
let accountEventRefreshTimer = null;
let inventoryEventRefreshPending = false;
let inventoryReportRefreshPending = false;
let mailboxRefreshPending = false;
let lastInventoryResume = 0;
const mailboxReportRevision = ref(0);
let unsubscribeAccountEvents = null;
const { items: itemCatalog, catalogSnapshot } = useItemCatalog();
const currentStockEntries = ref([]);
const currentEntries = computed(() => currentStockEntries.value.map(entry => ({
  ...entry, name: nameOf(entry.id, entry.name),
  category: entityType.value === "item" ? getItem(entry.id)?.category || "" : "",
})));
const rangeTo = ref(businessDate());
const rangeFrom = ref(addCalendarDays(rangeTo.value, openRecentHarvest ? -6 : -29));
const rangePreset = ref(openRecentHarvest ? "7d" : "30d");
const reportBooks = [
  { id: "resources", label: "抽卡资源" },
  { id: "base", label: "据点收获" },
  { id: "heartPaper", label: "心纸变化" },
  { id: "acquired", label: "获得明细" },
];
const rangePresets = [
  { id: "all", label: "全部" },
  { id: "today", label: "今日" },
  { id: "yesterday", label: "昨日" },
  { id: "7d", label: "近7日" },
  { id: "30d", label: "近30日" },
  { id: "this-week", label: "本周" },
  { id: "last-week", label: "上周" },
  { id: "this-month", label: "本月" },
  { id: "last-month", label: "上月" },
];
const savedReportBook = usePersistedTab(
  "yh_inventory_stats_book",
  "resources",
  reportBooks.map(book => book.id),
);
const recentHarvestOverride = ref(openRecentHarvest);
const reportBook = computed({
  get: () => recentHarvestOverride.value ? "base" : savedReportBook.value,
  set: book => {
    savedReportBook.value = book;
    recentHarvestOverride.value = false;
  },
});
const pickupVersion = ref(0);
let pickupRefreshPending = false;
const router = useRouter();
function openOperatorEntry() {
  if (inventoryAccountReady.value) void router.push({ name: "operator-quick", query: { account: accountId.value, mode: "supplement" } });
}

async function openHeartStock() {
  if (stockActionBlocked.value || !inventoryAccountReady.value) return;
  const seq = inventoryContextSeq;
  if (entityType.value !== "agent") {
    entityType.value = "agent";
    currentStockEntries.value = [];
    currentFullBaselineAt.value = null;
    error.value = "";
  }
  await Promise.all([setTab("manifest"), loadAgentCatalog()]);
  if (!inventoryDisposed && seq === inventoryContextSeq && entityType.value === "agent" && activeTab.value === "manifest") await startStockEdit();
}

const acquiredLoading = ref(false);
const acquiredError = ref("");
const acquiredAllRecords = ref([]);
const appliedAcquiredKey = ref("");
let acquiredStale = false;
const reportsByBook = new Map();
const syncAllowed = computed(allowsToolSync)
const maayuanSyncRoute = { path: "/user/profile", query: { connect: "maayuan", from: "inventory" } };
const inventoryImportSources = [
  { title: "本站库存备份" },
  { title: "其他工具导出的库存文件" },
];
const showArchive = ref(false);
const inventoryExchangeConfirmingClose = ref(false);
const inventoryExchangeTab = ref("import");
const inventoryImportFile = ref(null);
const importText = ref("");
const importFilename = ref("");
const inventoryBackupPreview = ref(null);
const inventoryFileSummary = ref(null);
const inventoryFileRetry = shallowRef(null);
const inventoryImportSuccess = computed(() => {
  const result = importResult.value;
  return result ? [
    `接受 ${result.accepted ?? 0} 条`, `重复 ${result.duplicates ?? 0} 条`,
    result.history_only ? `仅历史 ${result.history_only} 条` : "",
    result.superseded ? `已归档 ${result.superseded} 条` : "",
  ].filter(Boolean).join(" · ") : "";
});
const importPasteActive = computed(() => !importFilename.value && !!importText.value.trim());
const importError = ref("");
const importing = ref(false);
const exporting = ref(false);
const exportNotice = ref("");
const importResult = ref(null);
const loadingExample = ref(false);
const readingImportFile = ref(false);
const editingStock = ref(false);
const phoneManifest = computed(() => isPhone.value && !editingStock.value);
const BIRD_FOOD_ORDER_STORAGE_KEY = "inventory-bird-food-order";
const birdFoodOrder = ref(readBirdFoodOrder());
const savingStock = ref(false);
const stockDraft = ref({});
const stockOriginal = ref({});
const stockEditError = ref("");
const stockSaveNotice = ref("");
const rewardEntryWorkspace = ref(null);
const dailyRewards = ref(null);
const dailyBusy = ref(false);
const mailboxReserve = ref(null);
const mailboxBusy = ref(false);
const drawResourceEntry = ref(null);
const drawResourceLocked = ref(false);
const stockBaselineConfirmed = ref(false);
const pendingStockDocument = ref(null);
const stockInputsLocked = computed(() => savingStock.value || !!pendingStockDocument.value);
const stockEditContext = ref("");
const currentLoadedContext = ref("");
let stockEditSeq = 0;
let currentLoadSeq = 0;
let accountsLoadSeq = 0;
let inventoryContextSeq = 0;
let inventoryExchangeSeq = 0;
let inventoryPageReady = false;
let inventoryDisposed = false;

const inventoryExchangeDisabled = computed(() => !auth.isLoggedIn || editingStock.value || drawResourceLocked.value || importing.value || exporting.value);
const inventoryImportInputDisabled = computed(() => importing.value || loadingExample.value || drawResourceLocked.value || readingImportFile.value);
watch(showArchive, () => {
  inventoryExchangeSeq++;
  loadingExample.value = false;
  readingImportFile.value = false;
  exporting.value = false;
  exportNotice.value = "";
}, { flush: 'sync' });
watch([editingStock, drawResourceLocked], ([editing, locked]) => { if (editing || locked) showArchive.value = false; }, { flush: 'sync' });
function openInventoryExchange() {
  if (inventoryExchangeDisabled.value) return;
  inventoryExchangeTab.value = "import";
  showArchive.value = true;
}
async function beforeCloseInventoryExchange() {
  if (importing.value || inventoryExchangeConfirmingClose.value) return false;
  const contextSeq = inventoryContextSeq, exchangeSeq = inventoryExchangeSeq, text = importText.value, result = importResult.value;
  if (text.trim() && !result) {
    inventoryExchangeConfirmingClose.value = true;
    try {
      if (!(await dialog.confirm({ title: '放弃未导入的内容？', message: '关闭后需要重新选择文件或粘贴内容，已保存的数据不受影响。', confirmText: '放弃并关闭', cancelText: '继续核对' }))) return false;
    } finally {
      inventoryExchangeConfirmingClose.value = false;
    }
  }
  return !inventoryDisposed && !importing.value && contextSeq === inventoryContextSeq && exchangeSeq === inventoryExchangeSeq && text === importText.value && result === importResult.value && showArchive.value;
}
async function followInventoryImportGuide(navigate) {
  if (!navigate && stockEntryDisabled.value) return;
  if (!(await beforeCloseInventoryExchange()) || !showArchive.value || (!navigate && stockEntryDisabled.value)) return;
  showArchive.value = false;
  discardInventoryImport();
  await nextTick();
  if (navigate) return navigate();
  return openStockEntry();
}
function discardInventoryImport() {
  importText.value = "";
  importFilename.value = "";
  inventoryBackupPreview.value = null;
  inventoryFileSummary.value = null;
  inventoryFileRetry.value = null;
  importError.value = "";
  importResult.value = null;
}
const stockEditScopeIds = ref(null);
const stockEditScopeName = ref("");
const currentFullBaselineAt = ref(null);

// —— 统一子账号（库存 × 密探共用） ——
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
const agentGameFilter = computed({
  get: function () {
    return activeAccount.gameFor(accountId.value);
  },
  set: function (v) {
    activeAccount.setGame(v, accountId.value);
  },
});
const accountsLoading = ref(auth.isLoggedIn);
const accountError = ref("");
const inventoryAccountReady = computed(() => auth.isLoggedIn && !!accountId.value &&
  !accountsLoading.value && !accountError.value && accounts.value.some(account => account.id === accountId.value));
const inventoryVisible = ref(document.visibilityState !== "hidden");
const {
  favoriteAgentIds, favoriteBusyIds, favoriteLoading, favoriteLoaded, favoriteError,
  loadAgentFavorites, toggleAgentFavorite, invalidate: invalidateFavorites,
} = useOperatorFavorites({
  enabled: () => inventoryVisible.value && inventoryAccountReady.value && (
    activeTab.value === "manifest" && entityType.value === "agent" ||
    activeTab.value === "acquired" && ["resources", "base", "heartPaper"].includes(reportBook.value)
  ),
  humanErr,
  captureToast: captureInventoryToastFavorites,
  clearToast: clearInventoryToastFavorites,
});
const inventorySetupNeeded = computed(() => inventoryAccountReady.value && !loading.value && !error.value &&
  currentLoadedContext.value === stockContext.value && !currentFullBaselineAt.value && !currentEntries.value.length);
const inventoryHelpTo = usePageHelpLink('inventory');
const inventoryPrompt = computed(() => {
  if (!auth.isLoggedIn) return {
    icon: KeyRound, title: '登录后使用库存', description: '数据保存在你的 YuanHub 账号里。',
    primary: { label: '登录', to: { path: '/login', query: { redirect: '/inventory' } } }
  };
  if (accountsLoading.value) return null;
  if (accountError.value || error.value) return {
    icon: CircleAlert, title: '库存暂时读取不到', description: '网络或服务波动，已有数据不会丢失。', error: true,
    primary: { label: '重试', disabled: loading.value }
  };
  if (!inventoryAccountReady.value) return {
    icon: Users, title: '先建一个游戏账号', description: '按游戏存档分开记录。',
    primary: { label: '创建或选择账号', to: '/user/profile#game-accounts' }
  };
  if (!inventorySetupNeeded.value) return null;
  return {
    icon: PackageOpen, title: '记下你的第一份库存', description: '盘点一次背包，之后只记增减。',
    primary: { label: '手动盘点', disabled: stockEntryDisabled.value },
    secondary: syncAllowed.value ? { label: 'MaaYuan 同步', to: { ...maayuanSyncRoute, hash: '#maayuan-app-title' } } : null,
    help: inventoryHelpTo.value ? { label: '怎么盘点库存', to: inventoryHelpTo.value } : null
  };
});
const stockContext = computed(function () {
  return JSON.stringify([auth.isLoggedIn, auth.userInfo?.id || "", accountId.value, entityType.value, agentGameFilter.value]);
});
const stockReading = computed(() => accountsLoading.value || loading.value ||
  (inventoryAccountReady.value && !error.value && currentLoadedContext.value !== stockContext.value));
const showStockSkeleton = computed(() => auth.isLoggedIn && !error.value && !accountError.value &&
  (entityType.value !== 'agent' || !agentCatalogError.value) &&
  (accountsLoading.value && !accounts.value.length ||
    inventoryAccountReady.value && (stockReading.value && currentLoadedContext.value !== stockContext.value &&
      !currentEntries.value.length && !currentFullBaselineAt.value ||
      entityType.value === 'agent' && !agentCatalogReady.value)));
const inventoryExportDisabled = computed(() => !auth.isLoggedIn || !accountId.value || importing.value || exporting.value || loadingExample.value || drawResourceLocked.value);
const currentAccountName = computed(function () {
  const account = accounts.value.find(function (item) {
    return item.id === accountId.value;
  });
  return account ? account.name : "当前账号";
});

const recordsWorkspace = ref(null);
const recordsActionError = ref("");
const recordsBusyId = ref("");
const deletedRecordNotices = ref([]);
const statsError = computed(() => !inventoryAccountReady.value ? "请先登录并选择子账号" : acquiredError.value);
const rewardImportBusy = ref(false);
const rewardEntryDisabled = computed(() => !inventoryAccountReady.value || loading.value || !!error.value ||
  currentLoadedContext.value !== stockContext.value || editingStock.value || savingStock.value ||
  !!pendingStockDocument.value || importing.value || !!recordsBusyId.value);
const drawResourceDisabled = computed(() => !inventoryAccountReady.value || loading.value || !!error.value ||
  currentLoadedContext.value !== stockContext.value || editingStock.value || savingStock.value ||
  !!pendingStockDocument.value || importing.value || !!recordsBusyId.value || rewardImportBusy.value || dailyBusy.value || mailboxBusy.value);
const stockActionBlocked = computed(() => dailyBusy.value || mailboxBusy.value || rewardImportBusy.value || !!rewardEntryWorkspace.value?.mode ||
  importing.value || !!recordsBusyId.value || drawResourceLocked.value);
const agentStockCatalogPending = computed(() => entityType.value === "agent" &&
  (!agentCatalogReady.value || agentCatalogLoading.value));
const stockEntryDisabled = computed(() => rewardEntryDisabled.value || stockActionBlocked.value || agentStockCatalogPending.value);

function openRewardEntry(mode, trigger) {
  if (rewardEntryDisabled.value || rewardImportBusy.value || dailyBusy.value || mailboxBusy.value) return;
  if (mode === "daily") rewardEntryWorkspace.value?.openDaily(trigger);
  else if (mode === "manual") rewardEntryWorkspace.value?.openManual(trigger);
  else rewardEntryWorkspace.value?.openReport(trigger);
}

async function openMailboxReserve() {
  const context = stockContext.value;
  await setTab("manifest");
  await nextTick();
  if (stockContext.value === context && activeTab.value === "manifest") mailboxReserve.value?.openManage();
}
function loadMailboxReport(from, to) {
  return loadMailboxResourceReport(accountId.value, String(auth.userInfo?.id || ''), dayStartIso(from), nextDayStartIso(to));
}
function onMailboxSaved(targetAccountId) {
  if (targetAccountId !== accountId.value) return;
  scheduleInventoryEventRefresh(true);
}

function onRewardImported(targetAccountId) {
  if (targetAccountId !== accountId.value) return;
  void refreshAfterInventoryImport();
}

function readMailboxReport() {
  return readInventoryMailbox(accountId.value, String(auth.userInfo?.id || ""));
}

async function openHistoryFromStats(payload) {
  await setTab("records");
  if (activeTab.value !== "records") return;
  await nextTick();
  recordsWorkspace.value?.applyExternalFilter(payload);
}

async function setTab(t) {
  if (rewardImportBusy.value) return;
  const seq = inventoryContextSeq;
  const editSeq = stockEditSeq;
  if (activeTab.value === "records" && t !== "records" && recordsWorkspace.value &&
    !(await recordsWorkspace.value.leaveCountEdit())) return;
  if (editingStock.value && t !== "manifest") {
    if (!(await confirmStockDiscard())) return;
    if (inventoryDisposed || seq !== inventoryContextSeq || editSeq !== stockEditSeq) return;
    cancelStockEdit();
  }
  if (inventoryDisposed || seq !== inventoryContextSeq) return;
  if (activeTab.value === "acquired" && t !== "acquired" && acquiredRequestKey) invalidateAcquiredData();
  activeTab.value = t;
  if (t === "manifest") {
    if (entityType.value === "agent") {
      if (!editingStock.value) void loadAgentCatalog();
      void loadAgentFavorites();
    }
    if (inventoryEventRefreshPending && !editingStock.value) {
      inventoryEventRefreshPending = false;
      await reloadCurrent(true, true, true);
    } else if (currentLoadedContext.value !== stockContext.value && !loading.value) await reloadCurrent();
  }
  if (!inventoryPageReady) return;
  if (t === "acquired" && (acquiredStale || appliedAcquiredKey.value !== currentAcquiredKey.value))
    loadAcquired();
}
function setEntityType(t) {
  if (editingStock.value) return;
  if (t === entityType.value) return;
  entityType.value = t;
  currentStockEntries.value = [];
  currentFullBaselineAt.value = null;
  error.value = "";
  void reloadCurrent();
  if (t === "agent") loadAgentCatalog();
}

function invalidateAcquiredData() {
  reportsByBook.clear();
  acquiredSeq += 1;
  acquiredRequestKey = "";
  acquiredStale = true;
  acquiredLoading.value = false;
}

function resetAcquiredData() {
  invalidateAcquiredData();
  acquiredAllRecords.value = [];
  acquiredError.value = "";
  appliedAcquiredKey.value = "";
}

// —— 统一子账号（库存 × 密探共用） ——
async function loadAccounts() {
  const seq = ++accountsLoadSeq;
  const identity = auth.userInfo?.id;
  if (!auth.isLoggedIn) {
    accounts.value = [];
    accountsLoading.value = false;
    return;
  }
  accountsLoading.value = !inventoryAccountReady.value;
  accountError.value = "";
  try {
    const list = await listAccounts(identity, () => {
      if (!inventoryDisposed && seq === accountsLoadSeq && identity === auth.userInfo?.id) void loadAccounts();
    });
    if (seq !== accountsLoadSeq || !auth.isLoggedIn || identity !== auth.userInfo?.id || inventoryDisposed) return;
    accounts.value = Array.isArray(list) ? list : [];
    activeAccount.syncAccounts(accounts.value);
    // 优先保留 activeAccount 记住的账号；已不存在（被删 / 换人）才回退到第一个
    const still = accounts.value.some(function (a) {
      return a.id === accountId.value;
    });
    if (!still)
      accountId.value = accounts.value.length ? accounts.value[0].id : "";
  } catch (err) {
    if (seq === accountsLoadSeq && identity === auth.userInfo?.id && !inventoryDisposed)
      accountError.value = humanErr(err, "子账号加载失败");
  } finally {
    if (seq === accountsLoadSeq && !inventoryDisposed) accountsLoading.value = false;
  }
}

async function retryInventoryRead() {
  const retryAccounts = !!accountError.value;
  if (retryAccounts) await loadAccounts();
  if (inventoryDisposed || accountError.value) return;
  if (activeTab.value === "manifest" && entityType.value === "agent") void loadAgentFavorites();
  if (retryAccounts && activeTab.value !== "manifest") void setTab(activeTab.value);
  await reloadCurrent(false, false, true);
}

// 展示用日期（输入框仍使用 YYYY-MM-DD）；统计区间的实际边界由北京时间 05:00 生成。
function localDate(d) {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return y + "-" + m + "-" + day;
}

function inputDate(value) {
  const parts = String(value || "")
    .split("-")
    .map(Number);
  if (parts.length !== 3 || parts.some(Number.isNaN)) return null;
  const date = new Date(parts[0], parts[1] - 1, parts[2], 12);
  if (
    date.getFullYear() !== parts[0] ||
    date.getMonth() !== parts[1] - 1 ||
    date.getDate() !== parts[2]
  )
    return null;
  return date;
}

function addLocalDays(date, count) {
  const next = new Date(date);
  next.setDate(next.getDate() + count);
  return next;
}

function weekStart(date) {
  const start = new Date(date);
  const offset = (start.getDay() + 6) % 7;
  start.setDate(start.getDate() - offset);
  return start;
}

function applyCustomRange({ from, to }) {
  rangePreset.value = "custom";
  rangeFrom.value = from;
  rangeTo.value = to;
  void loadAcquired();
}

function applyRangePreset(id, referenceDay = businessDate(new Date())) {
  const today = inputDate(referenceDay);
  let from = today;
  let to = today;
  // 今日 / 昨日 都是单日时段：起始与结束取同一天，心纸基准由数据层回看前一次扫描。
  if (id === "yesterday") {
    const yesterday = addLocalDays(today, -1);
    from = yesterday;
    to = yesterday;
  }
  if (id === "7d") from = addLocalDays(today, -6);
  if (id === "30d") from = addLocalDays(today, -29);
  if (id === "this-week") from = weekStart(today);
  if (id === "last-week") {
    to = addLocalDays(weekStart(today), -1);
    from = addLocalDays(to, -6);
  }
  if (id === "this-month")
    from = new Date(today.getFullYear(), today.getMonth(), 1, 12);
  if (id === "last-month") {
    from = new Date(today.getFullYear(), today.getMonth() - 1, 1, 12);
    to = new Date(today.getFullYear(), today.getMonth(), 0, 12);
  }
  if (id !== "all" || rangePreset.value !== "all") rangeFrom.value = localDate(from);
  rangePreset.value = id;
  rangeTo.value = localDate(to);
  loadAcquired();
}

function fmtCount(n) {
  const v = Number(n) || 0;
  return v.toLocaleString("zh-CN");
}

function iconSrc(e) {
  const type = e.entity_type || entityType.value;
  return type === "agent" ? xinzhiIconUrl(e.id) : itemIconUrl(e.id);
}

function onImgError(ev) {
  if (fallbackItemIcon(ev) || fallbackXinzhiIcon(ev)) return;
  const img = ev && ev.currentTarget;
  if (!img) return;
  img.hidden = true;
  if (img.parentElement) img.parentElement.classList.add("has-icon-error");
}

function monogram(e) {
  const s = String(e.name || e.id || "?");
  return Array.from(s)[0] || "?";
}

function nameOf(id, name, requestedType) {
  const type = requestedType || entityType.value;
  const local =
    type === "agent" ? agentNameById.value.get(id) : getItem(id)?.name;
  if (local) return local;
  if (name && name !== id) return name;
  const hit = catalogSnapshot.value?.entities.find(function (e) {
    return e.id === id && e.entity_type === type;
  });
  return hit && hit.name ? hit.name : id;
}

const visibleItemCatalog = computed(() => visibleInventoryItems(itemCatalog.value));
const visibleAgentCatalog = computed(function () {
  return visibleAgentEntries(operatorCatalog.value);
});
const agentCatalogEntries = computed(function () {
  return visibleAgentCatalog.value;
});
const agentGameCatalogCount = computed(function () {
  return agentCatalogEntries.value.filter(function (entry) {
    return agentMatchesGame(entry, agentGameFilter.value);
  }).length;
});
const agentVersionFavoriteCount = computed(function () {
  return agentCatalogEntries.value.filter(function (entry) {
    return (
      agentMatchesGame(entry, agentGameFilter.value) &&
      favoriteAgentIds.value.has(entry.id)
    );
  }).length;
});
const stockCatalogSubsections = computed(() => new Map(buildItemCategorySections(visibleItemCatalog.value)
  .flatMap(section => section.subsections.map(subsection => [subsection.id, subsection]))));
const itemCatalogCount = computed(() => visibleItemCatalog.value.length);
const agentSubProfs = computed(function () {
  return Array.from(
    new Set(
      visibleAgentCatalog.value
        .map(function (entry) {
          return entry.subProf;
        })
        .filter(Boolean),
    ),
  );
});
const agentFacetCount = computed(function () {
  return (
    agentStatusFilters.value.length +
    agentRarityFilters.value.length +
    agentProfFilters.value.length +
    agentSubProfFilters.value.length
  );
});
const agentSortDirectionButtonLabel = computed(function () {
  return agentSortDirection.value === "desc" ? "切换为升序" : "切换为降序";
});

const agentNameById = computed(function () {
  return new Map(
    visibleAgentCatalog.value.map(function (e) {
      return [e.id, e.name];
    }),
  );
});
const localCatalog = computed(function () {
  return entityType.value === "agent"
    ? agentCatalogEntries.value
    : visibleItemCatalog.value;
});
const visibleCurrentEntries = computed(function () {
  return entityType.value === "item"
    ? visibleInventoryItems(currentEntries.value)
    : currentEntries.value;
});
const currentMap = computed(function () {
  const m = {};
  currentEntries.value.forEach(function (e) {
    m[e.id] = Number(e.count) || 0;
  });
  return m;
});
const resourceSummary = computed(function () {
  return resourceEquivalents(currentMap.value);
});
const phoneEquivalents = computed(() => ({
  fuchuan: `约 ${fmtCount(resourceSummary.value.fuchuanPity)} 保底`,
  tianjifuchuan: `约 ${fmtCount(resourceSummary.value.tianjiPity)} 保底`,
  baijinbi: `约 ${fmtCount(resourceSummary.value.baijinbiDraws)} 抽`,
  zhuyu: `≈ ${fmtCount(resourceSummary.value.zhuyuWhiteCoin)} ${itemName("baijinbi")}`,
}));
const manifestBaseEntries = computed(function () {
  const stock = currentMap.value;
  return localCatalog.value.map(function (entry) {
    const count = stock[entry.id] != null ? stock[entry.id] : 0;
    const known = entityType.value !== 'item' || !MANUAL_ITEM_IDS.has(entry.id) || stock[entry.id] != null;
    return Object.assign({}, entry, { count: count, owned: count > 0, known });
  });
});
const manifestEntries = computed(function () {
  const q = manifestSearch.value.toLowerCase();
  const f = manifestFilter.value;
  if (entityType.value === "agent") {
    const filtered = filterAgentEntries(
      manifestBaseEntries.value,
      {
        query: q,
        game: agentGameFilter.value,
        statuses: agentStatusFilters.value,
        favoriteMode: agentFavoriteMode.value,
        rarities: agentRarityFilters.value,
        profs: agentProfFilters.value,
        subProfs: agentSubProfFilters.value,
      },
      favoriteAgentIds.value,
    );
    return sortAgentEntries(filtered, agentSort.value, favoriteAgentIds.value, {
      favoriteFirst: agentFavoriteMode.value === "priority",
      direction: agentSortDirection.value,
    });
  }
  return manifestBaseEntries.value.filter(function (e) {
    if (f === "owned" && !e.owned) return false;
    if (f === "missing" && (e.owned || e.known === false)) return false;
    return !q || itemMatchesQuery(e, q);
  });
});
const manifestGameEntries = computed(function () {
  return sortItemsByGameOrder(manifestEntries.value);
});
const manifestCategorySections = computed(function () {
  return buildItemCategorySections(manifestGameEntries.value);
});
const agentGroups = computed(function () {
  return buildAgentGroups(manifestEntries.value, agentGroupBy.value);
});
const agentFiltersActive = computed(function () {
  return (
    !!manifestSearch.value ||
    agentFavoriteMode.value === "only" ||
    agentFacetCount.value > 0
  );
});
const agentEmptyMessage = computed(function () {
  if (agentFavoriteMode.value === "only" && favoriteAgentIds.value.size === 0) {
    if (!favoriteLoaded.value) return favoriteError.value ? "暂时无法筛选特别关注" : "正在同步关注…";
    return "还没有特别关注的密探";
  }
  if (manifestSearch.value) return "没有找到“" + manifestSearch.value + "”";
  return "当前筛选下没有密探";
});

function isAgentFavoriteBoundary(entries, index) {
  if (agentFavoriteMode.value !== "priority" || index <= 0) return false;
  const previous = entries[index - 1];
  const current = entries[index];
  return (
    !favoriteAgentIds.value.has(current.id) &&
    favoriteAgentIds.value.has(previous.id)
  );
}

function isPriorityReward(reward) {
  return (
    reward &&
    (reward.id === "baijinbi" ||
      reward.id === "zhuyu" ||
      favoriteAgentIds.value.has(reward.id))
  );
}

function clearAgentFacetFilters() {
  agentStatusFilters.value = [];
  agentRarityFilters.value = [];
  agentProfFilters.value = [];
  agentSubProfFilters.value = [];
}

function toggleAgentSortDirection() {
  agentSortDirection.value =
    agentSortDirection.value === "desc" ? "asc" : "desc";
}

function chooseAgentMenuValue(event, type, value) {
  if (type === "sort") {
    agentSort.value = value;
    if (value === "backpack") {
      agentSortDirection.value = "desc";
      if (agentFavoriteMode.value === "priority") agentFavoriteMode.value = "all";
    }
  }
  if (type === "group") agentGroupBy.value = value;
  const menu = event.currentTarget.closest("details");
  if (menu) menu.open = false;
}

function positionAgentFilterMenu() {
  const panel = agentFilterPanel.value;
  if (!panel?.open || !panel.getClientRects().length) return;
  const menu = panel.querySelector(".agent-filter-menu");
  const viewport = window.visualViewport;
  const viewportWidth = viewport?.width ?? document.documentElement.clientWidth;
  const leftEdge = (viewport?.offsetLeft ?? 0) + 16;
  const rightEdge = leftEdge + viewportWidth - 32;
  menu.style.maxWidth = `${Math.max(0, viewportWidth - 32)}px`;
  menu.style.transform = "";
  const bounds = menu.getBoundingClientRect();
  const anchor = agentControlsDefaultCollapsed.value ? panel.getBoundingClientRect().right - bounds.width : bounds.left;
  const left = Math.min(Math.max(leftEdge, anchor), rightEdge - bounds.width);
  const shift = left - bounds.left;
  if (shift) menu.style.transform = `translateX(${shift}px)`;
}

function syncAgentControlsLayout() {
  const width = manifestPanel.value?.clientWidth;
  if (!width) return;
  const collapsed = width <= 608;
  const filter = agentFilterPanel.value;
  if (collapsed && !agentControlsCollapsed.value && (filter?.open || filter?.closest(".agent-controls")?.contains(document.activeElement))) {
    agentControlsChoice.value = false;
  }
  agentControlsDefaultCollapsed.value = collapsed;
  nextTick(positionAgentFilterMenu);
}

function resetAgentFilters() {
  manifestSearch.value = "";
  manifestFilter.value = "all";
  agentFavoriteMode.value = agentSort.value === "backpack" ? "all" : "priority";
  clearAgentFacetFilters();
}

function readBirdFoodOrder() {
  try {
    const saved = localStorage.getItem(BIRD_FOOD_ORDER_STORAGE_KEY);
    if (BIRD_FOOD_ORDER_PRESETS.some(preset => preset.id === saved)) return saved;
  } catch {
    return "backpack";
  }
  return "backpack";
}

function setBirdFoodOrder(order) {
  birdFoodOrder.value = order;
  try {
    localStorage.setItem(BIRD_FOOD_ORDER_STORAGE_KEY, order);
  } catch {
    // 本地存储不可用时，当前选择仍然生效。
  }
}

const stockEditEntries = computed(function () {
  const baseCatalog =
    entityType.value === "agent"
      ? agentCatalogEntries.value
      : visibleItemCatalog.value;
  const ids = new Set(
    baseCatalog.map(function (item) {
      return item.id;
    }),
  );
  const entries = baseCatalog.slice();
  visibleCurrentEntries.value.forEach(function (item) {
    if (
      !ids.has(item.id) &&
      !(entityType.value === "agent" && isHiddenAgent(operatorCatalog.value.find(entry => entry.id === item.id) || item))
    )
      entries.push(item);
  });
  return entityType.value === "agent"
    ? sortAgentEntries(entries, "backpack", null, { direction: "desc" })
    : sortStockEditItems(entries);
});
const stockEditorEntries = computed(function () {
  const entries = editingStock.value && entityType.value === "item"
    ? stockEditEntries.value.filter(item => Object.hasOwn(stockDraft.value, item.id))
    : stockEditEntries.value;
  if (!stockEditScopeIds.value) return entries;
  const scopeIds = new Set(stockEditScopeIds.value);
  return entries.filter(function (item) {
    return scopeIds.has(item.id);
  });
});
const showBirdFoodOrder = computed(() => editingStock.value && entityType.value === "item" &&
  stockEditorEntries.value.some(item => BIRD_FOOD_ORDER_PRESETS[0].itemIds.includes(item.id)));
const orderedStockEditorEntries = computed(function () {
  return showBirdFoodOrder.value && birdFoodOrder.value === "game"
    ? sortStockEditItems(stockEditorEntries.value, birdFoodOrder.value)
    : stockEditorEntries.value;
});
const visibleStockEditorEntries = computed(function () {
  if (entityType.value !== "agent") return orderedStockEditorEntries.value;
  const rows = stockEditorEntries.value.map(function (entry) {
    const count = Number(currentMap.value[entry.id]) || 0;
    return Object.assign({}, entry, { count: count, owned: count > 0 });
  });
  const filtered = filterAgentEntries(
    rows,
    {
      query: manifestSearch.value,
      game: agentGameFilter.value,
      statuses: agentStatusFilters.value,
      favoriteMode: agentFavoriteMode.value,
      rarities: agentRarityFilters.value,
      profs: agentProfFilters.value,
      subProfs: agentSubProfFilters.value,
    },
    favoriteAgentIds.value,
  );
  const sorted = sortAgentEntries(filtered, agentSort.value, favoriteAgentIds.value, {
    favoriteFirst: agentFavoriteMode.value === "priority",
    direction: agentSortDirection.value,
  });
  return buildAgentGroups(sorted, agentGroupBy.value).flatMap(function (group) {
    return group.entries;
  });
});
const stockDraftError = computed(function () {
  const invalid = stockEditorEntries.value.find(function (item) {
    if (isBlankManualStock(item.id)) return false;
    return !isValidStockCount(stockDraft.value[item.id]);
  });
  return invalid
    ? (invalid.name || invalid.id) +
        "的库存必须是 0 至 2,147,483,647 之间的整数"
    : "";
});
const stockChangedCount = computed(function () {
  return stockEditorEntries.value.filter(function (item) {
    const value = stockDraft.value[item.id];
    return (
      isValidStockCount(value) &&
      (stockOriginal.value[item.id] === '' || Number(value) !== Number(stockOriginal.value[item.id] || 0))
    );
  }).length;
});
const needsFullStockConfirmation = computed(function () {
  return editingStock.value && !stockEditScopeIds.value &&
    !Number.isFinite(Date.parse(currentFullBaselineAt.value || ""));
});
const canSaveStock = computed(function () {
  return editingStock.value && inventoryAccountReady.value &&
    stockEditContext.value === stockContext.value &&
    currentLoadedContext.value === stockContext.value &&
    !loading.value && !error.value && !savingStock.value && !stockDraftError.value &&
    (!needsFullStockConfirmation.value || stockBaselineConfirmed.value) &&
    (stockChangedCount.value > 0 || (needsFullStockConfirmation.value && stockBaselineConfirmed.value));
});
const stockEditDirty = computed(function () {
  return editingStock.value &&
    (Boolean(stockDraftError.value) || stockChangedCount.value > 0 || stockBaselineConfirmed.value);
});
const confirmStockDiscard = useUnsavedChanges(stockEditDirty, "库存草稿");
const currentAcquiredKey = computed(function () {
  const from = rangePreset.value === "all" ? null : rangeFrom.value;
  return JSON.stringify([auth.userInfo?.id, accountId.value, reportBook.value, from, rangeTo.value]);
});
watch(reportBook, () => {
  if (activeTab.value === "acquired" && inventoryPageReady) void loadAcquired(true);
});
function isValidStockCount(value) {
  if (value === "" || value == null) return false;
  const count = Number(value);
  return Number.isInteger(count) && count >= 0 && count <= 2147483647;
}

function isBlankManualStock(id) {
  return entityType.value === 'item' && MANUAL_ITEM_IDS.has(id) && stockDraft.value[id] === '';
}

function adjustStockCount(id, delta) {
  const current = Number(stockDraft.value[id]);
  if (!Number.isInteger(current)) return;
  const step = id === "baijinbi" ? 10 : 1;
  stockDraft.value[id] = Math.min(2147483647, Math.max(0, current + delta * step));
}

function startSubsectionStockEdit(subcategory) {
  const subsection = stockCatalogSubsections.value.get(subcategory.id);
  startStockEdit(
    subsection ? subsection.entries : subcategory.entries,
    subcategory.name,
  );
}

function scrollToStockEditor() {
  nextTick(function () {
    const behavior = window.matchMedia("(prefers-reduced-motion: reduce)")
      .matches
      ? "auto"
      : "smooth";
    manifestPanel.value?.scrollIntoView({ block: "start", behavior });
  });
}

async function openStockEntry() {
  if (stockActionBlocked.value) return;
  if (activeTab.value === "manifest") return startStockEdit();
  const seq = inventoryContextSeq;
  await setTab("manifest");
  if (!inventoryDisposed && seq === inventoryContextSeq && activeTab.value === "manifest") startStockEdit();
}

async function startStockEdit(scopeEntries, scopeName) {
  if (!inventoryAccountReady.value || loading.value || error.value || savingStock.value || stockActionBlocked.value || currentLoadedContext.value !== stockContext.value) return;
  if (agentStockCatalogPending.value) return;
  if (!auth.isLoggedIn) {
    goLogin();
    return;
  }
  if (!accountId.value) {
    await dialog.alert("请先创建并选择一个子账号");
    return;
  }
  const context = stockContext.value;
  await reloadCurrent(false, false, true);
  if (inventoryDisposed || activeTab.value !== "manifest" || context !== stockContext.value ||
    currentLoadedContext.value !== context || loading.value || error.value || stockActionBlocked.value) return;
  stockEditSeq += 1;
  stockEditContext.value = stockContext.value;
  stockBaselineConfirmed.value = false;
  pendingStockDocument.value = null;
  const draft = {};
  stockEditEntries.value.forEach(function (item) {
    draft[item.id] = entityType.value === 'item' && MANUAL_ITEM_IDS.has(item.id) && currentMap.value[item.id] == null
      ? '' : Number(currentMap.value[item.id]) || 0;
  });
  stockDraft.value = Object.assign({}, draft);
  stockOriginal.value = Object.assign({}, draft);
  stockEditScopeIds.value = Array.isArray(scopeEntries)
    ? scopeEntries.map(function (item) {
        return item.id;
      })
    : null;
  stockEditScopeName.value = stockEditScopeIds.value
    ? String(scopeName || "")
    : "";
  stockEditError.value = "";
  stockSaveNotice.value = "";
  showArchive.value = false;
  if (entityType.value === "agent") {
    agentControlsCollapsedBeforeEdit.value = agentControlsChoice.value;
    agentControlsCollapsed.value = true;
  }
  editingStock.value = true;
  scrollToStockEditor();
}

function restoreAgentControlsAfterEdit() {
  if (agentControlsCollapsedBeforeEdit.value === undefined) return;
  agentControlsChoice.value = agentControlsCollapsedBeforeEdit.value;
  agentControlsCollapsedBeforeEdit.value = undefined;
}

async function requestCancelStockEdit() {
  const seq = stockEditSeq;
  if (savingStock.value || !(await confirmStockDiscard())) return;
  if (seq !== stockEditSeq) return;
  cancelStockEdit();
  if (isPhone.value) nextTick(() => phoneStockEntry.value?.focus());
}

function cancelStockEdit() {
  const refreshUnconfirmedStock = !!pendingStockDocument.value && stockEditContext.value === stockContext.value;
  stockEditSeq += 1;
  stockEditContext.value = "";
  stockBaselineConfirmed.value = false;
  pendingStockDocument.value = null;
  editingStock.value = false;
  savingStock.value = false;
  stockDraft.value = {};
  stockOriginal.value = {};
  stockEditScopeIds.value = null;
  stockEditScopeName.value = "";
  stockEditError.value = "";
  restoreAgentControlsAfterEdit();
  if (refreshUnconfirmedStock) {
    inventoryEventRefreshPending = false;
    reloadCurrent(false, false, true);
  }
  if (inventoryEventRefreshPending && !refreshUnconfirmedStock) flushInventoryRefreshSoon();
}

function manualSnapshotTime() {
  return nextManualSnapshotTime(
    currentFullBaselineAt.value,
    currentEntries.value.map(function (item) {
      return item.listedBaselineAt;
    }),
  );
}

function manualRecordId() {
  if (globalThis.crypto && typeof globalThis.crypto.randomUUID === "function") {
    return "yuanhub:manual:" + globalThis.crypto.randomUUID();
  }
  return (
    "yuanhub:manual:" + Date.now() + ":" + Math.random().toString(16).slice(2)
  );
}

async function saveStockEdit() {
  if (agentStockCatalogPending.value) return;
  stockEditError.value = stockDraftError.value;
  if (!canSaveStock.value) return;
  const seq = stockEditSeq;
  const expectedUserId = String(auth.userInfo?.id || "");
  const context = stockContext.value;
  const targetAccount = accountId.value;
  const targetType = entityType.value;
  const isCurrent = () => seq === stockEditSeq && context === stockContext.value;
  savingStock.value = true;
  try {
    if (!pendingStockDocument.value) {
      const snapshotScope = stockEditScopeIds.value ? "listed" : "full";
      const visibleDraftEntries = stockEditorEntries.value.filter(item => !isBlankManualStock(item.id)).map(function (item) {
        return { id: item.id, name: item.name || item.id, count: Number(stockDraft.value[item.id]) };
      });
      const draftEntries = targetType === "item" && snapshotScope === "full"
        ? preserveHiddenStockEntries(visibleDraftEntries, currentEntries.value, FRONTEND_HIDDEN_ITEM_IDS)
        : visibleDraftEntries;
      pendingStockDocument.value = buildManualStockSnapshot({
        accountId: targetAccount,
        entityType: targetType,
        catalogVersion: catalogSnapshot.value?.catalog_version || CATALOG_VERSION,
        effectiveAt: manualSnapshotTime(),
        recordId: manualRecordId(),
        snapshotScope,
        entries: draftEntries,
      });
      // 目录未知时的 ID 仅供展示，交换协议允许省略名称。
      pendingStockDocument.value.records[0].entries.forEach(function (entry) {
        if (entry.name === entry.id) delete entry.name;
      });
    }
    const result = await importInventory(pendingStockDocument.value, { expectedUserId });
    if (!isCurrent()) return;
    const receipt = classifyStockReceipt({ result });
    if (receipt === "superseded") {
      pendingStockDocument.value = null;
      throw new Error("快照时间早于现有库存，未能生效");
    }
    if (receipt === "unknown")
      throw new Error("保存结果无法确认，请原样重试盘点");
    pendingStockDocument.value = null;
    editingStock.value = false;
    restoreAgentControlsAfterEdit();
    stockSaveNotice.value =
      targetType === "agent" ? "密探心纸库存已更新" : "库存已更新";
    stockBaselineConfirmed.value = false;
    stockDraft.value = {};
    stockOriginal.value = {};
    stockEditScopeIds.value = null;
    stockEditScopeName.value = "";
    inventoryEventRefreshPending = false;
    invalidateAcquiredData();
    await reloadCurrent(false, false, true);
  } catch (err) {
    if (isCurrent()) {
      if (classifyStockReceipt({ error: err }) === "rejected") pendingStockDocument.value = null;
      stockEditError.value = humanErr(err, "库存保存失败") +
        (pendingStockDocument.value ? "；结果未确认，草稿已锁定，请原样重试。取消编辑不会撤销服务器可能已接受的盘点。" : "");
    }
  } finally {
    if (isCurrent()) savingStock.value = false;
  }
}

async function reloadCurrent(quiet, preserveContent, fresh = false) {
  if (inventoryDisposed) return;
  const seq = ++currentLoadSeq;
  const context = stockContext.value;
  if (!preserveContent) currentLoadedContext.value = "";
  // 未登录时不请求云端库存（避免 401 触发自动跳转登录页），数量保持初始 0
  if (!auth.isLoggedIn) {
    currentStockEntries.value = [];
    currentFullBaselineAt.value = null;
    error.value = "";
    currentLoadedContext.value = "";
    loading.value = false;
    return;
  }
  // 未选择账号时不请求（后端 /current 需要 account_id）
  if (!accountId.value || accountsLoading.value || accountError.value || !accounts.value.some(account => account.id === accountId.value)) {
    currentStockEntries.value = [];
    currentFullBaselineAt.value = null;
    error.value = "";
    currentLoadedContext.value = "";
    loading.value = false;
    return;
  }
  if (!preserveContent) loading.value = true;
  if (!quiet) error.value = "";
  try {
    const data = await getCurrent({
      accountId: accountId.value,
      entityType: entityType.value,
    }, { fresh, onRevalidated: () => {
      if (inventoryDisposed || seq !== currentLoadSeq || context !== stockContext.value) return;
      if (editingStock.value) queueInventoryRefresh();
      else void reloadCurrent(true, true);
    } });
    if (inventoryDisposed || seq !== currentLoadSeq || context !== stockContext.value) return;
    const stock = validateCurrentStock({ data, accountId: accountId.value, entityType: entityType.value });
    if (stock.kind === "invalid-response")
      throw new Error("库存响应无效，请重试读取");
    if (stock.kind === "mismatch")
      throw new Error("库存响应与当前账号或类型不符，请重试读取");
    if (stock.kind === "invalid-count")
      throw new Error("库存数量无效，请重试读取");
    const entriesObj = stock.entries;
    currentFullBaselineAt.value = stock.fullBaselineAt;
    currentStockEntries.value = Object.keys(entriesObj)
      .map(function (id) {
        const se = entriesObj[id] || {};
        return {
          id: id,
          name: se.name || "",
          count: Number(se.count) || 0,
          listedBaselineAt: se.listed_baseline_at || null,
        };
      })
      .sort(function (a, b) {
        return b.count - a.count;
      });
    currentLoadedContext.value = context;
    error.value = "";
  } catch (err) {
    if (seq === currentLoadSeq && context === stockContext.value) {
      currentLoadedContext.value = "";
      if (!quiet || preserveContent) error.value = humanErr(err, "加载失败，请稍后重试");
    }
  } finally {
    if (seq === currentLoadSeq && context === stockContext.value)
      loading.value = false;
  }
}

function queueInventoryRefresh() {
  inventoryEventRefreshPending = true;
  flushInventoryRefreshSoon();
}

function scheduleInventoryEventRefresh(mailboxOnly = false) {
  if (mailboxOnly) {
    mailboxRefreshPending = true;
  } else {
    invalidateAcquiredData();
    currentLoadSeq += 1;
    loading.value = false;
    inventoryReportRefreshPending = true;
    inventoryEventRefreshPending = true;
  }
  flushInventoryRefreshSoon();
}

function flushInventoryRefreshSoon() {
  if (accountEventRefreshTimer != null || document.visibilityState === "hidden") return;
  accountEventRefreshTimer = setTimeout(function () {
    accountEventRefreshTimer = null;
    if (document.visibilityState === "hidden") return;
    if (pickupRefreshPending) {
      pickupRefreshPending = false;
      pickupVersion.value += 1;
    }
    if (inventoryReportRefreshPending) {
      inventoryReportRefreshPending = false;
      if (activeTab.value === "acquired") void loadAcquired();
      if (activeTab.value === "records") void recordsWorkspace.value?.reload();
    }
    if (mailboxRefreshPending) {
      mailboxRefreshPending = false;
      mailboxReportRevision.value += 1;
    }
    if (inventoryEventRefreshPending && activeTab.value === "manifest" && !editingStock.value) {
      inventoryEventRefreshPending = false;
      void reloadCurrent(true, true, true);
    }
  }, 180);
}

function refreshUpgradeInventory() {
  scheduleInventoryEventRefresh();
}

function handleInventoryAccountEvent(message) {
  const data = message?.data || {};
  const target = data.account_id || data.accountId;
  if (isFavoritesChange(message, accountId.value)) invalidateFavorites();
  if (!message || data.preview || !inventoryAccountReady.value || (target && target !== accountId.value)) return;
  const event = message.event;
  if (activeTab.value === "acquired" && reportBook.value === "heartPaper" &&
      ["operator_current_changed", "operator_scan_import", "operator_heart_target", "operator_heart_pickup", "recruitment_changed"].includes(event)) {
    pickupRefreshPending = true;
    flushInventoryRefreshSoon();
  }
  if (event === "mailbox_changed") scheduleInventoryEventRefresh(true);
  if ((event === "account_stream_open" && data.reconnected) ||
      (event === "inventory_import" && (data.accepted == null || data.accepted > 0)) ||
      ["inventory_changed", "operator-upgrade", "operator-upgrade-undone", "operator_reset"].includes(event)) {
    if (event === "account_stream_open") mailboxRefreshPending = true;
    scheduleInventoryEventRefresh();
  }
}

function onInventoryVisible(event) {
  inventoryVisible.value = document.visibilityState !== "hidden";
  if (document.visibilityState !== "visible" || (event.type === "pageshow" && !event.persisted) || !inventoryAccountReady.value) return;
  const now = Date.now();
  if (!event.persisted && now - lastInventoryResume < (hasLiveAccountEvents(accountId.value) ? 30_000 : 1_000)) {
    if (pickupRefreshPending || inventoryReportRefreshPending || mailboxRefreshPending || inventoryEventRefreshPending) flushInventoryRefreshSoon();
    return;
  }
  lastInventoryResume = now;
  mailboxRefreshPending = true;
  scheduleInventoryEventRefresh();
}

function dayStartIso(dStr) {
  return businessDayStartIso(dStr);
}

function nextDayStartIso(dStr) {
  return nextBusinessDayStartIso(dStr);
}

let acquiredSeq = 0;
const MAX_ACQUIRED_RECORD_PAGES = 50;

let acquiredRequestKey = "";
function allAcquiredKey(expectedUserId, account, to) {
  return JSON.stringify([expectedUserId, account, to]);
}

function loadAgentRecords(from, to, isCurrent) {
  const expectedUserId = String(auth.userInfo?.id || "");
  const end = nextDayStartIso(to);
  const allRecords = reportsByBook.get("all");
  if (rangePreset.value === "all" && from === rangeFrom.value && isCurrent() &&
    allRecords?.key === allAcquiredKey(expectedUserId, accountId.value, end)) {
    return allRecords.records.filter(record => record.entity_type === "agent");
  }
  return loadRecordPages({
    accountId: accountId.value, entityType: "agent", limit: 100,
    from: dayStartIso(addCalendarDays(from, -1)), to: end,
  }, { expectedUserId, fresh: true }, isCurrent);
}

async function loadRecordPages(params, readOptions, isCurrent, maxPages = MAX_ACQUIRED_RECORD_PAGES) {
  const records = [];
  const seenCursors = new Set();
  let cursor = null;
  for (let pageIndex = 0; pageIndex < maxPages; pageIndex++) {
    const page = await listRecords({ ...params, cursor }, readOptions);
    if (!isCurrent()) return;
    records.push(...page.items);
    if (!page.next_cursor) return records;
    if (seenCursors.has(page.next_cursor)) throw new Error("记录分页游标重复");
    cursor = page.next_cursor;
    seenCursors.add(cursor);
  }
  throw new Error("统计范围内记录过多，无法完整读取。");
}

async function loadAcquired(reuseBook = false) {
  const queryKey = currentAcquiredKey.value;
  if (inventoryDisposed || activeTab.value !== "acquired" || !inventoryAccountReady.value || acquiredRequestKey === queryKey) return;
  const seq = ++acquiredSeq;
  const isCurrent = () => seq === acquiredSeq && queryKey === currentAcquiredKey.value && activeTab.value === "acquired";
  const forSameRange = appliedAcquiredKey.value === queryKey;
  acquiredRequestKey = queryKey;
  acquiredLoading.value = !forSameRange;
  if (!forSameRange) acquiredAllRecords.value = [];
  acquiredError.value = "";
  inventoryReportRefreshPending = false;
  const book = reportBook.value;
  const expectedUserId = String(auth.userInfo?.id || "");
  const entity = book === "resources" ? "item" : book === "heartPaper" ? "agent" : undefined;
  const to = nextDayStartIso(rangeTo.value);
  const allTime = rangePreset.value === "all";
  const cacheSlot = allTime ? "all" : book;
  const cacheKey = allTime ? allAcquiredKey(expectedUserId, accountId.value, to) : queryKey;
  const params = { accountId: accountId.value, entityType: allTime ? undefined : entity, to, limit: 100 };
  const readOptions = { expectedUserId, fresh: true };
  if (book === "resources" || book === "base" || book === "heartPaper") void loadAgentFavorites();
  if (book === "resources") mailboxRefreshPending = false;
  const saved = reportsByBook.get(cacheSlot);
  try {
    let records;
    if (reuseBook === true && saved?.key === cacheKey && Date.now() - saved.at < 30_000 && hasLiveAccountEvents(accountId.value)) {
      records = saved.records;
    } else {
      if (!allTime) {
        const from = dayStartIso(rangeFrom.value);
        if (book === "resources") {
          params.from = await ledgerOpeningAt({
            ...params, ids: [...DRAW_RESOURCES.map(resource => resource.id), "zhuyu"], from,
          }, readOptions, isCurrent);
          if (!isCurrent()) return;
        } else if (book === "heartPaper") {
          params.kind = "count";
        } else {
          params.from = from;
          params.kind = "gain";
        }
      }
      records = await loadRecordPages(params, readOptions, isCurrent, allTime ? Infinity : MAX_ACQUIRED_RECORD_PAGES);
      if (!isCurrent()) return;
      reportsByBook.set(cacheSlot, { key: cacheKey, at: Date.now(), records });
    }
    if (allTime) {
      // Record pages are newest first. Find the shared start before filtering by report.
      const oldest = records.at(-1);
      rangeFrom.value = (oldest && businessDate(oldest.effective_at)) || rangeTo.value;
      const kind = book === "resources" ? null : book === "heartPaper" ? "stock_snapshot" : "reward_delta";
      records = records.filter(record =>
        (!entity || record.entity_type === entity) && (!kind || record.record_type === kind));
    }
    acquiredAllRecords.value = records;
    appliedAcquiredKey.value = queryKey;
    acquiredStale = false;
  } catch (error) {
    if (isCurrent()) {
      acquiredError.value = humanErr(error, "统计读取失败");
      acquiredStale = true;
    }
  } finally {
    if (seq === acquiredSeq) {
      acquiredRequestKey = "";
      acquiredLoading.value = false;
    }
  }
}

function humanErr(err, fallback) {
  if (!err) return fallback;
  const msg = err.message;
  if (!msg) return fallback;
  if (/Failed to fetch|NetworkError|fetch/i.test(msg))
    return "暂时无法连接 YuanHub，请检查网络后重试；仍失败时请反馈。";
  return msg;
}

function goLogin() {
  location.href = "/login";
}

async function onSaveRewardCounts(rid, entries) {
  if (!rid || !inventoryAccountReady.value || inventoryDisposed || stockActionBlocked.value) return;
  const targetAccount = accountId.value;
  const contextSeq = inventoryContextSeq;
  const isCurrent = () => !inventoryDisposed && auth.isLoggedIn && contextSeq === inventoryContextSeq && accountId.value === targetAccount;
  recordsBusyId.value = rid;
  recordsActionError.value = "";
  try {
    const result = await changeRewardCounts(targetAccount, rid, entries, auth.userInfo.id);
    if (!isCurrent()) return;
    await refreshAfterInventoryImport();
    if (isCurrent()) recordsWorkspace.value?.applySavedCounts(rid, result.entries);
  } catch (err) {
    if (!isCurrent()) return;
    if (err?.code === "entry_count_changed") {
      recordsActionError.value = "记录已变化，请取消编辑，重新读取后再改";
      await refreshAfterInventoryImport();
    } else recordsActionError.value = humanErr(err, "数量修改失败，请重试");
  } finally {
    if (isCurrent()) recordsBusyId.value = "";
  }
}

async function onDeleteRecord(record, filterKey) {
  const rid = record.record_id;
  if (!rid || !inventoryAccountReady.value || inventoryDisposed || stockActionBlocked.value) return;
  const targetAccount = accountId.value;
  const contextSeq = inventoryContextSeq;
  const isCurrent = () => !inventoryDisposed && auth.isLoggedIn && contextSeq === inventoryContextSeq && accountId.value === targetAccount;
  recordsBusyId.value = rid;
  recordsActionError.value = "";
  try {
    await deleteRecord(rid, targetAccount);
    if (!isCurrent()) return;
    deletedRecordNotices.value = [
      ...deletedRecordNotices.value.filter(notice => notice.recordId !== rid),
      { recordId: rid, accountId: targetAccount, record, filterKey },
    ];
    await refreshAfterInventoryImport();
  } catch (err) {
    if (isCurrent()) recordsActionError.value = humanErr(err, "删除失败");
  } finally {
    if (isCurrent()) recordsBusyId.value = "";
  }
}

async function onRestoreRecord(notice) {
  if (!notice || !inventoryAccountReady.value || inventoryDisposed || stockActionBlocked.value || accountId.value !== notice.accountId) return;
  const contextSeq = inventoryContextSeq;
  const isCurrent = () => !inventoryDisposed && auth.isLoggedIn && contextSeq === inventoryContextSeq && accountId.value === notice.accountId;
  recordsBusyId.value = notice.recordId;
  recordsActionError.value = "";
  try {
    await restoreRecord(notice.recordId, notice.accountId);
    if (!isCurrent()) return;
    deletedRecordNotices.value = deletedRecordNotices.value.filter(function (item) { return item.recordId !== notice.recordId; });
    await refreshAfterInventoryImport();
  } catch (err) {
    if (isCurrent()) {
      recordsActionError.value = err?.code === "record_already_exists"
        ? "同编号记录已重新导入，无法撤销；现有库存未更改"
        : err?.code === "deleted_record_not_found"
          ? "这条删除备份不存在或已恢复，无法撤销"
          : humanErr(err, "恢复记录失败，请重试");
    }
  } finally {
    if (isCurrent()) recordsBusyId.value = "";
  }
}

function baselineAge(iso) {
  const today = dateInZone(BUSINESS_TIMEZONE);
  const baseline = dateInZone(BUSINESS_TIMEZONE, iso);
  const days = (Date.parse(today) - Date.parse(baseline)) / 86400000;
  if (!Number.isFinite(days) || days < 0) return "已盘点";
  return days ? `${days} 天前盘点` : "今天盘点";
}

function fmtTime(iso) {
  if (!iso) return "";
  const d = new Date(iso);
  if (isNaN(d.getTime())) return iso;
  return d.toLocaleString("zh-CN", { hour12: false, timeZone: BUSINESS_TIMEZONE });
}



// ---- 导入档案 ----
async function confirmDrawDraft() {
  return !drawResourceEntry.value || await drawResourceEntry.value.confirmDiscard();
}

const accountSwitchBusy = computed(() => dailyBusy.value || drawResourceLocked.value || mailboxBusy.value ||
  savingStock.value || !!pendingStockDocument.value || importing.value || rewardImportBusy.value ||
  !!recordsBusyId.value || favoriteBusyIds.value.size > 0);

async function beforeAccountSwitch() {
  if (accountSwitchBusy.value) return false;
  const ledger = rewardEntryWorkspace.value?.ledgerMode;
  const contextSeq = inventoryContextSeq;
  if (!ledger && drawResourceEntry.value && !(await drawResourceEntry.value.confirmDiscard())) return false;
  if (mailboxReserve.value && !(await mailboxReserve.value.confirmDiscard())) return false;
  if (contextSeq !== inventoryContextSeq || !(await confirmStockDiscard()) || contextSeq !== inventoryContextSeq) return false;
  if ((ledger && drawResourceEntry.value?.hasDraft()) || rewardEntryWorkspace.value?.hasDraft?.() || dailyRewards.value?.hasDraft?.() || (importText.value.trim() && !importResult.value)) {
    if (!(await dialog.confirm(ledger ? {
      title: '放弃当前账号的录入草稿？', message: '切换账号会清空未保存的记录。已保存的数据不受影响。',
      type: 'danger', confirmText: '放弃并切换', cancelText: '继续填写',
    } : { title: '放弃当前账号的录入草稿？', message: '切换账号会关闭录入工作台与导入预览。已保存的数据不受影响。', type: 'danger', confirmText: '放弃并切换', cancelText: '继续处理' }))) return false;
  }
  if (recordsWorkspace.value && !(await recordsWorkspace.value.leaveCountEdit())) return false;
  return contextSeq === inventoryContextSeq && !accountSwitchBusy.value;
}

async function doImport() {
  if (inventoryImportInputDisabled.value) return;
  const expectedUserId = String(auth.userInfo?.id || "");
  if (!auth.isLoggedIn) {
    goLogin();
    return;
  }
  importError.value = "";
  if (!importText.value.trim()) {
    importError.value = "请粘贴交换协议 JSON 或选择文件";
    return;
  }
  let doc = null;
  try {
    doc = JSON.parse(importText.value);
    const preview = inventoryBackupPreview.value;
    if (preview) {
      if (preview.text !== importText.value || preview.target !== accountId.value) throw new Error("备份内容或目标已变化，请重新选择文件。");
      doc.accounts = [{ id: preview.target }];
      doc.records = doc.records.map(record => ({ ...record, account_id: preview.target }));
    }
    validateInventoryExchangeDocument(doc);
  } catch (err) {
    importError.value =
      err instanceof SyntaxError
        ? "JSON 解析失败，请检查格式"
        : humanErr(err, "导入档案校验失败");
    return;
  }
  const contextSeq = inventoryContextSeq;
  importing.value = true;
  importResult.value = null;
  try {
    const res = await importInventory(doc, { expectedUserId });
    if (contextSeq !== inventoryContextSeq) return;
    importResult.value = res || {};
    void refreshAfterInventoryImport();
  } catch (err) {
    if (contextSeq !== inventoryContextSeq) return;
    importError.value = err?.code === "unknown_account_id"
      ? "找不到要导入的账号，请刷新页面后重新核对。"
      : humanErr(err, "导入失败");
  } finally {
    if (contextSeq === inventoryContextSeq) importing.value = false;
  }
}

function previewInventoryImport(doc, text, target, strict = false) {
  const records = Array.isArray(doc?.records) ? doc.records : [];
  const accountsById = new Map((Array.isArray(doc?.accounts) ? doc.accounts : []).map(account =>
    [account?.id, typeof account?.name === "string" ? account.name.trim() : ""]));
  const ids = [...new Set(records.map(record => record?.account_id))];
  const remapped = strict || (ids.length === 1 && typeof ids[0] === "string" && !!ids[0].trim());
  const accountName = id => accountsById.get(id) || "未命名账号";
  if (remapped && !target) throw new Error("请先选择要导入的账号。");
  if (ids.length > 1) {
    const missing = ids.filter(id => !accounts.value.some(account => account.id === id));
    if (missing.length) {
      throw new Error(`你的账号列表里没有「${missing.map(accountName).join("」、「")}」。请到原账号单独下载备份，再分别导入。`);
    }
  }
  inventoryBackupPreview.value = remapped ? { text, target } : null;
  inventoryFileSummary.value = {
    count: records.length,
    snapshots: records.filter(record => record?.record_type === "stock_snapshot").length,
    rewards: records.filter(record => record?.record_type === "reward_delta").length,
    sourceName: ids.length === 1 ? accountsById.get(ids[0]) : "",
    targetLabel: !remapped && ids.some(id => id !== accountId.value) ? "将导入到文件中指定的账号，请核对明细。" : "",
    accounts: remapped ? [currentAccountName.value] : ids.map(accountName),
  };
}

function onInventoryPasteInput() {
  importFilename.value = "";
  inventoryBackupPreview.value = null;
  inventoryFileSummary.value = null;
  inventoryFileRetry.value = null;
  importError.value = "";
  importResult.value = null;
}

function previewInventoryPaste() {
  importError.value = "";
  try {
    const doc = JSON.parse(importText.value);
    validateInventoryExchangeDocument(doc);
    previewInventoryImport(doc, importText.value, accountId.value);
  } catch (error) {
    inventoryFileSummary.value = null;
    importError.value = error instanceof SyntaxError ? "无法读取备份内容，请核对后重试。" : error.message || "无法核对备份";
  }
}

function restartInventoryImport() {
  discardInventoryImport();
}
const heartSaves = shallowReactive(new Map());
async function saveHeartCount({ id, name, count }) {
  const expectedUserId = String(auth.userInfo?.id || "");
  const account = accountId.value;
  const seq = inventoryContextSeq;
  const current = () => !inventoryDisposed && seq === inventoryContextSeq &&
    account === accountId.value && expectedUserId === String(auth.userInfo?.id || "");
  if (!expectedUserId || !inventoryAccountReady.value || !isValidStockCount(count))
    throw new Error("请核对当前账号和片数");
  const pending = heartSaves.get(id);
  if (pending?.busy) return;
  let doc = pending?.doc;
  heartSaves.set(id, { count, busy: true });
  try {
    if (!doc) {
      const query = { accountId: account, entityType: "agent" };
      const data = await getCurrent(query, { fresh: true, expectedUserId });
      if (!current()) return;
      const stock = validateCurrentStock({ data, ...query });
      if (stock.kind !== "valid") throw new Error("心纸库存读取失败，请重试");
      doc = buildManualStockSnapshot({
        ...query, snapshotScope: "listed", entries: [{ id, name, count }],
        catalogVersion: catalogSnapshot.value?.catalog_version || CATALOG_VERSION,
        effectiveAt: nextManualSnapshotTime(stock.fullBaselineAt, [stock.entries[id]?.listed_baseline_at]),
        recordId: manualRecordId(),
      });
    }
    const result = await importInventory(doc, { expectedUserId });
    if (!current()) return;
    const receipt = classifyStockReceipt({ result });
    if (receipt === "superseded") {
      doc = null;
      throw new Error("库存已更新，请核对片数后再保存");
    }
    if (receipt === "unknown") throw new Error("结果未确认，请原样重试");
    heartSaves.delete(id);
    // 与 inventory_changed 合并刷新，统计流水更新后会重读心纸估算。
    scheduleInventoryEventRefresh();
  } catch (err) {
    if (!current()) return;
    if (doc && classifyStockReceipt({ error: err }) !== "rejected") {
      heartSaves.set(id, { count, doc, busy: false, clear: () => heartSaves.delete(id) });
    } else {
      heartSaves.delete(id);
    }
    throw new Error(humanErr(err, "盘点失败，请重试"));
  }
}

async function onHeartPaperChange(change) {
  const owner = auth.userInfo?.id;
  const account = accountId.value;
  if (!owner || !inventoryAccountReady.value || appliedAcquiredKey.value !== currentAcquiredKey.value)
    throw new Error("请先查看当前账号和日期范围的统计");
  const sameAccount = () => !inventoryDisposed && auth.userInfo?.id === owner && accountId.value === account;
  try {
    await changeHeartPaperCount(account, change, owner);
  } catch (err) {
    if (err?.code === "entry_count_changed" && sameAccount()) {
      await refreshAfterInventoryImport();
      throw new Error(change.value === null ? "持有数已变化，请核对后再撤销" : "持有数已变化，请取消编辑，核对新数量后再改");
    }
    throw new Error(humanErr(err, "未能更新持有数，请重试"));
  }
  if (sameAccount()) await refreshAfterInventoryImport();
}

async function refreshAfterInventoryImport() {
  inventoryReportRefreshPending = false;
  let stockRead;
  if (editingStock.value) queueInventoryRefresh();
  else {
    inventoryEventRefreshPending = false;
    stockRead = reloadCurrent(false, false, true);
  }
  invalidateAcquiredData();
  await Promise.all([
    stockRead,
    activeTab.value === "records" ? recordsWorkspace.value?.reload() : undefined,
    activeTab.value === "acquired" ? loadAcquired() : undefined,
  ]);
}

function onFilePick(event) {
  return readBackupFile(event?.target?.files?.[0]);
}

async function readBackupFile(input, guided = false, sourceGame) {
  if (!input || inventoryImportInputDisabled.value) return;
  discardInventoryImport();
  importFilename.value = input.name;
  inventoryFileRetry.value = [input, guided, sourceGame];
  readingImportFile.value = true;
  const contextSeq = inventoryContextSeq, exchangeSeq = inventoryExchangeSeq;
  const current = () => !inventoryDisposed && contextSeq === inventoryContextSeq && exchangeSeq === inventoryExchangeSeq && showArchive.value;
  const showError = message => {
    if (!current()) return;
    readingImportFile.value = false;
    importError.value = message;
  };
  const game = agentGameFilter.value, target = accountId.value;
  try {
    if (guided && sourceGame !== game) throw new Error("备份游戏与当前账号不一致，请切换到对应游戏账号。");
    if (input.size > FULL_BACKUP_MAX_BYTES) await unwrapFullBackup(input, "inventory");
    if (contextSeq !== inventoryContextSeq || exchangeSeq !== inventoryExchangeSeq) return;
    const reader = new FileReader();
    reader.onload = async function () {
      if (!current()) return;
      try {
        const raw = String(reader.result || "");
        const file = input.size > FULL_BACKUP_MAX_BYTES ? input : await unwrapFullBackup(input, "inventory", { text: raw, game });
        const content = file === input ? raw : await file.text();
        if (!current()) return;
        if (!content.trim()) throw new Error("备份文件没有内容，请重新选择。");
        const doc = JSON.parse(content);
        validateInventoryExchangeDocument(doc);
        const strict = guided || file !== input;
        if (strict) {
          const [source] = Array.isArray(doc?.accounts) ? doc.accounts : [];
          if (doc?.format !== "myshare-inventory-exchange" || doc.version !== 2 ||
              doc.accounts?.length !== 1 || typeof source?.id !== "string" || !source.id ||
              !Array.isArray(doc.records) || !doc.records.length || doc.records.some(record => record?.account_id !== source.id)) {
            throw new Error("这份库存备份的账号信息不完整，请重新选择。");
          }
        }
        previewInventoryImport(doc, content, target, strict);
        inventoryFileRetry.value = null;
        importText.value = content;
        importFilename.value = input.name;
        importError.value = content.trim() ? "" : "备份文件没有内容，请重新选择。";
        importResult.value = null;
        readingImportFile.value = false;
      } catch (error) { showError(error.message || "无法读取备份文件，请重新选择。"); }
    };
    reader.onerror = () => showError("无法读取备份文件，请重新选择。");
    reader.readAsText(input, "utf-8");
  } catch (error) { showError(error.message || "无法读取备份文件，请重新选择。"); }
}

async function fillExample() {
  if (inventoryImportInputDisabled.value) return;
  loadingExample.value = true;
  inventoryBackupPreview.value = null;
  inventoryFileSummary.value = null;
  inventoryFileRetry.value = null;
  const contextSeq = inventoryContextSeq, exchangeSeq = inventoryExchangeSeq;
  try {
    const res = await fetch(
      import.meta.env.BASE_URL + "inventory-import-example.json",
    );
    if (!res.ok) throw new Error("HTTP " + res.status);
    const text = await res.text();
    if (inventoryDisposed || contextSeq !== inventoryContextSeq || exchangeSeq !== inventoryExchangeSeq || !showArchive.value) return;
    importResult.value = null;
    importFilename.value = "";
    // 示例文档里的 account_id 为占位符 acc_demo_main：若已选择子账号，则替换为当前账号，
    // 使示例可以直接导入（后端要求 records 引用的 account_id 必须归属当前用户）。
    if (accountId.value) {
      try {
        const doc = JSON.parse(text);
        if (doc && doc.accounts && Array.isArray(doc.accounts)) {
          doc.accounts = doc.accounts.map(function (a) {
            return Object.assign({}, a, { id: accountId.value });
          });
        }
        if (doc && Array.isArray(doc.records)) {
          doc.records = doc.records.map(function (r) {
            return Object.assign({}, r, { account_id: accountId.value });
          });
        }
        importText.value = JSON.stringify(doc, null, 2);
        importError.value = "";
      } catch (_e) {
        importText.value = text;
        importError.value = "";
      }
    } else {
      importText.value = text;
      importError.value = "";
    }
  } catch (err) {
    if (!inventoryDisposed && contextSeq === inventoryContextSeq && exchangeSeq === inventoryExchangeSeq) await dialog.alert(humanErr(err, "加载示例失败"));
  } finally {
    if (contextSeq === inventoryContextSeq && exchangeSeq === inventoryExchangeSeq) loadingExample.value = false;
  }
}

// ---- 导出档案 ----
async function doExport(allAccounts = false) {
  if (inventoryExportDisabled.value || (allAccounts && accounts.value.length < 2)) return;
  const contextSeq = inventoryContextSeq, exchangeSeq = inventoryExchangeSeq;
  const current = () => !inventoryDisposed && showArchive.value && contextSeq === inventoryContextSeq && exchangeSeq === inventoryExchangeSeq;
  exporting.value = true;
  exportNotice.value = "";
  try {
    const scope = allAccounts ? { scope: "all" } : { accountId: accountId.value };
    const data = await exportInventory({ ...scope, include: "current,rewards" });
    if (!current()) return;
    const accountName = allAccounts ? "全部账号" : accounts.value.find(account => account.id === accountId.value)?.name;
    const filename = backupFilename("库存", accountName, agentGameFilter.value);
    downloadJson(data, filename);
    exportNotice.value = backupDownloadNotice(filename);
  } catch (err) {
    if (current()) await dialog.alert(humanErr(err, "导出失败"));
  } finally {
    if (exchangeSeq === inventoryExchangeSeq) exporting.value = false;
  }
}

const beginOperators = useCatalogUpdates('operator', data => {
  if (!Array.isArray(data?.operators)) throw new Error("密探目录响应无效");
  operatorCatalog.value = normalizeOperatorCatalog(data.operators);
  agentCatalogReady.value = true;
})

let agentCatalogRequest;
function loadAgentCatalog() {
  if (inventoryDisposed) return;
  if (agentCatalogRequest) return agentCatalogRequest;
  const acceptOperators = beginOperators()
  agentCatalogLoading.value = true;
  agentCatalogError.value = "";
  agentCatalogRequest = getOperatorCatalog().then(data => {
    if (inventoryDisposed) return;
    acceptOperators(data);
  }).catch(() => {
    if (inventoryDisposed) return;
    agentCatalogError.value = "密探目录同步失败";
    agentCatalogReady.value = false;
    operatorCatalog.value = [];
  }).finally(() => {
    agentCatalogRequest = undefined;
    if (!inventoryDisposed) agentCatalogLoading.value = false;
  });
  return agentCatalogRequest;
}

onMounted(async function () {
  syncAgentControlsLayout();
  manifestResizeObserver = new ResizeObserver(syncAgentControlsLayout);
  manifestResizeObserver.observe(manifestPanel.value);
  window.visualViewport?.addEventListener("resize", positionAgentFilterMenu);
  window.visualViewport?.addEventListener("scroll", positionAgentFilterMenu);
  await loadAccounts();
  if (inventoryDisposed) return;
  inventoryPageReady = true;
  inventoryVisible.value = document.visibilityState !== "hidden";
  lastInventoryResume = Date.now();
  reloadCurrent();
  if (activeTab.value !== "manifest") setTab(activeTab.value);
  document.addEventListener("visibilitychange", onInventoryVisible);
  window.addEventListener("pageshow", onInventoryVisible);
  unsubscribeAccountEvents = subscribeAccountEvents(
    handleInventoryAccountEvent,
  );
});

watch([accountId, () => auth.isLoggedIn, () => auth.userInfo?.id, agentGameFilter], function (values, previous) {
  inventoryContextSeq += 1;
  heartSaves.clear();
  // 锁由发起 generation 持有；失效时释放，旧 finally 不得清除新操作的锁。
  recordsBusyId.value = "";
  recordsActionError.value = "";
  deletedRecordNotices.value = [];
  currentLoadSeq += 1;
  currentLoadedContext.value = "";
  currentFullBaselineAt.value = null;
  currentStockEntries.value = [];
  stockSaveNotice.value = "";
  discardInventoryImport();
  importing.value = false;
  showArchive.value = false;
  if (accountEventRefreshTimer != null) clearTimeout(accountEventRefreshTimer);
  accountEventRefreshTimer = null;
  inventoryEventRefreshPending = false;
  inventoryReportRefreshPending = false;
  mailboxRefreshPending = false;
  lastInventoryResume = 0;
  cancelStockEdit();
  resetAcquiredData();
  acquiredLoading.value = false;
  const authChanged = values[1] !== previous[1] || values[2] !== previous[2];
  if (authChanged) {
    accountsLoadSeq += 1;
    accounts.value = [];
    accountsLoading.value = false;
    accountError.value = "";
  }
  if (!inventoryPageReady) return;
  const refresh = () => {
    if (!inventoryPageReady || inventoryDisposed) return;
    reloadCurrent();
    if (activeTab.value === "acquired") loadAcquired();
  };
  if (authChanged && auth.isLoggedIn) {
    const identity = auth.userInfo?.id;
    loadAccounts().then(function () {
      if (auth.isLoggedIn && identity === auth.userInfo?.id) refresh();
    });
  } else refresh();
}, { flush: "sync" });

usePendingBackupRestore(["inventory"], () => inventoryAccountReady.value && !inventoryExchangeDisabled.value &&
  !loading.value && !error.value && currentLoadedContext.value === stockContext.value, async ({ file, sourceGame }, confirmOpened) => {
  openInventoryExchange();
  if (showArchive.value && confirmOpened()) await readBackupFile(file, true, sourceGame);
});

onBeforeUnmount(function () {
  manifestResizeObserver?.disconnect();
  window.visualViewport?.removeEventListener("resize", positionAgentFilterMenu);
  window.visualViewport?.removeEventListener("scroll", positionAgentFilterMenu);
  document.removeEventListener("visibilitychange", onInventoryVisible);
  window.removeEventListener("pageshow", onInventoryVisible);
  inventoryDisposed = true;
  inventoryContextSeq += 1;
  recordsBusyId.value = "";
  inventoryPageReady = false;
  currentLoadSeq += 1;
  accountsLoadSeq += 1;
  stockEditSeq += 1;
  acquiredSeq += 1;
  if (unsubscribeAccountEvents) unsubscribeAccountEvents();
  if (accountEventRefreshTimer != null) clearTimeout(accountEventRefreshTimer);
});
useStartupReady(() => !showStockSkeleton.value && (!inventoryAccountReady.value || activeTab.value !== 'manifest' || dailyRewards.value?.dailySettled === true))
</script>

<style scoped>
.inventory-skeleton { min-block-size: 0; }
.inventory-skeleton :deep(.catalog-portrait-grid) { margin-inline: 0; }
.skeleton-space { min-block-size: 100vh; min-block-size: 100svh; }
.manifest-items .item-section:first-child .slot { content-visibility: visible; }
.inventory-freshness.is-reading { min-width: 11em; justify-content: space-between; }
.inventory-quickbar :deep(.daily-quick-heading) { align-items: center; }
.inventory-quickbar :deep(.mail-quick > strong) { display: flex; gap: .25em; align-items: center; }
.manifest-items[inert] :is(.resource-equivalent, .slot-ic),
.inventory-quickbar[inert] :deep(.mail-quick) {
  background: color-mix(in srgb, var(--paper) 78%, var(--surface));
  color: transparent;
  border-radius: 8px;
}
.manifest-items[inert] :is(.resource-equivalent, .slot-ic) > *,
.inventory-quickbar[inert] :deep(.mail-quick > *) { visibility: hidden; }

/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
/* ---- 数据交换 ---- */
.archive-toggle {
  background: transparent;
}
.load-more {
  border: 1.5px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  border-radius: 999px;
  cursor: pointer;
  transition:
    color 0.3s var(--ease),
    background-color 0.3s var(--ease),
    border-color 0.3s var(--ease);
}
.load-more:hover:not(:disabled) {
  border-color: var(--ink);
  background: var(--cream);
}
.load-more:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.act-btn {
  border: 1.5px solid var(--line);
  background: var(--surface);
  border-radius: 999px;
  color: var(--ink-60);
  cursor: pointer;
  transition:
    color 0.3s var(--ease),
    background-color 0.3s var(--ease),
    border-color 0.3s var(--ease);
}
.act-btn.ghost:hover:not(:disabled) {
  border-color: var(--ink);
  color: var(--ink);
}
.act-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.import-error {
  color: var(--theme-danger-text, var(--rouge));
}
.file-label {
  cursor: pointer;
}
.type-switch {
  background: var(--theme-wash, rgba(73, 59, 44, 0.06));
  border-radius: 12px;
}
.type-switch button {
  border: none;
  background: transparent;
  border-radius: 9px;
  cursor: pointer;
  color: var(--ink-60);
  transition:
    color 0.3s var(--ease),
    background-color 0.3s var(--ease);
}
.type-switch button.on {
  background: var(--yellow);
  color: var(--ink);
}
.type-switch button:hover:not(.on) {
  color: var(--ink);
}
.type-switch button:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 1px;
}
.type-switch button:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.type-switch .hint {
  color: var(--ink-35);
}
.stock-save-notice {
  color: var(--theme-accent-text, var(--accent-strong));
}

/* ---- 追踪目录工具条 ---- */
.manifest-scope {
  border-right: 1px dashed var(--line);
  color: var(--ink-60);
}
.manifest-scope > svg {
  color: var(--theme-accent-text, var(--accent-strong));
}
.manifest-scope p b {
  color: var(--theme-accent-text, var(--accent-strong));
}
.scope-guidance svg {
  color: var(--theme-accent-text, var(--accent-strong));
}
.manifest-scope button {
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  cursor: pointer;
}
.manifest-scope button:hover:not(:disabled) {
  background: var(--yellow);
  color: var(--ink);
}
.manifest-scope button:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 2px;
}
.manifest-scope button:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.manifest-scope .manifest-edit-actions .primary {
  background: var(--tea);
  color: var(--on-strong);
}
.manifest-scope .manifest-edit-actions .primary:hover:not(:disabled) {
  background: var(--theme-control-bg, var(--ink));
  color: var(--on-strong);
}
.manifest-toolbar {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 16px;
}
.manifest-bar-divider {
  background: var(--line);
}
.mf-num {
  color: var(--theme-accent-text, var(--accent-strong));
}
.mf-k {
  color: var(--ink-60);
}
.mf-progress {
  border-radius: 999px;
  background: var(--paper);
  border: 1px solid var(--line);
}
.mf-progress i {
  border-radius: 999px;
  background: var(--accent);
  transition: transform 0.45s var(--ease);
}
.mf-search {
  border: 1.5px solid var(--line);
  border-radius: 10px;
  color: var(--ink);
  background: var(--paper);
  outline: none;
  transition: border-color 0.3s;
}
.mf-search:focus {
  border-color: var(--theme-focus, var(--accent));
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
  transition:
    color 0.3s var(--ease),
    background-color 0.3s var(--ease),
    box-shadow 0.3s var(--ease);
}
.mf-filter button.on {
  background: var(--surface);
  color: var(--theme-accent-text, var(--accent-strong));
  box-shadow: 0 1px 4px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16);
}
.mf-filter button:hover:not(.on) {
  color: var(--ink);
}
.mf-sync-error {
  color: var(--theme-danger-text, var(--rouge));
}
.agent-controls {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: 0 12px 28px -22px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.4);
}
.agent-controls-toggle {
  border: 1px solid var(--tea);
  border-radius: 6px;
  background: var(--tea);
  color: var(--on-strong);
  cursor: pointer;
  box-shadow: 0 3px 8px -6px var(--tea);
}
.agent-controls-toggle svg {
  transition: transform 0.2s var(--ease);
}
.agent-controls-toggle:hover {
  border-color: var(--ink);
  background: var(--theme-control-bg, var(--ink));
  color: var(--on-strong);
}
.agent-controls-toggle:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.agent-controls :is(
  .agent-control-search input,
  .agent-controls-toggle,
  .agent-filter-panel > summary,
  .agent-favorite-mode,
  .agent-menu-control > summary,
  .agent-sort-direction,
  .agent-reset
) {
  block-size: var(--control-h);
  min-block-size: var(--control-h);
}
.agent-controls .agent-sort-direction {
  min-inline-size: var(--control-h);
}
.agent-controls .agent-favorite-mode button {
  min-block-size: 0;
  padding-block: 0;
}
.agent-menu-control summary {
  border: 1.5px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  cursor: pointer;
  transition:
    border-color 0.18s var(--ease),
    background-color 0.18s var(--ease),
    box-shadow 0.18s var(--ease);
}
.agent-menu-control summary > svg:last-child {
  color: var(--ink-60);
  transition: transform 0.18s var(--ease);
}
.agent-menu-control summary:hover {
  border-color: var(--accent);
  background: var(--paper);
}
.agent-menu-control[open] summary {
  border-color: var(--accent);
  background: var(--paper);
  box-shadow: 0 4px 12px -10px var(--tea);
}
.agent-menu-control summary:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.agent-menu-options {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: 0 18px 34px -20px var(--tea);
}
.agent-menu-options button {
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-60);
  cursor: pointer;
  transition:
    background-color 0.16s var(--ease),
    color 0.16s var(--ease);
}
.agent-menu-options button:hover {
  background: var(--paper);
  color: var(--ink);
}
.agent-menu-options button.selected {
  background: var(--yellow);
  color: var(--ink);
}
.agent-menu-options button:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: -2px;
}
.agent-menu-options button svg {
  color: var(--theme-accent-text, var(--accent-strong));
}
.agent-controls > label > span:not(.sr-only) {
  color: var(--ink-60);
}
.agent-controls select,
.agent-control-search input {
  color: var(--ink);
}
.agent-select-control > svg {
  color: var(--ink-60);
  pointer-events: none;
}
.agent-select-control select {
  cursor: pointer;
}
.agent-select-control:hover select {
  border-color: var(--accent);
}
.agent-controls select:focus,
.agent-control-search input:focus {
  border-color: var(--theme-focus, var(--accent));
}
.agent-select-control select:focus {
  border-color: var(--theme-focus, var(--accent));
}
.agent-control-search > svg {
  color: var(--ink-35);
  pointer-events: none;
}
.agent-favorite-mode {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--paper);
}
.agent-favorite-mode button {
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-60);
  cursor: pointer;
}
.agent-favorite-mode button.on {
  background: var(--yellow);
  color: var(--ink);
  box-shadow: 0 1px 3px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.14);
}
.agent-favorite-mode button:hover:not(:disabled):not(.on) {
  color: var(--ink);
}
.agent-favorite-mode button:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 1px;
}
.agent-favorite-mode button:disabled {
  cursor: not-allowed;
  opacity: 0.42;
}
.agent-filter-panel summary {
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
  color: var(--ink-60);
  cursor: pointer;
}
.agent-filter-panel summary span {
  border-radius: 4px;
  background: var(--paper);
  color: var(--theme-strong-text, var(--tea));
}
.agent-filter-panel[open] summary {
  border-color: var(--accent);
  background: var(--paper);
  color: var(--ink);
}
.agent-filter-panel summary:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.agent-filter-menu {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: 0 18px 38px -22px var(--tea);
}
.agent-filter-menu-head {
  border-bottom: 1px solid var(--line);
}
.agent-filter-menu-head strong {
  color: var(--ink);
}
.agent-filter-menu-head button {
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  cursor: pointer;
}
.agent-filter-menu-head button:hover {
  background: var(--paper);
  color: var(--ink);
}
.agent-gold-filter {
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--paper);
  color: var(--ink);
  cursor: pointer;
}
.agent-gold-filter.selected {
  border-color: var(--accent);
  background: var(--yellow);
}
.agent-gold-filter:focus-within {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.agent-filter-group {
  border-bottom: 1px solid var(--line);
}
.agent-filter-group:last-child {
  border-bottom: 0;
}
.agent-filter-group-title {
  color: var(--ink-60);
}
.agent-filter-options label {
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--surface);
  color: var(--ink-60);
  cursor: pointer;
  transition:
    color 0.18s var(--ease),
    background-color 0.18s var(--ease),
    border-color 0.18s var(--ease);
}
.agent-filter-options label:hover {
  border-color: var(--accent);
  color: var(--ink);
}
.agent-filter-options label.selected {
  border-color: var(--accent);
  background: var(--yellow);
  color: var(--ink);
}
.agent-filter-options label:focus-within {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 1px;
}
.agent-sort-direction,
.agent-reset {
  border: 1.5px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
  color: var(--ink-60);
  cursor: pointer;
}
.agent-sort-direction {
  background: var(--paper);
}
.agent-sort-direction svg {
  transition: transform 0.18s var(--ease);
}
.agent-sort-direction:hover,
.agent-reset:hover {
  border-color: var(--ink);
  color: var(--ink);
}
.agent-sort-direction:focus-visible,
.agent-reset:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.agent-reset {
  background: transparent;
}
.agent-sort-direction::after,
.manifest-agents .agent-favorite-btn::after,
.agent-controls-toggle::after,
.agent-select-control::after {
  border-radius: 5px;
  background: var(--tea);
  color: var(--on-strong);
  content: attr(data-tooltip);
  opacity: 0;
  pointer-events: none;
  transition:
    opacity 0.16s var(--ease),
    transform 0.16s var(--ease);
}
.agent-sort-direction:hover::after,
.agent-sort-direction:focus-visible::after,
.manifest-agents .agent-favorite-btn:hover::after,
.manifest-agents .agent-favorite-btn:focus-visible::after,
.agent-controls-toggle:hover::after,
.agent-controls-toggle:focus-visible::after,
.agent-select-control:hover::after,
.agent-select-control:focus-within::after {
  opacity: 1;
}
.agent-result,
.agent-sync-state {
  color: var(--ink-60);
}
.agent-sync-state.is-error {
  color: var(--theme-danger-text, var(--rouge));
}
.state.slim {
  border-radius: 14px;
}

.sr-only {
  border: 0;
}
.acquired-query {
  border: 1px solid var(--line);
  border-radius: 16px;
  background: var(--surface);
}
.query-eyebrow,
.ledger-head > div > span {
  color: var(--theme-accent-text, var(--accent-strong));
}
.acquired-query h2 {
  color: var(--ink);
}
.quick-range {
  border-top: 1px dashed var(--line);
}
.quick-range button {
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--paper);
  color: var(--ink-60);
  cursor: pointer;
  transition:
    background-color 0.2s var(--ease),
    border-color 0.2s var(--ease),
    color 0.2s var(--ease);
}
.quick-range button.on {
  border-color: var(--yellow-deep);
  background: var(--yellow);
  color: var(--ink);
}
.quick-range button:hover:not(:disabled):not(.on) {
  border-color: var(--ink);
  color: var(--ink);
}
.quick-range button:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.range .lb {
  color: var(--ink-60);
}
.range-dash {
  color: var(--ink-35);
}
.range input {
  color: var(--ink);
}
.range input:focus {
  border-color: var(--theme-focus, var(--accent));
}
.range-caption {
  color: var(--ink-60);
}
.range-caption svg {
  color: var(--theme-accent-text, var(--accent-strong));
}
.range-caption-lines > span:last-child {
  color: var(--theme-accent-text, var(--accent-strong));
}
.query-dirty {
  border: 1px solid var(--accent);
  border-radius: 999px;
  color: var(--theme-accent-text, var(--accent-strong));
}
.spin {
  animation: acquired-spin 0.8s linear infinite;
}
@keyframes acquired-spin {
  to {
    transform: rotate(360deg);
  }
}
.btn {
  border-radius: 12px;
  cursor: pointer;
  transition:
    color 0.35s var(--ease),
    background-color 0.35s var(--ease),
    border-color 0.35s var(--ease),
    transform 0.35s var(--ease);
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

.state {
  background: var(--surface);
  border: 1.5px dashed var(--line);
  border-radius: 20px;
  color: var(--ink-35);
}
.state.err {
  color: var(--ink-60);
}
.inventory-inline-state {
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
  color: var(--ink-60);
}
.inventory-inline-state.is-error {
  border-color: var(--rouge);
  color: var(--theme-danger-text, var(--rouge));
}
.inventory-inline-state .link,
.state .link {
  background: none;
  border: none;
  color: var(--theme-accent-text, var(--accent-strong));
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 3px;
}
.acquired-loading {
  color: var(--ink-60);
}
.acquired-loading small {
  color: var(--ink-35);
}
.loading-seal {
  border: 1.5px solid var(--brand-blue);
  border-radius: 8px;
  color: var(--theme-info-text, var(--brand-blue));
}
.acquired-empty strong {
  color: var(--ink);
}
.acquired-empty span {
  color: var(--ink-60);
}

.acquired-notices {
  border: 1px dashed var(--accent);
  border-radius: 10px;
  background: var(--cream);
  color: var(--ink-60);
}
.acquired-views {
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
}
.acquired-views button {
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--ink-60);
  cursor: pointer;
  transition:
    background-color 0.2s var(--ease),
    color 0.2s var(--ease);
}
.acquired-views button.on {
  background: var(--tea);
  color: var(--on-strong);
}
.acquired-views button:hover:not(.on) {
  background: var(--paper);
  color: var(--ink);
}
.acquired-filters > label > span:not(.sr-only) {
  color: var(--ink-60);
}
.acquired-filters select,
.acquired-filters input {
  color: var(--ink);
}
.acquired-filters select {
  cursor: pointer;
}
.acquired-filters select:focus,
.acquired-filters input:focus {
  border-color: var(--theme-focus, var(--accent));
}
.acquired-search > svg {
  color: var(--ink-35);
  pointer-events: none;
}
.acquired-rarity-filter {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink-60);
  cursor: pointer;
  transition:
    background-color 0.2s var(--ease),
    border-color 0.2s var(--ease),
    color 0.2s var(--ease);
}
.acquired-rarity-filter:hover {
  border-color: var(--accent);
  color: var(--ink);
}
.acquired-rarity-filter.on {
  border-color: var(--accent);
  background: var(--yellow);
  color: var(--ink);
}
.acquired-rarity-filter:focus-within {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.acquired-rarity-filter input {
  cursor: pointer;
}
.acquired-overview .slot-ic:not(.is-agent) {
  border-radius: 11px;
}
.acquired-overview .slot-ic.is-agent {
  border: 0;
  background: transparent;
  box-shadow: none;
}
.acquired-overview .slot:hover .slot-ic.is-agent {
  border-color: transparent;
  background: transparent;
  box-shadow: none;
}
.acquired-overview .slot.is-priority .slot-ic,
.acquired-overview .slot.is-priority:hover .slot-ic {
  box-shadow: none;
}
.acquired-overview .slot.is-priority .slot-name {
  color: var(--ink);
  text-decoration: underline;
  text-decoration-color: var(--accent);
  text-decoration-thickness: 2px;
  text-underline-offset: 3px;
  background: none;
}
.acquired-overview .slot.is-priority .slot-meta {
  color: var(--ink-60);
}
.acquired-overview .slot-count {
  border-width: 1px;
  box-shadow: 0 2px 5px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.2);
}
.acquired-slot-grid .slot-action {
  border: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
}
.acquired-slot-grid .slot-action:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: 5px;
  border-radius: 8px;
}
.slot-meta {
  color: var(--ink-35);
}

.acquired-ledger {
  border: 1px solid var(--line);
  border-radius: 16px;
  background: var(--surface);
}
.ledger-head {
  border-bottom: 1px dashed var(--line);
}
.ledger-head h3 {
  color: var(--ink);
}
.ledger-head > small {
  color: var(--ink-60);
}
.source-list li + li,
.timeline-list li + li,
.detail-list li + li {
  border-top: 1px solid var(--line);
}
.source-list button {
  border: 0;
  background: transparent;
  color: var(--ink);
  cursor: pointer;
}
.source-list button:hover {
  background: var(--cream);
}
.source-rank {
  color: var(--ink-35);
}
.source-main i {
  border-radius: 999px;
  background: var(--paper);
}
.source-main i::after {
  border-radius: inherit;
  background: var(--accent);
  content: "";
}
.source-stat {
  color: var(--ink-60);
}
.source-stat b {
  color: var(--ink);
}
.source-top {
  color: var(--ink-60);
}
.source-list svg {
  color: var(--theme-accent-text, var(--accent-strong));
}
.timeline-list button {
  border: 0;
  background: transparent;
  color: var(--ink);
  cursor: pointer;
}
.timeline-list button:hover {
  background: var(--cream);
}
.timeline-list button:focus-visible {
  outline: 2px solid var(--theme-focus, var(--accent));
  outline-offset: -2px;
}
.timeline-list time b {
  color: var(--ink);
}
.timeline-list time span {
  color: var(--ink-35);
}
.daily-rewards > span {
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--paper);
}
.daily-rewards > span.is-priority {
  border-color: var(--theme-line, rgba(215, 137, 53, 0.55));
  background: var(--yellow);
  color: var(--ink);
}
.daily-rewards em {
  color: var(--theme-accent-text, var(--accent-strong));
}
.timeline-list svg {
  color: var(--theme-accent-text, var(--accent-strong));
}
.details-caption {
  color: var(--ink-60);
}
.detail-list time b {
  color: var(--ink);
}
.detail-list time span {
  color: var(--ink-35);
}
.detail-source {
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--ink-60);
}
.detail-stamina {
  color: var(--ink-60);
}
.detail-stamina b {
  color: var(--theme-accent-text, var(--accent-strong));
}
.detail-entries span {
  border-radius: 7px;
  background: var(--paper);
  color: var(--ink);
}
.detail-entries span.is-priority {
  border: 1px solid var(--theme-line, rgba(215, 137, 53, 0.55));
  background: var(--yellow);
}
.detail-entries em {
  color: var(--theme-accent-text, var(--accent-strong));
}

/* ---- 背包格（游戏背包样式）---- */
.backpack {
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 24px;
}
.bp-head {
  border-bottom: 1.5px dashed var(--line);
}
.bp-tip {
  color: var(--ink-60);
}
.bp-tip code {
  background: var(--paper);
  border: 1px solid var(--line);
  border-radius: 6px;
  color: var(--ink-60);
}
.bp-num {
  color: var(--theme-accent-text, var(--accent-strong));
}
.item-section + .item-section {
  border-top: 1.5px dashed var(--line);
}
.section-head h2 {
  color: var(--ink);
}
.section-head span {
  color: var(--ink-35);
}
.item-subsection + .item-subsection {
  border-top: 1.5px dashed var(--line);
}
.subsection-head::before {
  content: "";
  border-radius: 2px;
  background: var(--accent);
}
.subsection-head h3 {
  color: var(--ink);
}
.subsection-head span {
  color: var(--ink-35);
}
.resource-equivalent {
  border: 1px solid var(--line);
  border-left: 3px solid var(--resource-color, var(--tea));
  border-radius: 5px;
  background: var(--cream);
}
.resource-equivalent span {
  color: var(--ink-60);
}
.resource-equivalent strong {
  color: var(--ink);
}
.resource-equivalent b {
  color: var(--resource-color, var(--theme-strong-text, var(--tea)));
}
.subsection-edit {
  border: 0;
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
  cursor: pointer;
  transition: color 0.18s var(--ease);
}
.subsection-head .subsection-edit-label {
  color: currentColor;
}
.subsection-edit svg {
  transition: transform 0.18s var(--ease);
}
.subsection-edit:hover:not(:disabled) {
  color: var(--theme-strong-text, var(--tea));
}
.subsection-edit:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.subsection-edit::after {
  content: attr(data-tooltip);
  border-radius: 6px;
  background: var(--tea);
  color: var(--on-strong);
  opacity: 0;
  pointer-events: none;
  transition:
    opacity 0.16s var(--ease),
    transform 0.16s var(--ease);
}
.subsection-edit:hover::after,
.subsection-edit:focus-visible::after {
  opacity: 1;
}
.cultivation-group {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--cream);
}
.cultivation-group-head h4 {
  color: var(--ink);
}
.cultivation-group-head span {
  color: var(--ink-35);
}
.stock-edit-error {
  border: 1px solid var(--theme-danger-line, rgba(166, 81, 74, 0.35));
  border-radius: 8px;
  background: var(--theme-danger-wash, rgba(166, 81, 74, 0.06));
  color: var(--theme-danger-text, var(--rouge));
}
.is-agent-editor .stock-edit-slot {
  border-bottom: 1px solid var(--line);
}
.is-agent-editor .stock-edit-slot .slot-ic {
  border-radius: 10px;
}
.is-agent-editor .stock-edit-slot .slot-ic.is-agent {
  border: 0;
  border-radius: 0;
  background: transparent;
  box-shadow: none;
}
.is-agent-editor .stock-edit-slot:hover .slot-ic.is-agent {
  border-color: transparent;
  background: transparent;
  box-shadow: none;
}
.stock-stepper {
  border: 1.5px solid var(--accent);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: 0 3px 8px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.14);
}
.stock-stepper:focus-within {
  border-color: var(--theme-focus, var(--tea));
  box-shadow: 0 0 0 2px var(--yellow);
}
.stock-stepper.invalid {
  border-color: var(--rouge);
}
.stock-stepper button {
  border: 0;
  border-radius: 0;
  background: var(--paper);
  color: var(--ink);
  cursor: pointer;
}
.stock-stepper button:first-child {
  border-right: 1px solid var(--line);
}
.stock-stepper button:last-child {
  border-left: 1px solid var(--line);
}
.stock-stepper button:hover:not(:disabled) {
  background: var(--yellow);
}
.stock-stepper button:disabled {
  color: var(--ink-35);
  cursor: not-allowed;
  opacity: 0.55;
}
.stock-count-input {
  border: 0;
  border-radius: 0;
  background: var(--surface);
  color: var(--ink);
  outline: none;
}
.stock-stepper.invalid .stock-count-input {
  color: var(--theme-danger-text, var(--rouge));
}
.slot {
  transition: transform 0.22s var(--ease);
}
.slot-ic {
  border-radius: 17px;
  transition:
    border-color 0.22s,
    box-shadow 0.22s var(--ease),
    filter 0.22s;
}
.slot-ic.is-agent {
  border: 1.5px solid var(--theme-line, rgba(215, 137, 53, 0.38));
  background: var(--cream);
  box-shadow:
    inset 0 2px 0 rgba(var(--theme-shadow-rgb, 255, 255, 255), 0.7),
    inset 0 -10px 18px -10px rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.22);
}
.slot:hover .slot-ic:not(.is-agent) {
  filter: brightness(1.035);
}
.slot:hover .slot-ic.is-agent {
  border-color: var(--accent);
  box-shadow:
    inset 0 2px 0 rgba(var(--theme-shadow-rgb, 255, 255, 255), 0.7),
    0 14px 26px -14px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.4);
}
.slot-ph {
  opacity: 0;
  border-radius: inherit;
  background: linear-gradient(
    168deg,
    var(--surface) 0%,
    var(--cream) 62%,
    var(--paper) 100%
  );
  pointer-events: none;
}
.slot-ic.has-icon-error .slot-ph {
  opacity: 1;
}
.slot-ph .ph-seal {
  border: 1.5px solid var(--brand-blue);
  border-radius: 6px;
  color: var(--theme-info-text, var(--brand-blue));
  opacity: 0.8;
}
.slot-ph .ph-mono {
  color: var(--ink-35);
  user-select: none;
}
.slot-img {
  border-radius: inherit;
  transition:
    filter 0.22s,
    opacity 0.22s;
}
.slot-count {
  border: 1px solid var(--theme-line, rgba(255, 248, 236, 0.82));
  border-radius: 999px;
  background: rgba(90, 70, 51, 0.94);
  color: var(--on-strong);
  box-shadow: 0 3px 8px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.24);
}
.slot-count.gained {
  background: var(--accent);
  color: var(--on-strong);
}
.slot-name {
  color: var(--ink);
  transition: color 0.3s;
}
.slot:hover .slot-name {
  color: var(--theme-accent-text, var(--accent-strong));
}

/* ---- 清单格状态：未持有（数量 0）仅淡化图片，数量角标保持可读 ---- */
.slot.is-missing .slot-img {
  filter: grayscale(0.28) saturate(0.5);
  opacity: 0.68;
}
.slot.is-missing:hover .slot-ic:not(.is-agent) .slot-img {
  filter: grayscale(0.16) saturate(0.68);
  opacity: 0.8;
}
.slot.is-missing .slot-ic.is-agent {
  border-style: dashed;
}
.slot.is-missing .slot-ic.is-agent .slot-img {
  filter: grayscale(0.28) saturate(0.5);
  opacity: 0.55;
}
.slot.is-missing:hover .slot-ic.is-agent .slot-img {
  filter: grayscale(0.16) saturate(0.68);
  opacity: 0.8;
}
.slot.is-missing .slot-name {
  color: var(--ink-60);
}
.slot.is-missing:hover .slot-name {
  color: var(--theme-accent-text, var(--accent-strong));
}
.slot-count.zero {
  background: var(--theme-surface, rgba(255, 253, 246, 0.86));
  border: 1.5px dashed var(--line);
  color: var(--ink-60);
  box-shadow: none;
}
.slot-tag {
  color: var(--ink-60);
  background: var(--paper);
  border: 1px solid var(--line);
  border-radius: 999px;
}
.slot-tag.star.s5 {
  background: var(--yellow);
  border-color: transparent;
  color: var(--ink);
}
.slot-tag.star.s4 {
  background: transparent;
  border: 1.5px solid var(--theme-info-line, rgba(91, 106, 140, 0.45));
  color: var(--theme-info-text, var(--slate-deep));
}
.slot-tag.star.s3 {
  background: transparent;
  border: 1.5px solid var(--line);
  color: var(--ink-60);
}
.is-agent-editor .stock-edit-slot .slot-tag {
  border: 0;
  border-radius: 0;
  background: transparent;
  color: var(--ink-60);
}
.is-agent-editor .stock-edit-slot .slot-tag.star.s5 {
  background: transparent;
  color: var(--theme-accent-text, var(--accent-strong));
}
.is-agent-editor .stock-edit-slot .slot-tag.star.s4,
.is-agent-editor .stock-edit-slot .slot-tag.star.s3 {
  border: 0;
  color: var(--ink-60);
}
.is-agent-editor .stock-edit-slot .stock-stepper {
  border: 1px solid var(--line);
  box-shadow: 0 2px 6px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.08);
}
.is-agent-editor .stock-edit-slot .stock-stepper:focus-within {
  border-color: var(--theme-focus, var(--accent));
  box-shadow: 0 0 0 2px rgba(var(--theme-shadow-rgb, 239, 210, 142), 0.7);
}

/* ---- 密探目录：与背包道具同构的心纸盘点格 ---- */
.backpack.manifest-agents {
  border-radius: 16px;
}
.agent-favorite-help {
  color: var(--ink-60);
}
.manifest-agents .agent-group + .agent-group {
  border-top: 1px dashed var(--line);
}
.manifest-agents .agent-group-head::before {
  border-radius: 2px;
  background: var(--accent);
  content: "";
}
.manifest-agents .agent-group-head h2 {
  color: var(--ink);
}
.manifest-agents .agent-group-head span {
  color: var(--ink-35);
}
.manifest-agents .agent-favorite-divider {
  border-top: 1px dashed var(--line);
}
.manifest-agents .agent-card .slot-ic {
  border-radius: 0;
}
.manifest-agents .agent-card .slot-ic.is-agent {
  border: 0;
  background: transparent;
  box-shadow: none;
}
.manifest-agents .agent-card:hover .slot-ic.is-agent {
  border-color: transparent;
  box-shadow: none;
}
.manifest-agents .agent-card .slot-name {
  color: var(--ink);
}
.manifest-agents .agent-card.is-favorite .slot-name {
  color: var(--theme-strong-text, var(--tea));
}
.manifest-agents .agent-card .slot-count {
  border-radius: 999px;
  border-width: 1px;
  box-shadow: 0 2px 5px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.2);
}
.manifest-agents .agent-favorite-btn {
  border: 0;
  background: transparent;
  color: var(--ink-35);
  cursor: pointer;
}
.manifest-agents .agent-favorite-btn::before {
  border: 1px solid var(--line);
  border-radius: 50%;
  background: var(--surface);
  box-shadow: 0 2px 6px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16);
  content: "";
  opacity: 0.94;
  transition:
    background-color 0.18s var(--ease),
    border-color 0.18s var(--ease),
    box-shadow 0.18s var(--ease),
    transform 0.18s var(--ease);
}
.manifest-agents .agent-favorite-btn.on {
  color: var(--theme-accent-text, #ff9320);
}
.manifest-agents .agent-favorite-btn.on::before {
  border-color: var(--line);
  background: var(--surface);
  box-shadow: 0 2px 6px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16);
}
.manifest-agents .agent-favorite-btn:hover:not(:disabled)::before {
  border-color: var(--accent);
}
.manifest-agents .agent-favorite-btn.on:hover:not(:disabled)::before {
  border-color: var(--line);
  background: var(--surface);
  box-shadow: 0 2px 6px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16);
}
.manifest-agents .agent-favorite-btn:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.manifest-agents .agent-favorite-btn:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}
.manifest-agents .agent-favorite-btn.busy svg {
  opacity: 0.42;
}

/* ---- 背包道具追踪目录：盘点簿式紧凑清单 ---- */
.backpack.manifest-items {
  border-radius: 16px;
}
.manifest-items .slot-ic:not(.is-agent) {
  border-radius: 11px;
}
.manifest-items .slot-count {
  border-width: 1px;
  box-shadow: 0 2px 5px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.2);
}
.manifest-items .slot-count.zero {
  border-width: 1px;
}
.manifest-items .slot-ph .ph-seal {
  border-radius: 4px;
}
.manifest-items .cultivation-group {
  border-radius: 7px;
}

@media (max-width: 900px) {
  .acquired-overview {
    border-radius: 14px;
  }
}

/* ---- 导入记录 ---- */

.stock-baseline-confirmation {
  color: var(--ink);
}

@media (min-width: 1200px) {
  .manifest-toolbar {
    background: var(--theme-surface, rgba(255, 253, 246, 0.96));
    backdrop-filter: blur(12px);
    box-shadow: 0 12px 30px -26px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.62);
  }
}

@media (max-width: 640px) {
  .manifest-scope {
    border-left: 0;
    border-right: 0;
    border-top: 1px dashed var(--line);
    border-bottom: 1px dashed var(--line);
  }
  .manifest-scope.is-editing {
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--surface);
    box-shadow: 0 10px 24px -18px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.45);
  }
  .manifest-scope > button {
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .manifest-scope .manifest-edit-actions button {
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .manifest-type-switch {
    border: 1px solid var(--line);
    border-radius: 16px;
    background: var(--theme-surface, rgba(255, 253, 246, 0.96));
    backdrop-filter: blur(12px);
    box-shadow: 0 10px 24px -18px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.5);
    transition:
      top 0.18s cubic-bezier(0.25, 1, 0.5, 1),
      box-shadow 0.18s cubic-bezier(0.25, 1, 0.5, 1);
  }
  .manifest-type-switch > button {
    border-radius: 12px;
  }
  .backpack {
    border-radius: 20px;
  }
  .backpack.manifest-items {
    border-radius: 14px;
  }
  .acquired-overview {
    border-radius: 14px;
  }
  .acquired-query {
    border-radius: 12px;
  }
  .manifest-bar {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 16px;
  }
  .stock-stepper button:first-child {
    border-right: 1px solid var(--line);
  }
  .stock-stepper button:last-child {
    border-left: 0;
  }
  .stock-stepper .stock-count-input {
    border-bottom: 1px solid var(--line);
  }
  .agent-controls.is-editing.is-collapsed {
    border: 0;
    background: transparent;
    box-shadow: none;
  }
  .backpack.manifest-agents {
    border-radius: 14px;
  }
  .is-agent-editor .stock-stepper button:first-child {
    border-right: 1px solid var(--line);
  }
  .is-agent-editor .stock-stepper button:last-child {
    border-left: 1px solid var(--line);
  }
  .is-agent-editor .stock-stepper .stock-count-input {
    border-bottom: 0;
  }
  .acquired-filters {
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--surface);
  }
  .acquired-filters select,
  .acquired-filters input {
    border-radius: 8px;
  }
  .acquired-ledger {
    border-radius: 12px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .subsection-edit,
  .subsection-edit svg,
  .subsection-edit::after {
    transition: none;
  }
  .spin {
    animation: none;
  }
}
.report-book-fallback { border: 1px solid var(--line); border-radius: 8px; background: var(--surface) }
.report-book-fallback > div > span { color: var(--theme-accent-text, var(--accent-strong)) }
.report-book-fallback h2 { color: var(--ink) }
@media (min-width: 761px) and (max-width: 767px) {
  .report-book-switch.acquired-type-switch { width: fit-content; max-width: 100%; flex: 0 0 auto; flex-wrap: nowrap; gap: 2px; margin-left: auto; padding: 3px }
  .report-book-switch.acquired-type-switch > button { padding: 6px 8px; font-size: 11px; line-height: 1.2 }
  .report-book-switch .report-book-label-full { display: none }
  .report-book-switch .report-book-label-compact { display: inline }
}
.heart-book-switch.acquired-type-switch { gap: 4px }
.heart-book-switch.acquired-type-switch > button { font-family: var(--font-b) }
@media (max-width: 767px) {
  .heart-book-switch.acquired-type-switch { gap: 2px }
}
.inventory-freshness { border-bottom: 1px solid var(--line); }
.inventory-freshness-copy { color: var(--theme-strong-text, var(--tea)); }
.freshness-label { color: var(--ink-60); }
.inventory-entry,
.reward-entry { border-radius: 8px; }
.inventory-actions > .reward-entry { background: var(--tea); color: var(--on-strong); }
.manifest-toolbar { border: 0; border-radius: 0; background: transparent; box-shadow: none; backdrop-filter: none; }
.manifest-toolbar .manifest-type-switch { border: 0; border-radius: 0; background: transparent; box-shadow: none; backdrop-filter: none; }
.manifest-type-switch > button { border-radius: 8px; }
.manifest-type-switch > button.on { background: color-mix(in srgb, var(--yellow) 40%, var(--cream)); color: var(--theme-strong-text, var(--tea)); }
.manifest-toolbar .manifest-bar { border: 0; border-radius: 0; background: transparent; }
.manifest-bar-summary .mf-num { color: var(--ink-60); }
.manifest-item-tools .mf-search { background: var(--surface); }
.manifest-item-tools .mf-filter { background: transparent; }
.manifest-item-tools .mf-filter button.on { background: color-mix(in srgb, var(--yellow) 40%, var(--cream)); color: var(--theme-strong-text, var(--tea)); box-shadow: none; }
</style>
<style scoped src="./inventoryWorkspaceDesktop.css"></style>
<style scoped src="./inventoryWorkspaceMobile.css"></style>
<style scoped>
.data-account-context-bar.is-loading :deep(.selector-arrow) { visibility: hidden; }
#inventory-panel-manifest { scroll-margin-block-start: 16px; }
.stock-edit-order {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  margin-bottom: 10px;
  color: var(--ink-60);
  font: 600 12px/1.5 var(--font-b);
}
.stock-edit-order .type-switch {
  width: auto;
  min-width: 0;
  gap: 2px;
  padding: 2px;
  border-radius: 8px;
}
.stock-edit-order .type-switch > button {
  min-height: 28px;
  padding: 4px 10px;
  border-radius: 6px;
}
@media (max-width: 1199px) {
  #inventory-panel-manifest { scroll-margin-block-start: max(16px, var(--mobile-shell-follow-top, 16px)); }
  .stock-edit-order { margin-bottom: 8px; }
  .stock-edit-order .type-switch {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .stock-edit-order .type-switch > button { min-height: var(--control-h-sm); }
}
@media (hover: none), (pointer: coarse) {
  .stock-editor:not(.is-agent-editor) .stock-stepper,
  .is-agent-editor .stock-edit-slot .stock-stepper {
    height: auto;
    grid-template-columns: 44px minmax(0, 1fr) 44px;
    grid-template-rows: minmax(44px, auto);
  }
}
@media (min-width: 1200px) and (hover: none), (min-width: 1200px) and (pointer: coarse) {
  .is-agent-editor .stock-edit-slot {
    grid-template-columns: 52px minmax(0, 1fr);
    grid-template-areas: "media name" "media meta" "stepper stepper";
    grid-template-rows: auto auto minmax(44px, auto);
  }
  .is-agent-editor .stock-edit-slot .stock-stepper { width: min(100%, 132px); }
}
</style>
