<template>
  <div class="reward-workspace" :class="{ 'compact-daily': compactDaily, 'home-daily': homeDaily }">
    <form v-if="compactDaily" class="daily-quick" :class="{ 'is-all-recorded': allDailyRecorded, 'is-recorded-expanded': recordedExpanded, 'has-daily-selection': manual.presets.length && !result }" aria-label="今日奖励" @submit.prevent="submitDaily">
      <div class="daily-quick-heading">
        <strong>今日奖励</strong><time v-if="!homeDaily || dailyDate !== serverToday()" :datetime="dailyDate" title="北京时间 05:00 换日">{{ Number(dailyDate.slice(5, 7)) }}月{{ Number(dailyDate.slice(8, 10)) }}日</time>
        <span v-if="homeDaily && recordedCount > 0 && dailySettled && !dailyStatusError" class="daily-recorded-status">
          <Check v-if="allDailyRecorded" :size="14" aria-hidden="true" />
          {{ allDailyRecorded ? `${recordedCount}/${recordableDaily.length} 已记录` : `已记录 ${recordedCount} 项` }}
        </span>
        <button v-if="!homeDaily && recordedCount > 0 && dailySettled && !dailyStatusError" type="button" class="daily-recorded-toggle text-button" :aria-expanded="recordedExpanded" @click="recordedExpanded = !recordedExpanded">
          <Check v-if="allDailyRecorded" :size="14" aria-hidden="true" />
          {{ allDailyRecorded ? `${recordedCount}/${recordableDaily.length} 已记录` : `已记录 ${recordedCount} 项` }}
          <ChevronDown :size="14" :class="{ rotated: recordedExpanded }" aria-hidden="true" />
        </button>
      </div>
      <fieldset :class="{ 'daily-pending': !dailySettled }" :disabled="disabled || locked || dailyLoading || !!dailyStatusError || catalogLoading">
        <legend class="sr-only">选择实际领取的奖励</legend>
        <div v-for="preset in dailyPresets" :key="preset.id" class="daily-quick-option" :class="{ recorded: dailyRecorded.has(preset.id) }">
          <label>
            <input type="checkbox" :checked="manual.presets.some(entry => entry.id === preset.id) || !homeDaily && dailyRecorded.has(preset.id)" :disabled="preset.count === 0 && !manual.presets.some(entry => entry.id === preset.id) || dailyRecorded.has(preset.id) && !manual.presets.some(entry => entry.id === preset.id) || preset.id === 'monthly-card' && !monthlyReady && !mailboxMonthlyCoins || preset.id === 'daily-zhuyu' && !dailyZhuyuReady && !unconfirmedZhuyu" @change="toggleQuickPreset(preset)" />
            <img :src="iconSrc({ id: preset.itemId, entity_type: 'item' })" @load="showItemIcon" @error="hideFailedItemIcon" alt="" width="28" height="28" />
            <span v-if="isPhone && !homeDaily" class="daily-checkmark" aria-hidden="true"><Check :size="10" :stroke-width="3" /></span>
            <span class="daily-option-text"><b>{{ preset.channel }}</b><small v-if="isPhone && !homeDaily && preset.id === 'monthly-card' && mailboxMonthlyCoins && !dailyRecorded.has(preset.id) && manual.presets.some(entry => entry.id === preset.id)" class="daily-mailbox-deduction">扣当天邮件</small><small v-else>{{ dailyRecorded.has(preset.id) ? '已记录' : preset.count ? `+${preset.count} ${preset.itemName}` : '未启用' }}</small></span>
          </label>
          <template v-if="preset.id === 'monthly-card' && mailboxMonthlyCoins">
            <router-link v-if="homeDaily" class="quick-edit" to="/inventory" aria-label="到库存调整月卡奖励数量"><Pencil :size="14" aria-hidden="true" /></router-link>
            <button v-else type="button" class="quick-edit" :disabled="disabled || locked" aria-label="调整月卡奖励数量" @click="emit('manage-mailbox')"><Pencil :size="14" aria-hidden="true" /></button>
          </template>
          <button v-else type="button" class="quick-edit" :disabled="preset.id === 'daily-zhuyu' && !dailyZhuyuReady || preset.id === 'monthly-card' && (monthlyQueued || !monthlyReady && !monthlyPreferenceNote)" :aria-label="`编辑${preset.channel}`" @click="openQuickEdit(preset)"><Pencil :size="14" aria-hidden="true" /></button>
        </div>
      </fieldset>
      <div class="daily-quick-actions">
        <button v-if="isPhone && !homeDaily && manual.presets.length && !result" type="button" class="daily-clear text-button" :disabled="disabled || locked" @click="clearDailySelection">清空</button>
        <button class="primary-button" type="submit" :disabled="disabled || locked || dailyLoading || !!dailyStatusError || catalogLoading || !manual.presets.length || !!result || unconfirmedZhuyu">{{ busy ? '记录中…' : (homeDaily || isPhone) && !result ? (manual.presets.length ? `记录所选（${manual.presets.length}）` : '勾选后记录') : '记录所选' }}</button>
        <router-link v-if="homeDaily" class="quick-inventory text-button" to="/inventory">前往库存<ArrowRight :size="13" aria-hidden="true" /></router-link>
        <button v-else type="button" class="quick-history text-button" :disabled="disabled || locked" @click="openQuickHistory">补记历史</button>
        <details v-if="!homeDaily" class="quick-rules shortcut-note">
          <summary>领取规则</summary>
          <div class="quick-rules-content">
            <p>每日茱萸可选择记录茱萸或已领取的白金币；点击编辑选择本次结果。仅勾选实际已领取的奖励，未领取的邮件暂勿入账。</p>
            <p>收支报告可按每个50白金币展示等价值；这不是兑换，不会额外增加白金币。确认后请查看回执。</p>
            <p>同一业务日重复确认同一来源不会重复入账；日界线为北京时间05:00。跨日更正请通过操作历史管理原记录，不要重复补记同一笔领取。</p>
          </div>
        </details>
      </div>
      <p v-if="mailboxMonthlyCoins" class="shortcut-note daily-mailbox-note">领取月卡后会扣除当天邮件。</p>
      <p v-if="monthlyPreferenceNote" class="quick-feedback" role="status">{{ monthlyPreferenceNote }} <button type="button" class="text-button" :disabled="locked" @click="loadMonthlyPreference">重试设置</button></p>
      <p v-if="dailyZhuyuSelectionNote" class="quick-feedback" role="status">{{ dailyZhuyuSelectionNote }}</p>
      <p v-if="dailyZhuyuPreferenceNote" class="quick-feedback" role="alert">{{ dailyZhuyuPreferenceNote }} <button type="button" class="text-button" :disabled="locked" @click="loadDailyZhuyuPreference">重试</button></p>
      <p v-if="dailyLoading || catalogLoading" class="sr-only skeleton-status" role="status">正在核对今日奖励…</p>
      <p v-if="dailyStatusError" class="quick-feedback" role="alert">{{ dailyStatusError }} <button type="button" class="text-button" :disabled="locked" @click="loadDailyStatus">重试</button></p>
      <p v-if="error && !quickPanel" class="quick-feedback" role="alert">{{ error }} <button type="button" class="text-button" :disabled="busy || disabled" @click="submitDaily()">{{ pendingDocument ? '原样重试' : '重试' }}</button></p>
      <p v-if="result && !quickPanel" class="quick-feedback daily-quick-result" :class="{ 'is-accepted': result.accepted && !result.history_only }" role="status">{{ result.history_only ? '已补记录，已计入库存的部分未重复增加。' : result.accepted ? '今日领取已记录。' : '已记录，未重复增加。' }}<button type="button" class="text-button" @click="startNext">继续选择</button></p>
    </form>
    <InventoryQuickDialog :open="!!quickPanel" :title="quickPanel === 'history' ? '补记历史奖励' : `编辑${quickEdit?.channel || '奖励'}`" :locked="locked" @close="closeQuickPanel">
      <form v-if="quickPanel === 'edit' && quickEdit" class="quick-reward-editor" @submit.prevent="saveQuickEdit">
        <fieldset class="panel-fields" :disabled="locked || disabled">
          <label v-if="quickEdit.id === 'monthly-card'">月卡档位<select v-model="quickEdit.tier" @change="quickEdit.count = monthlyCardTier(quickEdit.tier, game).coins"><option v-for="tier in monthlyTiers" :key="tier.id" :value="tier.id">{{ tier.label }}</option></select></label>
          <label v-if="quickEdit.id === 'daily-zhuyu'">本次记录<select v-model="quickEdit.itemId" @change="quickEdit.count = quickEdit.itemId === 'zhuyu' ? 1 : 50"><option value="zhuyu">茱萸</option><option value="baijinbi">已领取的白金币</option></select></label>
          <p v-if="quickEdit.id === 'daily-zhuyu'" class="panel-note">记账方式同步到当前游戏账号；数量仅本次生效。每个茱萸可获得 50 白金币，仅在游戏中已领取白金币时选择该项。</p>
          <label>本次数量{{ quickEdit.id === 'daily-zhuyu' ? `（${quickEdit.itemId === 'zhuyu' ? '茱萸' : '白金币'}）` : '' }}<input v-model="quickEdit.count" type="number" :min="quickEdit.id === 'monthly-card' && quickEdit.tier === 'none' ? 0 : 1" max="2147483647" step="1" inputmode="numeric" /></label>
          <p v-if="quickEdit.id === 'monthly-card'" class="panel-note">月卡档位会记住，并同步到养成规划。</p>
        </fieldset>
        <p v-if="quickEditError" role="alert">{{ quickEditError }}</p>
        <div class="panel-actions"><button type="button" class="outline-button" :disabled="locked" @click="closeQuickPanel">取消</button><button type="submit" class="primary-button" :disabled="locked || disabled || dailyLoading || !!dailyStatusError">{{ quickSaving ? '保存中…' : '保存设置' }}</button></div>
      </form>
      <form v-if="quickPanel === 'history'" class="quick-history-form" @submit.prevent="submitDaily">
        <fieldset class="panel-fields" :disabled="locked || disabled || !!result">
          <RewardDateTimePicker v-model:date="manual.date" v-model:clock="manual.clock" @update:date="clearPreview" @update:clock="clearPreview" />
          <div class="history-rewards"><label v-for="preset in dailyPresets" :key="preset.id"><input type="checkbox" :checked="manual.presets.some(entry => entry.id === preset.id)" :disabled="dailyLoading || dailyRecorded.has(preset.id) && !manual.presets.some(entry => entry.id === preset.id) || !preset.count && !manual.presets.some(entry => entry.id === preset.id) || preset.id === 'daily-zhuyu' && !dailyZhuyuReady && !unconfirmedZhuyu" @change="toggleQuickPreset(preset)" /><span>{{ preset.channel }} {{ dailyRecorded.has(preset.id) ? '· 已记录' : `+${preset.count}` }}</span></label></div>
          <label v-for="entry in manual.presets" :key="entry.id">{{ entry.channel }}数量<input v-model="entry.count" type="number" min="1" max="2147483647" step="1" inputmode="numeric" @input="clearPreview" /></label>
          <label>库存处理<select v-model="manual.whiteCoinPurpose" @change="clearPreview"><option value="annotation">已计入当前数量，只补记录</option><option value="income">尚未计入，按领取时间补入</option></select></label>
          <p class="panel-note">填写实际领取时间。如果这次领取已经包含在盘点数量中，选择“已计入当前数量，只补记录”；需要对应盘点覆盖实际领取时间。未包含的领取按新增收入记录。</p>
        </fieldset>
        <p v-if="error || dailyStatusError" role="alert">{{ error || dailyStatusError }}</p>
        <p v-if="dailyZhuyuPreferenceNote" role="alert">{{ dailyZhuyuPreferenceNote }} <button type="button" class="text-button" :disabled="locked" @click="loadDailyZhuyuPreference">重试</button></p>
        <button v-if="dailyStatusError" type="button" class="text-button" @click="loadDailyStatus">重试读取</button>
        <p v-if="result" role="status">历史奖励已保存，已计入库存的部分未重复增加。</p>
        <div class="panel-actions"><button type="button" class="outline-button" :disabled="locked" @click="closeQuickPanel">{{ result ? '完成' : '取消' }}</button><button v-if="!result" type="submit" class="primary-button" :disabled="busy || checkingBaseline || disabled || !pendingDocument && (dailyLoading || !!dailyStatusError || !manual.presets.length || unconfirmedZhuyu)">{{ busy ? '保存中…' : pendingDocument ? '原样重试' : '保存补记' }}</button></div>
      </form>
    </InventoryQuickDialog>
    <slot v-if="!compactDaily && $slots.actions" name="actions" />
    <div v-else-if="!compactDaily" class="workspace-actions" aria-label="新增奖励或导入库存记录">
      <span v-if="disabled" class="muted">登录并选择子账号后可补录记录</span>
      <button ref="manualButton" type="button" class="entry-button" :class="{ active: mode === 'manual' }" :disabled="disabled || locked" :aria-expanded="mode === 'manual'" aria-haspopup="dialog" aria-controls="reward-entry-panel" @click="open('manual')"><Plus :size="15" aria-hidden="true" />添加奖励流水</button>
      <button ref="reportButton" type="button" class="entry-button" :class="{ active: mode === 'report' }" :disabled="disabled || locked" :aria-expanded="mode === 'report'" aria-haspopup="dialog" aria-controls="reward-entry-panel" @click="open('report')"><Upload :size="15" aria-hidden="true" />导入本地报告</button>
    </div>

    <Teleport v-if="!compactDaily" to="body">
      <Transition name="reward-dialog">
        <div v-if="mode" class="reward-dialog-mask" :class="{ 'is-short-viewport': shortViewport, 'compact-manual': ledgerMode, 'slip-sheet': slipSheet, 'is-typing': typing }" :style="viewportStyle" role="presentation" v-on="backdropClose">
          <section
            id="reward-entry-panel"
            ref="dialogEl"
            @focusin="onFocusIn" @keydown.enter="finishTyping"
            class="reward-panel reward-dialog"
            :class="[`mode-${mode}`, { 'daily-mode': dailyMode, 'compact-entry': compact && !dailyMode }]"
            role="dialog"
            aria-modal="true"
            aria-labelledby="reward-entry-title"
            :aria-describedby="locked ? 'reward-dialog-lock-status' : undefined"
            :aria-busy="busy"
            tabindex="-1"
          >
            <header class="panel-heading">
              <span class="heading-emblem" aria-hidden="true"><BookOpen v-if="mode === 'manual'" :size="25" /><ScrollText v-else :size="25" /></span>
              <div class="heading-copy"><span class="eyebrow">广陵库房 · {{ mode === 'manual' ? '奖励入簿' : '报告补传' }}</span><h3 id="reward-entry-title" ref="heading" tabindex="-1">{{ dialogTitle }}</h3></div>
              <div v-if="ledgerMode" class="ledger-tabs" role="group" aria-label="记一笔操作">
                <button v-for="item in rewardOperations" :key="item.id" type="button" :aria-pressed="operation === item.id" :disabled="locked" @click="changeOperation(item.id)">{{ item.name }}</button>
              </div>
              <div class="dialog-header-meta">
                <AccountSwitcher v-if="ledgerMode && !snapshotBackfill && accounts.length > 1" ledger class="account-pill"
                  :accounts="accounts" :account-id="accountId" :game="game" :before-switch="beforeAccountSwitch" :disabled="locked || accountSwitchBusy" />
                <span v-else class="account-badge"><span class="account-dot" />{{ accountName }}</span>
                <span v-if="locked" id="reward-dialog-lock-status" ref="lockNotice" class="dialog-lock-note" role="status" tabindex="-1">{{ closeLockMessage }}</span>
              </div>
              <button type="button" class="icon-button close-button" :aria-disabled="locked ? 'true' : 'false'" :aria-label="locked ? closeLockMessage : '关闭奖励工作台'" :title="locked ? closeLockMessage : '关闭奖励工作台'" @click="requestClose"><X :size="18" aria-hidden="true" /></button>
            </header>

            <div ref="scrollBody" class="reward-dialog-scroll">
              <Teleport v-if="error && (!ledgerMode || operation === 'gain')" :to="ledgerError || 'body'" :disabled="!ledgerError">
                <div ref="errorBox" class="error-message" role="alert" tabindex="-1"><CircleAlert :size="17" aria-hidden="true" /><span>{{ error }}<a v-if="dispatchAnnotation && !pendingDocument && !savedInPlace" href="#dispatch-reward-purpose" @click.prevent="focusPurpose">核对记录用途</a><a v-if="trainingByRuns && ['group', 'level', 'runs'].includes(trainingCalculation.field)" :href="`#${trainingErrorTarget}`" @click.prevent="focusTrainingError">{{ mainStage ? '返回主线关卡字段' : '返回历练字段' }}</a></span></div>
              </Teleport>
              <template v-if="!ledgerMode || operation === 'gain'">
                <div v-if="catalogLoading" class="loading-state" role="status">正在准备奖励目录…</div>
                <button v-else-if="!entities.length || mode === 'manual' && manual.entityType === 'agent' && agentCatalogUnavailable" type="button" class="outline-button retry-catalog" :disabled="busy" @click="loadCatalog">重新加载奖励目录</button>
              </template>

      <div v-if="resourceOpened" v-show="operation !== 'gain'" class="resource-entry-pane"><slot name="resource-entry" :operation="operation" /></div>
      <form v-if="mode === 'manual' && entities.length" v-show="operation === 'gain' || dailyMode" class="manual-form" :class="{ 'is-saved': slipSheet && !!result }" novalidate @submit.prevent="dailyMode ? submitDaily() : compact ? submitQuick() : previewManual()">
        <component :is="ledgerMode ? 'div' : 'fieldset'" :disabled="ledgerMode ? undefined : manualFieldsDisabled" :class="ledgerMode ? 'ledger-layout' : 'manual-columns legacy-manual'">
          <legend v-if="!ledgerMode" class="sr-only">填写奖励流水</legend>
          <div :class="ledgerMode ? 'ledger-input' : 'manual-contents'">
            <div v-if="ledgerMode" ref="ledgerError"></div>
            <component :is="ledgerMode ? 'fieldset' : 'div'" :class="!ledgerMode && 'manual-contents'" :disabled="ledgerMode ? manualFieldsDisabled : undefined">
              <legend v-if="ledgerMode" class="sr-only">填写奖励流水</legend>
              <RewardScreenshotEntry v-if="ledgerMode && !snapshotBackfill && !manual.presets.length" v-show="!result || savedInPlace" :class="{ 'is-beside': sourceCollapsed && manual.channel }" :brief="sourceCollapsed && !!manual.channel"
                :key="auth.sessionGeneration + '/' + accountId" :sharing="sharing" :send-failure="sendFailure" @sharing="setAllowed"
                ref="screenshotEntry" :disabled="manualFieldsDisabled || ledgerConfirmation || operation !== 'gain'"
                :manual-stamina-types="manualStaminaTypes"
                :entities="entities" :catalog-pending="catalogPending" :catalog-unavailable="agentCatalogUnavailable" :read-feiyun-location="readFeiyunLocation"
                @retry-catalog="loadCatalog" @apply="applyScreenshot" @pick-manual="focusPicker" />
          <div v-if="!compact || dailyMode" class="whitecoin-shortcuts">
            <p v-if="dailyMode" class="shortcut-note">游戏日 {{ dailyDate }} · 北京时间 05:00 切换。仅记录已经领取的奖励。</p>
            <p v-if="dailyLoading" role="status" class="shortcut-note">正在核对已记录项目…</p>
            <p v-if="dailyStatusError" role="alert" class="shortcut-note">{{ dailyStatusError }} <button type="button" class="text-button" @click="loadDailyStatus">重试</button></p>
            <div class="section-label">日常快捷录入<span>可同时选择多个来源；每个来源每个游戏日仅记一笔</span></div>
            <div class="shortcut-options" role="group" aria-label="日常来源">
              <button v-for="preset in dailyPresets" :key="preset.id" type="button" class="outline-button" :disabled="preset.count === 0 || ((dailyMode || preset.id === 'monthly-card') && (dailyLoading || !!dailyStatusError || dailyRecorded.has(preset.id)))" :aria-pressed="manual.presets.some(entry => entry.id === preset.id)" @click="selectDailyPreset(preset)">{{ preset.channel }} {{ preset.itemId === 'zhuyu' ? '+' + preset.count : preset.count }}<span v-if="dailyRecorded.has(preset.id)"> · 已记录</span></button>
              <p v-if="mailboxMonthlyCoins" class="shortcut-note">月卡领取将同时扣除当天邮件，每封 {{ mailboxMonthlyCoins }} 白金币；奖励设置请在邮件管理中调整。</p>
              <label v-else class="monthly-tier-field">月卡档位<select v-model="monthlyTier" aria-label="月卡奖励档位" @change="changeMonthlyTier"><option v-for="tier in monthlyTiers" :key="tier.id" :value="tier.id">{{ tier.label }}</option></select></label>
              <button v-if="manual.presets.length && !dailyMode" type="button" class="outline-button" @click="manual.presets = []; manual.whiteCoinPurpose = ''; clearPreview()">普通补录</button>
            </div>
            <details class="shortcut-note">
              <summary>记录领取1个茱萸，增加的是茱萸实物。</summary>
              <p>收支报告可按每个50白金币展示等价值；这不是兑换，不会额外增加白金币。确认前请核对奖励内容，确认后请查看回执。</p>
              <p>同一业务日重复确认同一来源不会重复入账；日界线为北京时间05:00。跨日更正请通过操作历史管理原记录，不要重复补记同一笔领取。</p>
            </details>
            <p class="shortcut-note">仅勾选已经领取的来源；邮箱待领取奖励请暂勿入账。月卡数量为可编辑预设，请按实际领取核对。{{ monthlyPreferenceNote }}</p>
            <label v-if="manual.presets.length" class="whitecoin-purpose">本次记录用途<select v-model="manual.whiteCoinPurpose" aria-label="日常记录用途" @change="clearPreview"><option value="">请选择记录用途</option><option value="income">增加库存（新增收入）</option><option value="annotation">已包含在库存中，仅补记录</option></select></label>
            <p v-if="manual.presets.length" class="shortcut-note">如果这次领取已经包含在盘点数量中，选择“已包含在库存中，仅补记录”并填写实际领取时间；需要对应盘点覆盖实际领取时间。未包含的领取按新增收入记录。</p>
          </div>
          <component :is="ledgerMode ? 'div' : 'details'" class="channel-section" :open="ledgerMode ? undefined : true">
            <h4 v-if="ledgerMode && (!sourceCollapsed || !manual.channel)" class="ledger-step"><span v-if="!slipSheet" aria-hidden="true">1</span>从哪里获得</h4>
            <div :class="sourceCollapsed && manual.channel ? 'source-field' : 'manual-contents'">
            <button v-if="sourceCollapsed && manual.channel" ref="sourceButton" type="button" class="source-row" :aria-expanded="sourceOpen" aria-controls="ledger-source-panel" @click="sourceOpen = !sourceOpen">
              <span>来源</span>
              <component :is="channelIcons[currentChannelIcon]" v-if="currentChannelIcon" :size="18" aria-hidden="true" />
              <b>{{ currentChannelLabel || '选择来源' }}</b>
              <ChevronDown :size="16" :class="{ rotated: sourceOpen }" aria-hidden="true" />
            </button>
            <div v-if="sourceCollapsed && sourceOpen" class="source-away" @click="sourceOpen = false" />
            <div v-if="ledgerMode" v-show="!sourceCollapsed || sourceOpen || !manual.channel" id="ledger-source-panel" class="channel-choices" role="radiogroup" aria-label="获取渠道">
              <label v-for="channel in visibleChannels" :key="channel.id">
                <input class="sr-only" type="radio" name="reward-channel" :value="channel.id" :checked="manual.channel === channel.id" @click="sourceOpen = false" @change="pickChannel(channel.id)" />
                <component :is="channelIcons[channel.icon]" :size="20" aria-hidden="true" />
                <b>{{ channel.label }}</b>
                <span v-if="manual.channel === channel.id" class="channel-check" aria-hidden="true"><Check :size="11" /></span>
              </label>
            </div>
            </div>
            <p v-if="snapshotBackfill && channelNotice" class="shortcut-note" role="status">{{ channelNotice }}</p>
            <div v-if="!compact && !dailyMode" class="section-label">获取渠道</div>
            <div v-if="!compact && !dailyMode" class="channel-options" role="group" aria-label="获取渠道">
              <button v-for="channel in REWARD_CHANNELS" :key="channel.id" type="button" class="channel-option" :class="{ selected: manual.channel === channel.id }" :aria-pressed="manual.channel === channel.id" @click="changeChannel(channel.id)">
                <component :is="channelIcons[channel.icon]" :size="20" aria-hidden="true" /><span><b>{{ channel.label }}</b><small>{{ channel.hint }}</small></span><span v-if="manual.channel === channel.id" class="channel-check"><Check :size="11" aria-hidden="true" /></span>
              </button>
            </div>
            <div v-if="!ledgerMode || manual.channel === '手动补录' || staminaFields.length" :class="ledgerMode ? 'ledger-channel-extra' : 'manual-contents'">
              <div class="reward-metadata" :class="{ 'combo-stamina': dispatchCombo }">
                <div v-if="!dailyMode && manual.channel === '手动补录' && !manual.presets.length" class="custom-channel-field">
                  <span><label :for="customChannelInputId">{{ slipSheet ? '来自哪里' : '自定义渠道名称' }}</label><small v-if="!slipSheet">选常见渠道或自行填写</small></span>
                  <div class="custom-channel-controls">
                    <select :value="customChannelPreset" aria-label="常见渠道" @change="changeCustomChannelPreset($event.target.value)">
                      <option v-for="preset in CUSTOM_REWARD_CHANNEL_PRESETS" :key="preset" :value="preset">{{ preset }}</option>
                      <option value="__custom__">其他（自定义）</option>
                    </select>
                    <input :id="customChannelInputId" ref="customChannelInput" v-model.trim="customChannelText" type="text" maxlength="64" :placeholder="customChannelPlaceholder" />
                  </div>
                </div>
                <RewardDateTimePicker v-if="!ledgerMode" v-model:date="manual.date" v-model:clock="manual.clock" :disabled="manualFieldsDisabled" @update:date="clearPreview" @update:clock="clearPreview" />
                <StaminaField v-for="{ name, channel } in staminaFields" :key="channel"
                  :compact="slipSheet" :model-value="manual.stamina[channel]" :name="dispatchCombo ? name : ''"
                  :feiyun-default="feiyunDefault(channel)" :disabled="manualFieldsDisabled"
                  @update:model-value="editStamina(channel, $event)" />
                <p v-if="!ledgerMode" class="baseline-note"><History :size="14" aria-hidden="true" /><span>{{ manualBeforeLatestSnapshot ? '这笔奖励早于最近一次已知盘点，已在盘点中计入的部分只补历史，不会再次增加库存。' : '按实际获得时间记录。已在后续盘点中计入的部分只补历史，不会再次增加库存；奖励记录不能代替完整盘点。' }}</span></p>
              </div>
              <div v-if="manual.channel === '派遣-寿春' && !manual.presets.length && !slipSheet" :class="ledgerMode ? 'ledger-dispatch-purpose' : 'manual-contents'">
                <label class="whitecoin-purpose">本次记录用途
                  <select id="dispatch-reward-purpose" v-model="manual.dispatchPurpose" aria-label="派遣记录用途" :aria-describedby="dispatchPurposeDescription" @change="clearPreview">
                    <option value="income">增加库存（新增收入）</option><option value="annotation">已包含在库存中，仅补记录</option>
                  </select>
                </label>
                <p v-if="showDispatchPurposeHelp" id="dispatch-purpose-help" class="shortcut-note">按实际领取时间填写全部碎片，体力可留空。只补记录需要每个碎片都有覆盖领取时间的盘点；缺少覆盖时请先核对并盘点。</p>
                <p v-if="dispatchAnnotation && error && !pendingDocument" id="dispatch-purpose-error" class="shortcut-note">{{ error }}</p>
              </div>
            </div>
          </component>
          <h4 v-if="ledgerMode && !snapshotBackfill && manual.channel" class="ledger-step reward-step">获得了什么</h4>
          <div v-if="trainingChannel" class="training-mode-section">
            <div class="shortcut-options" role="group" :aria-label="`${currentChannelLabel}填写方式`">
              <button type="button" class="outline-button" :aria-pressed="trainingByRuns" :disabled="!!trainingUnavailable" @click="changeTrainingMode('runs')">{{ trainingRunsLabel }}</button>
              <button type="button" class="outline-button" :aria-pressed="!trainingByRuns" @click="changeTrainingMode('materials')">按材料填写</button>
              <details v-if="slipSheet && trainingByRuns && !fixedRewardStages && !experienceTraining" class="training-level-settings">
                  <summary>常用关卡<ChevronDown :size="13" aria-hidden="true" /></summary>
                  <div class="training-settings-panel">
                  <p id="training-level-help" class="shortcut-note">关卡按顺序排列，勾选的关卡会标注「常用」。至少留一关。</p>
                  <div class="training-level-options" role="group" aria-label="常用关卡" aria-describedby="training-level-help">
                    <label v-for="level in TRAINING_REWARD_LEVELS" :key="level" :class="{ selected: commonTrainingLevels.includes(level) }"><input type="checkbox" :value="level" :checked="commonTrainingLevels.includes(level)" :disabled="commonTrainingLevels.length === 1 && commonTrainingLevels.includes(level)" @change="changeCommonTrainingLevel(level, $event.target.checked)" />第 {{ level }} 关</label>
                  </div>
                  </div>
                </details>
            </div>
            <p v-if="trainingUnavailable" class="shortcut-note">{{ trainingUnavailable }}</p>
            <div v-if="manual.training.replacePrompt" class="training-replace" role="group" aria-label="确认替换材料草稿">
              <p>切回{{ trainingRunsLabel }}将替换当前材料草稿，手工修改及额外奖励不会保留。</p>
              <button type="button" class="outline-button" @click="changeTrainingMode('runs', true)">替换并{{ trainingRunsLabel }}</button>
              <button type="button" class="outline-button" @click="manual.training.replacePrompt = false">保留按材料填写</button>
            </div>
          </div>
            <section v-if="trainingByRuns" class="reward-picker training-picker" :aria-label="`按完成次数计算${currentChannelLabel}奖励`">
              <div v-if="!slipSheet" class="training-toolbar"><h4>{{ currentChannelLabel }}奖励</h4>
                <details v-if="!fixedRewardStages && !experienceTraining" class="training-level-settings">
                  <summary>常用关卡<ChevronDown :size="13" aria-hidden="true" /></summary>
                  <div class="training-settings-panel">
                  <p id="training-level-help" class="shortcut-note">至少选择一关。三种修为历练共用此设置，按游戏账号和游戏保存在当前浏览器；取消常用不影响已填关卡。</p>
                  <div class="training-level-options" role="group" aria-label="常用关卡" aria-describedby="training-level-help">
                    <label v-for="level in TRAINING_REWARD_LEVELS" :key="level" :class="{ selected: commonTrainingLevels.includes(level) }"><input type="checkbox" :value="level" :checked="commonTrainingLevels.includes(level)" :disabled="commonTrainingLevels.length === 1 && commonTrainingLevels.includes(level)" @change="changeCommonTrainingLevel(level, $event.target.checked)" />第 {{ level }} 关</label>
                  </div>
                  <label class="training-show-all"><input v-model="showAllTrainingLevels" type="checkbox" />显示全部 1–12 关</label>
                  </div>
                </details>
              </div>
              <div class="training-selection" :aria-label="`${currentChannelLabel}录入区`">
                <div v-if="!mainStage" id="training-group" class="training-group-options" :class="{ 'official-affairs-groups': officialAffairs }" role="group" :aria-label="officialAffairs ? '公务类型' : '历练类型'" tabindex="-1" :aria-invalid="!!error && trainingInputError.field === 'group'" :aria-describedby="error && trainingInputError.field === 'group' ? 'training-error' : undefined">
                  <button v-for="group in trainingGroups" :key="group.id" type="button" class="outline-button" :aria-pressed="manual.training.draft.groupId === group.id" @click="changeTrainingGroup(group.id)">{{ group.name }}</button>
                </div>
                <p v-if="error && trainingInputError.field === 'group'" id="training-error" class="row-error" tabindex="-1">{{ trainingInputError.error }}</p>
                <div class="training-fields" :class="{ 'fixed-reward-fields': fixedRewardStages }">
                  <label for="training-level">{{ trainingLevelLabel }}<select id="training-level" v-model="manual.training.draft.level" :aria-invalid="!!error && trainingInputError.field === 'level'" :aria-describedby="error && trainingInputError.field === 'level' ? 'training-error' : undefined" @change="changeTrainingDraft"><option value="">请选择{{ trainingLevelLabel }}</option><option v-for="level in trainingLevelOptions(manual.training.draft.level)" :key="level" :value="level">{{ trainingOptionLabel(level) }}</option></select><span v-if="error && trainingInputError.field === 'level'" id="training-error" class="row-error" tabindex="-1">{{ trainingInputError.error }}</span></label>
                  <label for="training-runs">{{ trainingRunsFieldLabel }}<span class="training-stepper"><button type="button" class="outline-button" :aria-label="`减少${trainingRunsFieldLabel}`" :disabled="!canAdjustTrainingRuns(-1)" @click="adjustTrainingRuns(-1)">−</button><input id="training-runs" v-model="manual.training.draft.runs" type="text" inputmode="numeric" :enterkeyhint="slipSheet ? 'done' : undefined" @focus="slipSheet && $event.target.select()" :aria-invalid="!!error && trainingInputError.field === 'runs'" :aria-describedby="error && trainingInputError.field === 'runs' ? (mainStage ? 'training-error' : 'training-error training-note') : (mainStage ? undefined : 'training-note')" @input="changeTrainingDraft" /><button type="button" class="outline-button" :aria-label="`增加${trainingRunsFieldLabel}`" :disabled="!canAdjustTrainingRuns(1)" @click="adjustTrainingRuns(1)">+</button></span><span v-if="error && trainingInputError.field === 'runs'" id="training-error" class="row-error" tabindex="-1">{{ trainingInputError.error }}</span></label>
                </div>
                <p v-if="trainingInputError.field === 'catalog' || trainingInputError.field === 'game'" class="row-error">{{ trainingInputError.error }}</p>
                <div v-if="slipSheet || trainingDraftResult.entries.length" class="training-draft-rewards" aria-label="本条预计获得"><small v-if="!trainingDraftResult.entries.length">选好关卡，这里显示能拿到什么</small><span v-for="entry in trainingDraftResult.entries" :key="entry.id" class="training-reward-chip"><span class="reward-item-icon" aria-hidden="true"><img class="xinzhi-icon" @load="onXinzhiLoad" v-if="!failedImages.has(iconSrc(entry))" :src="iconSrc(entry)" :data-rarity="xinzhiRarity(entry.id, agentRarityById.get(entry.id))" alt="" width="24" height="24" @error="fallbackItemIcon($event) || fallbackXinzhiIcon($event) || failedImages.add(iconSrc(entry))" /><span v-else>{{ entry.name.slice(0, 1) }}</span></span><span>{{ entry.name }} <strong>+{{ entry.count }}</strong></span></span></div>
                <div class="training-entry-actions"><span v-if="slipSheet && trainingDraftIsExtra" class="training-counted"><Check :size="13" aria-hidden="true" />已算进本次</span><button v-if="manual.training.editingKey != null || manual.training.dirty" type="button" class="text-button" @click="cancelTrainingEdit">{{ manual.training.editingKey == null ? '清除本条' : '取消修改' }}</button><button type="button" class="outline-button add-training" :disabled="slipSheet ? !trainingDraftResult.entries.length : !trainingPending" @click="addTrainingSelection"><Plus v-if="manual.training.editingKey == null" :size="14" aria-hidden="true" />{{ manual.training.editingKey == null ? (slipSheet ? `再记一${officialAffairs ? '档' : '关'}` : '加入本次记录') : (slipSheet ? '改好了' : '保存修改') }}</button></div>
                <p v-if="!slipSheet" class="shortcut-note">{{ trainingPending ? `当前输入会参与预览，加入相同${officialAffairs ? '档位' : '关卡'}将合并次数。` : '已加入清单，修改后可继续添加。' }}</p>
              </div>
              <p v-if="manual.training.notice" :class="slipSheet ? 'sr-only' : 'shortcut-note'" role="status">{{ manual.training.notice }}</p>
              <div v-if="!slipSheet || trainingRecordCount" class="training-records" :aria-label="`本次${currentChannelLabel}记录`">
                <h4>{{ slipSheet ? '本次一共' : '已加入清单' }} <small>{{ trainingRecordCount }} 条</small></h4>
                <ul v-if="trainingRecordCount"><li v-for="selection in trainingRows" :key="selection.key"><span><b>{{ trainingSelectionLabel(selection) }}</b><small>{{ selection.runs }} 次{{ manual.training.editingKey === selection.key ? ' · 正在编辑' : '' }}</small></span><div><button type="button" class="text-button" :aria-label="'编辑' + trainingSelectionLabel(selection)" @click="editTrainingSelection(selection)">编辑</button><button type="button" class="text-button" :aria-label="'删除' + trainingSelectionLabel(selection)" @click="removeTrainingSelection(selection.key)">删除</button></div></li>
                  <li v-if="trainingDraftIsExtra" class="is-drafting"><span><b>{{ trainingSelectionLabel(manual.training.draft) }}</b><small>{{ manual.training.draft.runs }} 次 · 正在上面填</small></span><button type="button" class="text-button" :aria-label="'删除' + trainingSelectionLabel(manual.training.draft)" @click="cancelTrainingEdit">删除</button></li></ul>
              </div>
              <button v-if="trainingCalculation.field === 'catalog'" type="button" class="outline-button" @click="loadCatalog">重新加载奖励目录</button>
              <p v-if="trainingLevelNotice && !fixedRewardStages && !experienceTraining" class="shortcut-note" role="status">{{ trainingLevelNotice }}</p>
              <details v-if="!fixedRewardStages" class="training-help"><summary><span>仅计算必得材料</span><span>掉落说明<ChevronDown :size="12" aria-hidden="true" /></span></summary><p id="training-note" class="shortcut-note">修为历练第 1、2 关各一种材料，其余各两种；经验历练新手档仅兵书残卷，其余档位计算兵书残卷与兵书全卷。额外掉落请按实际结果补录。次数可以超过 6。多条记录共用上方发生时间，不同发生时间请分别录入；确认补录后才入账。</p></details>
            </section>
            <section v-else-if="!dailyMode && !snapshotBackfill" class="reward-picker" aria-label="选择奖励">
              <div v-if="!ledgerMode" class="picker-heading"><h4>{{ manual.entityType === 'agent' ? '选择密探心纸' : '选择奖励道具' }}</h4><span v-if="!compact">{{ manual.presets.length ? '日常来源在本次入账中调整；其他奖励请选择普通补录' : '点击图标增加，选中后从左下角减少' }}</span></div>
              <template v-for="group in pickerGroups" :key="group.channel">
              <h4 v-if="dispatchCombo" class="ledger-step">{{ group.name }}</h4>
              <div v-if="!group.fixed" :class="ledgerMode ? 'ledger-picker-controls' : 'manual-contents'">
              <div v-if="rewardTypes.length" class="type-options" role="group" aria-label="奖励类型"><button v-for="type in rewardTypes" :key="type.id" type="button" :disabled="!!manual.presets.length" :class="{ selected: manual.entityType === type.id }" :aria-pressed="manual.entityType === type.id" @click="changeType(type.id)">{{ type.label }}</button></div>
              <p v-if="!slipSheet && manual.channel === '手动补录' && !manual.presets.length" class="shortcut-note">可切换类型继续添加，已选内容会保留。</p>
              <div class="picker-tools">
                <label class="search-field"><Search :size="16" aria-hidden="true" /><input v-model="search" type="text" :enterkeyhint="slipSheet ? 'done' : undefined" @focus="slipSheet && $event.target.select()" :aria-label="manual.entityType === 'agent' ? '搜索密探姓名' : '搜索奖励道具'" :placeholder="manual.entityType === 'agent' ? (slipSheet ? '搜索密探…' : '搜索密探姓名…') : '搜索道具名称…'" /><button v-if="search" type="button" class="clear-search" aria-label="清空搜索" @click="search = ''"><X :size="14" aria-hidden="true" /></button></label>
                <div v-if="manual.entityType === 'agent'" class="rarity-options" role="group" aria-label="密探品质筛选"><button v-for="quality in qualities" :key="quality.id" type="button" :class="{ selected: rarity === quality.id }" :aria-pressed="rarity === quality.id" @click="rarity = quality.id">{{ quality.label }}</button></div>
                <select v-if="slipSheet && manual.entityType === 'agent'" v-model.number="rarity" class="rarity-select" aria-label="密探品质筛选"><option v-for="quality in qualities" :key="quality.id" :value="quality.id">{{ quality.id ? quality.label : '品质' }}</option></select>
                <label v-if="manual.entityType === 'agent'" class="prof-filter"><span>属性</span><select v-model="agentProf" aria-label="密探属性筛选"><option value="">{{ sourceCollapsed ? '属性' : '全部' }}</option><option v-for="prof in AGENT_PROFS" :key="prof" :value="prof">{{ prof }}</option></select></label>
              </div>
              </div>
              <div class="reward-grid" :class="{ 'agent-grid': group.entityType === 'agent', 'luoyang-grid': group.channel === '派遣-洛阳', 'fixed-grid': group.fixed }">
                <template v-for="(entity, index) in group.visible" :key="rewardKey(entity)">
                <p v-if="group.top && (!index || index === group.top)" class="tile-section">{{ index ? '全部' : group.entityType === 'agent' ? '最近记过' : '常用' }}</p>
                <div class="reward-tile-wrap" :style="{ '--quality': qualityColor(entity.rarity) }">
                  <button type="button" class="reward-tile" :disabled="!!manual.presets.length" :class="{ chosen: selectedReward(entity), 'is-agent': entity.entity_type === 'agent' }" :aria-label="`添加${entity.name}，${selectedCountLabel(entity)}`" @click="addReward(entity)">
                    <span class="tile-image">
                      <img v-if="!failedImages.has(iconSrc(entity))" v-batch-image="iconSrc(entity)" class="xinzhi-icon"
                        :data-rarity="xinzhiRarity(entity.id, entity.rarity)" alt="" @load="onXinzhiLoad"
                        @error="fallbackItemIcon($event) || fallbackXinzhiIcon($event) || failedImages.add(iconSrc(entity))" />
                      <span v-else class="image-fallback">{{ entity.name.slice(0, 1) }}</span>
                      <span class="tile-plus" aria-hidden="true"><Plus :size="12" /></span>
                    </span>
                    <span class="tile-name">{{ entity.name }}</span><span v-if="!editableTileCount && selectedReward(entity)" class="tile-count">{{ tileCountText(entity) || '—' }}</span>
                  </button>
                  <button v-if="selectedReward(entity)" type="button" class="tile-minus" :aria-label="`减少${entity.name}，${selectedCountLabel(entity)}`" @click="decreaseRewardFromTile(entity, $event)"><span><Minus :size="12" aria-hidden="true" /></span></button>
                  <label v-if="editableTileCount && selectedReward(entity)" class="tile-count tile-count-editor">
                    <span aria-hidden="true">{{ tileCountText(entity) || '—' }}</span>
                    <input
                      class="field-unstyled"
                      type="text" inputmode="numeric" enterkeyhint="done" :aria-label="`${entity.name}的数量`"
                      :value="selectedReward(entity).count" @focus="$event.target.select()"
                      @input="setCount(selectedReward(entity), $event.target.value)"
                      @keydown.enter.prevent="$event.target.blur()"
                    />
                  </label>
                </div>
                </template>
              </div>
              <p v-if="!group.visible.length" class="empty-search">{{ group.entityType === 'agent' ? '没有匹配的密探。' : '没有匹配的奖励。' }}</p>
              <p v-if="!dispatchCombo || group.entityType === 'agent'" class="picker-caption">{{ group.options.length }} {{ group.entityType === 'agent' ? '位密探可选' : '种道具可选' }}<span v-if="search || rarity || agentProf"> · 当前显示 {{ group.visible.length }} 项</span></p>
              </template>
            </section>
            <template v-if="officialAffairs">
              <details class="training-help"><summary><span>仅记录库存内道具</span><span>公务奖励说明<ChevronDown :size="12" aria-hidden="true" /></span></summary><p id="training-note" class="shortcut-note">五铢钱、建筑材料箱、功绩筹不计入库存。决策事件选择「声东击西」只获得五铢钱，无需记录。实际奖励有出入时，可以切换到「按材料填写」。</p></details>
              <div class="whitecoin-purpose official-cost-field">
                <label :for="officialCostInputId">同时消耗鸡炙（个）</label>
                <span class="training-stepper cost-stepper" :class="{ deducted: officialUse?.completed, invalid: !!officialCostError }">
                  <button type="button" class="outline-button" aria-label="减少鸡炙消耗数量" :disabled="!canAdjustOfficialCost(-1)" @click="adjustOfficialCost(-1)">−</button>
                  <input :id="officialCostInputId" v-model="manual.jizhiQuantity" enterkeyhint="done" @focus="slipSheet && $event.target.select()" type="text" inputmode="numeric" placeholder="选填" :disabled="officialCostDisabled" :aria-invalid="!!officialCostError || undefined" :aria-describedby="officialCostStatusId" @input="clearPreview" />
                  <button type="button" class="outline-button" aria-label="增加鸡炙消耗数量" :disabled="!canAdjustOfficialCost(1)" @click="adjustOfficialCost(1)">+</button>
                </span>
              </div>
              <p :id="officialCostStatusId" class="shortcut-note" role="status">
                {{ officialUse?.completed ? '鸡炙已扣减' : officialStockLoading ? '正在读取鸡炙库存…' : officialStockError || (Number.isInteger(officialStock?.balances?.jizhi) ? `当前鸡炙库存 ${officialStock.balances.jizhi.toLocaleString()} 个` : '尚未盘点鸡炙库存，可只记录公务奖励。') }}
                <button v-if="officialStockError && !officialUse" type="button" class="text-button" @click="loadOfficialStock">重新读取</button>
              </p>
            </template>

            </component>
            <div v-if="ledgerMode" ref="ledgerFeedback"></div>
          </div>

            <aside :class="ledgerMode ? ['ledger-slip', `show-${slipPart}`, { 'is-open': slipOpen }] : 'reward-receipt'" aria-label="本次入账清单" @click.self="slipOpen = false">
              <div :class="ledgerMode ? 'ledger-slip-body' : 'manual-contents'" :role="ledgerMode ? 'group' : undefined" :aria-label="ledgerMode ? '本次入账明细' : undefined">
              <component :is="ledgerMode ? 'fieldset' : 'div'" :class="!ledgerMode && 'manual-contents'" :disabled="ledgerMode ? manualFieldsDisabled : undefined">
              <template v-if="ledgerMode">
                <h4 ref="rewardReceipt" class="ledger-title" tabindex="-1">{{ slipSheet ? '已选奖励' : '本次入账' }}</h4>
                <dl class="ledger-metadata">
                  <dt>来源</dt><dd>{{ manual.channel === '手动补录' ? manual.customChannel || '其他奖励' : currentChannelLabel || '请选择来源' }}</dd>
                </dl>
                <div class="ledger-time">
                  <div :id="`${ledgerTimeId}-label`" class="ledger-time-title">时间</div>
                  <div class="ledger-time-options" role="group" :aria-labelledby="`${ledgerTimeId}-label`">
                    <button ref="ledgerTimeButton" type="button" :aria-pressed="!ledgerBackfillSelected" @click="ledgerBackfillSelected && restoreLedgerNow()">现在</button>
                    <button type="button" :aria-pressed="ledgerBackfillSelected" :aria-expanded="editingLedgerTime" :aria-controls="ledgerTimeId" @click="editLedgerTime">{{ slipSheet ? '选时间' : '补录过去时间' }}</button>
                  </div>
                  <p v-if="slipSheet || !editingLedgerTime || !ledgerTime.isNow" class="ledger-time-summary">{{ officialAffairs && !ledgerBackfillSelected ? '按保存时间记录' : ledgerTime.label }}</p>
                  <div v-show="editingLedgerTime" :id="ledgerTimeId" class="ledger-time-editor">
                    <RewardDateTimePicker v-if="editingLedgerTime" v-model:date="manual.date" v-model:clock="manual.clock" inline :precise="!!snapshotBackfill" :disabled="manualFieldsDisabled" @update:date="clearPreview" @update:clock="clearPreview" />
                  </div>
                </div>
              <div v-if="manual.channel === '派遣-寿春' && !manual.presets.length && slipSheet" :class="ledgerMode ? 'ledger-dispatch-purpose' : 'manual-contents'">
                <label class="whitecoin-purpose">这批奖励
                  <select id="dispatch-reward-purpose" v-model="manual.dispatchPurpose" aria-label="派遣记录用途" :aria-describedby="dispatchPurposeDescription" @change="clearPreview">
                    <option value="income">加进库存</option><option value="annotation">库存里已经有了，只补记录</option>
                  </select>
                </label>
                <p v-if="showDispatchPurposeHelp" id="dispatch-purpose-help" class="shortcut-note">按实际领取时间填写全部碎片，体力可留空。只补记录需要每个碎片都有覆盖领取时间的盘点；缺少覆盖时请先核对并盘点。</p>
                <p v-if="dispatchAnnotation && error && !pendingDocument" id="dispatch-purpose-error" class="shortcut-note">{{ error }}</p>
              </div>
                <p v-if="snapshotBackfill" class="baseline-note" role="status">
                  {{ snapshotStockNote }}
                  <button v-if="snapshotStockError && snapshotAfterCount" type="button" class="text-button" @click="loadSnapshotStock">重试</button>
                </p>
                <p v-else-if="manualBeforeLatestSnapshot" class="baseline-note">这笔奖励早于最近一次已知盘点，已在盘点中计入的部分只补历史，不会再次增加库存。</p>
              </template>
              <div v-if="!compact || dailyMode" class="receipt-heading"><span class="eyebrow">本次入账</span><span class="receipt-mark" aria-hidden="true"><ScrollText :size="20" /></span><h4>奖励清单</h4></div>
              <div class="basket-heading" :class="{ 'ledger-rule': ledgerMode }"><span :class="{ 'sr-only': ledgerMode && (!slipSheet || !basketEntries.length) }" role="status" aria-live="polite" aria-atomic="true">已选 <b>{{ basketEntries.length }}</b> 项</span><button v-if="trainingByRuns || basketEntries.length || hasStamina" type="button" class="text-button" @click="clearBasket">清空</button></div>
              <div v-if="!basketEntries.length" class="basket-empty"><PackageOpen v-if="!ledgerMode" :size="32" aria-hidden="true" /><span>{{ trainingByRuns ? (officialAffairs ? '请选择公务类型、档位和次数' : mainStage ? '请选择主线关卡并填写扫荡次数' : '请选择历练类型、关卡和次数') : dailyMode ? '勾选上方已经领取的日常项目' : ledgerMode ? (slipSheet ? '还没选奖励' : '从左侧选取本次奖励') : '从候选区选取本次奖励' }}</span><small v-if="!ledgerMode">{{ trainingByRuns ? '必得材料将自动计算' : '选中后可在这里调整数量' }}</small></div>
              <ul v-else class="basket-list"><li v-for="entry in basketEntries" :key="rewardKey(entry)"><span class="basket-name" :class="{ 'training-material': manual.channel === '历练' }"><span v-if="compact && !dailyMode || manual.channel === '历练'" class="reward-item-icon" aria-hidden="true"><img class="xinzhi-icon" @load="onXinzhiLoad" v-if="!failedImages.has(iconSrc(entry))" :src="iconSrc(entry)" :data-rarity="xinzhiRarity(entry.id, agentRarityById.get(entry.id))" alt="" width="32" height="32" loading="lazy" @error="fallbackItemIcon($event) || fallbackXinzhiIcon($event) || failedImages.add(iconSrc(entry))" /><span v-else>{{ entry.name.slice(0, 1) }}</span></span><span>{{ entry.name }}</span></span><strong v-if="trainingByRuns" class="training-count">+{{ entry.count }}</strong><template v-else><div class="quantity-control"><button type="button" :aria-label="`减少${entry.name}`" @click="adjustReward(entry, -1)"><Minus :size="12" aria-hidden="true" /></button><input :class="{ 'long-count': slipSheet && String(entry.count).length > 4 }" :value="entry.count" type="text" inputmode="numeric" :enterkeyhint="slipSheet ? 'done' : undefined" @focus="slipSheet && $event.target.select()" :aria-label="entry.channel ? entry.channel + entry.itemName + '数量' : `${entry.name}数量`" @input="setCount(entry, $event.target.value)" /><button type="button" :aria-label="`增加${entry.name}`" @click="adjustReward(entry, 1)"><Plus :size="12" aria-hidden="true" /></button></div><button type="button" class="remove-reward" :aria-label="`移除${entry.name}`" @click="removeReward(entry.id, entry.entity_type)"><X :size="13" aria-hidden="true" /></button></template></li></ul>
              <p v-if="officialCostRow" class="shortcut-note" role="status">{{ officialUse?.completed ? '已同时扣减' : '同时扣减' }}：鸡炙 −{{ Math.abs(officialCostRow.count).toLocaleString() }}（{{ officialCostRow.before.toLocaleString() }} → {{ officialCostRow.after.toLocaleString() }}）</p>
              <p v-if="officialCostError" class="row-error" role="status">{{ officialCostError }}</p>
              <p v-if="manual.presets.length" class="shortcut-note">合计 {{ dailyRewardTotal }}，分别保存 {{ manual.presets.length }} 条来源流水。</p>
              <button v-if="!compact || dailyMode" type="submit" class="primary-button preview-button" :disabled="(!trainingByRuns && !basketEntries.length) || (dailyMode && (dailyLoading || !!dailyStatusError))"><span>{{ busy ? '保存中…' : checkingBaseline ? '核对中…' : dailyMode ? '一键记录' : previewed ? '更新预览' : '预览本次流水' }}</span><ArrowRight :size="16" aria-hidden="true" /></button>
              </component>
              </div>
              <div v-if="ledgerMode && !cardActions" class="ledger-footer">
                <p v-if="undoError" class="undo-error" role="alert">{{ undoError }}</p>
                <div v-if="savedInPlace" class="saved-row" role="status"><span><Check :size="15" aria-hidden="true" />{{ savedLabel }} {{ slipLines.join(' ') }}</span><button type="button" :disabled="locked || disabled" @click="undoSave">撤销</button></div>
                <div v-else-if="basketEntries.length" class="ledger-total"><span>合计</span><strong>{{ basketEntries.length }} 种 · {{ basketTotal }} 件</strong><button v-if="!slipSheet" type="button" class="text-button basket-jump" aria-label="查看已选奖励" @click="rewardReceipt?.focus()">已选 {{ basketEntries.length }} 项</button></div>
                <div v-if="slipSheet && !savedInPlace" class="slip-bar">
                  <button type="button" class="slip-when" :aria-expanded="slipOpen && slipPart === 'time'" @click="openSlip('time')"><Clock :size="15" aria-hidden="true" />{{ ledgerBackfillSelected ? ledgerTime.label : '现在' }}</button>
                  <button type="button" class="slip-open" :aria-expanded="slipOpen && slipPart === 'items'" @click="openSlip('items')">
                    <span class="slip-count" aria-live="polite"><template v-if="slipLines.length"><b v-if="slipLines.length > 1">{{ slipLines.length }} {{ trainingByRuns ? '条' : '种' }}</b>{{ slipLines.join(' ') }}</template><template v-else>还没选奖励</template></span>
                    <ChevronUp :size="16" :class="{ rotated: slipOpen && slipPart === 'items' }" aria-hidden="true" />
                  </button>
                </div>
                <button v-if="slipSheet && result" type="button" class="ledger-primary" :disabled="locked" @click="startNext">再记一笔</button>
                <button v-else-if="ledgerConfirmation" type="button" class="ledger-primary" :disabled="confirmationDisabled" :aria-describedby="ledgerSaveHint ? ledgerSaveHintId : undefined" @click="submit">{{ confirmationLabel }}</button>
                <button v-else type="submit" class="ledger-primary" :disabled="manualFieldsDisabled || !basketEntries.length && !(dispatchCombo && hasStamina) || snapshotSaveBlocked" :aria-describedby="ledgerSaveHint ? ledgerSaveHintId : undefined">{{ busy ? '保存中…' : checkingBaseline ? '核对中…' : '保存记录' }}</button>
                <p v-if="ledgerSaveHint" :id="ledgerSaveHintId" class="ledger-hint">{{ ledgerSaveHint }}</p>
                <div v-if="!locked && !result && (undoSwitch || undone)" class="undo-bar" role="status"><span>{{ undoSwitch ? channelNotice : '已撤销，改好再保存' }}</span><button v-if="undoSwitch" type="button" @click="pickChannel(undoSwitch)">切回去</button></div>
              </div>
            </aside>
        </component>
      </form>

      <div v-if="mode === 'report' && entities.length" class="report-workbench">
        <fieldset :disabled="locked || disabled">
          <legend class="sr-only">选择上报报告</legend>
          <div class="report-source">
            <div class="file-section">
              <input ref="fileInput" class="sr-only" type="file" tabindex="-1" aria-label="选择上报报告文件" accept=".txt,.json,text/plain,application/json" @change="pickFile" />
              <button type="button" class="file-drop" :class="{ dragging: dragActive, loaded: fileName }" :disabled="readingFile" @click="fileInput?.click()" @dragover.prevent="dragActive = true" @dragleave.prevent="dragActive = false" @drop.prevent="dropFile">
                <span class="file-emblem"><FileCheck2 v-if="fileName" :size="27" aria-hidden="true" /><Upload v-else :size="27" aria-hidden="true" /></span>
                <span class="file-description"><b>{{ readingFile ? '正在读取报告…' : fileName || '点击选择，或拖入本地报告' }}</b><small>{{ fileName ? '已读取 · 点击更换文件' : 'DailyRewards / StockReport TXT / 库存交换 JSON · 最大 5 MB' }}</small></span><ArrowUpRight :size="20" aria-hidden="true" />
              </button>
            </div>
            <div class="import-notes"><span><Check :size="14" aria-hidden="true" />支持奖励流水与库存快照，默认选中上报失败项</span><span><Check :size="14" aria-hidden="true" />重复记录自动去重</span><span><Check :size="14" aria-hidden="true" />未注明账号时归入「{{ accountName }}」</span></div>
          </div>
          <button type="button" class="paste-toggle" :aria-expanded="showPaste" aria-controls="reward-report-text" @click="showPaste = !showPaste"><ClipboardPaste :size="15" aria-hidden="true" />{{ showPaste ? '收起文本输入' : '也可以粘贴报告内容' }}<ChevronDown :size="14" :class="{ rotated: showPaste }" aria-hidden="true" /></button>
          <div v-if="showPaste" id="reward-report-text" class="paste-area"><label><span class="sr-only">上报报告内容</span><textarea v-model="reportText" rows="5" placeholder="粘贴 MaaYuan 库存记录或库存交换 v2 JSON…" @input="clearReportPreview" /></label><button type="button" class="outline-button" :disabled="!reportText.trim() || readingFile" @click="previewReport">解析并预览<ArrowRight :size="14" aria-hidden="true" /></button></div>
        </fieldset>
      </div>

      <Teleport v-if="previewed || result" :to="ledgerFeedback || 'body'" :disabled="!ledgerFeedback">
      <div v-if="previewed && !savedInPlace && (!compact || mode === 'report' || pendingDocument || dispatchAnnotation) && (!dailyMode || pendingDocument)" class="preview-section">
        <p v-if="dispatchAnnotation" class="shortcut-note" role="status">
          {{ annotationPreview?.can_confirm ? '本次仅补充历史与获得报告，库存数量不增加。' : '预览已失效，请重新预览。' }}
          <template v-if="selectedRecords[0]?.stamina_cost != null">消耗体力：{{ selectedRecords[0].stamina_cost }} 点。</template>
        </p>
        <p v-if="mode === 'manual' && manual.channel === '历练'" class="shortcut-note">子账号：{{ accountName }} · 游戏：{{ game || '未指定' }}。已同步或录入过的同一笔奖励，请勿再次补录；换一种录入方式仍可能重复计数。</p>
        <div class="preview-heading">
          <h4>{{ mode === 'manual' ? '确认本次流水' : '报告中的库存记录' }}</h4>
          <span class="preview-count" role="status" aria-live="polite">已选 <b>{{ selectedRecords.length }}</b><template v-if="mode === 'report'"> / 可选 {{ selectableCount }}</template> 条</span>
          <div v-if="mode === 'report' && rows.length" class="preview-tools">
            <button type="button" class="text-button select-all" :disabled="disabled || locked || !!result || !selectableCount" @click="selectAll">全选</button>
            <span aria-hidden="true">·</span>
            <button type="button" class="text-button" :disabled="disabled || locked || !!result" @click="selectFailed">仅选失败</button>
            <span aria-hidden="true">·</span>
            <button type="button" class="text-button" :disabled="disabled || locked || !!result" @click="rows.forEach(row => row.selected = false)">清空选择</button>
          </div>
        </div>
        <p v-if="mode === 'report' && selectedRecords.length > 1000" class="row-error" role="alert">单次最多补传 1000 条，请减少选择或按日期拆分报告。</p>
        <p v-if="!rows.length" class="empty-search">报告中没有可补传的库存记录。</p>
        <ul v-else class="preview-list"><li v-for="row in rows" :key="row.key" :class="{ invalid: row.error, selected: row.selected }">
          <div v-if="row.record" class="preview-record">
            <label v-if="mode === 'report'" class="record-checkbox"><input v-model="row.selected" class="field-unstyled" type="checkbox" :disabled="!!row.error || locked || !!result" :aria-label="`选择 ${row.record.acquisition_channel || '库存记录'} ${row.record.effective_at}`" /><span class="checkbox-art"><Check :size="13" aria-hidden="true" /></span></label>
            <div class="record-date"><small>{{ new Date(row.record.effective_at).getFullYear() }}</small><b>{{ displayDay(row.record.effective_at) }}</b><time :datetime="row.record.effective_at" :title="row.record.effective_at">{{ displayClock(row.record.effective_at) }}</time></div>
            <div class="record-body"><div class="record-title"><b>{{ row.record.acquisition_channel || '未注明渠道' }}</b><span class="record-status">{{ row.record.record_type === 'stock_snapshot' ? `库存快照 · ${row.record.snapshot_scope === 'full' ? '完整库存' : '列出条目'}` : '奖励增量' }}</span><span class="record-status" :class="{ failed: row.status?.includes('失败') }">{{ statusLabel(row.status) }}</span><span v-if="row.record.stamina_cost !== undefined" class="record-stamina"><Flame :size="12" aria-hidden="true" />{{ row.record.stamina_cost }}</span></div><div class="record-rewards"><span v-for="entry in row.record.entries" :key="entry.id"><span v-if="mode === 'manual' && row.record.acquisition_channel === '历练'" class="reward-item-icon" aria-hidden="true"><img class="xinzhi-icon" @load="onXinzhiLoad" v-if="!failedImages.has(iconSrc(entry))" :src="iconSrc(entry)" :data-rarity="xinzhiRarity(entry.id, agentRarityById.get(entry.id))" alt="" width="32" height="32" loading="lazy" @error="fallbackItemIcon($event) || fallbackXinzhiIcon($event) || failedImages.add(iconSrc(entry))" /><span v-else>{{ (entry.name || entry.id).slice(0, 1) }}</span></span>{{ entry.name || entry.id }}<b>{{ row.record.record_type === 'stock_snapshot' ? '=' : '+' }} {{ entry.count }}</b></span></div></div>
            <button type="button" class="record-info" :aria-label="`查看${row.record.acquisition_channel || '库存记录'}记录详情`" :aria-expanded="expandedRows.has(row.key)" @click="toggleDetails(row.key)"><ChevronDown :size="16" :class="{ rotated: expandedRows.has(row.key) }" aria-hidden="true" /></button>
          </div>
          <div v-if="row.record && expandedRows.has(row.key)" class="record-details"><span>{{ row.record.effective_at }}</span><span>{{ row.status }}</span><span>{{ row.record.record_id }}</span></div>
          <p v-if="row.error" class="row-error">第 {{ row.block }} 个记录块：{{ row.error }}</p>
        </li></ul>
        <div v-if="!result" class="confirm-bar"><p><ShieldCheck :size="16" aria-hidden="true" /><span>{{ pendingDocument ? '本次内容已锁定，请原样重试确认结果。' : dispatchAnnotation ? '请核对实际领取时间、全部碎片和体力；本次只补记报告。' : selectedRecords.some(record => record.snapshot_scope === 'full') ? '完整快照会按原始时间重设该类库存，未列出的条目归零；请核对账号、时间和数量。' : selectedRecords.some(record => record.record_type === 'stock_snapshot') ? '快照按原始时间更新列出项目的库存总量，零值也会更新；请核对账号、时间和数量。' : '请核对发生时间与奖励内容，再确认入账。' }}</span></p><button v-if="!ledgerMode" type="button" class="primary-button submit-button" :disabled="confirmationDisabled" @click="submit"><Check :size="16" aria-hidden="true" />{{ confirmationLabel }}</button></div>
      </div>
      <div v-if="result && operation === 'gain' && !savedInPlace" ref="resultBox" class="result" role="status" tabindex="-1">
        <CircleCheck :size="23" aria-hidden="true" />
        <div>
          <h4>{{ annotationResult ? '已补记报告，库存数量未增加' : result.accepted === 0 && result.duplicates > 0 ? '记录已存在，未重复补录' : mode === 'report' ? '报告已补传' : officialAffairs ? '公务奖励已入簿' : '奖励已入簿' }}</h4>
          <p v-if="slipSheet && ledgerBackfillSelected && result.accepted">已记好 {{ ledgerTime.label }}</p>
          <p v-if="officialUse?.completed">已扣减鸡炙 {{ officialUse.body.quantity.toLocaleString() }} 个（{{ officialUse.row.before.toLocaleString() }} → {{ officialUse.row.after.toLocaleString() }}）。</p>
          <p v-if="dailyMode">本次提交：{{ dailyRewardTotal }}。仅历史部分不会增加库存。</p>
          <p v-if="mode === 'manual' && !dailyMode && !manual.presets.length && selectedRecords.length > 1 && result.accepted === selectedRecords.length">已保存 {{ result.accepted }} 条流水，可在操作历史中分别查看或撤销。</p>
          <p v-if="slipSheet && result.duplicates">可在操作历史中核对已记录的流水。</p>
          <p v-else-if="compact && (!slipSheet || selectedRecords.length < 2)">{{ result.history_only || result.superseded ? '已保存到最近记录，已计入当前数量的部分不会重复增加。' : '已保存，可在最近记录中查看或撤销。' }}</p>
          <p v-else-if="!compact">接受 {{ result.accepted }} 条 · 重复 {{ result.duplicates }} 条 · 仅历史 {{ result.history_only }} 条 · 已归档 {{ result.superseded }} 条</p>
          <ul v-if="result.warnings?.length"><li v-for="(warning, index) in result.warnings" :key="index">{{ warningText(warning) }}</li></ul>
        </div>
        <button v-if="!slipSheet || reportPrompt" type="button" class="outline-button" @click="startNext">{{ dailyMode ? '继续打卡' : officialAffairs ? '继续记录' : mode === 'manual' ? '再添加一条' : '继续导入' }}<ArrowRight :size="14" aria-hidden="true" /></button>
      </div>
      <div v-if="result && reportPrompt" class="report-prompt" :class="{ shared: sharing }">
        <span>没认好？允许把有问题的截图发给我们改进识别</span>
        <button type="button" class="text-button touch-target" :disabled="sharing" @click="setAllowed(true)">允许</button>
        <span v-if="sharing" role="status">已允许，可在「对照原图」里关闭</span>
      </div>
      </Teleport>
              <footer v-if="mode === 'report' || (operation === 'gain' && (!compact || dailyMode))" class="panel-footnote"><Info :size="13" aria-hidden="true" />{{ mode === 'report' ? '奖励记录统计获得量，盘点记录保存库存总量。导入保留原记录时间，同一条记录不会重复导入。' : '历史奖励会补齐获得量；已被较新库存快照覆盖的部分，不重复增加库存。' }}</footer>
            </div>
          </section>
        </div>
      </Transition>
    </Teleport>
  </div>
</template>

<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { createUuid } from '../../utils/createUuid.js'
import { xinzhiRarity } from '../../utils/xinzhiRarity.js'
import { batchImageDirective as vBatchImage } from '../../utils/batchImage.js'
import { onXinzhiLoad, fallbackXinzhiIcon } from '../../api/images.js'
import { xinzhiIconUrl } from '../../store/operatorCatalog.js'
import { computed, inject, nextTick, onBeforeUnmount, onMounted, ref, shallowReactive, shallowRef, useId, watch } from 'vue'
import { matchedRouteKey, onBeforeRouteLeave, onBeforeRouteUpdate } from 'vue-router'
import InventoryQuickDialog from './InventoryQuickDialog.vue'
import { classifyDeductionReceipt, classifyRewardReceipt } from './rewardReceipt.js'
import { emptyStaminaSources } from '../../data/dailyStaminaSources.js'
import { serverToday } from '../../data/activityCalendar.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { dialog } from '../../utils/dialog.js'
import { useModalViewport } from '../../composables/useModalViewport.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { Plus, Minus, Upload, X, Check, BookOpen, ScrollText, Bird, Flower2, Pencil, Search, Flame, PackageOpen, ArrowRight, ArrowUpRight, FileCheck2, ClipboardPaste, ChevronDown, ChevronUp, Clock, CircleAlert, CircleCheck, ShieldCheck, Info, History, ListChecks } from '@lucide/vue'
import { deleteRecord, getCurrent, importInventory, listRecords, previewRewardAnnotations, annotateRewards } from '../../api/inventory.js'
import { getDrawResources, recordDrawResources } from '../../api/drawResources.js'
import { hasLiveAccountEvents, subscribeAccountEvents } from '../../store/accountEvents.js'
import { auth } from '../../store/auth.js'
import { getRewardCatalog } from '../../api/rewardCatalog.js'
import { fallbackItemIcon, hideFailedItemIcon, showItemIcon, itemIconUrl, itemMatchesQuery, itemName, useItemCatalog } from '../../store/itemCatalog.js'
import { getTrainingWorkspace, peekTrainingWorkspace, putTrainingWorkspace } from '../../api/operatorPlanner.js'
import { readScheduleCache, workspaceFromRemote, workspaceBody } from '../../data/operatorPlannerRemote.js'
import { readTrainingWorkspace } from '../../data/operatorTrainingPlans.js'
import { routineForDate } from '../../data/plannerRoutinePeriods.js'
import { getDailyZhuyuPreference, saveDailyZhuyuPreference } from '../../api/dailyZhuyuPreference.js'
import { monthlyCardTier, monthlyCardTiers } from '../../data/monthlyCard.js'
import { buildRewardDocument, buildReportDocument, parseRewardReport } from '../../data/inventory/rewardImport.js'
import { REWARD_CHANNELS, DISPATCH_COMBO, MIXED_REWARDS, mixedHeartCounts, splitMixedRewards, BASE_INTEL_CHANNEL, SHOUCHUN_DISPATCH_CHANNEL, CUSTOM_REWARD_CHANNEL_PRESETS, DAILY_REWARD_PRESETS, dailyRewardRecordId, validateRewardAnnotation, rewardOptionsForChannel, validateManualRewardChannel, manualAcquisitionChannel, manualRewardTimestamp } from '../../data/inventory/rewardChannels.js'
import { MAX_STAMINA_COST } from '../../data/inventory/exchange.js'
import { agentMatchesGame } from '../../data/inventory/agentManifest.js'
import { AGENT_PROFS } from '../../data/inventory/catalog.js'
import { TRAINING_REWARD_GROUPS, TRAINING_REWARD_LEVELS, DEFAULT_TRAINING_REWARD_LEVELS, calculateTrainingRewards, calculateTrainingRewardBatch, trainingRewardUnavailableReason } from '../../data/inventory/trainingRewards.js'
import { OFFICIAL_AFFAIRS_CHANNEL, OFFICIAL_AFFAIRS_GROUPS, calculateOfficialAffairsRewards, calculateOfficialAffairsRewardBatch, officialAffairsStageLabel, officialAffairsUnavailableReason } from '../../data/inventory/officialAffairsRewards.js'
import { MAIN_STAGE_CHANNEL, MAIN_STAGE_REWARD_STAGES } from '../../data/inventory/mainStageRewards.js'
import { drawBackfillCutoff, drawResourcePreview } from '../../data/inventory/drawResources.js'
import { businessDate, businessDayStartIso, nextBusinessDayStartIso } from '../../utils/businessDay.js'
import { confirmDisplayedReads, hasRestoredRead } from '../../api/readCache.js'
import { getMailboxDailyStatus } from '../../api/mailboxReserve.js'
import { useScreenshotReports } from '../../utils/rewardScreenshot/report.js'
import RewardScreenshotEntry from './RewardScreenshotEntry.vue'
import AccountSwitcher from '../AccountSwitcher.vue'
import { entryTimeLabel } from './rewardEntryTime.js'
import StaminaField from './StaminaField.vue'
import { staminaFromHours } from '../../utils/rewardScreenshot/dispatchStamina.js'
import RewardDateTimePicker from './RewardDateTimePicker.vue'

const props = defineProps({ accountId: { type: String, default: '' }, accountName: { type: String, default: '当前账号' }, game: { type: String, default: '' }, latestInventoryAt: { type: String, default: '' }, disabled: Boolean, compact: Boolean, compactDaily: Boolean, homeDaily: Boolean, resourceBusy: Boolean, beforeClose: Function,
  accounts: { type: Array, default: () => [] }, beforeAccountSwitch: Function, accountSwitchBusy: Boolean,
})
const emit = defineEmits(['imported', 'busy', 'manage-mailbox', 'snapshot-saved'])
const mode = ref(props.compactDaily ? 'manual' : '')
const dailyMode = ref(props.compactDaily)
const dailyRecorded = ref(new Set())
const dailyLoading = ref(false)
const dailySettled = ref(false)
const dailyStatusError = ref('')
const recordedExpanded = ref(false)
let dailyStatusSeq = 0
let catalogSeq = 0
let ordinaryDraft = null
let dailyDraftBaseline = ''
const operation = ref('gain'), resourceOpened = ref(false)
const slipOpen = ref(false), slipPart = ref('items'), sourceOpen = ref(false), sourceButton = ref(null)
const snapshotBackfill = ref(null)
const snapshotStock = ref(null)
const snapshotStockError = ref(false)
let manualBeforeBackfill
const ledgerChannels = computed(() => snapshotBackfill.value
  ? REWARD_CHANNELS.filter(channel => channel.entityType !== 'item')
  : REWARD_CHANNELS.flatMap(channel => channel.id === SHOUCHUN_DISPATCH_CHANNEL ? [channel, DISPATCH_COMBO] : [channel]))
const rewardOperations = computed(() => snapshotBackfill.value ? [{ id: 'gain', name: '获得' }]
  : [{ id: 'gain', name: '获得' }, { id: 'use', name: '使用' }, { id: 'exchange', name: '兑换' }])
const ledgerMode = computed(() => props.compact && !props.compactDaily && !dailyMode.value && mode.value === 'manual')
const slipSheet = computed(() => ledgerMode.value && !snapshotBackfill.value)
const { isPhone } = useViewportTier()
const editableTileCount = computed(() => ledgerMode.value && isPhone.value)
const ledgerTimeId = useId()
const ledgerSaveHintId = useId()
const ledgerError = ref(null)
const ledgerFeedback = ref(null)
const editingLedgerTime = ref(false)
const ledgerTimeButton = ref(null)
watch(operation, () => {
  if (!result.value) return
  resetManual()
  clearPreview()
  if (slipSheet.value) restorePreferences()
})
function changeOperation(value) {
  if (locked.value || snapshotBackfill.value || operation.value === value) return
  operation.value = value
  resourceOpened.value ||= value !== 'gain'
  if (scrollBody.value) scrollBody.value.scrollTop = 0
  if (shortViewport.value && dialogEl.value) dialogEl.value.scrollTop = 0
}
const dialogTitle = computed(() => props.compact && !dailyMode.value && mode.value === 'manual' ? '记一笔' : mode.value === 'report' ? '导入本地报告' : dailyMode.value ? '日常打卡' : '添加奖励流水')
const quickPanel = ref(''), quickEdit = ref(null), quickEditError = ref(''), quickSaving = ref(false), quickCounts = ref({}), dailyZhuyuItem = ref('zhuyu'), dailyZhuyuPreferenceNote = ref(''), dailyZhuyuSelectionNote = ref('')
const dailyZhuyuReady = ref(false), dailyZhuyuCloud = ref(null)
const unconfirmedZhuyu = computed(() => props.compactDaily && !dailyZhuyuReady.value && manual.value.presets.some(entry => entry.id === 'daily-zhuyu'))
let dailyZhuyuSeq = 0
let quickEditBaseline = '', quickOrdinaryBaseline = ''
const monthlyTier = ref('yinghuo'), monthlyPreferenceNote = ref(''), monthlyReady = ref(false)
let monthlyPreferenceSeq = 0, monthlyTierTouched = false
// undefined 表示尚未取得云端基准，null 表示云端尚未设置。
let cloudMonthlyTier, quickEditCloudMonthlyTier
const monthlyTiers = computed(() => monthlyCardTiers(props.game))
const mailboxMonthlyCoins = ref(null)
const dailyPresets = computed(() => DAILY_REWARD_PRESETS.map(preset => ({ ...preset, ...(preset.id === 'daily-zhuyu' && dailyZhuyuItem.value === 'baijinbi' ? { itemId: 'baijinbi' } : {}), count: (preset.id === 'monthly-card' ? mailboxMonthlyCoins.value : null) ?? manual.value.presets.find(entry => entry.id === preset.id)?.count ?? quickCounts.value[preset.id] ?? (preset.id === 'monthly-card' ? (mailboxMonthlyCoins.value ?? monthlyCardTier(monthlyTier.value, props.game).coins) : preset.id === 'daily-zhuyu' && dailyZhuyuItem.value === 'baijinbi' ? 50 : preset.count) })).map(preset => ({ ...preset, itemName: itemName(preset.itemId, preset.itemName) })))
const recordableDaily = computed(() => dailyPresets.value.filter(preset => preset.count !== 0 || dailyRecorded.value.has(preset.id)))
const recordedCount = computed(() => recordableDaily.value.filter(preset => dailyRecorded.value.has(preset.id)).length)
const allDailyRecorded = computed(() => dailySettled.value && !dailyStatusError.value && recordableDaily.value.length > 0 && recordedCount.value === recordableDaily.value.length)
function dailyZhuyuPreferenceKey() {
  return `yuanhub:inventory:daily-zhuyu:${encodeURIComponent(auth.userInfo?.id || '')}:${encodeURIComponent(props.game)}:${encodeURIComponent(props.accountId)}`
}
async function loadDailyZhuyuPreference() {
  const seq = ++dailyZhuyuSeq, account = props.accountId, game = props.game, user = auth.userInfo?.id
  dailyZhuyuReady.value = false; dailyZhuyuPreferenceNote.value = ''
  if (!account || !user) return
  const current = () => !disposed && seq === dailyZhuyuSeq && props.accountId === account && props.game === game && auth.userInfo?.id === user
  try {
    let data = await getDailyZhuyuPreference(account, user)
    if (!current()) return
    if (data.account_id !== account || data.game !== game || ![null, 'zhuyu', 'baijinbi'].includes(data.preference)) throw new Error('设置与账号不匹配')
    let saved = null
    try { saved = localStorage.getItem(dailyZhuyuPreferenceKey()) } catch (_) { /* 本机设置不可用时仍读取云端 */ }
    if (data.preference === null && ['zhuyu', 'baijinbi'].includes(saved)) {
      try { data = await saveDailyZhuyuPreference(account, user, game, null, saved) }
      catch (err) { if (err.status !== 409) throw err; data = await getDailyZhuyuPreference(account, user) }
      if (!current()) return
      if (data.account_id !== account || data.game !== game || !['zhuyu', 'baijinbi'].includes(data.preference)) throw new Error('设置与账号不匹配')
    }
    if (busy.value || checkingBaseline.value || pendingDocument.value || result.value) {
      dailyZhuyuPreferenceNote.value = '请先完成当前奖励记录，再重试读取茱萸记账设置。'
      return
    }
    const nextItem = data.preference || 'zhuyu'
    if (nextItem !== dailyZhuyuItem.value) {
      let removed = false
      for (const draft of [manual.value, ordinaryDraft].filter(Boolean)) {
        if (!draft.presets.some(entry => entry.id === 'daily-zhuyu')) continue
        draft.presets = draft.presets.filter(entry => entry.id !== 'daily-zhuyu')
        if (!draft.presets.length) draft.whiteCoinPurpose = ''
        removed = true
      }
      delete quickCounts.value['daily-zhuyu']
      if (removed) { clearPreview(); dailyZhuyuSelectionNote.value = '茱萸记账方式已变更，请重新选择本次奖励。' }
    }
    dailyZhuyuCloud.value = data.preference; dailyZhuyuItem.value = nextItem; dailyZhuyuReady.value = true
  } catch (_) { if (current()) dailyZhuyuPreferenceNote.value = '云端茱萸记账设置读取失败，请重试。' }
}
function changeMonthlyTier() {
  monthlyTierTouched = true; monthlyReady.value = true
  const entry = manual.value.presets.find(preset => preset.id === 'monthly-card')
  if (entry) {
    const count = monthlyCardTier(monthlyTier.value, props.game).coins
    if (count) entry.count = count
    else removeReward('monthly-card')
  }
  clearPreview()
}
async function loadMonthlyPreference(joinPending = false) {
  const token = ++monthlyPreferenceSeq, account = props.accountId, game = props.game, draft = manual.value
  monthlyPreferenceNote.value = ''
  monthlyReady.value = !props.compactDaily && monthlyTierTouched
  try {
    const workspace = workspaceFromRemote(await getTrainingWorkspace(account, props.compactDaily && joinPending === true
      ? { onRevalidated: () => { if (token === monthlyPreferenceSeq && !disposed) void loadMonthlyPreference(true) } }
      : { fresh: true, joinPending }), account)
    if (token !== monthlyPreferenceSeq || disposed || props.accountId !== account || props.game !== game || mode.value !== 'manual' || !props.compactDaily && (manual.value !== draft || monthlyTierTouched)) return
    cloudMonthlyTier = workspace.staminaSources?.monthlyCard.tier ?? null
    if (props.compactDaily || cloudMonthlyTier !== null) monthlyTier.value = cloudMonthlyTier ?? 'yinghuo'
    monthlyReady.value = true
  } catch (_) {
    if (token === monthlyPreferenceSeq && !disposed && props.accountId === account && props.game === game && mode.value === 'manual') monthlyPreferenceNote.value = '云端月卡设置暂不可用，可手动选择。'
  }
}
let switchDraftBaseline = ''
const entities = ref([])
const agentCatalogUnavailable = ref(false)
let itemCatalogNeedsCheck = false
const agentRarityById = computed(() => new Map(entities.value.filter(entity => entity.entity_type === 'agent').map(entity => [entity.id, entity.rarity])))
const catalogLoading = ref(false)
const busy = ref(false)
const checkingBaseline = ref(false)
const error = ref('')
const result = ref(null)
const errorBox = ref(null)
const resultBox = ref(null)
const heading = ref(null)
const dialogEl = ref(null)
const scrollBody = ref(null)
const screenshotEntry = ref(null)
// 还原暂存后手填体力和截图体力可能并存，补图只替换截图部分。
const screenshotStamina = shallowReactive(new Map())
watch(() => auth.sessionGeneration, () => {
  if (slipSheet.value) {
    clearStash()
    if (savedRecord.value) { busy.value = false; resetManual(); clearPreview() }
  }
})
const { allowed: sharing, setAllowed, asked: reportPrompt, saved: offerReports, reset: resetReports, sendFailure } = useScreenshotReports(props)
const catalogPending = ref(false)
const rewardTypes = computed(() => {
  if (snapshotBackfill.value) return []
  const agent = { id: 'agent', label: '密探心纸' }
  if (manual.value.channel === BASE_INTEL_CHANNEL) return [agent, { id: 'item', label: '材料' }]
  if (manual.value.channel === '手动补录') return [{ id: 'item', label: '背包道具' }, agent]
  return []
})
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(() => !props.compactDaily && !!mode.value, scrollBody, dialogEl, {
  skipReveal: target => slipSheet.value && target.closest('.ledger-slip')
})
// 键盘弹起看高度，不看焦点：安卓点一下格子就会失焦，这时马上换布局会点错。
const typing = ref(false)
let fullHeight = 0
const isTextField = target => target?.matches?.('input:not([type="radio"], [type="checkbox"], [type="file"]), textarea')
function onFocusIn() { if (typing.value) nextTick(revealTyping); else revealFocusedControl() }
function checkTyping() {
  const height = parseFloat(viewportStyle.value['--modal-viewport-height']) || 0
  if (!slipSheet.value || !isPhone.value || !height) return
  fullHeight ||= height
  typing.value = height <= fullHeight - 120
  if (typing.value) nextTick(revealTyping)
}
function revealTyping() {
  const target = document.activeElement
  if (!typing.value || !isTextField(target)) return
  const body = shortViewport.value ? dialogEl.value : target.closest('.ledger-slip-body') || scrollBody.value
  if (!body?.contains(target)) return
  const search = target.closest('.search-field')
  if (search) body.scrollTop += search.getBoundingClientRect().top - body.getBoundingClientRect().top - 10
  else {
    const rect = target.getBoundingClientRect(), bounds = body.getBoundingClientRect()
    body.scrollTop += rect.top + rect.height / 2 - bounds.top - bounds.height / 2
  }
}
watch(() => viewportStyle.value['--modal-viewport-height'], checkTyping, { flush: 'post' })
watch([mode, isPhone], () => { fullHeight = 0; typing.value = false; checkTyping() })
function finishTyping(event) {
  if (!slipSheet.value || event.isComposing || !isTextField(event.target)) return
  event.preventDefault()
  event.target.blur()
}
const lockNotice = ref(null)
const manualButton = ref(null)
const reportButton = ref(null)
const fileInput = ref(null)
const reportText = ref('')
const fileName = ref('')
const readingFile = ref(false)
const showPaste = ref(false)
const dragActive = ref(false)
const rows = ref([])
const previewed = ref(false)
const pendingDocument = ref(null)
const officialUse = ref(null)
const annotationPreview = ref(null)
const annotationDocument = ref(null)
const pendingAnnotationRevision = ref(null)
const annotationResult = ref(false)
let previewSeq = 0
const search = ref('')
const rarity = ref(0)
const agentProf = ref('')
const failedImages = ref(new Set())
const expandedRows = ref(new Set())
const ownLocked = computed(() => busy.value || checkingBaseline.value || quickSaving.value || !!pendingDocument.value)
const locked = computed(() => ownLocked.value || props.resourceBusy)
const manualFieldsDisabled = computed(() => locked.value || !!result.value || !!officialUse.value?.rewardRejected || props.disabled || !!snapshotBackfill.value && catalogLoading.value)
const closeLockMessage = computed(() => {
  if (props.resourceBusy) return '正在保存使用或兑换，请先确认结果。'
  if (checkingBaseline.value) return '正在核对奖励库存盘点，请等待完成。'
  if (busy.value) return '正在提交本次入账，请等待完成后再关闭工作台。'
  if (pendingDocument.value && officialUse.value?.completed) return '鸡炙已扣减，请原样重试公务奖励入账后再关闭。'
  if (pendingDocument.value) return '上次提交结果未确认，请先原样重试；为避免重复入账，当前工作台暂不能关闭。'
  return ''
})
const selectableCount = computed(() => rows.value.filter(row => !row.error).length)
const selectedRecords = computed(() => rows.value.filter(row => row.selected && !row.error).map(row => row.record))
const dispatchAnnotation = computed(() => mode.value === 'manual' && !manual.value.presets.length && manual.value.channel === '派遣-寿春' && manual.value.dispatchPurpose === 'annotation')
const showDispatchPurposeHelp = computed(() => !ledgerMode.value || dispatchAnnotation.value)
const dispatchPurposeDescription = computed(() => {
  if (dispatchAnnotation.value && error.value && !pendingDocument.value) return 'dispatch-purpose-help dispatch-purpose-error'
  return showDispatchPurposeHelp.value ? 'dispatch-purpose-help' : undefined
})
const ledgerConfirmation = computed(() => previewed.value && !result.value && (dispatchAnnotation.value || !!pendingDocument.value && !busy.value))
const confirmationDisabled = computed(() => busy.value || (props.disabled && !officialUse.value) || !selectedRecords.value.length || selectedRecords.value.length > 1000)
const confirmationLabel = computed(() => busy.value ? '正在提交…' : pendingDocument.value ? (officialUse.value ? '原样重试' : '原样重试补录') : `${mode.value === 'report' ? '确认补传' : '确认补录'} ${selectedRecords.value.length} 条`)
const channelIcons = { bird: Bird, flower: Flower2, scroll: ScrollText, book: BookOpen, clipboard: ListChecks, pencil: Pencil }
const qualities = [{ id: 0, label: '全部' }, { id: 5, label: '金' }, { id: 4, label: '紫' }, { id: 3, label: '蓝' }]
let fileReadSeq = 0
let disposed = false
let trainingSelectionKey = 0
function localRewardTime(date = new Date()) {
  const local = new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString()
  return { date: local.slice(0, 10), clock: local.slice(11, 19) }
}
function preferenceKey() {
  const user = auth.userInfo?.id
  return user && props.accountId ? `yuanhub:inventory:reward-entry:${encodeURIComponent(user)}:${encodeURIComponent(props.accountId)}` : ''
}
function readPreferences() {
  const key = preferenceKey()
  if (!key) return {}
  try {
    const data = JSON.parse(localStorage.getItem(key))
    if (!ledgerChannels.value.some(channel => channel.id === data?.channel) || !data.recent || typeof data.recent !== 'object' || Array.isArray(data.recent)) return {}
    const recent = {}
    for (const { id } of ledgerChannels.value) {
      const keys = data.recent[id]
      if (Array.isArray(keys) && keys.length <= 8 && keys.every(key => typeof key === 'string' && /^(item|agent):.+$/.test(key))) recent[id] = keys
    }
    return { channel: data.channel, recent }
  } catch { return {} }
}
const recentRewards = shallowRef({})
function freshManual() {
  const channel = props.compactDaily ? '手动补录' : props.compact ? '' : '派遣-洛阳'
  return { ...localRewardTime(), channel, customChannel: props.compact ? '手动记录' : '', entityType: 'item', stamina: {}, entries: [], presets: [], whiteCoinPurpose: '', dispatchPurpose: 'income', training: freshTraining(), jizhiQuantity: '' }
}
function freshTrainingSelection() { return { key: ++trainingSelectionKey, groupId: '', level: '', runs: '1' } }
function trainingUnavailableReason(channel, game) {
  return channel === OFFICIAL_AFFAIRS_CHANNEL || channel === MAIN_STAGE_CHANNEL
    ? officialAffairsUnavailableReason(game, channel)
    : trainingRewardUnavailableReason(game)
}
function freshTraining(channel = '历练') {
  return { mode: trainingUnavailableReason(channel, props.game) ? 'materials' : 'runs', selections: [], draft: freshTrainingSelection(), dirty: false, editingKey: null, notice: '', replacePrompt: false }
}
const manual = ref(freshManual())
const customChannelInputId = useId()
const customChannelInput = ref(null)
const customEditing = ref(false)
const customChannelPreset = computed(() => {
  if (customEditing.value) return '__custom__'
  const name = manual.value.customChannel.trim()
  return CUSTOM_REWARD_CHANNEL_PRESETS.includes(name) ? name : '__custom__'
})
const customChannelText = computed({
  get: () => customChannelPreset.value === '__custom__' ? manual.value.customChannel : '',
  set(value) {
    customEditing.value = true
    manual.value.customChannel = value
    clearPreview()
  },
})
const customChannelPlaceholder = computed(() => {
  if (customChannelPreset.value !== '__custom__') return '或自己填'
  return slipSheet.value ? '填写来源' : '填写这笔奖励的来源'
})
const officialAffairs = computed(() => manual.value.channel === OFFICIAL_AFFAIRS_CHANNEL)
const mainStage = computed(() => manual.value.channel === MAIN_STAGE_CHANNEL)
const fixedRewardStages = computed(() => officialAffairs.value || mainStage.value)
const trainingChannel = computed(() => manual.value.channel === '历练' || fixedRewardStages.value)
const officialAffairsActive = computed(() => mode.value === 'manual' && !dailyMode.value && operation.value === 'gain' && officialAffairs.value)
const officialCostInputId = useId()
const officialCostStatusId = useId()
const officialCostDisabled = computed(() => manualFieldsDisabled.value || !!officialUse.value)
const officialStock = ref(null)
const officialStockLoading = ref(false)
const officialStockError = ref('')
let officialStockSeq = 0
async function loadOfficialStock() {
  const seq = ++officialStockSeq
  const account = props.accountId, game = props.game, user = String(auth.userInfo?.id || '')
  officialStock.value = null
  officialStockError.value = ''
  officialStockLoading.value = false
  if (!officialAffairsActive.value || !account || !user) return
  officialStockLoading.value = true
  const current = () => !disposed && seq === officialStockSeq && officialAffairsActive.value && props.accountId === account && props.game === game && String(auth.userInfo?.id || '') === user
  try {
    const data = await getDrawResources(account, user)
    if (!current()) return
    if (data?.account_id !== account || data.game !== game || !Number.isSafeInteger(data.inventory_revision) || data.inventory_revision < 0) throw new Error('库存上下文不匹配')
    officialStock.value = data
  } catch {
    if (current()) officialStockError.value = '鸡炙库存读取失败，可重试读取或只记录公务奖励。'
  } finally {
    if (current()) officialStockLoading.value = false
  }
}
watch([officialAffairsActive, () => props.accountId, () => props.game, () => auth.userInfo?.id], loadOfficialStock)
const ledgerTimeBaseline = ref({ date: manual.value.date, clock: manual.value.clock })
const channelNotice = ref('')
const rewardReceipt = ref(null)
const currentChannelLabel = computed(() => ledgerChannels.value.find(channel => channel.id === manual.value.channel)?.label || manual.value.channel)
const ledgerClock = computed(() => slipSheet.value && editingLedgerTime.value ? manual.value.clock.split(':').slice(0, 2).join(':') + ':00' : manual.value.clock)
const ledgerTime = computed(previous => {
  const { date, clock } = manual.value
  let timestamp
  try { timestamp = Date.parse(manualRewardTimestamp(date, clock)) }
  catch {
    const label = slipSheet.value ? entryTimeLabel(manual.value, previous?.label) : [date, clock].filter(Boolean).join(' ')
    return { label: label || '待填写', isNow: false }
  }
  const base = snapshotBackfill.value ? snapshotBackfill.value.now : ledgerTimeBaseline.value
  const baseline = base ? Date.parse(`${base.date}T${base.clock}`) : NaN
  const [, month, day] = date.split('-')
  return { label: `${Number(month)}月${Number(day)}日 ${snapshotBackfill.value ? clock : clock.slice(0, 5)}`, isNow: timestamp === baseline }
})
const ledgerBackfillSelected = computed(() => editingLedgerTime.value || !ledgerTime.value.isNow)
const snapshotTimestamp = computed(() => {
  const backfill = snapshotBackfill.value
  if (!backfill) return null
  const { date, clock } = manual.value
  if (!backfill.now && date === backfill.date && clock === backfill.clock) return backfill.defaultAt
  try { return manualRewardTimestamp(date, clock) } catch { return null }
})
const snapshotAfterCount = computed(() => Date.parse(snapshotTimestamp.value) > Date.parse(snapshotBackfill.value?.effectiveAt))
const snapshotUncovered = computed(() => {
  if (!snapshotAfterCount.value || !snapshotStock.value) return 0
  const stock = snapshotStock.value.find(type => type.entity_type === 'agent')
  const fullAt = Date.parse(stock?.full_baseline_at) || -Infinity
  const at = Date.parse(snapshotTimestamp.value)
  return manual.value.entries.filter(entry => at > Math.max(fullAt, Date.parse(stock?.entries?.[entry.id]?.listed_baseline_at) || -Infinity)).length
})
const snapshotStockNote = computed(() => {
  if (!snapshotTimestamp.value) return '请填写有效的发生时间。'
  if (Date.parse(snapshotTimestamp.value) <= Date.parse(snapshotBackfill.value.previousAt)) return '发生时间须晚于上次盘点。'
  if (snapshotAfterCount.value && snapshotStockError.value) return '未能核对当前库存。'
  if (snapshotAfterCount.value && !snapshotStock.value) return '正在核对最近一次盘点…'
  if (!snapshotUncovered.value) return snapshotAfterCount.value
    ? '只补记录，不重复增加库存。时间晚于本次盘点，不计入本次差额。'
    : '只补记录，不重复增加库存。'
  const change = snapshotUncovered.value === manual.value.entries.length ? '会增加当前库存。' : '会增加部分心纸的当前库存。'
  return `所填时间晚于最近一次相关盘点，${dispatchAnnotation.value ? '改选「增加库存」后，' : ''}${change}`
})
const snapshotSaveBlocked = computed(() => !!snapshotBackfill.value && (!manual.value.channel ||
  !snapshotTimestamp.value || Date.parse(snapshotTimestamp.value) <= Date.parse(snapshotBackfill.value.previousAt) ||
  snapshotAfterCount.value && (!snapshotStock.value || dispatchAnnotation.value && snapshotUncovered.value > 0)))
const protectedReward = computed(() => dispatchAnnotation.value || (!!snapshotBackfill.value &&
  (!snapshotAfterCount.value || !!snapshotStock.value && !snapshotUncovered.value)))
function validateOfficialCost() {
  if (!officialAffairsActive.value || !manual.value.jizhiQuantity.trim()) return null
  if (officialStockLoading.value) throw new Error('正在读取鸡炙库存，请稍后再保存。')
  if (!officialStock.value) throw new Error(officialStockError.value || '请先读取鸡炙库存。')
  const draft = { action: 'use', ticketId: 'jizhi', quantity: manual.value.jizhiQuantity, channel: OFFICIAL_AFFAIRS_CHANNEL }
  const [row] = drawResourcePreview(draft, officialStock.value.balances)
  let occurredAt
  if (ledgerBackfillSelected.value) {
    occurredAt = manualRewardTimestamp(manual.value.date, ledgerClock.value)
    const time = Date.parse(occurredAt)
    const cutoff = drawBackfillCutoff(draft, officialStock.value.earliest_backfill_at)
    if (time > Date.now()) throw new Error('鸡炙消耗时间不能晚于现在。')
    if (cutoff === null) throw new Error('无法确定鸡炙补录范围，请重新读取库存。')
    if (time <= cutoff) throw new Error('鸡炙消耗时间须晚于鸡炙最近一次盘点或变动。')
  }
  return { row, occurredAt }
}
const officialCostPreview = computed(() => {
  if (officialUse.value) return { row: officialUse.value.row }
  try { return validateOfficialCost() || {} }
  catch (err) { return { error: err.message } }
})
const officialCostRow = computed(() => officialCostPreview.value.row)
const officialCostError = computed(() => officialCostPreview.value.error)
async function restoreLedgerNow() {
  const now = snapshotBackfill.value ? (snapshotBackfill.value.now = localRewardTime()) : ledgerTimeBaseline.value
  Object.assign(manual.value, now)
  editingLedgerTime.value = false
  clearPreview()
  await nextTick()
  ledgerTimeButton.value?.focus({ preventScroll: true })
}
function editLedgerTime() {
  editingLedgerTime.value = true
  if (snapshotBackfill.value) snapshotBackfill.value.now = null
}
switchDraftBaseline = JSON.stringify(manual.value)
function resetManual() {
  customEditing.value = false
  resetChannelNotice()
  screenshotStamina.clear()
  resetReports()
  screenshotEntry.value?.reset()
  manual.value = freshManual(); monthlyTierTouched = false; channelNotice.value = ''
  officialUse.value = null
  editingLedgerTime.value = false
  if (dailyMode.value) {
    manual.value.channel = '手动补录'
    if (props.compactDaily) manual.value.whiteCoinPurpose = 'income'
    dailyDraftBaseline = JSON.stringify(manual.value)
  } else {
    ledgerTimeBaseline.value = { date: manual.value.date, clock: manual.value.clock }
    switchDraftBaseline = JSON.stringify(manual.value)
  }
}
const trainingUnavailable = computed(() => trainingUnavailableReason(manual.value.channel, props.game))
const trainingGroups = computed(() => officialAffairs.value ? OFFICIAL_AFFAIRS_GROUPS : TRAINING_REWARD_GROUPS)
const trainingRunsLabel = computed(() => officialAffairs.value ? '按档位填写' : '按次数填写')
const trainingRunsFieldLabel = computed(() => mainStage.value ? '扫荡次数' : '完成次数')
const experienceTraining = computed(() => manual.value.training.draft.groupId === 'experience')
const trainingLevelLabel = computed(() => officialAffairs.value || experienceTraining.value ? '档位' : '关卡')
const commonTrainingLevels = ref([...DEFAULT_TRAINING_REWARD_LEVELS])
const showAllTrainingLevels = ref(false)
const trainingLevelNotice = ref('')
function trainingLevelStorageKey() { return `yuanhub:inventory:training-levels:${encodeURIComponent(props.accountId)}:${encodeURIComponent(props.game)}` }
function loadTrainingLevelPreference() {
  commonTrainingLevels.value = [...DEFAULT_TRAINING_REWARD_LEVELS]
  showAllTrainingLevels.value = false
  trainingLevelNotice.value = ''
  if (!props.accountId || trainingUnavailable.value) return
  try {
    const raw = localStorage.getItem(trainingLevelStorageKey())
    if (raw === null) return
    const saved = JSON.parse(raw)
    if (!Array.isArray(saved) || !saved.length || !saved.every(level => TRAINING_REWARD_LEVELS.includes(level))) throw new TypeError('Invalid training levels')
    commonTrainingLevels.value = [...new Set(saved)].sort((a, b) => a - b)
  } catch (_) { trainingLevelNotice.value = '无法读取常用关卡设置，已恢复默认；本次仍可调整。' }
}
function changeCommonTrainingLevel(level, selected) {
  if (locked.value || result.value || props.disabled || !props.accountId) return
  if (!selected && commonTrainingLevels.value.length === 1) return
  commonTrainingLevels.value = TRAINING_REWARD_LEVELS.filter(item => item === level ? selected : commonTrainingLevels.value.includes(item))
  try {
    localStorage.setItem(trainingLevelStorageKey(), JSON.stringify(commonTrainingLevels.value))
    trainingLevelNotice.value = ''
  } catch (_) { trainingLevelNotice.value = '无法保存到当前浏览器，常用关卡仅在本次页面内生效。' }
}
function trainingLevelOptions(selectedLevel) {
  if (mainStage.value) return MAIN_STAGE_REWARD_STAGES.map(stage => stage.level)
  if (officialAffairs.value) return trainingGroups.value.find(group => group.id === manual.value.training.draft.groupId)?.stages.map(stage => stage.level) || []
  if (experienceTraining.value) return TRAINING_REWARD_GROUPS.find(group => group.id === 'experience').stages.map(stage => stage.level)
  if (slipSheet.value) return TRAINING_REWARD_LEVELS
  return TRAINING_REWARD_LEVELS.filter(level => showAllTrainingLevels.value || commonTrainingLevels.value.includes(level) || selectedLevel === level)
}
function trainingOptionLabel(level) {
  const label = trainingStageLabel(manual.value.training.draft.groupId, level)
  if (fixedRewardStages.value || experienceTraining.value) return label
  const common = commonTrainingLevels.value.includes(level)
  if (slipSheet.value) return common ? label + ' 常用' : label
  return !showAllTrainingLevels.value && !common ? label + '（当前选择）' : label
}
function trainingStageLabel(groupId, level) {
  if (fixedRewardStages.value) {
    const stages = mainStage.value ? MAIN_STAGE_REWARD_STAGES : trainingGroups.value.find(group => group.id === groupId)?.stages
    const stage = stages?.find(stage => stage.level === level)
    return stage ? officialAffairsStageLabel(stage) : ''
  }
  if (groupId === 'experience') return TRAINING_REWARD_GROUPS.find(group => group.id === groupId).stages.find(stage => stage.level === level)?.name || ''
  return `第 ${level} 关`
}
loadTrainingLevelPreference()
const trainingByRuns = computed(() => trainingChannel.value && manual.value.training.mode === 'runs')
// 已有记录时，下一关没选好就不参与计算，避免合计突然清空。
const trainingPending = computed(() => {
  const { dirty, selections, editingKey, draft } = manual.value.training
  return !selections.length || dirty && (!slipSheet.value || editingKey != null || !!draft.level)
})
const trainingDraftIsExtra = computed(() => slipSheet.value && manual.value.training.editingKey == null && trainingPending.value && !!trainingDraftResult.value.entries.length)
const trainingRecordCount = computed(() => manual.value.training.selections.length + (trainingDraftIsExtra.value ? 1 : 0))
const trainingRows = computed(() => {
  const { selections, editingKey, draft } = manual.value.training
  if (!slipSheet.value || editingKey == null || trainingDraftResult.value.error) return selections
  return selections.map(row => row.key === editingKey ? draft : row)
})
const trainingDraftResult = computed(() => {
  const calculate = fixedRewardStages.value ? calculateOfficialAffairsRewards : calculateTrainingRewards
  try { return calculate({ game: props.game, ...manual.value.training.draft, entities: entities.value, channel: manual.value.channel }) }
  catch (err) { return { entries: [], error: err.message, field: err.field } }
})
const trainingCalculation = computed(() => {
  if (!trainingByRuns.value) return { entries: [] }
  try {
    const training = manual.value.training
    const selections = training.selections.filter(selection => selection.key !== training.editingKey).map(selection => ({ ...selection }))
    const calculate = fixedRewardStages.value ? calculateOfficialAffairsRewardBatch : calculateTrainingRewardBatch
    if (trainingPending.value) {
      if (trainingDraftResult.value.error) {
        if (!slipSheet.value || !training.selections.length) return trainingDraftResult.value
        const previous = calculate({ game: props.game, selections: training.selections, entities: entities.value, channel: manual.value.channel })
        return { ...trainingDraftResult.value, entries: previous.entries }
      }
      const draft = { ...training.draft, runs: trainingDraftResult.value.runs }
      const existing = selections.find(selection => selection.groupId === draft.groupId && selection.level === draft.level)
      if (existing) existing.runs = Number(existing.runs) + draft.runs
      else {
        const editingIndex = training.selections.findIndex(selection => selection.key === training.editingKey)
        selections.splice(editingIndex < 0 ? selections.length : editingIndex, 0, draft)
      }
    }
    return { ...calculate({ game: props.game, selections, entities: entities.value, channel: manual.value.channel }), selections }
  } catch (err) { return { entries: [], error: err.message, field: err.field } }
})
const trainingInputError = computed(() => trainingPending.value ? trainingCalculation.value : {})
const trainingErrorTarget = computed(() => `training-${trainingCalculation.value.field}`)
const basketEntries = computed(() => trainingByRuns.value ? trainingCalculation.value.entries : manual.value.presets.length ? manual.value.presets : manual.value.entries)
const basketTotal = computed(() => {
  let total = 0
  for (const entry of basketEntries.value) {
    const count = Number(entry.count)
    if (!/^\d+$/.test(String(entry.count)) || count < 1 || count > 2147483647) return '—'
    total += count
  }
  return total.toLocaleString()
})
const savedRecord = shallowRef(null)
const undoError = ref('')
const cardActions = computed(() => !!result.value && slipSheet.value && !!reportPrompt.value)
const savedInPlace = computed(() => !!savedRecord.value && !!result.value)
const savedLabel = computed(() => {
  const time = ledgerBackfillSelected.value ? ' ' + ledgerTime.value.label : ''
  if (annotationResult.value || result.value.history_only === result.value.accepted) return '已补记录' + time + '，库存未增加'
  return '已记好' + time + (result.value.history_only ? '，部分只补记录' : '')
})
const ledgerSaveHint = computed(() => {
  if (busy.value || checkingBaseline.value) return ''
  if (result.value) return slipSheet.value ? '' : '本次记录已处理。'
  if (props.disabled) return '选择可用账号后可保存。'
  const missing = screenshotEntry.value?.missing, unread = screenshotEntry.value?.missingStamina
  const parts = [missing && `${missing} 种奖励没填数量`, unread && `${unread} 笔体力没填`].filter(Boolean)
  if (parts.length) return `还有 ${parts.join('、')}，保存时不会记入`
  return ''
})
const dailyRewardTotal = computed(() => {
  const totals = new Map()
  for (const entry of manual.value.presets) {
    const count = Number(entry.count)
    if (!Number.isInteger(count) || count < 1) return '—'
    totals.set(entry.itemName, (totals.get(entry.itemName) || 0) + count)
  }
  return [...totals].map(([name, count]) => `${count} ${name}`).join('、')
})
const liveDailyDay = ref(businessDate())
const dailyDate = computed(() => {
  if (props.compactDaily && quickPanel.value !== 'history') return liveDailyDay.value
  try { return businessDate(manualRewardTimestamp(manual.value.date, manual.value.clock)) }
  catch (_) { return '' }
})
let lastDailyRead = 0
let dailyStatusKey = ''
async function loadDailyStatus(fresh = false) {
  const seq = ++dailyStatusSeq, account = props.accountId, game = props.game, day = dailyDate.value
  const user = String(auth.userInfo?.id || ''), daily = dailyMode.value
  const key = JSON.stringify([user, account, game, day, mode.value, daily])
  if (key !== dailyStatusKey) {
    dailyStatusKey = key
    dailySettled.value = !!account && hasRestoredRead(user, 'daily', account)
    dailyRecorded.value = new Set()
    mailboxMonthlyCoins.value = null
  }
  dailyStatusError.value = ''
  if (mode.value !== 'manual' || !account || !day || !user) { dailyLoading.value = false; return }
  lastDailyRead = Date.now()
  dailyLoading.value = true
  const current = () => !disposed && seq === dailyStatusSeq && props.accountId === account && props.game === game && dailyDate.value === day && mode.value === 'manual' && dailyMode.value === daily && String(auth.userInfo?.id || '') === user
  try {
    const mail = await getMailboxDailyStatus(account, user, day, { fresh: fresh === true,
      onRevalidated: props.compactDaily ? () => { if (current()) void loadDailyStatus() } : undefined })
    if (!current()) return
    if (!mail || typeof mail.monthly_claimed !== 'boolean' ||
      !(mail.monthly_coins === null || Number.isInteger(mail.monthly_coins) && mail.monthly_coins >= 0)) {
      throw new Error('邮件领取状态不完整')
    }
    let presets = mail.recorded_presets
    if (!Object.hasOwn(mail, 'recorded_presets')) {
      const ids = new Set(), cursors = new Set()
      let cursor
      const from = businessDayStartIso(day), to = nextBusinessDayStartIso(day)
      if (daily) do {
        const page = await listRecords({ accountId: account, entityType: 'item', from, to, cursor, limit: 100 }, { expectedUserId: user, fresh: true })
        if (!current()) return
        if (!Array.isArray(page?.items)) throw new Error('无法读取日常记录')
        for (const record of page.items) {
          const at = Date.parse(record?.effective_at)
          if (typeof record?.record_id !== 'string' || !Number.isFinite(at)) throw new Error('日常记录格式异常')
          if (at >= Date.parse(from) && at < Date.parse(to)) ids.add(record.record_id)
        }
        cursor = page.next_cursor
        if (cursor && cursors.has(cursor)) throw new Error('日常记录分页异常')
        cursors.add(cursor)
      } while (cursor)
      presets = DAILY_REWARD_PRESETS.filter(preset => ids.has(dailyRewardRecordId(preset.id, businessDayStartIso(day)))).map(preset => preset.id)
    }
    if (!Array.isArray(presets) || !presets.every(id => DAILY_REWARD_PRESETS.some(preset => preset.id === id))) {
      throw new Error('日常记录状态不完整')
    }
    dailyRecorded.value = new Set(presets)
    if (mail.monthly_claimed) dailyRecorded.value.add('monthly-card')
    mailboxMonthlyCoins.value = mail.monthly_coins || null

    if (!pendingDocument.value && !result.value && !quickPanel.value) {
      manual.value.presets = manual.value.presets.filter(preset => !dailyRecorded.value.has(preset.id)).map(preset => preset.id === 'monthly-card' && mailboxMonthlyCoins.value ? { ...preset, count: mailboxMonthlyCoins.value } : preset)
    }
  } catch (error) {
    if (current()) {
      if ([401, 403, 404].includes(error?.status)) { dailyRecorded.value = new Set(); mailboxMonthlyCoins.value = null }
      dailyStatusError.value = '已记录状态读取失败，请重试后再打卡。'
    }
  } finally {
    if (current()) {
      dailyLoading.value = false
      dailySettled.value = true
    }
  }
}
let refreshTimer, dayTimer
let refreshQueued = false
const monthlyQueued = ref(false)
function queueDailyRefresh(monthly = false) {
  if (mode.value !== 'manual' || !props.accountId) return
  ++dailyStatusSeq
  refreshQueued = true
  monthlyQueued.value ||= monthly
  dailyLoading.value = true
  flushDailyRefresh()
}
function flushDailyRefresh() {
  if (!refreshQueued || props.disabled || locked.value || refreshTimer || document.visibilityState === 'hidden') return
  refreshTimer = setTimeout(() => {
    refreshTimer = undefined
    if (props.disabled || locked.value || document.visibilityState === 'hidden') return
    refreshQueued = false
    void loadDailyStatus(true)
    if (monthlyQueued.value && !quickPanel.value) {
      monthlyQueued.value = false
      if (props.compactDaily) {
        void loadMonthlyPreference()
        if (!result.value && !manual.value.presets.some(preset => preset.id === 'daily-zhuyu')) void loadDailyZhuyuPreference()
      }
    }
  }, 100)
}
function refreshMailboxDaily(event) {
  if (event?.detail && (event.detail.accountId !== props.accountId || event.detail.userId !== String(auth.userInfo?.id || ''))) return
  if (event?.detail?.source !== 'reward') queueDailyRefresh()
}
function refreshVisibleDaily() {
  if (document.visibilityState !== 'visible') return
  const crossedDay = liveDailyDay.value !== businessDate()
  scheduleDailyBoundary()
  if (crossedDay || Date.now() - lastDailyRead >= (hasLiveAccountEvents(props.accountId) ? 30_000 : 1_000)) queueDailyRefresh(true)
  else flushDailyRefresh()
}
function scheduleDailyBoundary() {
  clearTimeout(dayTimer)
  if (!props.compactDaily) return
  const day = businessDate()
  if (day !== liveDailyDay.value && !quickPanel.value && !locked.value && !manual.value.presets.length && !result.value) {
    const now = freshManual()
    manual.value.date = now.date; manual.value.clock = now.clock
    dailyDraftBaseline = JSON.stringify(manual.value)
  }
  liveDailyDay.value = day
  dayTimer = setTimeout(scheduleDailyBoundary, Math.max(1, Date.parse(nextBusinessDayStartIso(liveDailyDay.value)) - Date.now()))
}
const unsubscribeDaily = subscribeAccountEvents(message => {
  const { event, data } = message
  if (data?.preview || data?.account_id !== props.accountId) return
  if (event === 'account_stream_open' && data.reconnected) queueDailyRefresh(true)
  if (['operator_training_workspace', 'daily_zhuyu_preference_changed'].includes(event) && props.compactDaily) queueDailyRefresh(true)
  if (['inventory_changed', 'mailbox_changed'].includes(event) || event === 'inventory_import' && data.accepted > 0) queueDailyRefresh()
})
watch(locked, flushDailyRefresh)
watch(quickPanel, panel => { if (!panel && monthlyQueued.value) queueDailyRefresh(true) })
watch(() => props.disabled, value => { if (!value) flushDailyRefresh() })
watch([dailyDate, dailyMode, mode, () => props.accountId, () => props.game, () => auth.userInfo?.id], loadDailyStatus)
let quickCountsDay = dailyDate.value
watch(dailyDate, day => {
  if (!day) return
  if (quickCountsDay && day !== quickCountsDay && !pendingDocument.value) quickCounts.value = {}
  quickCountsDay = day
})
function openQuickEdit(preset) {
  if (locked.value || props.disabled) return
  if (result.value) { startNext(); preset = dailyPresets.value.find(entry => entry.id === preset.id) }
  quickEdit.value = { ...preset, count: manual.value.presets.find(entry => entry.id === preset.id)?.count ?? preset.count, tier: monthlyTier.value }
  quickEditCloudMonthlyTier = cloudMonthlyTier
  quickEditBaseline = JSON.stringify(quickEdit.value); quickEditError.value = ''; quickPanel.value = 'edit'
}
async function saveQuickEdit() {
  if (locked.value || props.disabled || dailyLoading.value || dailyStatusError.value || !quickEdit.value) return
  const edit = quickEdit.value, account = props.accountId
  const token = edit.id === 'monthly-card' ? ++monthlyPreferenceSeq : monthlyPreferenceSeq
  const count = Number(edit.count), min = edit.id === 'monthly-card' && edit.tier === 'none' ? 0 : 1
  if (!/^\d+$/.test(String(edit.count)) || !Number.isInteger(count) || count < min || count > 2147483647 || min === 0 && count !== 0) { quickEditError.value = '请输入有效的整数数量'; return }
  quickSaving.value = true; quickEditError.value = ''
  try {
    const catalog = await getRewardCatalog()
    if (disposed || props.accountId !== account || token !== monthlyPreferenceSeq || props.disabled) return
    if (!catalog.some(entity => entity.entity_type === 'item' && entity.id === edit.itemId)) throw new Error('该奖励已不在最新目录中')
    if (edit.id === 'monthly-card') {
      const workspace = workspaceFromRemote(await getTrainingWorkspace(account, { fresh: true }), account)
      if (disposed || props.accountId !== account || token !== monthlyPreferenceSeq) return
      if (quickEditCloudMonthlyTier !== undefined && (workspace.staminaSources?.monthlyCard.tier ?? null) !== quickEditCloudMonthlyTier) {
        monthlyQueued.value = true
        quickEditError.value = '云端月卡设置已变更，请关闭后重新打开编辑。'
        return
      }
      const sources = workspace.staminaSources || emptyStaminaSources()
      const body = workspaceBody({ ...workspace, staminaSources: { ...sources, monthlyCard: { ...sources.monthlyCard, tier: edit.tier } } })
      const saved = workspaceFromRemote(await putTrainingWorkspace(account, body), account)
      if (disposed || props.accountId !== account || token !== monthlyPreferenceSeq) return
      cloudMonthlyTier = saved.staminaSources?.monthlyCard.tier ?? null
      monthlyTier.value = edit.tier; monthlyTierTouched = true; monthlyReady.value = true; monthlyPreferenceNote.value = ''
    }
    if (edit.id === 'daily-zhuyu') {
      const user = auth.userInfo?.id, game = props.game, seq = dailyZhuyuSeq
      if (!dailyZhuyuReady.value || !user) throw new Error('请先读取云端茱萸记账设置')
      const saved = await saveDailyZhuyuPreference(account, user, game, dailyZhuyuCloud.value, edit.itemId)
      if (disposed || seq !== dailyZhuyuSeq || props.accountId !== account || props.game !== game || auth.userInfo?.id !== user) return
      if (saved.account_id !== account || saved.game !== game || saved.preference !== edit.itemId) throw new Error('设置结果无法确认，请重试')
      dailyZhuyuCloud.value = saved.preference; dailyZhuyuItem.value = saved.preference
    }
    quickCounts.value[edit.id] = count
    const selected = manual.value.presets.find(entry => entry.id === edit.id)
    if (selected) { if (!count) removeReward(edit.id); else { selected.count = count; selected.itemId = edit.itemId; selected.itemName = itemName(edit.itemId, edit.itemName); selected.name = `${selected.itemName} · ${selected.channel}` } }
    clearPreview(); quickPanel.value = ''; quickEdit.value = null
  } catch (err) {
    if (!disposed && props.accountId === account && token === monthlyPreferenceSeq) {
      quickEditError.value = err.status === 409 ? '设置已在其他页面变更，已重新读取；请核对后再保存。' : rewardErrorMessage(err.message || '设置保存失败，请重试')
      if (err.status === 409 && edit.id === 'daily-zhuyu') {
        await loadDailyZhuyuPreference()
        if (!dailyZhuyuReady.value) quickEditError.value = '设置已在其他页面变更；读取失败，请关闭后重试。'
      }
    }
  } finally { if (token === monthlyPreferenceSeq) quickSaving.value = false }
}
function openQuickHistory() {
  if (locked.value || props.disabled) return
  if (result.value) startNext()
  quickOrdinaryBaseline = dailyDraftBaseline
  ordinaryDraft = manual.value
  resetManual(); manual.value.whiteCoinPurpose = 'annotation'; dailyDraftBaseline = JSON.stringify(manual.value)
  clearPreview(); quickPanel.value = 'history'
}
async function closeQuickPanel() {
  if (locked.value) return
  const account = props.accountId, panel = quickPanel.value
  const dirty = panel === 'edit' ? JSON.stringify(quickEdit.value) !== quickEditBaseline : !result.value && JSON.stringify(manual.value) !== dailyDraftBaseline
  if (dirty && !(await dialog.confirm({ title: '放弃未保存的输入？', message: '已保存的数据不受影响。', confirmText: '放弃输入', cancelText: '继续填写' }))) return
  if (locked.value || props.accountId !== account || panel !== quickPanel.value) return
  if (panel === 'history') {
    if (result.value) quickCounts.value = {}
    manual.value = ordinaryDraft; ordinaryDraft = null; clearPreview(); dailyDraftBaseline = quickOrdinaryBaseline
  }
  quickPanel.value = ''; quickEdit.value = null
}
function toggleQuickPreset(preset) {
  if (result.value) { startNext(); preset = dailyPresets.value.find(entry => entry.id === preset.id) }
  if (preset.id === 'daily-zhuyu') dailyZhuyuSelectionNote.value = ''
  const purpose = manual.value.whiteCoinPurpose || 'income'
  selectDailyPreset(preset)
  manual.value.whiteCoinPurpose = purpose
}
function clearDailySelection() {
  manual.value.presets = []
  dailyZhuyuSelectionNote.value = ''
  clearPreview()
}
function captureRewardSubmission() {
  const targetAccount = props.accountId
  const targetGame = props.game
  const targetUser = auth.userInfo?.id
  const generation = auth.sessionGeneration
  const targetDraft = manual.value
  const current = () => !disposed && props.accountId === targetAccount && props.game === targetGame &&
    auth.userInfo?.id === targetUser && auth.sessionGeneration === generation && manual.value === targetDraft
  return { targetAccount, targetGame, targetDraft, current, requestOptions: { expectedUserId: String(targetUser || '') } }
}
async function submitQuick() {
  slipOpen.value = false
  const token = dailyStatusSeq
  if (!await confirmDisplayedReads(props.accountId, ['daily', 'operator', 'inventory']) || disposed || token !== dailyStatusSeq) return
  if (locked.value || props.disabled || result.value) return
  const submission = captureRewardSubmission()
  await previewManual(submission)
  if (submission.current() && previewed.value && selectedRecords.value.length && !error.value && !dispatchAnnotation.value) await submitReward(submission)
}
async function submitDaily() {
  if (props.compactDaily && pendingDocument.value) return submit()
  const token = dailyStatusSeq
  if (!await confirmDisplayedReads(props.accountId, ['daily', 'operator', 'inventory']) || disposed || token !== dailyStatusSeq) return
  if (unconfirmedZhuyu.value) { error.value = '请先重新读取茱萸记账设置，或取消选择每日茱萸。'; return }
  if (dailyLoading.value || dailyStatusError.value || locked.value || props.disabled || result.value || props.compactDaily && !manual.value.presets.length) return
  if (props.compactDaily && quickPanel.value !== 'history' && manual.value.whiteCoinPurpose === 'income') {
    const now = freshManual()
    const day = businessDate(manualRewardTimestamp(now.date, now.clock))
    if (day !== businessDate(manualRewardTimestamp(manual.value.date, manual.value.clock))) {
      manual.value.date = now.date; manual.value.clock = now.clock
      if (day !== liveDailyDay.value) scheduleDailyBoundary()
      queueDailyRefresh()
      error.value = '游戏日已切换，请核对所选奖励后再提交。'
      return
    }
    manual.value.date = now.date; manual.value.clock = now.clock
  }
  const submission = captureRewardSubmission()
  await previewManual(submission)
  if (submission.current() && dailyMode.value && previewed.value && selectedRecords.value.length && !error.value) await submitReward(submission)
}

const mixedRewards = computed(() => manual.value.channel === MIXED_REWARDS.id)
const dispatchCombo = computed(() => mixedRewards.value || manual.value.channel === DISPATCH_COMBO.id)
const optionGroups = computed(() => {
  const { channel, entityType } = manual.value
  if (!channel) return []
  const parts = mixedRewards.value ? MIXED_REWARDS.parts : dispatchCombo.value ? DISPATCH_COMBO.parts : [{ channel, entityType }]
  return parts.map(part => ({ ...part, options: rewardOptionsForChannel(part.channel, entities.value, part.entityType) }))
})
const pickerGroups = computed(() => optionGroups.value.map(group => ({
  ...group, ...(group.channel === '派遣-洛阳' || mixedRewards.value && group.entityType === 'item'
    ? { fixed: true, visible: group.options } : frontOptions(group, filterOptions(group.options))),
})))
const COMMON_ITEMS = ['baijinbi', 'fuchuan', 'tianjifuchuan', 'jizhi']
function frontOptions(group, options) {
  if (!slipSheet.value || search.value || rarity.value || agentProf.value || options.length < 13) return { visible: options }
  const keys = recentRewards.value[manual.value.channel] || []
  const byKey = new Map(options.map(entity => [rewardKey(entity), entity]))
  const top = [...new Set(keys)].map(key => byKey.get(key)).filter(Boolean).slice(0, 4)
  if (!top.length && manual.value.channel === '手动补录' && group.entityType === 'item') {
    top.push(...COMMON_ITEMS.map(id => byKey.get('item:' + id)).filter(Boolean))
  }
  return { visible: [...top, ...options.filter(entity => !top.includes(entity))], top: top.length }
}
function rememberRewards() {
  const key = preferenceKey(), { channel, entries } = manual.value
  if (!key || !channel || mixedRewards.value) return
  const { recent = {} } = readPreferences()
  if (entries.length && !trainingByRuns.value) {
    recent[channel] = [...new Set([...entries.map(rewardKey), ...(recent[channel] || [])])].slice(0, 8)
  }
  try { localStorage.setItem(key, JSON.stringify({ channel, recent })) } catch { /* 存储不可用时仍可记账。 */ }
}
function restorePreferences() {
  const { channel, recent } = readPreferences()
  recentRewards.value = recent || {}
  if (JSON.stringify(manual.value) !== switchDraftBaseline) return
  if (channel && !channelStash.has(channel)) changeChannel(channel)
  switchDraftBaseline = JSON.stringify(manual.value)
}
function filterOptions(options) {
  const query = search.value.trim().toLowerCase()
  return options.filter(entity =>
    (!rarity.value || entity.rarity === rarity.value) &&
    (!agentProf.value || (Array.isArray(entity.prof) ? entity.prof.includes(agentProf.value) : entity.prof === agentProf.value)) &&
    (!query || (entity.entity_type === 'item' ? itemMatchesQuery(entity, query)
      : entity.name.toLowerCase().includes(query) || entity.id.toLowerCase().includes(query))))
}
const isDispatchChannel = computed(() => manualAcquisitionChannel(manual.value.channel, manual.value.customChannel).includes('派遣'))
const staminaFields = computed(() => dispatchCombo.value ? DISPATCH_COMBO.parts : isDispatchChannel.value ? [{ channel: manual.value.channel }] : [])
const hasStamina = computed(() => staminaFields.value.some(({ channel }) => manual.value.stamina[channel]?.value))
const manualStaminaTypes = computed(() => DISPATCH_COMBO.parts
  .filter(({ channel }) => (dispatchCombo.value || manual.value.channel === channel) && hasManualStamina(channel))
  .map(part => part.entityType))
const manualBeforeLatestSnapshot = computed(() => {
  if (officialAffairs.value && !ledgerBackfillSelected.value) return false
  if (!props.latestInventoryAt || !manual.value.date || !manual.value.clock) return false
  const selected = Date.parse(`${manual.value.date}T${ledgerClock.value}`)
  const latest = Date.parse(props.latestInventoryAt)
  return Number.isFinite(selected) && Number.isFinite(latest) && selected < latest
})
const rewardKey = entry => `${entry.entity_type || 'item'}:${entry.id}`
const selectedRewards = computed(() => new Map(manual.value.entries.map(entry => [rewardKey(entry), entry])))
const selectedReward = entity => selectedRewards.value.get(rewardKey(entity))
const tileCountText = entity => String(selectedReward(entity)?.count ?? 0).trim()
function selectedCountLabel(entity) {
  const count = tileCountText(entity)
  return count === '' ? '数量待填写' : `当前已选 ${count}`
}
const qualityColor = rarity => ({ 5: 'var(--accent)', 4: 'var(--brand-blue)', 3: 'var(--line)' })[rarity] || 'var(--line)'
const iconSrc = entity => entity.entity_type === 'agent' ? xinzhiIconUrl(entity.id) : itemIconUrl(entity.itemId || entity.id)
let bodyOverflowBefore = ''
let rootOverflowBefore = ''
let bodyPaddingRightBefore = ''
let bodyScrollLocked = false

function lockBackgroundScroll() {
  if (typeof document === 'undefined' || bodyScrollLocked) return
  bodyOverflowBefore = document.body.style.overflow
  rootOverflowBefore = document.documentElement.style.overflow
  bodyPaddingRightBefore = document.body.style.paddingRight
  const scrollbarGap = Math.max(0, window.innerWidth - document.documentElement.clientWidth)
  if (scrollbarGap > 0) {
    const currentPadding = Number.parseFloat(window.getComputedStyle(document.body).paddingRight) || 0
    document.body.style.paddingRight = `${currentPadding + scrollbarGap}px`
  }
  document.body.style.overflow = 'hidden'
  document.documentElement.style.overflow = 'hidden'
  bodyScrollLocked = true
}

function unlockBackgroundScroll() {
  if (typeof document === 'undefined' || !bodyScrollLocked) return
  document.body.style.overflow = bodyOverflowBefore
  document.documentElement.style.overflow = rootOverflowBefore
  document.body.style.paddingRight = bodyPaddingRightBefore
  bodyScrollLocked = false
}

watch(ownLocked, value => emit('busy', value), { flush: 'sync' })
useModalFocus(() => !props.compactDaily && !!mode.value, dialogEl, { preventScroll: true, initialFocus: () => heading.value, onEscape: escapeTop })
watch(mode, (value, previous) => {
  if (props.compactDaily) return
  if (value && !previous) lockBackgroundScroll()
  if (!value && previous) unlockBackgroundScroll()
})
watch(() => [props.accountId, props.game, auth.userInfo?.id], ([account, game, owner], [, , previousOwner]) => {
  const keepOpen = ledgerMode.value && !snapshotBackfill.value && account && owner === previousOwner
  clearTimeout(refreshTimer); refreshTimer = undefined
  refreshQueued = false; monthlyQueued.value = false
  scheduleDailyBoundary()
  recordedExpanded.value = false
  quickPanel.value = ''; quickEdit.value = null; quickCounts.value = {}; dailyZhuyuItem.value = 'zhuyu'; dailyZhuyuSelectionNote.value = ''; quickSaving.value = false
  if (props.compactDaily && props.accountId) void loadDailyZhuyuPreference()
  ++monthlyPreferenceSeq; monthlyTierTouched = false; monthlyTier.value = 'yinghuo'; monthlyPreferenceNote.value = ''; monthlyReady.value = false
  cloudMonthlyTier = quickEditCloudMonthlyTier = undefined
  loadTrainingLevelPreference()
  fileReadSeq++
  readingFile.value = false
  mode.value = props.compactDaily || keepOpen ? 'manual' : ''
  operation.value = 'gain'; resourceOpened.value = false
  snapshotBackfill.value = null; manualBeforeBackfill = null
  ordinaryDraft = null
  dailyMode.value = props.compactDaily
  entities.value = []
  ++catalogSeq; catalogLoading.value = false
  busy.value = false; checkingBaseline.value = false
  pendingDocument.value = null
  pendingAnnotationRevision.value = null
  reportText.value = ''
  fileName.value = ''
  showPaste.value = false
  clearStash()
  resetManual()
  search.value = ''; rarity.value = 0; agentProf.value = ''
  clearPreview()
  if (props.compactDaily && props.accountId) void loadMonthlyPreference()
  if (keepOpen) {
    restorePreferences()
    void loadMonthlyPreference()
    void loadCatalog()
  }
})
function rewardErrorMessage(message) {
  return /Failed to fetch|NetworkError|Load failed/i.test(message) ? '网络连接失败，请检查连接后重试。' : message
}
async function showError(message) {
  error.value = rewardErrorMessage(message)
  await nextTick()
  const fieldError = trainingByRuns.value && error.value === trainingInputError.value.error ? document.getElementById('training-error') : null
  if (fieldError) {
    fieldError.focus({ preventScroll: true })
    fieldError.scrollIntoView({ block: 'nearest' })
  } else errorBox.value?.focus()
}
async function loadCatalog() {
  const seq = ++catalogSeq
  catalogPending.value = true
  const targetAccount = props.accountId
  const targetGame = props.game
  const targetMode = mode.value
  const manualDisplay = targetMode === 'manual'
  catalogLoading.value = !manualDisplay || !!snapshotBackfill.value
  agentCatalogUnavailable.value = false
  itemCatalogNeedsCheck = manualDisplay
  clearPreview()
  if (manualDisplay) {
    const { items } = useItemCatalog()
    entities.value = items.value
  } else entities.value = []
  try {
    let unavailable
    const catalog = await getRewardCatalog(manualDisplay ? { onUnavailable: status => { unavailable = status } } : undefined)
    if (disposed || seq !== catalogSeq || props.accountId !== targetAccount || props.game !== targetGame || mode.value !== targetMode) return
    if (!catalog.length) throw new Error('奖励目录为空，请稍后重试')
    agentCatalogUnavailable.value = !!unavailable?.agent
    itemCatalogNeedsCheck = !!(unavailable?.item || unavailable?.agent)
    entities.value = manualDisplay ? catalog.filter(entity => entity.entity_type !== 'agent' || agentMatchesGame(entity, props.game)) : catalog
  } catch (err) {
    if (!disposed && seq === catalogSeq && props.accountId === targetAccount && props.game === targetGame && mode.value === targetMode) {
      entities.value = []
      await showError(err.message || '奖励目录加载失败')
    }
  }
  finally { if (seq === catalogSeq) catalogPending.value = catalogLoading.value = false }
}
async function open(nextMode, trigger, daily = false) {
  if (props.disabled || locked.value || (daily && !props.accountId)) return
  if (props.compact && !mode.value && JSON.stringify(manual.value) === switchDraftBaseline) resetManual()
  if (!mode.value) (trigger || (nextMode === 'manual' ? manualButton.value : reportButton.value))?.focus({ preventScroll: true })
  if (mode.value !== nextMode) {
    if (mode.value === 'manual' && result.value) resetManual()
    fileReadSeq++; readingFile.value = false; clearPreview()
  }
  if (daily && !dailyMode.value) {
    ordinaryDraft = manual.value
    manual.value = freshManual(); manual.value.channel = '手动补录'; dailyDraftBaseline = JSON.stringify(manual.value); clearPreview()
  } else if (!daily && dailyMode.value) {
    manual.value = ordinaryDraft || freshManual(); ordinaryDraft = null; clearPreview()
  }
  dailyMode.value = daily
  operation.value = 'gain'
  mode.value = nextMode
  if (slipSheet.value) restorePreferences()
  if (nextMode === 'manual' && !snapshotBackfill.value) void loadMonthlyPreference()
  // 每次打开重新核对目录，避免管理员删改密探后继续使用页面内缓存。
  await loadCatalog()
}
function openSnapshotBackfill({ entries, previousAt, effectiveAt }, trigger) {
  if (!props.accountId || props.disabled || locked.value || mode.value) return
  const start = Date.parse(previousAt), end = Date.parse(effectiveAt)
  const minuteBefore = end - 60_000
  const lastSecond = Math.floor(end / 1000) * 1000
  const effective = new Date(minuteBefore > start ? minuteBefore : lastSecond > start ? lastSecond : end)
  const { date, clock } = localRewardTime(effective)
  manualBeforeBackfill = manual.value
  manual.value = { ...freshManual(), date, clock, channel: '', customChannel: '其他奖励', entityType: 'agent', entries }
  snapshotBackfill.value = { previousAt, effectiveAt, date, clock, defaultAt: effective.toISOString(), draftBaseline: JSON.stringify(manual.value), now: null }
  snapshotStock.value = null; snapshotStockError.value = false
  void open('manual', trigger)
  void loadSnapshotStock()
}
async function loadSnapshotStock() {
  const backfill = snapshotBackfill.value
  snapshotStockError.value = false
  try {
    const stock = await getCurrent({ accountId: props.accountId, entityType: 'agent' }, { expectedUserId: String(auth.userInfo?.id || ''), fresh: true })
    if (snapshotBackfill.value === backfill) snapshotStock.value = stock
  } catch {
    if (snapshotBackfill.value === backfill) snapshotStockError.value = true
  }
}
const manualDraftBaseline = () => snapshotBackfill.value?.draftBaseline ?? (dailyMode.value ? dailyDraftBaseline : switchDraftBaseline)
function hasDraft() {
  return quickPanel.value === 'edit' && JSON.stringify(quickEdit.value) !== quickEditBaseline || !!ordinaryDraft && JSON.stringify(ordinaryDraft) !== (props.compactDaily ? quickOrdinaryBaseline : switchDraftBaseline) ||
    !!manualBeforeBackfill && JSON.stringify(manualBeforeBackfill) !== switchDraftBaseline ||
    channelStash.size > 0 || !result.value && (screenshotEntry.value?.hasFiles || JSON.stringify(manual.value) !== manualDraftBaseline() || !!reportText.value.trim() || readingFile.value)
}
async function confirmLeave() {
  if (locked.value) return false
  if (!hasDraft()) return true
  const account = props.accountId, draft = manual.value
  const confirmed = await dialog.confirm({ title: '放弃未保存的记录？', message: '本次输入尚未保存，已保存的数据不受影响。', confirmText: '放弃并离开', cancelText: '继续填写' })
  return confirmed && !locked.value && props.accountId === account && manual.value === draft
}
if (inject(matchedRouteKey, null)?.value) { onBeforeRouteLeave(confirmLeave); onBeforeRouteUpdate(confirmLeave) }
function beforeUnload(event) { if (locked.value || hasDraft()) { event.preventDefault(); event.returnValue = '' } }
window.addEventListener('beforeunload', beforeUnload)
defineExpose({ dailySettled, mode, dailyMode, ledgerMode, openDaily: trigger => open('manual', trigger, true), openManual: trigger => open('manual', trigger), openReport: trigger => open('report', trigger), openSnapshotBackfill, hasDraft })

function close() {
  if (locked.value) return
  clearStash()
  if (slipSheet.value) resourceOpened.value = false
  if (officialUse.value?.rewardRejected) {
    officialUse.value = null
    manual.value.jizhiQuantity = ''
  }
  if (snapshotBackfill.value) {
    manual.value = manualBeforeBackfill
    manualBeforeBackfill = null
    snapshotBackfill.value = null
    clearPreview()
  } else if (mode.value === 'manual' && result.value) resetManual()
  fileReadSeq++; readingFile.value = false
  editingLedgerTime.value = false
  mode.value = ''
}
async function requestClose(discardConfirmed = false) {
  if (!locked.value) {
    const account = props.accountId
    if (snapshotBackfill.value) {
      if (backdropDraft.value && !(await confirmLeave())) return
    } else {
      if (slipSheet.value && channelStash.size && discardConfirmed !== true && !(await confirmLeave())) return
      if (props.beforeClose && !(await props.beforeClose())) return
    }
    if (!locked.value && props.accountId === account) {
      close()
      return true
    }
    return
  }
  await nextTick()
  lockNotice.value?.focus({ preventScroll: true })
}
const backdropDraft = computed(() => {
  if (slipSheet.value && channelStash.size) return true
  if (result.value || officialUse.value?.rewardRejected) return false
  if (mode.value === 'report') return !!reportText.value
  return mode.value === 'manual' && JSON.stringify(manual.value) !== manualDraftBaseline()
})
const backdropClose = useBackdropClose(async () => {
  const currentMode = mode.value
  const discard = !snapshotBackfill.value && backdropDraft.value
  if (!await requestClose(discard) || !discard || mode.value) return
  if (currentMode === 'manual') resetManual()
  else { reportText.value = ''; fileName.value = ''; showPaste.value = false }
}, { dirty: () => !snapshotBackfill.value && backdropDraft.value, busy: () => locked.value || readingFile.value || ledgerConfirmation.value })
function clearPreview() {
  ++previewSeq
  savedRecord.value = null
  undoError.value = ''
  rows.value = []; previewed.value = false; result.value = null; error.value = ''; expandedRows.value.clear()
  annotationPreview.value = null; annotationDocument.value = null; annotationResult.value = false
}
function clearReportPreview() { fileReadSeq++; readingFile.value = false; fileName.value = ''; clearPreview() }
function changeTrainingMode(nextMode, confirmed = false) {
  if (locked.value || result.value || props.disabled || nextMode === manual.value.training.mode) return
  if (nextMode === 'runs') {
    if (trainingUnavailable.value) return
    if (manual.value.entries.length && !confirmed) {
      manual.value.training.replacePrompt = true
      clearPreview()
      return
    }
    manual.value.entries = []
  } else {
    if ((manual.value.training.dirty || manual.value.training.selections.length) && trainingCalculation.value.error) { showError(trainingCalculation.value.error); return }
    manual.value.entries = trainingCalculation.value.entries.map(({ id, name, count }) => ({ id, name, count, entity_type: 'item' }))
  }
  manual.value.training.mode = nextMode
  manual.value.training.replacePrompt = false
  clearPreview()
}
function focusTrainingError() { document.getElementById(trainingErrorTarget.value)?.focus() }
function changeTrainingDraft() { manual.value.training.dirty = true; manual.value.training.notice = ''; clearPreview() }
function changeTrainingGroup(groupId) {
  const draft = manual.value.training.draft
  if (officialAffairs.value && groupId !== draft.groupId) {
    const stages = trainingGroups.value.find(group => group.id === groupId).stages
    draft.level = stages.length === 1 ? stages[0].level : ''
  } else if ((draft.groupId === 'experience') !== (groupId === 'experience')) draft.level = ''
  draft.groupId = groupId
  changeTrainingDraft()
}
function trainingSelectionLabel(selection) {
  const stage = trainingStageLabel(selection.groupId, selection.level)
  if (mainStage.value) return stage
  return `${trainingGroups.value.find(group => group.id === selection.groupId)?.name || ''} · ${stage}`
}
function canAdjustTrainingRuns(delta) {
  const runs = manual.value.training.draft.runs
  const next = Number(runs) + delta
  return /^\d+$/.test(String(runs)) && Number.isSafeInteger(next) && next >= 1 && next <= (trainingDraftResult.value.maxRuns || 2147483647)
}
function adjustTrainingRuns(delta) {
  if (locked.value || result.value || props.disabled || !canAdjustTrainingRuns(delta)) return
  manual.value.training.draft.runs = String(Number(manual.value.training.draft.runs) + delta)
  changeTrainingDraft()
}
function canAdjustOfficialCost(delta) {
  if (officialCostDisabled.value) return false
  const raw = manual.value.jizhiQuantity.trim()
  if (raw && !/^\d+$/.test(raw)) return false
  const current = Number(raw)
  if (!Number.isSafeInteger(current)) return false
  if (delta < 0) return raw !== ''
  const stock = officialStock.value?.balances?.jizhi
  const next = current + delta
  return Number.isSafeInteger(next) && next <= (Number.isInteger(stock) ? stock : 2147483647)
}
function adjustOfficialCost(delta) {
  if (!canAdjustOfficialCost(delta)) return
  const next = Number(manual.value.jizhiQuantity.trim()) + delta
  manual.value.jizhiQuantity = next > 0 ? String(next) : ''
  clearPreview()
}
function addTrainingSelection() {
  if (locked.value || result.value || props.disabled) return
  if (!trainingPending.value) return
  const training = manual.value.training
  training.dirty = true
  clearPreview()
  if (trainingCalculation.value.error) { showError(trainingCalculation.value.error); return }
  const merged = training.selections.some(selection => selection.key !== training.editingKey && selection.groupId === training.draft.groupId && selection.level === training.draft.level)
  training.selections = trainingCalculation.value.selections
  training.notice = merged ? `已合并相同${officialAffairs.value ? '档位' : '关卡'}的次数，请核对本次记录。` : training.editingKey == null ? '已加入本次记录，尚未入账。' : '已保存修改，尚未入账。'
  training.editingKey = null
  training.dirty = false
  training.draft = { ...freshTrainingSelection(), groupId: training.draft.groupId, level: slipSheet.value ? '' : training.draft.level }
}
function cancelTrainingEdit() {
  if (locked.value || result.value || props.disabled) return
  const training = manual.value.training
  training.draft = freshTrainingSelection(); training.editingKey = null; training.dirty = false; training.notice = ''
  clearPreview()
}
async function editTrainingSelection(selection) {
  if (locked.value || result.value || props.disabled) return
  if (manual.value.training.dirty && trainingPending.value) { showError('请先加入当前输入、保存修改或取消修改，再编辑其他记录。'); return }
  const training = manual.value.training
  training.draft = { ...selection, runs: String(selection.runs) }; training.editingKey = selection.key; training.dirty = true; training.notice = ''
  clearPreview()
  await nextTick()
  document.getElementById('training-runs')?.focus()
}
async function removeTrainingSelection(key) {
  if (locked.value || result.value || props.disabled) return
  if (manual.value.training.editingKey === key) cancelTrainingEdit()
  manual.value.training.selections = manual.value.training.selections.filter(selection => selection.key !== key)
  manual.value.training.notice = '已删除本次草稿中的记录。'
  if (!manual.value.training.selections.length && !manual.value.training.dirty) manual.value.training.draft = freshTrainingSelection()
  clearPreview()
  await nextTick()
  document.getElementById('training-runs')?.focus()
}
function changeCustomChannelPreset(value) {
  if (manualFieldsDisabled.value) return
  if (value !== '__custom__') {
    customEditing.value = false
    manual.value.customChannel = value
    clearPreview()
    return
  }
  if (customChannelPreset.value !== '__custom__') {
    manual.value.customChannel = ''
    clearPreview()
  }
  customEditing.value = true
  nextTick(() => customChannelInput.value?.focus())
}
function allowedRewardKeys() {
  const options = rewardTypes.value.length
    ? rewardTypes.value.flatMap(type => rewardOptionsForChannel(manual.value.channel, entities.value, type.id))
    : optionGroups.value.flatMap(group => group.options)
  return new Set(options.map(rewardKey))
}
const sourceCollapsed = computed(() => slipSheet.value && isPhone.value)
const visibleChannels = computed(() => mixedRewards.value || channelStash.has(MIXED_REWARDS.id)
  ? [...ledgerChannels.value, MIXED_REWARDS] : ledgerChannels.value)
const currentChannelIcon = computed(() => visibleChannels.value.find(channel => channel.id === manual.value.channel)?.icon)
const undoSwitch = shallowRef(null)
let undoTimer
// Esc 先收最上面的一层，都收完才关弹窗。
function escapeTop() {
  if (!slipSheet.value) return requestClose()
  const popup = dialogEl.value.querySelector('.reward-datetime button[aria-expanded="true"]')
  if (popup) { popup.click(); return }
  const settings = dialogEl.value.querySelector('.training-level-settings[open]')
  if (settings) { settings.open = false; settings.querySelector('summary')?.focus(); return }
  const slip = [...dialogEl.value.querySelectorAll('.ledger-slip.is-open .slip-bar [aria-expanded="true"]')].find(item => item.offsetParent)
  if (sourceOpen.value) { sourceOpen.value = false; sourceButton.value?.focus({ preventScroll: true }) }
  else if (slip) { slip.click(); slip.focus({ preventScroll: true }) }
  else requestClose()
}
// 其他来源的暂存跟随本次弹窗，切回时取出。
const channelStash = shallowReactive(new Map())
function clearStash() {
  channelStash.clear()
  resetChannelNotice()
}
function resetChannelNotice() {
  window.clearTimeout(undoTimer)
  window.clearTimeout(undoneTimer)
  undoSwitch.value = null
  undone.value = false
  slipOpen.value = false
  sourceOpen.value = false
}
function offerSwitch(channel, message) {
  window.clearTimeout(undoTimer)
  channelNotice.value = message
  undoSwitch.value = channel
  undoTimer = window.setTimeout(() => { undoSwitch.value = null }, 6000)
}
function mergeReward(entries, incoming) {
  const index = entries.findIndex(entry => rewardKey(entry) === rewardKey(incoming))
  if (index < 0) { entries.push(incoming); return }
  // 保留带截图关联的那一项，另一项只增加手填基数。
  const [entry, extra] = screenshotAmounts.has(incoming) ? [incoming, entries[index]] : [entries[index], incoming]
  const amount = Number(extra.count)
  const applied = screenshotAmounts.get(entry)
  if (applied) {
    applied.manual += amount
    applied.initialManual += amount
  }
  entry.count = Number(entry.count) + amount
  entries[index] = entry
}
function mergeStamina(first, second) {
  if (!first?.value) return second || first
  if (!second?.value) return first
  const withHours = first.with + second.with, without = first.without + second.without
  const value = Number(first.value) + Number(second.value)
  if (withHours * 9 + without * 10 !== value) return { value: String(value), with: 0, without: 0, feiyun: first.feiyun }
  return staminaFromHours({ with: withHours, without }, first.feiyun)
}
function pickChannel(channel, automatic = false) {
  if (!slipSheet.value) return changeChannel(channel)
  const draft = manual.value, from = draft.channel
  if (channel === from || manualFieldsDisabled.value) return
  const { training, entries, stamina, jizhiQuantity, dispatchPurpose, entityType, customChannel } = draft
  const label = currentChannelLabel.value, materials = trainingByRuns.value ? basketEntries.value : null
  const hasStages = training.dirty || training.selections.length > 0
  const shots = screenshotEntry.value
  const parked = !automatic && shots?.hasFiles ? shots.park() : null
  const screenshot = draft.screenshot
  if (!automatic) delete draft.screenshot
  const previousStamina = new Map(screenshotStamina)
  screenshotStamina.clear()
  draft.entries = []
  draft.stamina = {}
  changeChannel(channel)
  // 首批单一来源没能带走的手填材料或体力，补成混合截图后也适用。
  const original = screenshot?.from
  const recover = automatic && mixedRewards.value && (original === BASE_INTEL_CHANNEL || original === DISPATCH_COMBO.id ||
    DISPATCH_COMBO.parts.some(part => part.channel === original)) && !channelStash.get(original)?.parked
  const restoreChannel = recover ? original : channel
  const kept = channelStash.get(restoreChannel)
  if (kept) {
    channelStash.delete(restoreChannel)
    Object.assign(draft, kept.fields)
    if (mixedRewards.value) draft.entityType = 'agent'
    if (!automatic && kept.shots === shots && shots?.resume(kept.parked)) {
      for (const [source, state] of kept.stamina) screenshotStamina.set(source, state)
    } else {
      for (const entry of draft.entries) screenshotAmounts.delete(entry)
    }
  }

  // 手填内容按适用范围移动。截图跟随识别批次，只有补图自动切换时才一起移动。
  const fields = { entries: [], stamina: {}, training, jizhiQuantity, dispatchPurpose, entityType, customChannel }
  // 由关卡转出的材料和原次数一起保留，避免切回次数后再算一遍。
  // 混合清单里的同一项可跨来源，手动切走时整份暂存，避免切回时改变归属。
  const separate = !automatic && (from === MIXED_REWARDS.id || mixedRewards.value)
  const leavingMixed = automatic && from === MIXED_REWARDS.id
  const allowed = trainingByRuns.value || hasStages || separate ? new Set() : allowedRewardKeys()
  if (!automatic && screenshot) fields.screenshot = screenshot
  for (const entry of entries) {
    const move = allowed.has(rewardKey(entry))
    const applied = screenshotAmounts.get(entry)
    if (leavingMixed && move && entry.entity_type === 'agent') {
      const hand = Number(entry.count) - screenshotCount(entry)
      const { intel, dispatch } = manualHeartCounts(hand, screenshot.manualHearts.get(entry.id), channel)
      const retained = channel === BASE_INTEL_CHANNEL ? dispatch : intel
      if (retained > 0) {
        fields.entries.push({ ...entry, count: retained })
        entry.count -= retained
        if (applied) {
          applied.manual = Math.max(0, applied.manual - retained)
          applied.initialManual = Math.max(0, applied.initialManual - retained)
        }
        screenshot.manualHearts.delete(entry.id)
        if (!entry.count) continue
      }
    }
    if (applied && move !== automatic) {
      const recognized = screenshotCount(entry)
      const hand = Number(entry.count) - recognized
      if (hand) mergeReward(move ? draft.entries : fields.entries, { ...entry, count: hand })
      if (!automatic) {
        entry.count = recognized
        applied.manual = applied.initialManual = 0
        if (recognized) fields.entries.push(entry)
      }
    } else if (move) mergeReward(draft.entries, entry)
    else fields.entries.push(entry)
  }
  const parkedStamina = new Map()
  for (const [source, state] of Object.entries(stamina)) {
    const previous = previousStamina.get(source)
    const hand = previous ? previous.manual : state
    const move = !separate && staminaFields.value.some(field => field.channel === source)
    if (hand && !move) fields.stamina[source] = hand
    if (previous && !automatic) {
      fields.stamina[source] = mergeStamina(fields.stamina[source], previous.shot)
      parkedStamina.set(source, { shot: previous.shot, manual: move ? undefined : hand })
    }
    if (!move) continue
    const reading = automatic ? previous : screenshotStamina.get(source)
    const restored = !automatic && reading ? reading.manual : draft.stamina[source]
    const manual = mergeStamina(restored, hand)
    const total = mergeStamina(manual, reading?.shot)
    if (total) draft.stamina[source] = total
    if (reading) screenshotStamina.set(source, { shot: reading.shot, manual })
  }
  window.clearTimeout(undoTimer)
  undoSwitch.value = null
  const retained = materials || fields.entries, count = retained.length
  if (from && (count || hasStages || jizhiQuantity || Object.keys(fields.stamina).length || parked)) {
    const target = leavingMixed ? (channel === BASE_INTEL_CHANNEL ? DISPATCH_COMBO.id : BASE_INTEL_CHANNEL) : from
    const summary = count === 1 && retained[0].name ? retained[0].name : `「${leavingMixed ? target : label}」的${count ? ' ' + count + ' 种' : '填写内容'}`
    const existing = channelStash.get(target)
    if (existing) {
      for (const entry of fields.entries) mergeReward(existing.fields.entries, entry)
      for (const [source, state] of Object.entries(fields.stamina)) {
        const reading = existing.stamina.get(source)
        if (reading) reading.manual = mergeStamina(reading.manual, state)
        existing.fields.stamina[source] = mergeStamina(existing.fields.stamina[source], state)
      }
    } else channelStash.set(target, { summary, fields, shots, parked, stamina: parkedStamina })
    offerSwitch(target, summary + '先留着')
  }
  if (sourceCollapsed.value && !automatic) nextTick(() => sourceButton.value?.focus({ preventScroll: true }))
}
function openSlip(part) {
  slipOpen.value = !(slipOpen.value && slipPart.value === part); slipPart.value = part
}
// 历练写哪几关、各几次；其余写选了什么、各多少。
const slipLines = computed(() => {
  if (!trainingByRuns.value) return basketEntries.value.map(entry => `${entry.name}×${Number(entry.count).toLocaleString()}`)
  return (trainingCalculation.value.selections || manual.value.training.selections)
    .map(item => `${trainingSelectionLabel(item).replace(/ · 第 (\d+) 关/, '$1关').replaceAll(' ', '')}×${item.runs}`)
})
const undone = ref(false)
let undoneTimer
// 撤销后内容原样留着，改完再保存
async function undoSave() {
  const record = savedRecord.value
  if (locked.value || props.disabled || !record?.current()) return
  const account = props.accountId
  const before = record.pending.length
  const current = () => record.current() && savedRecord.value === record
  busy.value = true
  undoError.value = ''
  try {
    // 接口一次删除一条，只重试尚未收到删除确认的流水。
    while (record.pending.length) {
      const deleted = await deleteRecord(record.pending[0], account)
      if (!current()) return
      if (deleted !== true) throw new Error('未收到删除确认，请到操作历史核对。')
      record.pending.shift()
    }
    clearPreview()
    undone.value = true
    undoneTimer = window.setTimeout(() => { undone.value = false }, 4000)
  } catch (err) {
    if (!current()) return
    const removed = record.total - record.pending.length
    undoError.value = removed
      ? `已撤 ${removed} 条，还剩 ${record.pending.length} 条。再点撤销，或到历史处理。`
      : `撤销失败，${err.message || '请到操作历史核对。'}`
  } finally {
    if (record.current()) {
      busy.value = false
      if (record.pending.length < before) emit('imported', account)
    }
  }
}
async function focusPurpose() {
  slipOpen.value = slipSheet.value; slipPart.value = 'items'
  await nextTick()
  dialogEl.value?.querySelector('#dispatch-reward-purpose')?.focus()
}
watch([mode, operation], () => { slipOpen.value = false; sourceOpen.value = false; undoSwitch.value = null })
function changeChannel(channel) {
  if (channel === manual.value.channel || locked.value) return
  const previousCount = basketEntries.value.length
  if (trainingChannel.value) manual.value.entries = []
  manual.value.training = freshTraining(channel)
  manual.value.jizhiQuantity = ''
  manual.value.presets = []; manual.value.whiteCoinPurpose = ''
  manual.value.dispatchPurpose = snapshotBackfill.value && channel === SHOUCHUN_DISPATCH_CHANNEL ? 'annotation' : 'income'
  const draft = manual.value
  for (const source of Object.keys(draft.stamina)) {
    const dispatch = DISPATCH_COMBO.parts.some(part => part.channel === source)
    if (dispatch && (channel === DISPATCH_COMBO.id || channel === MIXED_REWARDS.id || channel === source)) continue
    delete draft.stamina[source]
    screenshotStamina.delete(source)
  }
  manual.value.channel = channel
  manual.value.entityType = dispatchCombo.value || channel === BASE_INTEL_CHANNEL ? 'agent' : REWARD_CHANNELS.find(item => item.id === channel)?.entityType || manual.value.entityType
  if (!snapshotBackfill.value && draft.entries.length) {
    const allowed = allowedRewardKeys()
    manual.value.entries = manual.value.entries.filter(entry => allowed.has(rewardKey(entry)))
  }
  const removed = previousCount - basketEntries.value.length
  channelNotice.value = removed > 0 ? `已移除 ${removed} 项不适用于「${currentChannelLabel.value}」的奖励` : ''
  search.value = ''; rarity.value = 0; agentProf.value = ''
  clearPreview()
}
function selectDailyPreset(preset) {
  if (preset.id === 'monthly-card') monthlyTierTouched = true
  if (manual.value.presets.some(entry => entry.id === preset.id)) {
    removeReward(preset.id)
  } else {
    changeChannel('手动补录')
    manual.value.presets.push({ ...preset, name: `${preset.itemName} · ${preset.channel}` })
  }
  manual.value.entityType = 'item'
  manual.value.entries = []
  manual.value.customChannel = ''
  search.value = ''; rarity.value = 0; agentProf.value = ''
  clearPreview()
}
function focusPicker() {
  const picker = scrollBody.value?.querySelector('.reward-picker')
  picker?.scrollIntoView({ block: 'start', behavior: 'smooth' })
  const target = picker?.querySelector('.search-field input') ?? picker?.querySelector('.reward-tile')
  target?.focus({ preventScroll: true })
}

// 清单条目被移除后，同名的新条目不继承旧截图的数量。
let screenshotAmounts = new WeakMap()
watch(screenshotEntry, (_, previous) => {
  screenshotAmounts = new WeakMap()
  screenshotStamina.clear()
  // 原图随弹窗释放，留在草稿里的心纸按本次分配固定来源。
  const draft = ordinaryDraft ?? manualBeforeBackfill ?? manual.value
  if (previous && draft.screenshot) {
    const screenshot = draft.screenshot
    if (draft.channel === MIXED_REWARDS.id) screenshot.manualHearts = mixedHeartCounts(draft.entries, screenshot)
    else rememberManualHearts(draft, screenshot.manualHearts)
    screenshot.rewards = new Map()
    screenshot.removed.clear()
  }
})
function readFeiyunLocation() {
  const account = props.accountId
  try {
    const cached = peekTrainingWorkspace(account, auth.userInfo?.id)
    const workspace = cached ? workspaceFromRemote(cached, account) : readTrainingWorkspace(localStorage, account)
    const snapshot = readScheduleCache(localStorage, account, workspace.activePlanId)
    let preferences = snapshot?.preferences ?? {}
    if (!snapshot?.schedule && !preferences.routinePeriods?.length && workspace.routineDefaults) {
      preferences = { ...preferences, ...workspace.routineDefaults }
    }
    return routineForDate(preferences, businessDate()).feiyunLocation
  } catch {
    return routineForDate().feiyunLocation
  }
}
const feiyunLocation = computed(readFeiyunLocation)
function feiyunDefault(channel) {
  return channel === '派遣-洛阳' ? feiyunLocation.value === 'luoyang'
    : channel === SHOUCHUN_DISPATCH_CHANNEL && feiyunLocation.value === 'shouchun'
}
function editStamina(channel, state) {
  manual.value.stamina[channel] = state
  screenshotStamina.delete(channel)
  clearPreview()
}
function hasManualStamina(channel) {
  const reading = screenshotStamina.get(channel)
  return !!(reading ? reading.manual : manual.value.stamina[channel])?.value
}
function applyStamina(stamina) {
  const draft = manual.value.stamina
  for (const { channel } of staminaFields.value) {
    const previous = screenshotStamina.get(channel)
    if (!previous && hasManualStamina(channel)) continue
    const hours = stamina[channel]
    if (hours) {
      const enabled = hours.with && hours.without ? draft[channel]?.feiyun ?? feiyunDefault(channel) : !!hours.with
      const shot = staminaFromHours(hours, enabled)
      draft[channel] = mergeStamina(previous?.manual, shot)
      screenshotStamina.set(channel, { shot, manual: previous?.manual })
    } else {
      if (previous?.manual) draft[channel] = previous.manual
      else delete draft[channel]
      screenshotStamina.delete(channel)
    }
  }
}
function screenshotCount(entry) {
  const applied = screenshotAmounts.get(entry)
  return applied ? Math.min(applied.requested, Math.max(0, (Number(entry.count) || 0) - applied.manual)) : 0
}
// 新增归当前来源，减少时优先保留情报。
function manualHeartCounts(count, previous, channel) {
  const { intel = 0, dispatch = 0 } = previous ?? {}
  const added = channel === BASE_INTEL_CHANNEL ? Math.max(0, count - intel - dispatch) : 0
  const kept = Math.min(count, intel + added)
  return { intel: kept, dispatch: count - kept }
}
function rememberManualHearts(draft, manualHearts) {
  if (![BASE_INTEL_CHANNEL, SHOUCHUN_DISPATCH_CHANNEL, DISPATCH_COMBO.id].includes(draft.channel)) return
  for (const entry of draft.entries) {
    if (entry.entity_type !== 'agent') continue
    const count = Number(entry.count) - screenshotCount(entry)
    if (!Number.isInteger(count) || count < 0 || count > 2147483647) continue
    manualHearts.set(entry.id, manualHeartCounts(count, manualHearts.get(entry.id), draft.channel))
  }
}
function applyScreenshot({ channel, rewards, stamina, undo, reject, newBatch }) {
  if (manualFieldsDisabled.value || ledgerConfirmation.value || operation.value !== 'gain') return
  const draft = manual.value
  if (channel && channel !== draft.channel && DISPATCH_COMBO.parts.some(part => part.channel === channel)) {
    const other = DISPATCH_COMBO.parts.find(part => part.channel !== channel)
    const manualKeys = new Set(draft.entries.filter(entry => Number(entry.count) > screenshotCount(entry)).map(rewardKey))
    const manualRewards = manualKeys.size && rewardOptionsForChannel(other.channel, entities.value, other.entityType)
      .some(entry => manualKeys.has(rewardKey(entry)))
    if (hasManualStamina(other.channel) || manualRewards) channel = DISPATCH_COMBO.id
  }
  if (dispatchAnnotation.value && channel && channel !== draft.channel) {
    reject()
    showError('请先保存这笔补记，再单独上传其他截图。')
    return
  }
  for (const [source, kept] of channelStash) {
    if (!kept.parked || !channel) continue
    if (channel !== source && channel !== MIXED_REWARDS.id && source !== MIXED_REWARDS.id) continue
    const overlap = kept.fields.entries.some(entry => screenshotCount(entry) && rewards.has(rewardKey(entry)))
    if (!overlap && (channel !== source || source !== MIXED_REWARDS.id)) continue
    reject()
    offerSwitch(source, '已暂存「' + source + '」的截图')
    showError('这个来源已暂存截图奖励，请切回去补图。本次截图未计入。')
    return
  }
  const screenshot = draft.screenshot ?? { from: draft.channel, manualHearts: new Map(), removed: new Map() }
  if (newBatch) screenshot.removed.clear()
  rememberManualHearts(draft, screenshot.manualHearts)
  if (channel === MIXED_REWARDS.id && !mixedRewards.value && !screenshot.from) screenshot.from = draft.channel
  const leaveMixed = mixedRewards.value && !channel
  if (channel && channel !== draft.channel) pickChannel(channel, true)
  applyStamina(leaveMixed ? {} : stamina)
  syncScreenshotRewards(rewards, screenshot.removed)
  if (leaveMixed) pickChannel(mixedFallback(screenshot.from), true)
  if (undo) delete draft.screenshot
  else draft.screenshot = { ...screenshot, rewards }
}
function mixedFallback(from) {
  if (channelStash.has(from)) from = ''
  const entries = manual.value.entries
  const luoyang = hasManualStamina('派遣-洛阳') || optionGroups.value[0].options.some(entity => selectedReward(entity))
  const shouchun = hasManualStamina(SHOUCHUN_DISPATCH_CHANNEL) || entries.some(entry => entry.entity_type === 'agent')
  if (from === BASE_INTEL_CHANNEL || from === DISPATCH_COMBO.id) return from
  if (luoyang) return shouchun ? DISPATCH_COMBO.id : '派遣-洛阳'
  if (from === SHOUCHUN_DISPATCH_CHANNEL || hasManualStamina(SHOUCHUN_DISPATCH_CHANNEL)) return SHOUCHUN_DISPATCH_CHANNEL
  if (from === '派遣-洛阳' && !entries.length) return from
  return entries.length ? BASE_INTEL_CHANNEL : ''
}
function syncScreenshotRewards(rewards, removed) {
  const pending = new Map(rewards)
  for (const [key, deleted] of removed) {
    const reward = rewards.get(key)
    if (reward) pending.set(key, { ...reward, count: Math.max(0, reward.count - deleted.count) })
  }
  for (const entry of manual.value.entries) {
    const previous = screenshotAmounts.get(entry)
    if (!previous) continue
    const key = rewardKey(entry)
    const desired = pending.get(key)?.count || 0
    const applied = screenshotCount(entry)
    const delta = Math.max(-applied, desired - previous.requested)
    const current = Number(entry.count) || 0
    const count = current + delta
    if (desired && count > 0) screenshotAmounts.set(entry, { manual: current - applied, initialManual: previous.initialManual, requested: desired })
    else screenshotAmounts.delete(entry)
    if (count <= 0) removeReward(entry.id, entry.entity_type)
    else if (delta) entry.count = count
    pending.delete(key)
  }
  for (const { id, name, entity_type, count } of pending.values()) {
    if (!count) continue
    let entry = selectedReward({ id, entity_type })
    const existing = Number(entry?.count) || 0
    if (entry) entry.count = existing + count
    else {
      manual.value.entries.push({ id, name, entity_type, count })
      entry = manual.value.entries.at(-1)
    }
    screenshotAmounts.set(entry, { manual: existing, initialManual: existing, requested: count })
  }
  clearPreview()
}
function changeType(type) {
  if (locked.value || type === manual.value.entityType) return
  manual.value.entityType = type; search.value = ''; rarity.value = 0; agentProf.value = ''; clearPreview()
}
function addReward(entity) {
  const entry = selectedReward(entity)
  if (entry) adjustReward(entry, 1)
  else { manual.value.entries.push({ id: entity.id, name: entity.name, entity_type: entity.entity_type, count: entity.entity_type === 'item' && entity.id === 'baijinbi' ? 10 : 1 }); clearPreview() }
}
function adjustReward(entry, delta) {
  const value = Number(entry.count)
  const step = (entry.entity_type || 'item') === 'item' && (entry.id === 'baijinbi' || entry.itemId === 'baijinbi') ? 10 : 1
  const next = Math.min(2147483647, (Number.isInteger(value) ? value : 0) + delta * step)
  if (next <= 0) removeReward(entry.id, entry.entity_type)
  else {
    const applied = screenshotAmounts.get(entry)
    if (applied && delta > 0 && screenshotCount(entry) < applied.requested) applied.manual = next - screenshotCount(entry)
    setCount(entry, next)
  }
}
function decreaseRewardFromTile(entity, event) {
  const entry = selectedReward(entity)
  if (!entry) return
  const addButton = event.currentTarget.previousElementSibling
  adjustReward(entry, -1)
  if (!selectedReward(entity)) nextTick(() => addButton.focus())
}
function setCount(entry, value) { entry.count = value; clearPreview() }
function removeReward(id, entityType = 'item') {
  const key = rewardKey({ id, entity_type: entityType })
  const screenshot = manual.value.screenshot
  if (entityType === 'agent') screenshot?.manualHearts.delete(id)
  if (screenshotAmounts.has(selectedRewards.value.get(key))) screenshot.removed.set(key, screenshot.rewards.get(key))
  manual.value.entries = manual.value.entries.filter(entry => entry.id !== id || entry.entity_type !== entityType)
  manual.value.presets = manual.value.presets.filter(entry => entry.id !== id)
  if (!manual.value.presets.length) manual.value.whiteCoinPurpose = ''
  clearPreview()
}
function clearBasket() {
  const from = manual.value.screenshot?.from
  screenshotEntry.value?.reset()
  manual.value.stamina = {}
  screenshotStamina.clear()
  const trainingMode = manual.value.training.mode
  manual.value.training = { ...freshTraining(manual.value.channel), mode: trainingMode }
  manual.value.entries = []; manual.value.presets = []; manual.value.whiteCoinPurpose = ''; clearPreview()
  delete manual.value.screenshot
  if (mixedRewards.value) changeChannel(mixedFallback(from))
}
async function previewManual(submission = captureRewardSubmission()) {
  if (locked.value || props.disabled || officialUse.value?.rewardRejected || snapshotSaveBlocked.value) return
  clearPreview()
  const seq = previewSeq
  const { targetAccount, targetDraft: draft, requestOptions } = submission
  const isCurrent = () => seq === previewSeq && submission.current()
  try {
    if (props.compactDaily || itemCatalogNeedsCheck) {
      checkingBaseline.value = true
      const catalog = await getRewardCatalog()
      if (!isCurrent() || props.disabled) return
      if (!catalog.length) throw new Error('奖励目录为空，请稍后重试')
      entities.value = catalog.filter(entity => entity.entity_type !== 'agent' || agentMatchesGame(entity, props.game))
      itemCatalogNeedsCheck = false
    }
    if (trainingByRuns.value && trainingCalculation.value.error) throw new TypeError(trainingCalculation.value.error)
    validateOfficialCost()
    if (draft.presets.length && !['income', 'annotation'].includes(draft.whiteCoinPurpose)) throw new Error('请选择新增收入或补标已盘点收入')
    const effectiveAt = snapshotTimestamp.value ?? (officialAffairsActive.value && !ledgerBackfillSelected.value ? new Date().toISOString() : manualRewardTimestamp(draft.date, ledgerClock.value))
    const count = value => /^\d+$/.test(String(value)) ? Number(value) : NaN
    const base = { record_type: 'reward_delta', entity_type: draft.entityType, effective_at: effectiveAt }
    function addStamina(record, state, name) {
      record.stamina_cost = count(state.value)
      if (name && (!Number.isInteger(record.stamina_cost) || record.stamina_cost < 0 || record.stamina_cost > MAX_STAMINA_COST)) {
        throw new TypeError(`${name}体力必须是 0 至 ${MAX_STAMINA_COST} 的整数`)
      }
      const hours = state.with + state.without
      if (hours > 0) record.dispatch_hours = hours
    }
    if (isDispatchChannel.value && draft.stamina[draft.channel]?.value) addStamina(base, draft.stamina[draft.channel])
    const entries = trainingByRuns.value ? trainingCalculation.value.entries : draft.entries
    const parts = mixedRewards.value ? splitMixedRewards(entries, draft.screenshot)
      : dispatchCombo.value ? DISPATCH_COMBO.parts : [{ entityType: 'item' }, { entityType: 'agent' }]
    const groups = parts.map(part => {
      const rewards = part.entries ?? entries.filter(entry => (entry.entity_type || draft.entityType) === part.entityType)
      const group = { entity_type: part.entityType, acquisition_channel: part.channel ?? manualAcquisitionChannel(draft.channel, draft.customChannel), entries: rewards }
      const state = draft.stamina[part.channel]
      if (part.channel && part.channel !== BASE_INTEL_CHANNEL && state?.value) {
        if (!rewards.length) throw new TypeError(`已填写${part.name}体力，请选择${part.name}奖励或清空该地体力。`)
        addStamina(group, state, part.name)
      }
      return group
    }).filter(group => group.entries.length)
    const records = draft.presets.length ? draft.presets.map(preset => ({
      ...base, record_id: dailyRewardRecordId(preset.id, effectiveAt), acquisition_channel: preset.channel,
      entries: [{ id: preset.itemId, name: preset.itemName, count: count(preset.count) }],
    })) : groups.map(group => ({ ...base, ...group, record_id: `yuanhub:reward:${createUuid()}`,
      entries: group.entries.map(entry => ({ id: entry.id, name: entry.name, count: count(entry.count) })) }))
    records.forEach(record => validateManualRewardChannel(record, entities.value, dispatchCombo.value ? record.acquisition_channel : draft.channel))
    if (base.stamina_cost !== undefined && groups.length > 1) throw new TypeError('为避免重复统计体力，请清空体力后一起录入，或将背包道具和密探心纸分开录入。已选内容已保留。')
    const doc = buildRewardDocument(records, targetAccount, entities.value)
    const annotate = protectedReward.value
    if ((draft.presets.length && draft.whiteCoinPurpose === 'annotation') || annotate) {
      checkingBaseline.value = true
      const current = await getCurrent({ accountId: targetAccount, entityType: draft.entityType }, { fresh: true })
      if (!isCurrent() || mode.value !== 'manual') return
      validateRewardAnnotation(current, effectiveAt, draft.entityType, doc.records.flatMap(record => record.entries.map(entry => entry.id)))
      if (annotate) {
        const response = await previewRewardAnnotations(doc, requestOptions)
        if (!isCurrent() || mode.value !== 'manual') return
        if (!response || !Number.isSafeInteger(response.expected_inventory_revision) || response.expected_inventory_revision < 0 || !Array.isArray(response.entries)) throw new Error('未收到有效的补记预览，请重新预览')
        const uncovered = response.entries.find(entry => !entry.history_only)
        if (uncovered) {
          const name = entities.value.find(entity => entity.entity_type === uncovered.entity_type && entity.id === uncovered.id)?.name || uncovered.id
          throw new Error(`「${name}」未被盘点覆盖，请回到盘点核对后再补记`)
        }
        if (!response.can_confirm || response.entries.length !== doc.records.reduce((sum, record) => sum + record.entries.length, 0)) throw new Error('部分碎片未被盘点覆盖，请回到盘点核对后再补记')
        annotationPreview.value = response
        annotationDocument.value = doc
      }
    }
    rows.value = doc.records.map(record => ({ key: record.record_id, block: 1, record, status: dispatchAnnotation.value || draft.whiteCoinPurpose === 'annotation' ? '补标已盘点收入' : '手动添加', selected: true, error: '' }))
    previewed.value = true
    await nextTick()
    heading.value?.closest('.reward-panel')?.querySelector('.preview-section')?.scrollIntoView({ block: 'nearest' })
  } catch (err) { if (isCurrent()) showError(err.message) }
  finally { if (manual.value === draft) checkingBaseline.value = false }
}
function pickFile(event) { const file = event.target.files?.[0]; event.target.value = ''; readReportFile(file) }
function dropFile(event) { dragActive.value = false; if (event.dataTransfer.files.length !== 1) { showError('请每次选择一份报告'); return }; readReportFile(event.dataTransfer.files[0]) }
async function readReportFile(file) {
  if (!file || locked.value || props.disabled || !entities.value.length) return
  const seq = ++fileReadSeq
  clearPreview(); reportText.value = ''; fileName.value = ''; readingFile.value = false
  if (file.size > 5 * 1024 * 1024) { showError('报告超过 5 MB，请按日期拆分后导入'); return }
  readingFile.value = true
  try {
    const text = await file.text()
    if (seq !== fileReadSeq) return
    fileName.value = file.name; reportText.value = text
    previewReport()
  } catch (err) { if (seq === fileReadSeq) showError(err.message || '文件读取失败') }
  finally { if (seq === fileReadSeq) readingFile.value = false }
}
function previewReport() {
  if (locked.value || props.disabled) return
  clearPreview()
  try {
    if (new Blob([reportText.value]).size > 5 * 1024 * 1024) throw new Error('报告超过 5 MB，请按日期拆分后导入')
    const preview = parseRewardReport(reportText.value, props.accountId, entities.value, props.game)
    rows.value = preview.rows; previewed.value = true
  } catch (err) { showError(err.message) }
}
function selectAll() { rows.value.forEach(row => { row.selected = !row.error }) }
function selectFailed() { rows.value.forEach(row => { row.selected = !row.error && !!row.status?.includes('上报失败') }) }
function toggleDetails(key) { if (expandedRows.value.has(key)) expandedRows.value.delete(key); else expandedRows.value.add(key) }
const retryRewardMessage = '鸡炙已扣减，公务奖励入账尚未确认。请点「原样重试」完成奖励入账。'
function collectScreenshotProblems(records) {
  if (!screenshotEntry.value || trainingByRuns.value) return
  try {
    const saved = new Map()
    for (const record of records) {
      for (const entry of record.entries) {
        const key = record.entity_type + ':' + entry.id
        saved.set(key, (saved.get(key) ?? 0) + Number(entry.count))
      }
    }
    const removed = manual.value.screenshot?.removed
    const allowed = removed?.size ? allowedRewardKeys() : null
    offerReports(screenshotEntry.value.problems(key => {
      const entry = selectedRewards.value.get(key)
      const applied = screenshotAmounts.get(entry)
      if (applied && saved.has(key)) return Math.max(0, saved.get(key) - applied.initialManual)
      if (!saved.has(key) && removed?.has(key) && allowed?.has(key)) return 0
    }))
  } catch { /* 截图诊断失败不影响已确认的入簿结果。 */ }
}
function submit() {
  return submitReward(captureRewardSubmission())
}
async function submitReward({ targetAccount, targetGame, targetDraft, current, requestOptions }) {
  if (!pendingDocument.value && (dailyMode.value || manual.value.presets.some(entry => entry.id === 'monthly-card')) && (dailyLoading.value || dailyStatusError.value)) return
  if (busy.value || checkingBaseline.value || (props.disabled && !officialUse.value) || !props.accountId || result.value) return
  error.value = ''
  try {
    busy.value = true
    if (!pendingDocument.value && props.compactDaily && manual.value.presets.some(preset => dailyRecorded.value.has(preset.id))) {
      throw new Error('所选奖励已有记录，请取消该项后再保存。')
    }
    if (!pendingDocument.value && props.compactDaily && quickPanel.value !== 'history' &&
        businessDate() !== businessDate(selectedRecords.value[0]?.effective_at)) {
      scheduleDailyBoundary()
      throw new Error('游戏日已切换，请核对所选奖励后再提交。')
    }
    if (!pendingDocument.value && mode.value === 'manual' && manual.value.presets.length && manual.value.whiteCoinPurpose === 'annotation') {
      const inventory = await getCurrent({ accountId: targetAccount, entityType: 'item' }, { fresh: true })
      if (!current()) return
      validateRewardAnnotation(inventory, selectedRecords.value[0]?.effective_at, 'item', selectedRecords.value.flatMap(record => record.entries.map(entry => entry.id)))
    }
    if (!pendingDocument.value) {
      if (protectedReward.value) {
        if (!annotationPreview.value?.can_confirm || !annotationDocument.value) throw new Error('请重新预览补记，再确认提交')
        pendingAnnotationRevision.value = annotationPreview.value.expected_inventory_revision
        pendingDocument.value = annotationDocument.value
      } else {
        pendingAnnotationRevision.value = null
        const doc = mode.value === 'report'
          ? buildReportDocument(selectedRecords.value, targetAccount, entities.value, props.game)
          : buildRewardDocument(selectedRecords.value, targetAccount, entities.value)
        const cost = validateOfficialCost()
        if (cost) {
          const { row, occurredAt } = cost
          const body = {
            account_id: targetAccount, game: targetGame, operation_id: createUuid(), expected_inventory_revision: officialStock.value.inventory_revision,
            action: 'use', ticket_id: 'jizhi', quantity: -row.count, channel: OFFICIAL_AFFAIRS_CHANNEL,
            ...(occurredAt ? { occurred_at: occurredAt } : {}),
          }
          const detail = `鸡炙 −${body.quantity} 个（${row.before} → ${row.after}）。`
          const confirmed = await dialog.confirm({ title: '确认记录公务奖励和鸡炙消耗？', message: detail, confirmText: '确认记账', cancelText: '返回修改' })
          if (!confirmed || !current() || props.disabled) return
          officialUse.value = { body, row, completed: false }
        }
        pendingDocument.value = doc
      }
    }
    if (officialUse.value && !officialUse.value.completed) {
      const { body } = officialUse.value
      let deduction, failure
      try {
        const response = await recordDrawResources(body, requestOptions.expectedUserId)
        if (!current()) return
        deduction = classifyDeductionReceipt({ targetAccount, body, response })
        if (deduction === 'deducted') {
          officialUse.value.completed = true
          emit('imported', targetAccount)
        }
      } catch (err) {
        if (!current()) return
        failure = err
        deduction = classifyDeductionReceipt({ targetAccount, body, error: err })
      }
      if (deduction !== 'deducted') {
        const rejected = deduction === 'rejected' || deduction === 'conflict'
        if (rejected) {
          officialUse.value = null
          pendingDocument.value = null
        }
        void loadOfficialStock()
        await showError(rejected ? `${failure.message || '鸡炙扣减失败'}。公务奖励尚未入账，请核对鸡炙库存后再保存。` : '鸡炙扣减结果尚未确认，公务奖励尚未入账。请点「原样重试」确认本次扣减。')
        return
      }
    }
    const isAnnotation = pendingAnnotationRevision.value !== null
    const response = isAnnotation
      ? await annotateRewards(pendingDocument.value, pendingAnnotationRevision.value, requestOptions)
      : await importInventory(pendingDocument.value, requestOptions)
    if (!current()) return
    const receipt = classifyRewardReceipt({ document: pendingDocument.value, deducted: officialUse.value?.completed, response })
    if (receipt !== 'success') {
      await showError(receipt === 'retry-reward' ? retryRewardMessage : '未收到有效的补录结果，请原样重试确认状态')
      return
    }
    if (isAnnotation && (response.accepted !== response.history_only || response.superseded !== 0)) throw new Error('补记回执未确认库存保护结果，请原样重试')
    annotationResult.value = isAnnotation
    pendingAnnotationRevision.value = null
    if (props.compactDaily && businessDate(pendingDocument.value.records[0]?.effective_at) === dailyDate.value) {
      manual.value.presets.forEach(preset => dailyRecorded.value.add(preset.id))
    }
    collectScreenshotProblems(pendingDocument.value.records)
    if (slipSheet.value) {
      channelStash.delete(manual.value.channel)
      resetChannelNotice()
      rememberRewards()
      const records = pendingDocument.value.records
      if (records.length && response.accepted === records.length && !response.duplicates &&
          !response.warnings?.length && !screenshotEntry.value?.hasWarnings && !reportPrompt.value && !officialUse.value) {
        savedRecord.value = { pending: records.map(record => record.record_id), total: records.length, current }
      }
    }
    result.value = response; pendingDocument.value = null
    window.dispatchEvent(new CustomEvent('yuanhub:mailbox-updated', { detail: { accountId: targetAccount, userId: requestOptions.expectedUserId, source: 'reward' } }))
    if (snapshotBackfill.value) {
      busy.value = false
      close()
      emit('snapshot-saved')
      emit('imported', targetAccount)
      return
    }
    emit('imported', targetAccount)
    await nextTick()
    resultBox.value?.focus({ preventScroll: true })
    if (ledgerMode.value && reportPrompt.value) ledgerFeedback.value?.scrollIntoView({ block: 'center' })
    else if (ledgerMode.value) resultBox.value?.scrollIntoView({ block: slipSheet.value ? 'end' : 'nearest' })
    else if (resultBox.value) revealFocusedControl()
  } catch (err) {
    if (current()) {
      const receipt = classifyRewardReceipt({ document: pendingDocument.value, deducted: officialUse.value?.completed, error: err })
      if (receipt === 'reward-rejected') {
        officialUse.value.rewardRejected = true
        pendingDocument.value = null
        clearPreview()
        await showError(`已扣减 ${officialUse.value.body.quantity} 个鸡炙，公务奖励入账被拒绝。草稿已保留。请关闭后到库存「历史」核对，删除本次「鸡炙使用 · 待办公务」即可撤销扣减。`)
        return
      }
      if (receipt === 'retry-reward') {
        await showError(retryRewardMessage)
        return
      }
      const rejected = receipt === 'rejected' || receipt === 'conflict'
      const rejectedAnnotation = pendingAnnotationRevision.value !== null && rejected
      if (rejectedAnnotation) {
        pendingAnnotationRevision.value = null
        clearPreview()
      }
      if (rejected) pendingDocument.value = null
      if (receipt === 'conflict' && dailyMode.value) { previewed.value = false; rows.value = []; await loadDailyStatus() }
      if (!current()) return
      await showError(err.code === 'mailbox_claim_conflict' ? err.message : rejectedAnnotation ? `${err.message || '库存盘点已变化'}。草稿已保留，请核对盘点后重新预览。` : receipt === 'conflict' && (dailyMode.value || manual.value.presets.length) ? '所选日常来源已有记录，未重复入账。请核对已记录项目后补录其他来源；修正时先在操作历史删除原记录。' : err.message || '补录失败，请重试')
    }
  } finally { if (manual.value === targetDraft) busy.value = false }
}
function startNext() {
  clearPreview(); resetManual(); quickCounts.value = {}; dailyZhuyuSelectionNote.value = ''
  if (dailyMode.value) queueDailyRefresh()
  reportText.value = ''; fileName.value = ''; search.value = ''; rarity.value = 0; agentProf.value = ''
  if (ledgerMode.value) {
    if (slipSheet.value) {
      restorePreferences()
      const last = [...channelStash.keys()].at(-1)
      if (last) offerSwitch(last, channelStash.get(last).summary + '还没保存')
    }
    const inputPane = scrollBody.value?.querySelector('.manual-form .ledger-input')
    if (inputPane) inputPane.scrollTop = 0
    if (scrollBody.value) scrollBody.value.scrollTop = 0
    if (shortViewport.value && dialogEl.value) dialogEl.value.scrollTop = 0
    heading.value?.focus({ preventScroll: true })
  }
}
function warningText(warning) { return typeof warning === 'string' ? warning : warning?.message || JSON.stringify(warning) }
function displayDay(value) { return new Date(value).toLocaleDateString('zh-CN', { month: '2-digit', day: '2-digit' }) }
function displayClock(value) { return new Date(value).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false }) }
function statusLabel(value) { return value?.includes('失败') ? '上报失败' : value?.includes('成功') ? '已上报' : ['手动添加', '补标已盘点收入'].includes(value) ? value : '待核对' }
onMounted(() => {
  if (props.compactDaily && props.accountId) void loadDailyZhuyuPreference()
  window.addEventListener('yuanhub:mailbox-updated', refreshMailboxDaily)
  window.addEventListener('yuanhub:inventory-updated', refreshMailboxDaily)
  document.addEventListener('visibilitychange', refreshVisibleDaily)
  scheduleDailyBoundary()
  if (props.compactDaily && props.accountId) { resetManual(); void loadDailyStatus(); void loadMonthlyPreference(props.homeDaily) }
})
onBeforeUnmount(() => {
  clearStash()
  unsubscribeDaily()
  clearTimeout(refreshTimer)
  clearTimeout(dayTimer)
  document.removeEventListener('visibilitychange', refreshVisibleDaily)
  window.removeEventListener('yuanhub:mailbox-updated', refreshMailboxDaily)
  window.removeEventListener('yuanhub:inventory-updated', refreshMailboxDaily)
  disposed = true
  window.removeEventListener('beforeunload', beforeUnload)
  unlockBackgroundScroll()
  emit('busy', false)
})
</script>

<style scoped>
.daily-quick { color: var(--ink); }
.daily-quick fieldset { border: 0; }
.daily-pending .daily-quick-option { position: relative; }
.daily-pending .daily-quick-option > * { visibility: hidden; }
.daily-pending .daily-quick-option::after {
  content: "";
  position: absolute;
  inset: 4px;
  border-radius: 6px;
  background: color-mix(in srgb, var(--paper) 78%, var(--surface));
}
.daily-quick-heading small, .daily-quick-option small { color: var(--ink-60); }
.daily-quick-option { border: 1px solid var(--line); border-radius: 9px; background: var(--cream); cursor: pointer; }
.daily-quick-option:not(.recorded):has(input:checked) { border-color: var(--theme-accent-text, var(--tea)); background: color-mix(in srgb, var(--yellow) 24%, var(--surface)); }
.daily-quick-option.recorded { background: var(--surface); cursor: default; }
.daily-quick :is(button, summary):focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.quick-feedback { overflow-wrap: anywhere; }
.manual-contents { display: contents; }

.compact-manual { grid-template-columns: minmax(0, 1fr); }
.compact-manual .reward-panel { min-width: 0; font-size: 14px; container-type: inline-size; }
.compact-manual .reward-panel::before { display: none; }
.compact-manual .panel-heading { background: var(--surface); }
.compact-manual .heading-emblem { background: var(--cream); border-color: var(--line); box-shadow: none; }
.compact-manual h3 { margin: 0; font: 700 22px/1.25 var(--font-s); }
.ledger-tabs, .compact-manual :deep(.ledger-time-options) { display: flex; flex: none; gap: 8px; padding: 4px; border-radius: 999px; background: var(--cream); box-shadow: inset 0 0 0 1px var(--line); }
.ledger-tabs button, .compact-manual :deep(.ledger-time-options button) { min-height: 36px; padding: 0 16px; border-radius: 999px; color: var(--ink-60); font: 600 14px var(--font-b); }
.ledger-tabs button[aria-pressed="true"], .compact-manual :deep(.ledger-time-options button[aria-pressed="true"]) { color: var(--ink); background: var(--surface); box-shadow: 0 1px 3px var(--line); }
.compact-manual :is(button, .channel-choices label) { transition: color .15s, background-color .15s; }
.ledger-title:focus-visible, .channel-choices label:has(input:focus-visible) { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.ledger-step { display: flex; align-items: center; gap: 8px; margin: 0 0 12px; font: 600 13px/1.5 var(--font-b); }
.ledger-step > span { display: grid; place-items: center; width: 18px; height: 18px; border-radius: 50%; color: var(--on-strong); background: var(--tea); font-size: 11px; }
.reward-step { margin-top: 24px; }
.channel-choices { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
.channel-choices label { position: relative; display: flex; align-items: center; gap: 8px; min-height: var(--control-h-sm); padding: 8px 12px; border-radius: 12px; background: var(--surface); box-shadow: inset 0 0 0 1px var(--line); cursor: pointer; }
.channel-choices label:hover { background: var(--cream); }
.channel-choices label:has(input:checked) { background: var(--cream); box-shadow: inset 0 0 0 1.5px var(--theme-focus, var(--tea)); }
.channel-choices label:has(input:disabled) { cursor: not-allowed; }
.channel-choices label > svg { flex: none; color: var(--ink-60); }
.channel-choices .channel-check { top: 4px; right: 4px; width: 16px; height: 16px; border: 0; }
.channel-choices b { font-size: 13px; white-space: nowrap; }
.ledger-channel-extra { display: flex; align-items: start; flex-wrap: wrap; gap: 8px 16px; margin-top: 12px; padding: 12px; border-radius: 10px; background: var(--cream); }
.ledger-channel-extra .reward-metadata { display: flex; flex-wrap: wrap; gap: 8px; margin: 0; }
.ledger-channel-extra .combo-stamina { width: 100%; min-width: 0; gap: 16px 24px; }
.ledger-channel-extra .reward-metadata:has(.stamina-row) { flex: 1 1 100%; }
@media (min-width: 768px) { .ledger-channel-extra .combo-stamina .stamina-row { flex: 1 1 252px; } }
.fixed-grid + .ledger-step { margin-top: 16px; }
.ledger-channel-extra .reward-metadata:has(.custom-channel-field), .ledger-dispatch-purpose { flex: 1 1 240px; min-width: 0; }
.ledger-channel-extra :is(label, .custom-channel-field) > span:first-child, .ledger-dispatch-purpose .whitecoin-purpose { font-size: 13px; font-weight: 600; }
.ledger-channel-extra :is(label, .custom-channel-field) small { font-size: 12px; }
.ledger-channel-extra :is(input, select), .ledger-dispatch-purpose select { height: var(--control-h); padding-block: 5px; font-size: 14px; font-weight: 400; }
.ledger-channel-extra .custom-channel-field { width: auto; flex: 1 1 220px; }
.ledger-dispatch-purpose .whitecoin-purpose { gap: 8px; margin: 0; }
.ledger-dispatch-purpose .shortcut-note { margin-top: 8px; color: var(--ink-60); }
.compact-manual .training-mode-section { padding: 0 0 12px; }
.compact-manual .training-group-options button { min-height: var(--control-h-sm); }
.compact-manual .training-stepper { gap: 4px; }
.compact-manual .training-stepper .outline-button { min-height: 36px; }
.compact-manual .training-fields .training-stepper input,
.compact-manual .cost-stepper :is(input, .outline-button) { min-height: 36px; padding-block: 4px; }
.compact-manual :is(.training-records .text-button, .training-entry-actions .text-button, .training-entry-actions .add-training, .record-info) { min-width: var(--control-h-sm); min-height: var(--control-h-sm); }
.compact-manual .channel-section, .compact-manual .reward-picker { padding: 0; }
.ledger-picker-controls { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-bottom: 12px; }
.ledger-picker-controls .picker-tools { display: contents; }
.ledger-picker-controls > .shortcut-note { order: 1; flex-basis: 100%; margin: 0; color: var(--ink-60); }
.ledger-picker-controls .type-options { margin: 0; gap: 8px; }
.ledger-picker-controls select { min-width: 44px; min-height: var(--control-h); font-weight: 400; }
.ledger-picker-controls :is(.type-options, .rarity-options) button { min-height: 32px; }
.ledger-picker-controls .search-field { min-width: 120px; min-height: var(--control-h); background: var(--surface); border-radius: 999px; }
.ledger-picker-controls .search-field input { font-size: 14px; font-weight: 400; }
.compact-manual .reward-grid { --tile-size: 52px; --tile-half: 26px; --tile-padding: 8px; grid-template-columns: repeat(auto-fill, minmax(80px, 1fr)); gap: 8px; max-height: none; overflow: visible; padding: 4px; }
.compact-manual .reward-grid:empty { display: none; }
.compact-manual .reward-tile { padding: 8px 4px; border: 0; }
.compact-manual .reward-tile.chosen { box-shadow: inset 0 0 0 1.5px var(--theme-focus, var(--tea)); }
.compact-manual .tile-image { width: var(--tile-size); height: var(--tile-size); }
.compact-manual .tile-plus { display: none; }
.compact-manual .tile-count { top: 4px; right: 4px; }
/* 保留角标文字占位，让输入框随位数向左展开。 */
.compact-manual :deep(.tile-count-editor:focus-within) {
  min-width: 30px;
  max-width: calc(100% - 8px);
  height: 24px;
  border: 2px solid var(--theme-focus, var(--tea));
  background: var(--surface);
  color: var(--ink);
  font: 600 16px/1 var(--font-b);
  font-variant-numeric: tabular-nums;
}
.compact-manual :deep(.tile-count-editor:focus-within > span) { visibility: hidden; }
.compact-manual :deep(.tile-count-editor input:focus) { inset: 0; width: 100%; height: 100%; min-height: 0; padding: 0; outline: none; font: inherit; opacity: 1; }
.compact-manual .tile-minus { top: calc(var(--tile-padding) + var(--tile-size) - 21px); left: calc(50% - var(--tile-half) - 4px); width: 28px; height: 28px; }
.compact-manual :is(.tile-name, .picker-caption) { font-size: 12px; }
.compact-manual .tile-name { font-weight: 600; }
.compact-manual :deep(.ledger-slip) { display: contents; }
.compact-manual :deep(.ledger-slip-body) { min-width: 0; padding: 20px; border-top: 1px solid var(--line); background: var(--cream); }
.compact-manual :deep(.ledger-title) { margin: 0; font: 700 16px/1.4 var(--font-s); }
.ledger-metadata { display: grid; grid-template-columns: auto minmax(0, 1fr); align-items: center; gap: 4px 12px; margin: 16px 0 0; font-size: 13px; }
.ledger-metadata dt, .ledger-total > span { color: var(--ink-60); }
.ledger-metadata dd { margin: 0; overflow-wrap: anywhere; }
.compact-manual :deep(.ledger-time) { display: grid; gap: 8px; margin-top: 16px; }
.compact-manual :deep(.ledger-time-title) { font: 600 13px/1.5 var(--font-b); }
.compact-manual :deep(.ledger-time-options button) { flex: 1; padding: 0 8px; border: 0; background: transparent; font-size: 13px; cursor: pointer; transition: color .15s, background-color .15s; }
.compact-manual :deep(.ledger-time-options button:focus-visible) { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.compact-manual :deep(.ledger-time-options button:disabled) { opacity: .45; cursor: not-allowed; }
.compact-manual :deep(:is(.ledger-time-summary, .ledger-time-note)) { margin: 0; font: 12px/1.5 var(--font-b); color: var(--ink-60); font-variant-numeric: tabular-nums; }
.compact-manual :deep(.ledger-time-note) { display: block; margin-top: 8px; }
.ledger-slip-body .baseline-note { font-size: 12px; }
.compact-manual :deep(.ledger-rule) { margin-top: 16px; border-top: 1px dashed var(--line); padding-top: 12px; }
.compact-manual :deep(.ledger-footer) { position: sticky; bottom: 0; z-index: var(--z-sticky-low); display: grid; gap: 8px; padding: 12px 20px max(12px, env(safe-area-inset-bottom)); border-top: 1px dashed var(--line); background: var(--cream); }
.ledger-total { display: flex; align-items: center; gap: 8px; font-size: 13px; font-variant-numeric: tabular-nums; }
.ledger-total > .basket-jump { margin-inline-start: auto; }
.compact-manual :deep(.ledger-primary) { width: 100%; min-height: 46px; padding: 8px 12px; border: 0; border-radius: 12px; background: var(--tea); color: var(--on-strong); box-shadow: 0 5px 12px -8px var(--tea); font: 700 15px/1.4 var(--font-b); cursor: pointer; transition: color .15s, background-color .15s; }
.compact-manual :deep(.ledger-primary:hover:not(:disabled)) { background: var(--theme-control-bg, var(--ink)); }
.compact-manual :deep(.ledger-primary:disabled) { opacity: 1; background: color-mix(in srgb, var(--tea) 18%, transparent); color: var(--ink-35); box-shadow: none; cursor: not-allowed; }
.compact-manual :deep(.ledger-hint) { margin: 0; font: 12px/1.5 var(--font-b); color: var(--ink-60); text-align: center; }
.ledger-slip .text-button { min-width: 32px; min-height: 32px; font-size: 12px; }
.ledger-slip .basket-heading { justify-content: flex-end; }
.ledger-slip .basket-empty { min-height: 80px; padding: 16px; border: 1px dashed var(--line); border-radius: 12px; font-size: 13px; text-align: center; }
.ledger-slip .basket-list { max-height: none; overflow: visible; margin: 0; padding: 0; }
.ledger-slip .basket-list li { gap: 8px; flex-wrap: wrap; }
.ledger-slip .basket-name { display: flex; align-items: center; gap: 8px; flex-basis: 64px; font-size: 13px; }
.ledger-slip .basket-name .reward-item-icon { width: 28px; height: 28px; flex-basis: 28px; }
.ledger-slip .quantity-control { gap: 4px; }
.ledger-slip :is(.quantity-control button, .remove-reward) { flex: none; width: 32px; min-height: 36px; }
.ledger-slip .quantity-control input { width: 42px; height: 36px; font-size: 14px; }
@media (min-width: 768px) {
  .ledger-slip .quantity-control input.long-count { width: calc(6ch + 8px); }
}
.ledger-input > div > .error-message { margin: 0 0 16px; }
.ledger-input .error-message a { align-content: center; min-height: var(--control-h); }
.ledger-input :is(.preview-section, .result) { margin: 16px 0 0; }
.ledger-input .preview-section { padding: 16px 0 0; }
.ledger-input .preview-list { max-height: none; overflow: visible; }
@container not (min-width: 920px) {
  .compact-manual:not(.is-short-viewport) .reward-dialog-scroll { display: flex; flex-direction: column; scroll-padding-bottom: calc(124px + env(safe-area-inset-bottom)); }
  .compact-manual:not(.is-short-viewport) :is(.manual-form, .resource-entry-pane),
  .compact-manual:not(.is-short-viewport) :deep(:is(.resource-entry-pane > .draw-resource-entry, .ledger-layout)) { display: flex; flex: 1 0 auto; flex-direction: column; }
  .compact-manual:not(.is-short-viewport) :deep(.ledger-slip-body) { flex: 1 0 auto; }
}
.compact-manual.is-short-viewport :deep(.ledger-footer) { position: static; }

.rotated { transform: rotate(180deg); }
.slip-sheet:not(.is-short-viewport) .reward-panel { padding-bottom: 0; }
.slip-bar { display: none; }
.undo-bar { position: absolute; z-index: var(--z-sticky-low); right: 20px; bottom: calc(100% + 8px); left: 20px; display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 40px; padding: 4px 4px 4px 14px; border-radius: 10px; background: var(--tea); color: var(--on-strong); font-size: 13px; }
.saved-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 36px; font-size: 13px; }
.saved-row svg { margin-right: 5px; vertical-align: -2px; }
.saved-row button { position: relative; flex: none; min-height: 30px; padding: 0 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); font: 600 13px var(--font-b); }
.saved-row button::after { content: ""; position: absolute; inset: -7px 0; }
.undo-bar button { position: relative; min-width: 52px; min-height: 32px; border-radius: 8px; color: inherit; font: 700 13px var(--font-b); }
.undo-bar button:hover { background: color-mix(in srgb, var(--on-strong) 14%, transparent); }
.undo-bar button:focus-visible { outline-color: currentColor; outline-offset: -3px; }
.compact-manual.slip-sheet:not(.is-short-viewport) :deep(.ledger-footer) { position: relative; grid-template-columns: minmax(0, 1fr); }
.manual-form.is-saved :is(.ledger-input > fieldset, .ledger-slip-body) { opacity: .65; }
.manual-form.is-saved :deep(:is(.ledger-input, .ledger-slip-body) :is(button, select):disabled) { opacity: 1; }
.manual-form.is-saved .ledger-picker-controls select:disabled { background-color: var(--field-fill, var(--field-bg)); color: var(--ink); }
.undo-error { position: absolute; bottom: 100%; inset-inline: 0; margin: 0; padding: 8px 16px; background: var(--surface); color: var(--theme-danger-text, var(--rouge)); font-size: 13px; }
.is-short-viewport .undo-error { position: static; }
.training-counted { display: inline-flex; align-items: center; gap: 4px; margin-right: auto; color: var(--ink-60); font-size: 12px; }
.training-records .is-drafting b { color: var(--ink-60); }
.ledger-slip .ledger-dispatch-purpose { margin-top: 14px; }
.ledger-slip .ledger-dispatch-purpose select { flex: 1; min-width: 0; }
.slip-sheet .ledger-slip .basket-heading { justify-content: space-between; min-height: 32px; font-size: 13px; }
.slip-sheet .training-mode-section { position: relative; border-bottom: 0; }
.slip-sheet .training-mode-section .shortcut-options { align-items: center; }
.slip-sheet .training-level-settings { position: static; margin-left: auto; }
.source-field { position: relative; }
.source-row { position: relative; display: flex; align-items: center; gap: 8px; width: 100%; min-height: 44px; padding: 0 12px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); font: 700 14px var(--font-b); text-align: left; }
.source-row > span { margin-right: 4px; color: var(--ink-60); font-size: 13px; font-weight: 400; }
.source-row > svg { flex: none; color: var(--ink-60); }
.source-row > svg:last-child { margin-left: auto; }
.source-row[aria-expanded="true"] { border-color: var(--tea); z-index: 2; }
.source-away { position: fixed; z-index: 1; inset: 0; }
.source-field > .channel-choices { position: absolute; z-index: 3; top: calc(100% + 6px); right: 0; left: 0; padding: 10px; border: 1px solid var(--line); border-radius: 14px; background: var(--surface); box-shadow: 0 12px 28px -14px color-mix(in srgb, var(--ink) 50%, transparent); }
@container not (min-width: 920px) {
  /* 仅主内容为底栏预留滚动距离，避免浏览器把已吸底的控件再次滚到视口中央。 */
  .slip-sheet:not(.is-short-viewport) .reward-dialog-scroll { scroll-padding-bottom: 0; }
  .slip-sheet:not(.is-short-viewport) :deep(.ledger-input :is(:focus-visible, .result, .report-prompt)) { scroll-margin-bottom: calc(124px + env(safe-area-inset-bottom)); }
  .slip-sheet:not(.is-short-viewport) :deep(.ledger-slip :focus-visible) { scroll-margin-bottom: 0; }
  .slip-sheet:not(.is-short-viewport) :deep(.ledger-input) { flex: 1 0 auto; }
  .slip-sheet:not(.is-short-viewport) :deep(.ledger-slip) { position: sticky; bottom: 0; z-index: var(--z-sticky-low); display: block; }
  .slip-sheet:not(.is-short-viewport) :deep(.ledger-slip.is-open)::before { content: ""; position: fixed; inset: 0; background: var(--theme-overlay, color-mix(in srgb, var(--ink) 50%, transparent)); }
  .slip-sheet:not(.is-short-viewport) :deep(.ledger-slip-body) { position: absolute; right: 0; bottom: 100%; left: 0; max-height: min(400px, calc(var(--modal-viewport-height, 100dvh) - 260px)); overflow-y: auto; overscroll-behavior: contain; border-top: 0; border-radius: 18px 18px 0 0; opacity: 0; visibility: hidden; transform: translateY(16px); transition: opacity .18s, transform .18s, visibility 0s .18s; }
  .slip-sheet:not(.is-short-viewport) :deep(.ledger-slip.is-open .ledger-slip-body) { opacity: 1; visibility: visible; transform: none; transition: opacity .18s, transform .18s; }
  .slip-sheet:not(.is-short-viewport) :deep(.ledger-footer) { padding-top: 6px; }
  .slip-sheet:not(.is-short-viewport) :deep(.ledger-hint) { position: absolute; inset-inline: 0; bottom: 100%; padding: 4px 16px; background: var(--cream); }
  .slip-sheet:not(.is-short-viewport) :deep(.is-open .ledger-hint) { display: none; }
  .slip-sheet:not(.is-short-viewport) :is(.ledger-total, .ledger-metadata) { display: none; }
  .slip-sheet:not(.is-short-viewport) .basket-heading { padding-top: 6px; }
  .slip-sheet:not(.is-short-viewport) :deep(.slip-bar) { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 36px; padding: 0; border: 0; background: transparent; color: var(--ink); font: 400 13px var(--font-b); font-variant-numeric: tabular-nums; cursor: pointer; }
  .slip-sheet:not(.is-short-viewport) :deep(.slip-when) { display: inline-flex; align-items: center; gap: 5px; padding: 3px 10px 3px 8px; border-radius: 99px; background: var(--surface); box-shadow: inset 0 0 0 1px var(--line); font-weight: 600; white-space: nowrap; }
  .slip-sheet:not(.is-short-viewport) :deep(.slip-count) { flex: 1; min-width: 0; overflow: hidden; text-align: right; text-overflow: ellipsis; white-space: nowrap; }
  .slip-sheet:not(.is-short-viewport) :deep(.slip-bar svg) { flex: none; color: var(--ink-60); }
  .slip-sheet:not(.is-short-viewport) :deep(.slip-bar .rotated) { transform: rotate(180deg); }
}
@media (max-width: 767px) {
  .undo-bar { right: 16px; left: 16px; }
  .slip-sheet .ledger-channel-extra { margin-top: 10px; padding: 10px 12px; }
}
@media (prefers-reduced-motion: reduce) { .slip-sheet :deep(.ledger-slip-body) { transition: none !important; } }

.slip-sheet :deep(:is(.search-field, .quantity-control, .training-stepper, .stamina-stepper, .draw-quantity, .clock-segments, .date-input) input:focus) { border-color: transparent; box-shadow: none; }
.slip-sheet .ledger-slip .quantity-control:focus-within { border-color: var(--theme-focus, var(--tea)); box-shadow: inset 0 0 0 1px var(--theme-focus, var(--tea)); }
@media (max-width: 767px) {
  .slip-sheet .reward-grid:not(.fixed-grid) { min-height: calc(var(--modal-viewport-height, 100dvh) - 300px); align-content: start; }
  .slip-sheet .tile-minus { left: calc(50% - var(--tile-half) - 9px); }
  .slip-sheet .tile-minus::after { content: ""; position: absolute; inset: 0 0 -8px -8px; }
  .is-typing .panel-heading { display: none; }
  .is-typing .reward-grid:not(.fixed-grid) { min-height: calc(var(--modal-viewport-height, 100dvh) - 150px); }
  .is-typing .manual-form .ledger-footer, .is-typing :deep(.ledger-footer) { padding-block: 4px max(4px, env(safe-area-inset-bottom)); }
  .is-typing :deep(.ledger-primary), .is-typing .ledger-primary, .is-typing :deep(.ledger-hint), .is-typing .ledger-hint { display: none; }
  .is-typing.slip-sheet:not(.is-short-viewport) :deep(.ledger-slip-body) { max-height: calc(var(--modal-viewport-height, 100dvh) - 60px); }
}

.tile-section { grid-column: 1 / -1; margin: 0; color: var(--ink-60); font-size: 12px; line-height: 18px; }
.tile-section:not(:first-child) { padding-top: 6px; border-top: 1px dashed var(--line); }
.rarity-select { display: none; }
.slip-sheet .training-draft-rewards { min-height: 26px; align-items: center; }
.training-draft-rewards small { color: var(--ink-60); font-size: 12px; }
.slip-sheet .training-level-settings[open] summary::before { content: ""; position: fixed; inset: 0; z-index: 1; }
.saved-row > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
@container not (min-width: 920px) {
  .slip-sheet:not(.is-short-viewport) :deep(.slip-open) { display: flex; flex: 1; align-items: center; gap: 6px; min-width: 0; min-height: 36px; padding: 0; border: 0; background: transparent; color: inherit; font: inherit; }
  .slip-sheet:not(.is-short-viewport) :deep(.slip-count b) { margin-right: 6px; }
  .slip-sheet:not(.is-short-viewport) :deep(.slip-when) { position: relative; flex: none; min-height: 28px; border: 0; color: inherit; font-size: 13px; }
  .slip-sheet:not(.is-short-viewport) :deep(.slip-when)::after { content: ""; position: absolute; inset: -6px -4px; }
  .slip-sheet:not(.is-short-viewport) :deep(.slip-when[aria-expanded="true"]) { box-shadow: inset 0 0 0 1.5px var(--theme-focus, var(--tea)); }
  .slip-sheet:not(.is-short-viewport) :deep(.show-items :is(.ledger-time, .bill-time)) { display: none; }
  .slip-sheet:not(.is-short-viewport) :deep(.show-time :is(.ledger-title, .basket-heading, .basket-list, .basket-empty, .ledger-dispatch-purpose, .draw-ledger-detail)) { display: none; }
  .slip-sheet:not(.is-short-viewport) .show-items .ledger-slip-body > fieldset { display: flex; flex-direction: column; }
  .slip-sheet:not(.is-short-viewport) .show-items .ledger-dispatch-purpose { order: 5; }
  .slip-sheet:not(.is-short-viewport) .show-items .basket-heading { border-top: 0; margin-top: -30px; padding-top: 0; }
  .slip-sheet:not(.is-short-viewport) .show-items .basket-heading > span { visibility: hidden; }
  .slip-sheet:not(.is-short-viewport) :deep(.show-items .ledger-rule) { border-top: 0; }
  .slip-sheet:not(.is-short-viewport) :deep(.show-time .ledger-time) { margin-top: 0; }
}
@media (max-width: 767px) {
  .source-field { display: flow-root; }
  .source-field:has(> .source-row) { margin-right: 112px; }
  .source-row { gap: 6px; padding-inline: 10px; white-space: nowrap; }
  .slip-sheet .ledger-channel-extra .combo-stamina { row-gap: 6px; }
  .slip-sheet .reward-picker > .ledger-step { margin-bottom: 6px; }
  .slip-sheet .fixed-grid + .ledger-step { margin-top: 4px; }
  .slip-sheet .training-fields:not(.fixed-reward-fields) select { font-size: 14px; }
  .slip-sheet .training-entry-actions { gap: 8px; }
  .slip-sheet :deep(.tile-count-editor) { min-width: 30px; height: 24px; padding-inline: 5px; border: 1px solid var(--tea); border-radius: 6px; background: var(--surface); color: var(--ink); font: 600 14px/1 var(--font-b); }
  .slip-sheet :deep(.tile-count-editor:focus-within) { min-width: 34px; }
  .slip-sheet :deep(.tile-count-editor input:not(:focus)) { inset: -4px; width: calc(100% + 8px); height: calc(100% + 8px); }
  .is-beside.filled ~ .channel-section .source-field { margin-right: 0; }
  .is-beside.filled ~ .channel-section .source-field > .channel-choices { right: 0; }
  .source-field ~ * { clear: both; }
  .source-field > .channel-choices { right: -112px; }
  .slip-sheet .ledger-channel-extra:not(:has(.custom-channel-field)) { margin-top: 8px; padding: 0; background: none; }
  .slip-sheet .reward-step { display: none; }
  .slip-sheet .reward-picker, .slip-sheet .training-mode-section { margin-top: 10px; }
  .slip-sheet .ledger-picker-controls { flex-wrap: nowrap; margin-bottom: 8px; }
  .slip-sheet .ledger-picker-controls:has(.type-options) { flex-wrap: wrap; }
  .slip-sheet .ledger-picker-controls .rarity-options, .slip-sheet .prof-filter > span { display: none; }
  .slip-sheet .ledger-picker-controls .search-field { flex: 1 1 120px; }
  .slip-sheet .rarity-select { display: block; }
  .slip-sheet :is(.rarity-select, .prof-filter select) { width: 70px; padding: 0 22px 0 10px; font-size: 14px; }
  .slip-sheet .custom-channel-field > span { position: absolute; width: 1px; height: 1px; margin: -1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .slip-sheet .custom-channel-controls { grid-template-columns: 152px minmax(0, 1fr); }
  .slip-sheet .custom-channel-controls :is(input, select) { font-size: 16px; }
  .slip-sheet .custom-channel-controls select { --field-select-end: 26px; --field-chevron-offset: 8px; }
  .slip-sheet .reward-grid:not(.fixed-grid) { grid-template-columns: repeat(auto-fill, minmax(72px, 1fr)); gap: 4px 6px; }
}

/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.reward-workspace, .reward-dialog-mask { color: var(--ink); }
.whitecoin-shortcuts { border-bottom: 1px solid var(--line); }
.shortcut-options [aria-pressed="true"], .training-group-options [aria-pressed="true"] { background: var(--cream); border-color: var(--reward-gold); }
.monthly-tier-field select { color: var(--ink); }
.shortcut-note { color: var(--ink-60); }
.training-mode-section { border-bottom: 1px solid var(--line); }
.training-replace { border: 1px solid var(--reward-gold); border-radius: 9px; background: var(--cream); }
.training-level-settings { border: 1px solid var(--line); border-radius: 9px; }
.training-level-settings summary { cursor: pointer; }
.training-level-settings summary span { color: var(--ink-60); }
.training-level-options label { border: 1px solid var(--line); border-radius: 8px; cursor: pointer; }
.training-level-options label.selected { border-color: var(--reward-gold); background: var(--cream); }
.training-show-all { cursor: pointer; }
.training-selection { border-top: 1px solid var(--line); }
.reward-item-icon { border-radius: 6px; background: var(--cream); color: var(--ink-60); }
.error-message a { text-decoration: underline; }
button, input, select, textarea { color: inherit; }
button { appearance: none; border: 0; cursor: pointer; background: transparent; transition: background .16s, border-color .16s, box-shadow .16s; }
button:disabled { opacity: .45; cursor: not-allowed; }
button:focus-visible, .error-message:focus, .dialog-lock-note:focus, .result:focus { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
h3:focus { outline: none; }
input:disabled { cursor: not-allowed; }
.entry-button, .outline-button, .primary-button { border: 1px solid var(--line); border-radius: 10px; }
.entry-button { background: var(--surface); box-shadow: 0 3px 8px -6px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.3); }
.entry-button:hover:not(:disabled), .entry-button.active { background: var(--cream); border-color: var(--reward-gold); }
.entry-button.active { box-shadow: inset 0 -2px 0 var(--reward-gold); }
.muted { color: var(--ink-60); }
.reward-dialog-enter-active, .reward-dialog-leave-active { transition: opacity .2s var(--ease); }
.reward-dialog-enter-active .reward-dialog, .reward-dialog-leave-active .reward-dialog { transition: transform .2s var(--ease), opacity .2s var(--ease); }
.reward-dialog-enter-from, .reward-dialog-leave-to { opacity: 0; }
.reward-dialog-enter-from .reward-dialog, .reward-dialog-leave-to .reward-dialog { opacity: 0; }
.reward-dialog-mask { background: var(--theme-overlay, rgba(73,59,44,.5)); backdrop-filter: blur(6px); }
.reward-panel { border: 1px solid var(--reward-gold-soft); border-radius: 20px; background: var(--surface); box-shadow: 0 32px 90px -34px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.48), 0 2px 6px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.06); }
.reward-panel::before { content: ''; border: 1px solid var(--reward-gold-soft); border-radius: 15px; pointer-events: none; }
.panel-heading { border-bottom: 1px solid var(--line); background: linear-gradient(110deg, var(--cream), var(--surface) 70%); border-radius: 20px 20px 0 0; }
.heading-emblem { border-radius: 50%; color: var(--reward-gold); border: 1px solid var(--reward-gold-soft); box-shadow: 0 0 0 4px var(--surface), 0 0 0 5px var(--reward-gold-soft); }
.eyebrow { color: var(--ink-60); }
.account-badge { border: 1px solid var(--line); border-radius: 99px; }
.account-dot { background: var(--reward-gold); border-radius: 50%; }
.dialog-lock-note { color: var(--theme-danger-text, var(--rouge)); }
.icon-button { border-radius: 50%; color: var(--ink-60); }
.icon-button:hover:not(:disabled):not([aria-disabled="true"]) { background: var(--paper); }
.icon-button[aria-disabled="true"] { opacity: .45; cursor: not-allowed; }
fieldset { border: 0; }
.section-label > span { color: var(--ink-60); }
.channel-option { border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
.channel-option > svg { color: var(--ink-60); }
.channel-option small { color: var(--ink-60); }
.channel-option:hover:not(:disabled) { border-color: var(--reward-gold); background: var(--cream); }
.channel-option.selected { border-color: var(--reward-gold); background: linear-gradient(130deg,var(--cream),var(--paper)); box-shadow: inset 0 0 0 2px var(--surface); }
.channel-option.selected > svg { color: var(--theme-strong-text, var(--tea)); }
.channel-check { border-radius: 50%; background: var(--tea); color: var(--on-strong); border: 2px solid var(--surface); }
.custom-channel-controls { gap: 8px; }
.custom-channel-controls :is(input, select) { min-width: 0; padding-inline: 11px var(--field-native-end, 11px); }
.legacy-manual .custom-channel-controls :is(input, select) { height: 40px; min-height: 40px; padding-block: 9px; }
.ledger-channel-extra .custom-channel-controls :is(input, select) { min-height: var(--control-h); }
.custom-channel-field small { color: var(--ink-60); }
.custom-channel-field input:focus { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.legacy-manual :is(.reward-picker, .reward-receipt) { border-top: 1px solid var(--line); }
.picker-heading > span { color: var(--ink-60); }
.search-field { border: 1px solid var(--line); border-radius: 8px; background: var(--cream); color: var(--ink-60); }
.search-field input { background: transparent; border: 0; outline: none; }
.search-field:focus-within { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.rarity-options, .type-options { border-radius: 8px; background: var(--cream); border: 1px solid var(--line); }
.rarity-options button, .type-options button { border-radius: 5px; }
.rarity-options .selected, .type-options .selected { background: var(--surface); color: var(--theme-strong-text, var(--tea)); box-shadow: 0 1px 4px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.1); }
.reward-grid { scrollbar-color: var(--reward-gold-soft) transparent; }
.reward-tile { border: 1px solid transparent; border-radius: 12px; }
.reward-tile:hover:not(:disabled) { background: var(--cream); border-color: var(--line); }
.reward-tile.chosen { background: var(--cream); border-color: var(--reward-gold); }
.tile-image { border-radius: 11px; background: radial-gradient(ellipse at center, var(--paper), transparent 72%); }
.is-agent .tile-image { border-radius: 11px; border: 0; background: radial-gradient(ellipse at center, var(--paper), transparent 72%); }
.is-agent img { border-radius: 0; }
.account-pill { min-width: 0; }
@media (max-width: 767px) { .slip-sheet .account-pill { grid-column: 3; grid-row: 1; justify-self: end; } }
.tile-plus { border: 1px solid var(--line); border-radius: 50%; background: var(--surface); color: var(--ink-60); }
.chosen .tile-plus { color: var(--theme-strong-text, var(--tea)); border-color: var(--reward-gold); }
.tile-minus { color: var(--theme-strong-text, var(--tea)); }
.tile-minus span { border: 1px solid var(--reward-gold); border-radius: 50%; background: var(--surface); }
.tile-minus:hover:not(:disabled) span { background: var(--paper); }
.tile-count { background: var(--tea); color: var(--on-strong); border: 2px solid var(--surface); border-radius: 99px; }
.image-fallback { color: var(--reward-gold); }
.picker-caption { color: var(--ink-60); }
.reward-receipt { border-left: 1px solid var(--line); background: linear-gradient(150deg, var(--cream), var(--surface)); }
.receipt-heading { border-bottom: 1px solid var(--reward-gold-soft); }
.receipt-mark { color: var(--reward-gold); border: 1px solid var(--reward-gold); border-radius: 4px; box-shadow: inset 0 0 0 2px var(--cream); opacity: .65; }
.baseline-note { color: var(--ink-60); }
.baseline-note svg { color: var(--reward-gold); }
.text-button { color: var(--ink-60); }
.text-button:hover:not(:disabled) { color: var(--theme-strong-text, var(--tea)); text-decoration: underline; text-underline-offset: 3px; }
.basket-empty { color: var(--ink-60); }
.basket-empty svg { color: var(--reward-gold); opacity: .55; }
.basket-list { scrollbar-color: var(--reward-gold-soft) transparent; }
.basket-list li { border-bottom: 1px solid var(--reward-gold-soft); }
.basket-list li:last-child { border: 0; }
.quantity-control { border: 1px solid var(--line); border-radius: 7px; background: var(--surface); }
.quantity-control button { color: var(--ink-60); border-radius: 6px; }
.quantity-control button:hover:not(:disabled) { background: var(--paper); }
.quantity-control input { border: 0; background: transparent; }
.remove-reward { color: var(--ink-60); }
.primary-button { background: var(--tea); color: var(--on-strong); border-color: var(--tea); box-shadow: inset 0 0 0 2px rgba(var(--theme-shadow-rgb, 255, 248, 236), 0.08), 0 5px 12px -8px var(--tea); }
.primary-button:hover:not(:disabled) { background: var(--theme-control-bg, var(--ink)); }
.outline-button { background: var(--surface); }
.outline-button:hover:not(:disabled) { border-color: var(--reward-gold); background: var(--cream); }
.file-drop { border: 1px dashed var(--reward-gold); border-radius: 14px; background: linear-gradient(120deg,var(--cream),var(--surface)); }
.file-drop:hover:not(:disabled), .file-drop.dragging { background: var(--paper); box-shadow: inset 0 0 0 4px var(--surface); }
.file-drop.loaded { border-style: solid; }
.file-emblem { color: var(--reward-gold); border: 1px solid var(--line); border-radius: 8px 8px 15px 8px; background: var(--surface); box-shadow: 4px 4px 0 var(--reward-gold-soft); }
.file-description small { color: var(--ink-60); }
.file-drop > svg { color: var(--reward-gold); }
.import-notes { color: var(--ink-60); }
.import-notes svg { color: var(--reward-gold); }
.paste-toggle { color: var(--ink-60); }
.preview-section { border-top: 1px solid var(--line); }
.preview-count { color: var(--ink-60); }
.preview-count b { color: var(--ink); }
.preview-tools { color: var(--ink-60); }
.preview-tools .text-button { color: var(--ink); white-space: nowrap; }
.preview-tools .select-all { border: 1px solid var(--reward-gold); border-radius: 7px; background: var(--cream); color: var(--theme-accent-text, var(--tea)); }
.preview-tools .select-all:hover:not(:disabled) { background: var(--paper); text-decoration: none; }
.preview-list { scrollbar-color: var(--reward-gold-soft) transparent; }
.preview-list > li { border-bottom: 1px solid var(--line); }
.preview-list > li:first-child { border-top: 1px solid var(--line); }
.record-checkbox { cursor: pointer; }
.record-checkbox input { opacity: 0; cursor: pointer; }
.checkbox-art { border: 1px solid var(--reward-gold); border-radius: 5px; color: transparent; background: var(--surface); pointer-events: none; }
.record-checkbox input:checked + .checkbox-art { background: var(--tea); border-color: var(--tea); color: var(--on-strong); }
.record-checkbox input:focus-visible + .checkbox-art { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
.record-checkbox input:disabled + .checkbox-art { opacity: .4; }
.record-date { border-right: 1px solid var(--line); }
.record-date small { color: var(--ink-60); }
.record-date time { color: var(--ink-60); }
.record-status { border: 1px solid var(--line); border-radius: 5px; color: var(--ink-60); }
.record-status.failed { color: var(--theme-danger-text, var(--rouge)); border-color: var(--theme-danger-line, rgba(166,81,74,.2)); }
.record-stamina { color: var(--ink-60); }
.record-info { color: var(--ink-60); border-radius: 6px; }
.record-info:hover { background: var(--cream); }
.record-details { background: var(--cream); border-radius: 7px; }
.confirm-bar p { color: var(--ink-60); }
.panel-footnote { border-top: 1px solid var(--line); color: var(--ink-60); }
.error-message { color: var(--theme-danger-text, var(--rouge)); background: var(--cream); border: 1px solid var(--theme-danger-line, rgba(166,81,74,.25)); border-radius: 9px; }
.row-error { color: var(--theme-danger-text, var(--rouge)); }
.empty-search, .loading-state { color: var(--ink-60); }
.result { background: var(--cream); border: 1px solid var(--reward-gold-soft); border-radius: 12px; }
.report-prompt { position: relative; display: flex; justify-content: center; align-items: center; gap: 8px; color: var(--ink-60); font-size: 12px; line-height: 1.5; padding: 4px 0; }
.report-prompt button { flex: none; min-height: 32px; color: var(--tea); font-weight: 600; }
.report-prompt.shared > :is(button, span:first-child) { visibility: hidden; }
.report-prompt [role="status"] { position: absolute; text-align: center; }
.result > svg { color: var(--reward-gold); }
.sr-only { border: 0; }
@media (max-width: 767px) {
  .reward-panel { border: 0; border-radius: 0; }
  .panel-heading { border-radius: 0; }
  .reward-receipt { border-left: 0; border-top: 1px solid var(--line); }
}

.training-toolbar h4 { color: var(--ink); }
.training-settings-panel { background: var(--surface); border: 1px solid var(--line); border-radius: 10px; box-shadow: 0 8px 24px -12px var(--tea); }
.training-level-settings { border: 0; border-radius: 0; }
.training-level-settings summary { color: var(--theme-strong-text, var(--tea)); list-style: none; }
.training-level-settings[open] summary > svg, .training-help[open] summary svg { transform: rotate(180deg); }
.training-selection { border: 1px solid var(--line); border-radius: 12px; background: var(--surface); }
.training-group-options { background: var(--cream); border-radius: 9px; }
.training-group-options.official-affairs-groups { grid-template-columns: repeat(auto-fit, minmax(84px, 1fr)); }
.training-fields.fixed-reward-fields { grid-template-columns: minmax(0, 1fr); }
.fixed-reward-fields .training-stepper { max-width: 10rem; }
.official-cost-field { font-weight: 600; }
.training-group-options .outline-button { border: 1px solid transparent; border-radius: 6px; background: transparent; color: var(--ink-60); }
.training-group-options .outline-button[aria-pressed="true"] { color: var(--theme-strong-text, var(--tea)); background: var(--surface); border-color: var(--line); box-shadow: 0 1px 3px -2px var(--tea); }
.training-stepper { border: 1px solid var(--line); border-radius: 8px; background: var(--surface); }
.training-stepper .outline-button { border: 0; border-radius: 0; background: transparent; box-shadow: none; }
.training-fields .training-stepper input,
.cost-stepper input { border: 0; border-radius: 0; background: transparent; }
.training-stepper:focus-within { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.training-stepper button:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: -4px; }
.training-stepper.cost-stepper { width: 10rem; max-width: 100%; overflow: visible; }
.cost-stepper .outline-button { position: relative; }
.cost-stepper .outline-button:first-child { border-radius: 7px 0 0 7px; }
.cost-stepper .outline-button:last-child { border-radius: 0 7px 7px 0; }
.cost-stepper input { font: inherit; font-weight: 400; font-variant-numeric: tabular-nums; }
.cost-stepper input::placeholder { font-size: 12px; font-weight: 400; color: var(--ink-35); }
.cost-stepper.invalid { border-color: var(--theme-danger-text, var(--rouge)); }
.cost-stepper input[aria-invalid="true"] { color: var(--theme-danger-text, var(--rouge)); }
.cost-stepper.deducted { background: var(--cream); border-style: dashed; opacity: .72; cursor: not-allowed; }
.cost-stepper.deducted input { color: var(--ink-60); }
.training-reward-chip { color: var(--ink-60); }
.training-reward-chip strong { color: var(--theme-strong-text, var(--tea)); }
.training-entry-actions .add-training { border-color: var(--reward-gold-soft); background: var(--cream); color: var(--theme-strong-text, var(--tea)); box-shadow: none; }
.training-help summary { color: var(--ink-60); cursor: pointer; list-style: none; }
.training-help summary > span:last-child { color: var(--theme-strong-text, var(--tea)); }
.training-picker summary:focus-visible, #training-group:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
@media (prefers-reduced-motion: reduce) {
  button, .reward-dialog-enter-active, .reward-dialog-leave-active, .reward-dialog-enter-active .reward-dialog, .reward-dialog-leave-active .reward-dialog { transition: none; }
  .slip-sheet :is(button, .channel-choices label), .slip-sheet :deep(.ledger-primary), .slip-sheet :deep(.ledger-time-options button) { transition: none; }
}
</style>
<style scoped src="./dailyRewardLayoutDesktop.css"></style>
<style scoped src="./dailyRewardLayoutMobile.css"></style>
<style scoped src="./rewardEntryWorkspaceDesktop.css"></style>
<style scoped src="./rewardEntryWorkspaceMobile.css"></style>
<style scoped>
@media (hover: none), (pointer: coarse) {
  .legacy-manual .training-stepper .outline-button { flex-basis: var(--control-h); min-height: var(--control-h); }
  .legacy-manual .training-fields .training-stepper input, .prof-filter select { min-height: var(--control-h); }
  /* 热区只向外侧扩展，不覆盖中间输入框。 */
  .cost-stepper .outline-button::after {
    content: "";
    position: absolute;
    top: 50%;
    width: max(100%, 44px);
    height: max(100%, 44px);
    transform: translateY(-50%);
  }
  .cost-stepper .outline-button:first-child::after { right: 0; }
  .cost-stepper .outline-button:last-child::after { left: 0; }
  .legacy-manual .type-options button { min-height: var(--control-h-sm); }
  .reward-receipt .quantity-control button { min-width: 36px; min-height: 36px; }
  .reward-receipt .quantity-control input { height: var(--control-h); font-weight: 400; }
}
</style>
