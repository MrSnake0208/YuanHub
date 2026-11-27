<template>
  <Teleport to="body">
    <div v-if="open && pool" class="modal-mask" v-on="backdropClose">
      <section ref="panel" class="pool-editor" :class="{ 'is-dragging': dragging, 'is-header-compact': mobileEditor && headerScrolled && !guideVisible && !screenshotMode, 'is-progress-expanded': progressExpanded, 'is-screenshot': screenshotMode, 'is-choosing-agent': choosingAgent, 'is-autosaving': autosaving }" :data-practice="practice || undefined" role="dialog" aria-modal="true" :aria-labelledby="editorId + '-title'" tabindex="-1">
        <header class="editor-header">
          <div class="editor-title">
            <span v-if="practice" class="editor-eyebrow">练习 · 不会保存到你的账号</span>
            <h2 :id="editorId + '-title'">{{ poolName }}</h2>
            <p class="pool-confirmation"><span>{{ recruitmentPoolDateLabel(poolDefinition) }}</span><span v-show="!screenshotMode" class="confirmation-separator"> · </span><span v-show="!screenshotMode" class="confirmation-hint">{{ practice ? '这是临时示例卡池' : '请确认是实际抽取的池' }}</span></p>
          </div>
          <button v-if="mobileEditor" v-show="!screenshotMode" type="button" class="compact-progress" :aria-controls="editorId + '-progress-fields'" :aria-expanded="progressExpanded" @click="revealCompactProgress">
            {{ tailProgress == null ? '保底未知' : `距保底 ${40 - tailProgress} 抽` }}
          </button>
          <button v-if="TUTORIALS_ENABLED && !guideVisible && !screenshotMode" type="button" class="guide-entry" @click="practice ? startGuide() : openGuide()">使用教程</button>
          <button v-if="guideVisible" type="button" class="guide-exit" @click="dismissGuide">退出教程</button>
          <button v-if="screenshotMode" ref="screenshotExit" type="button" class="screenshot-exit" @click="exitScreenshot">退出截图</button>
          <button v-show="!screenshotMode" type="button" class="close-button" :aria-label="closeAfterSave ? '正在保存，完成后关闭' : '关闭卡池编辑'" :disabled="busy || !!closeAfterSave" @click="close">
            <X :size="20" aria-hidden="true" />
          </button>
        </header>

        <RecruitmentGuideChoice v-if="guidePicker" @record="startGuide" @practice="openPractice" @close="guidePicker = false" />
        <form @submit.prevent="practice && submit()" @focusin="scheduleEntryVisibility" @pointerdown.capture="holdGuideHint">
          <Teleport defer :to="'#' + editorId + '-mobile-progress'" :disabled="!mobileEditor || screenshotMode">
            <section ref="progressCard" class="progress-card" :class="{ 'is-saved': !screenshotMode && receiptVerified && Number(remaining) === saveReceipt.remaining_pulls }" :aria-labelledby="editorId + '-progress'">
              <h3 :id="editorId + '-progress'">当前保底（选填）</h3>
              <div class="progress-overview">
                <RecruitmentGuideHint v-if="guideVisible && guideStep === 'saved-progress'" target="saved-progress" :message="guideMessage" />
                <div data-guide-target="saved-progress" class="progress-number" aria-live="polite">
                  <span>{{ progressLabel === '已抽' ? '距保底' : '已垫' }}</span>
                  <strong>{{ displayedProgress == null ? '—' : displayedProgress }}</strong><span>抽</span>
                  <small>{{ tailProgress == null ? '进度未知' : progressLabel === '已抽' ? `已垫 ${tailProgress} 抽` : `距保底 ${40 - tailProgress} 抽` }}</small>
                </div>
                <div class="progress-rail" aria-hidden="true"><span :style="{ width: tailProgress == null ? '0%' : tailProgress / 40 * 100 + '%' }"></span></div>
              </div>
              <span v-if="mobileEditor" v-show="!screenshotMode" class="progress-saved" role="status">
                <Transition name="progress-saved">
                  <span v-if="progressSaved && remaining === initialRemaining">✓ 已保存</span>
                </Transition>
              </span>
              <button v-if="!guideVisible && !practice" v-show="!screenshotMode" type="button" class="progress-edit" :aria-controls="editorId + '-progress-fields'" :aria-expanded="progressExpanded" :disabled="busy || !!progressError" @click="toggleProgress">{{ progressExpanded ? '收起' : readOnly ? '查看' : '编辑' }}</button>
              <div v-show="!screenshotMode" :id="editorId + '-progress-fields'" class="remaining-guide">
                <RecruitmentGuideHint v-if="guideVisible && guideStep === 'progress'" target="progress" :message="guideMessage" />
                <div class="record-view-switch progress-label-switch" role="group" aria-label="保底进度填写方式">
                  <button v-for="label in ['已抽', '已垫']" :key="label" type="button" :class="{ 'is-selected': progressLabel === label }" :aria-pressed="progressLabel === label" :disabled="busy || readOnly || recordsLoading" @click="progressLabel = label">{{ label === '已抽' ? '距保底' : '已垫' }}</button>
                </div>
                <div data-guide-target="progress" class="remaining-field">
                  <label :for="editorId + '-remaining'">
                    <span class="remaining-label">{{ progressLabel === '已抽' ? '距保底还差' : '已经垫了' }}</span>
                    <span class="sr-only">（选填，留空保留原进度）</span>
                  </label>
                  <span class="remaining-input">
                    <input :id="editorId + '-remaining'" ref="remainingInput" v-model="progressInput" type="number" inputmode="numeric" :min="progressLabel === '已抽' ? 1 : 0" :max="progressLabel === '已抽' ? 40 : 39" placeholder="未知" :disabled="busy || readOnly || recordsLoading" :aria-invalid="!!progressError || undefined" :aria-describedby="progressError ? editorId + '-progress-error' : undefined" @input="progressReviewed = false; progressError = ''" @blur="onProgressBlur" @keydown.enter="onProgressEnter" @invalid="revealProgress">
                    <span>抽</span>
                    <span v-if="!practice && !mobileEditor" class="progress-saved" role="status">
                      <Transition name="progress-saved">
                        <span v-if="progressSaved && remaining === initialRemaining">✓ 已保存</span>
                      </Transition>
                    </span>
                  </span>
                </div>
              </div>
              <p v-if="progressError" :id="editorId + '-progress-error'" class="progress-error" role="alert">
                {{ progressError }}
                <button v-if="showSaveRetry && !serverError && !error" type="button" data-guide-target="save-changes" class="inline-action save-retry" :disabled="saveRetryDisabled" @click="submit()">重试</button>
              </p>
            </section>
          </Teleport>
          <div ref="editorBody" class="editor-body" @scroll.passive="onEditorScroll" @scrollend="revealProgressOnTop = false">
            <div v-show="mobileEditor && !screenshotMode" :id="editorId + '-mobile-progress'" class="mobile-progress-slot"></div>
            <p v-show="!screenshotMode" v-if="readOnly && !practiceResult" data-guide-target="read-only" class="state-note">当前档案只可查看，暂不能修改。</p>
            <p v-show="!screenshotMode" v-else-if="pool?.catalog_state === 'hidden'" data-guide-target="read-only" class="state-note">此卡池已隐藏。已有记录、统计与保底保留，可维护和导出；不能新增出货。</p>
            <p v-show="!screenshotMode" v-else-if="!canRecord" data-guide-target="read-only" class="state-note">此卡池已停用或目录暂不可用。可以修改已有记录与保底，暂不能新增出货。</p>

            <RecruitmentGuideHint v-if="guideVisible && guideStep === 'read-state'" target="read-state" :message="guideMessage"><button type="button" :disabled="busy" @click="openPractice">先练习一下</button></RecruitmentGuideHint>
            <div data-guide-target="read-state">
            <p v-if="error" ref="errorSummary" class="form-error" role="alert" tabindex="-1">
              {{ error }}
              <button v-if="showSaveRetry && !serverError" type="button" data-guide-target="save-changes" class="inline-action save-retry" :disabled="saveRetryDisabled" @click="submit()">重试</button>
            </p>
            <p v-if="serverError" class="form-error" role="alert">
              {{ showSaveRetry ? '没保存上：' + serverError : serverError }}
              <button v-if="showSaveRetry" type="button" data-guide-target="save-changes" class="inline-action save-retry" :disabled="saveRetryDisabled" @click="submit()">重试</button>
            </p>
            <div v-if="missingRecordIds.length" class="form-error" role="alert">
              有 {{ missingRecordIds.length }} 笔旧记录已在其他设备移除。其余草稿仍保留，请核对后移除失效草稿，再重新调整顺序。
              <button type="button" :disabled="busy" @click="discardMissingRecords">核对失效草稿</button>
            </div>
            <p v-if="busy" :class="practice ? 'state-note' : 'sr-only'" role="status">正在处理保存或刷新请求…</p>
            <p v-if="recordsLoading" :class="!practice && initialized ? 'sr-only' : 'state-note'" role="status">正在读取本池出货记录…</p>
            <div v-if="recordsError" class="form-error" role="alert">
              {{ recordsError }}
              <button type="button" class="inline-action" :disabled="busy || recordsLoading" @click="$emit('retry')">重新读取</button>
            </div>

            </div>
            <RecruitmentGuideHint v-if="guideVisible && guideStep === 'read-only'" target="read-only" :message="guideMessage"><button type="button" @click="openPractice">先练习一下</button></RecruitmentGuideHint>
            <RecruitmentGuideHint v-if="guideVisible && guideStep === 'practice-result'" target="practice-result" :message="guideMessage" />
            <section v-if="practiceResult" data-guide-target="practice-result" class="save-result" role="status"><strong>练习结果 · 仅示例</strong><p>已经熟悉怎么记录；需要时到自己的卡池里记一笔。</p><p>下方记录与保底都是临时示例，没有保存到账号。</p></section>
            <RecruitmentGuideHint v-if="guideVisible && guideStep === 'readback'" target="readback" :message="guideMessage" />
            <section v-if="unverifiedSave && (practice || (!busy && !recordsLoading))" data-guide-target="readback" class="save-result" aria-live="polite" role="status">
                <strong>{{ busy ? '正在保存这笔…' : '保存请求已接收，结果尚未确认' }}</strong>
                <p>请重新核对保存结果，无需再新建一条。若其它设备更新了档案，可关闭并重新打开本池查看最新记录。</p>
                <button type="button" :disabled="busy || recordsLoading" @click="$emit('retry')">重新核对本笔</button>
            </section>


            <RecruitmentGuideHint v-if="guideVisible && guideStep === 'save-progress'" target="save-progress" :message="guideMessage" />
            <div v-if="dailyMode === 'progress' && !activeRow" data-guide-target="save-progress" class="progress-actions">
              <button class="primary" type="button" :disabled="busy || readOnly || !recordsReady || !!unverifiedSave || !pendingCount" @click="submit">{{ busy ? '保存中…' : practice ? '查看练习结果' : '保存保底进度' }}</button>
            </div>
            <section v-if="guideVisible || practice" class="daily-entry" :aria-labelledby="editorId + '-result'">
              <h3 :id="editorId + '-result'">{{ readOnly ? '本池记录' : '这次抽到了哪位密探？' }}</h3>
              <RecruitmentGuideHint v-if="guideVisible && guideStep === 'result'" target="result" :message="guideMessage" />
              <div v-if="!readOnly" data-guide-target="result" class="daily-choices" role="group" aria-label="这次抽卡结果">
                <button type="button" :aria-pressed="dailyMode === 'record'" :disabled="busy || !recordsReady || !canRecord || !!activeRow || recordPendingCount > 0 || !!unverifiedSave" @click="chooseDailyMode('record')">记录密探</button>
                <button type="button" :aria-pressed="dailyMode === 'progress'" :disabled="busy || !recordsReady || !!activeRow || recordPendingCount > 0 || !!unverifiedSave" @click="chooseDailyMode('progress')">还没出绝密</button>
              </div>
              <p v-if="!dailyMode">选完再填写；以前的记录在下方，点击即可修改。</p>
              <p v-else-if="dailyMode === 'record' && !activeRow">选择这次真实出货的密探：本池 UP 可直接点头像，其他密探可搜索。出货间隔不知道可留空。</p>
              <p v-else-if="dailyMode === 'progress'">只更新游戏里当前的保底，不会新增密探记录。下方填「还差几抽保底」，不是「这次又抽了几次」。</p>
            </section>

            <section v-if="cumulativeChoiceSlots.length" v-show="!screenshotMode" class="cumulative-choice-strip" aria-label="累抽自选">
              <span class="cumulative-choice-label">累抽自选</span>
              <div class="cumulative-choice-tags">
                <button
                  v-for="slot in cumulativeChoiceSlots"
                  :key="slot.index"
                  type="button"
                  class="cumulative-choice-tag"
                  :aria-label="slot.id ? '修改 ' + slot.pulls + ' 累抽自选密探：' + slot.name : '选择 ' + slot.pulls + ' 累抽自选密探'"
                  :aria-expanded="cumulativeChoicePicker === slot.index"
                  :aria-controls="editorId + '-agent-picker'"
                  :class="{ 'is-selected': cumulativeChoicePicker === slot.index, 'is-empty': !slot.id }"
                  :disabled="cumulativeChoiceEntryDisabled"
                  @click="openCumulativeChoicePicker(slot.index, $event)"
                >
                  <OperatorAvatar v-if="slot.agent" class="cumulative-choice-avatar" :avatar="agentAvatar(slot.agent)" :name="slot.name" :rarity="5" aria-hidden="true" />
                  <Plus v-else-if="!slot.id" :size="18" aria-hidden="true" />
                  <span>{{ slot.id ? slot.name + ' · ' + slot.pulls : slot.pulls + ' 累抽' }}</span>
                </button>
              </div>
            </section>

            <section v-show="!screenshotMode" class="entry-section" :aria-labelledby="editorId + '-entry'">
              <div class="entry-heading" :class="{ 'sr-only': mobileEditor && !editingStoredRecord }">
                <h3 :id="editorId + '-entry'">{{ editingStoredRecord ? '编辑这条出货' : '记录本次出货' }}</h3>
              </div>
              <div class="entry-workflow" :class="{ 'is-choosing': choosingAgent }">
                <RecruitmentGuideHint v-if="guideVisible && guideStep === 'agents'" target="agents" :message="guideMessage" />
                <div v-show="dailyMode === 'record' || (!guideVisible && !practice)" data-guide-target="agents" class="entry-shortcuts" role="group" aria-label="密探选择与快速登记出货">
                  <div v-for="(agent, index) in shortcutAgents" :key="poolDefinition.allow_custom_up ? index : agent.id" class="quick-up-slot" :class="{ 'is-wish-slot': poolDefinition.allow_custom_up }">
                  <button
                    type="button"
                    class="quick-up-button"
                    :data-agent-id="agent?.id"
                    :aria-label="agent ? '快速登记 ' + agent.name + ' 的出货' : '选择心愿密探 ' + (index + 1)"
                    :title="agent ? '快速登记 ' + agent.name : '选择心愿密探 ' + (index + 1)"
                    :aria-pressed="agent ? activeRow?.agent_id === agent.id : undefined"
                    :aria-expanded="!agent ? wishPickerIndex === index : undefined"
                    :aria-controls="!agent ? editorId + '-agent-picker' : undefined"
                    :class="{ 'is-selected': agent ? activeRow?.agent_id === agent.id : wishPickerIndex === index }"
                    :disabled="agent ? recordEntryDisabled : wishEntryDisabled"
                    @click="agent ? add(agent.id, $event) : openWishPicker(index, $event)"
                  >
                    <OperatorAvatar v-if="agent" class="quick-up-avatar" :avatar="agentAvatar(agent)" :name="agent.name" :rarity="Number(agent.rarity) || 5" aria-hidden="true" />
                    <span v-else class="other-agent-placeholder"><Plus :size="22" aria-hidden="true" /></span>
                    <span v-if="agent" class="quick-up-mark" aria-hidden="true">UP</span>
                    <span class="quick-up-name">{{ agent?.name || '心愿 ' + (index + 1) }}</span>
                    <Check v-if="practice && agent && activeRow?.agent_id === agent.id" class="quick-up-check" :size="14" aria-hidden="true" />
                  </button>
                  <button v-if="poolDefinition.allow_custom_up && agent" type="button" class="wish-edit" :aria-label="'修改心愿密探 ' + (index + 1) + '：' + agent.name" :title="'修改心愿密探 ' + (index + 1)" :aria-expanded="wishPickerIndex === index" :aria-controls="editorId + '-agent-picker'" :disabled="wishEntryDisabled" @click="openWishPicker(index, $event)"><Pencil :size="10" aria-hidden="true" /></button>
                  </div>
                  <button
                    type="button"
                    class="add-record"
                    :aria-label="selectedOtherAgent ? '更换密探：' + selectedOtherAgent.name : shortcutAgents.length ? '其他密探' : '新增记录'"
                    :aria-expanded="choosingAgent && wishPickerIndex === null && cumulativeChoicePicker === null"
                    :aria-controls="editorId + '-agent-picker'"
                    :aria-pressed="!!selectedOtherAgent"
                    :class="{ 'is-selected': choosingAgent && wishPickerIndex === null && cumulativeChoicePicker === null || selectedOtherAgent }"
                    :disabled="recordEntryDisabled"
                    @click="add('', $event)"
                  >
                    <OperatorAvatar v-if="selectedOtherAgent" class="quick-up-avatar" :avatar="agentAvatar(selectedOtherAgent)" :name="selectedOtherAgent.name" :rarity="Number(selectedOtherAgent.rarity) || 5" aria-hidden="true" />
                    <span v-else class="other-agent-placeholder"><Plus :size="22" aria-hidden="true" /></span>
                    <span class="quick-up-name">{{ selectedOtherAgent?.name || (shortcutAgents.length ? '其他密探' : '新增记录') }}</span>
                    <Check v-if="practice && selectedOtherAgent" class="quick-up-check" :size="14" aria-hidden="true" />
                  </button>
                </div>

              <div
                v-if="activeRow || choosingAgent"
                ref="entryComposer"
                class="entry-composer"
                role="group"
                :aria-label="cumulativeChoicePicker !== null ? '选择 ' + (cumulativeChoicePicker + 1) * 300 + ' 累抽自选密探' : wishPickerIndex !== null ? '选择心愿密探 ' + (wishPickerIndex + 1) : activeRow && originals.has(activeRow.event_id) ? '编辑抽卡记录' : '添加抽卡记录'"
              >

                <RecruitmentGuideHint v-if="guideVisible && ['agent-search', 'agent-results'].includes(guideStep)" :target="guideStep" :message="guideMessage" />
                <div v-if="choosingAgent" :id="editorId + '-agent-picker'" ref="agentPicker" class="agent-picker" :class="{ 'is-name-search': agentSearch.trim() && agentProfFilter === 'all' && agentSubProfFilter === 'all' }" tabindex="-1" role="group" :aria-label="cumulativeChoicePicker !== null ? '选择 ' + (cumulativeChoicePicker + 1) * 300 + ' 累抽自选密探' : wishPickerIndex !== null ? '选择心愿密探 ' + (wishPickerIndex + 1) : '选择其他密探'">
                  <label data-guide-target="agent-search" class="agent-search">
                    <span class="sr-only">搜索密探名字</span>
                    <input
                      ref="agentSearchInput"
                      v-model="agentSearch"
                      type="search"
                      autocomplete="off"
                      placeholder="搜索密探名字"
                      :disabled="busy || readOnly || recordsLoading"
                      @input="scheduleEntryVisibility"
                    >
                  </label>
                  <div class="agent-filter-head">
                    <span><b>{{ filteredPickerAgents.length }}</b> / {{ pickerAgents.length }} 位</span>
                    <div class="agent-filter-actions">
                      <button v-if="cumulativeChoicePicker !== null && cumulativeChoiceAgentIds[cumulativeChoicePicker]" type="button" class="agent-filter-reset" :disabled="cumulativeChoiceEntryDisabled" @click="clearCumulativeChoice">清除选择</button>
                      <button v-if="hasAgentFilters" type="button" class="agent-filter-reset" @click="resetAgentFilters">重置</button>
                      <button type="button" class="agent-picker-cancel" :disabled="busy" @click="cancelAgentPicker">取消</button>
                    </div>
                  </div>
                  <div class="agent-filter-row">
                    <span class="agent-filter-label">属性</span>
                    <div class="agent-filter-options is-prof" role="group" aria-label="按属性筛选密探">
                      <button type="button" :class="{ on: agentProfFilter === 'all' }" :aria-pressed="agentProfFilter === 'all'" @click="agentProfFilter = 'all'">全部</button>
                      <button
                        v-for="prof in agentProfOptions"
                        :key="prof"
                        type="button"
                        :class="{ on: agentProfFilter === prof }"
                        :aria-pressed="agentProfFilter === prof"
                        @click="agentProfFilter = prof"
                      >
                        <img v-if="profIcon(prof)" :src="profIcon(prof)" alt="" aria-hidden="true" />{{ prof }}
                      </button>
                    </div>
                  </div>
                  <div class="agent-filter-row">
                    <span class="agent-filter-label">职业</span>
                    <div class="agent-filter-options is-subprof" role="group" aria-label="按职业筛选密探">
                      <button type="button" :class="{ on: agentSubProfFilter === 'all' }" :aria-pressed="agentSubProfFilter === 'all'" @click="agentSubProfFilter = 'all'">全部</button>
                      <button
                        v-for="subProf in agentSubProfOptions"
                        :key="subProf"
                        type="button"
                        :class="{ on: agentSubProfFilter === subProf }"
                        :aria-pressed="agentSubProfFilter === subProf"
                        @click="agentSubProfFilter = subProf"
                      >{{ subProf }}</button>
                    </div>
                  </div>
                  <div data-guide-target="agent-results" class="agent-picker-results" role="group" aria-label="选择密探">
                    <button
                      v-for="agent in filteredPickerAgents"
                      :key="agent.id"
                      type="button"
                      class="agent-choice"
                      :data-agent-id="agent.id"
                      :aria-label="'选择 ' + agent.name"
                      :disabled="cumulativeChoicePicker !== null ? cumulativeChoiceEntryDisabled || !poolDefinition.allow_cumulative_choice : wishPickerIndex !== null ? wishEntryDisabled || wishAgentIds[1 - wishPickerIndex] === agent.id : busy || readOnly || recordsLoading"
                      @click="chooseOtherAgent(agent.id)"
                    >
                      <OperatorAvatar class="agent-choice-avatar" :avatar="agentAvatar(agent)" :name="agent.name" :rarity="Number(agent.rarity) || 5" aria-hidden="true" />
                      <span>{{ agent.name }}</span>
                    </button>
                    <p v-if="!filteredPickerAgents.length" class="agent-picker-empty">没有符合筛选条件的密探</p>
                  </div>
                </div>
                <div v-if="activeRow" class="compact-entry-row">
                  <RecruitmentGuideHint v-if="guideVisible && guideStep === 'pulls'" target="pulls" :message="guideMessage" />
                  <RecruitmentGuideHint v-if="guideVisible && guideStep === 'save-record'" target="save-record" :message="guideMessage" />
                  <div class="composer-actions">
                    <div class="pull-controls">
                      <div data-guide-target="pulls" class="pull-count-field">
                        <div class="pull-count-heading">
                          <label :for="editorId + '-pull-span'">本次出货抽数</label>
                          <button v-if="!practice && !isFourStar(activeRow) && activeRow.pull_span !== ''" type="button" class="set-unknown" :disabled="busy || readOnly || recordsLoading || choosingAgent || !activeRow.agent_id" @click="markPullsUnknown">设为未知</button>
                        </div>
                        <span class="pull-stepper">
                          <button type="button" aria-label="减少本次出货抽数" :disabled="busy || readOnly || recordsLoading || choosingAgent || !activeRow.agent_id || isFourStar(activeRow) || (activeRow.pull_span !== '' && Number(activeRow.pull_span) <= 1)" @click="stepPullSpan(-1)"><Minus :size="16" aria-hidden="true" /></button>
                          <input v-if="isFourStar(activeRow)" :id="editorId + '-pull-span'" type="text" value="计次" aria-label="4星只计次，不影响保底" disabled>
                          <input v-else :id="editorId + '-pull-span'" ref="pullSpanInput" v-model="activeRow.pull_span" type="number" inputmode="numeric" min="1" :max="MAX_EVENT_PULLS" step="1" placeholder="未知" :aria-invalid="!!entryError || undefined" :aria-describedby="entryError ? editorId + '-entry-error' : undefined" :disabled="busy || readOnly || recordsLoading || choosingAgent || !activeRow.agent_id" @input="onPullInput" @blur="reviewPulls">
                          <button type="button" aria-label="增加本次出货抽数" :disabled="busy || readOnly || recordsLoading || choosingAgent || !activeRow.agent_id || isFourStar(activeRow) || Number(activeRow.pull_span) >= MAX_EVENT_PULLS" @click="stepPullSpan(1)"><Plus :size="16" aria-hidden="true" /></button>
                        </span>
                      </div>
                      <button v-if="practice" type="button" class="unknown-pulls" :aria-pressed="!isFourStar(activeRow) && activeRow.pull_span === ''" :disabled="busy || readOnly || recordsLoading || choosingAgent || !activeRow.agent_id || isFourStar(activeRow)" @click="markPullsUnknown"><span class="desktop-copy">未知</span><span class="mobile-copy">抽数未知 <span aria-hidden="true">{{ activeRow.pull_span === '' ? '●' : '○' }}</span></span></button>
                    </div>
                    <button data-guide-target="save-record" type="button" class="primary" :aria-label="composerAction.label" :disabled="busy || readOnly || recordsLoading || choosingAgent || !activeRow.agent_id || ((!!recordsError || !!unverifiedSave) && !originals.has(activeRow.event_id))" @click="saveRecord()">{{ composerAction.text }}</button>
                    <button type="button" class="entry-cancel" :aria-label="practice ? undefined : '取消当前录入'" title="取消当前录入" :disabled="busy" @click="cancelEntry"><X class="desktop-copy" :size="16" aria-hidden="true" /><span v-if="practice" class="sr-only">取消</span><span class="mobile-copy" aria-hidden="true">{{ practice ? '重置' : '取消' }}</span></button>
                  </div>
                </div>
                <button v-if="isStoredRow(activeRow)" type="button" class="entry-delete" title="删除记录" :disabled="busy || readOnly || recordsLoading" @click="remove(activeRow)"><Trash2 :size="16" aria-hidden="true" /><span class="sr-only">删除记录</span></button>
              </div>

              <div v-if="!mobileEditor && !activeRow && !choosingAgent" class="entry-placeholder" aria-label="请先选择出货密探">
                <div class="composer-actions">
                <div class="pull-controls">
                  <div class="pull-count-field">
                    <div class="pull-count-heading">
                      <label :for="editorId + '-pull-span'">本次出货抽数</label>
                    </div>
                    <span class="pull-stepper">
                      <button type="button" aria-label="减少本次出货抽数" disabled><Minus :size="16" aria-hidden="true" /></button>
                      <input :id="editorId + '-pull-span'" type="number" placeholder="未知" disabled>
                      <button type="button" aria-label="增加本次出货抽数" disabled><Plus :size="16" aria-hidden="true" /></button>
                    </span>
                  </div>
                  <button v-if="practice" type="button" class="unknown-pulls" disabled><span class="desktop-copy">未知</span><span class="mobile-copy">抽数未知 ○</span></button>
                </div>
                  <button type="button" class="primary" :aria-label="practice ? undefined : composerAction.label" disabled>{{ composerAction.text }}</button>
                  <button type="button" class="entry-cancel" aria-label="取消当前录入" title="取消当前录入" disabled><X class="desktop-copy" :size="16" aria-hidden="true" /><span class="mobile-copy" aria-hidden="true">重置</span></button>
                </div>
              </div>
              </div>
              <p v-if="entryError" :id="editorId + '-entry-error'" class="form-error" role="alert">{{ entryError }}</p>
              <p v-if="activeRow?.batch_id" class="composer-note">修改这条记录的出货间隔不会改变总抽数。</p>
              <p v-if="tailProgress == null && (!mobileEditor || activeRow || choosingAgent)" class="unknown-progress-note">保底选填，留空保留原进度。</p>
            </section>

            <section class="records-section" :aria-labelledby="editorId + '-records'">
              <RecruitmentGuideHint v-if="guideVisible && guideStep === 'views'" target="views" :message="guideMessage" />
              <div data-guide-target="views" class="records-toolbar">
                <div class="records-heading">
                  <h3 :id="editorId + '-records'">抽卡档案 <span>{{ rows.length }} 条{{ visibleHasMore ? ' · 尚未读完' : '' }}</span></h3>
                  <button v-if="rows.length && canCollapseRecordSearch" v-show="!screenshotMode" type="button" class="record-search-toggle" aria-label="查找密探" :aria-controls="editorId + '-record-search'" :aria-expanded="recordSearchExpanded" :disabled="dragging" @click="openRecordSearch"><Search :size="16" aria-hidden="true" /></button>
                  <button v-if="!practice && !guideVisible" v-show="!screenshotMode" ref="screenshotEntry" type="button" class="screenshot-entry" :disabled="busy || !recordsReady || !!unverifiedSave || dragging" @click="enterScreenshot"><Camera :size="15" aria-hidden="true" />截图</button>
                </div>
                <label v-if="rows.length" v-show="!screenshotMode && (!canCollapseRecordSearch || recordSearchExpanded)" :id="editorId + '-record-search'" class="record-search"><span class="sr-only">查找已有记录</span><Search :size="16" aria-hidden="true" /><input ref="recordSearchInput" v-model="recordSearch" :disabled="dragging" type="search" placeholder="查找密探" autocomplete="off" @focus="recordSearchExpanded = true" @blur="recordSearchExpanded = false"></label>
                <div v-show="!screenshotMode" class="record-view-switch" role="group" aria-label="本池抽卡记录视图">
                  <button type="button" :class="{ 'is-selected': recordView === 'progress' }" :aria-pressed="recordView === 'progress'" @click="switchRecordView('progress')" aria-label="进度条视图">进度条<span class="desktop-copy">视图</span></button>
                  <button type="button" :class="{ 'is-selected': recordView === 'agents' }" :aria-pressed="recordView === 'agents'" @click="switchRecordView('agents')" aria-label="密探视图">密探<span class="desktop-copy">视图</span></button>
                </div>
              </div>
              <p v-if="rows.length" v-show="!screenshotMode" :id="editorId + '-sort-help'" class="sort-help" :class="{ 'sr-only': mobileEditor && !visibleSortHelp && !orderChanged && !visibleHasMore }" role="status">
                <template v-if="visibleSortHelp">{{ visibleSortHelp }}</template>
                <template v-else>
                  <span class="desktop-copy">拖动排序 · 点击编辑<span :class="{ 'sr-only': !practice }"> · 触屏长按拖动 · 聚焦头像后用上下键移动</span></span>
                  <span class="mobile-copy">点击编辑 · 长按排序<span class="sr-only"> · 聚焦头像后用上下键移动</span></span>
                </template>
                <button v-if="visibleHasMore" type="button" :disabled="busy || readOnly || recordsLoading" @click="$emit('load-all')">{{ recordsLoading && !autosaving ? '正在读取…' : recordsError ? '重试读取全部记录' : '读取全部后排序' }}</button>
                <button v-if="orderChanged" type="button" :disabled="busy || !!unverifiedSave || dragging" @click="resetOrder">恢复保存前顺序</button>
              </p>
              <p class="sort-announcement" aria-live="polite" aria-atomic="true">{{ sortAnnouncement }}</p>

              <ol key="progress-records" ref="recordList" v-if="displayRows.length && recordView === 'progress'" class="record-feed">
                <li v-for="row in displayRows" :key="row.event_id" :data-event-id="row.event_id" :data-guide-target="isGuideRow(row) ? 'guide-record' : undefined" class="gacha-record" :class="{ 'is-saved': isSavedRow(row) && !screenshotMode, 'is-sortable': !sortBlocked, 'is-editing': row.event_id === editingRecordId }" @contextmenu="!sortBlocked && $event.preventDefault()">
                  <RecruitmentGuideHint v-if="guideVisible && guideStep === 'guide-record' && isGuideRow(row)" target="guide-record" :message="guideMessage" />
                  <button type="button" class="record-handle" :disabled="screenshotMode || busy || readOnly || recordsLoading || !!activeRow" :data-sort-disabled="!!sortBlocked" :aria-label="screenshotMode ? recordLabel(row) : handleLabel(row)" :aria-describedby="screenshotMode ? undefined : editorId + '-sort-help'" @keydown="moveByKey($event, row)" @click="edit(row, $event)" @contextmenu.prevent>
                    <GripVertical v-show="!screenshotMode" class="drag-grip" :size="14" aria-hidden="true" />
                    <OperatorAvatar
                      class="record-avatar"
                      :avatar="agentAvatar(selectedAgent(row))"
                      :name="selectedAgent(row)?.name || row.agent_id"
                      :rarity="Number(selectedAgent(row)?.rarity) || 5"
                      aria-hidden="true"
                    >
                      <Check v-if="isSavedRow(row) && !screenshotMode" class="record-saved-check" :size="12" aria-hidden="true" />
                    </OperatorAvatar>
                  </button>
                  <button
                    type="button"
                    class="record-detail"
                    :disabled="screenshotMode || busy || readOnly || recordsLoading || !!activeRow"
                    :aria-label="recordLabel(row)"
                    @click="edit(row, $event)"
                  >
                    <span class="record-track">
                      <span class="record-bar" :class="barClass(row)" :style="{ width: spanWidth(row) }">
                        <span class="pull-result"><b>{{ isFourStar(row) ? '计次' : row.pull_span === '' ? '未知' : row.pull_span }}</b><small>{{ isFourStar(row) ? '4星' : row.pull_span === '' ? '抽数' : '抽' }}</small></span>
                      </span>
                      <span v-if="row.up_status === 'non_up'" class="non-up-stamp" aria-hidden="true">歪</span>
                      <span v-if="isChanged(row)" class="pending-mark">{{ pendingRecordLabel }}</span>
                    </span>
                  </button>
                </li>
              </ol>

              <ol key="agent-records" ref="recordList" v-else-if="displayRows.length" class="agent-record-grid" aria-label="密探视图">
                <li v-for="row in displayRows" :key="row.event_id" :data-event-id="row.event_id" :data-guide-target="isGuideRow(row) ? 'guide-record' : undefined" class="agent-record-card" :class="{ 'is-saved': isSavedRow(row) && !screenshotMode, 'is-editing': row.event_id === editingRecordId }">
                  <RecruitmentGuideHint v-if="guideVisible && guideStep === 'guide-record' && isGuideRow(row)" target="guide-record" :message="guideMessage" />
                  <button type="button" class="agent-record-portrait record-handle" :disabled="screenshotMode || busy || readOnly || recordsLoading || !!activeRow" :data-sort-disabled="!!sortBlocked" :aria-label="screenshotMode ? recordLabel(row) : handleLabel(row)" :aria-describedby="screenshotMode ? undefined : editorId + '-sort-help'" @keydown="moveByKey($event, row)" @click="edit(row, $event)" @contextmenu.prevent>
                    <OperatorAvatar
                      class="agent-record-avatar"
                      :avatar="agentAvatar(selectedAgent(row))"
                      :name="selectedAgent(row)?.name || row.agent_id"
                      :rarity="Number(selectedAgent(row)?.rarity) || 5"
                      aria-hidden="true"
                    />
                    <span v-if="!isFourStar(row)" class="agent-order-badge" :title="goldOrder.get(row.event_id) ? '本池已记录第' + goldOrder.get(row.event_id) + '个金' : '读取完整记录后显示序号'" aria-hidden="true">{{ goldOrder.get(row.event_id) ?? '…' }}</span>
                    <span v-if="row.up_status === 'non_up'" class="agent-non-up non-up-stamp" aria-hidden="true">歪</span>
                    <Check v-if="isSavedRow(row) && !screenshotMode" class="record-saved-check" :size="12" aria-hidden="true" />
                  </button>
                  <button
                    type="button"
                    class="agent-record-detail"
                    :disabled="screenshotMode || busy || readOnly || recordsLoading || !!activeRow"
                    :aria-label="recordLabel(row)"
                    @click="edit(row, $event)"
                  >
                    <span class="agent-pull-badge" :class="barClass(row)" aria-hidden="true">{{ isFourStar(row) ? '4星计次' : row.pull_span === '' ? '未知' : row.pull_span + '抽' }}</span>
                    <span v-if="isChanged(row)" class="agent-record-flag is-pending" aria-hidden="true">{{ pendingRecordLabel }}</span>
                  </button>
                </li>
              </ol>

              <div v-else-if="initialized && (!recordsLoading || autosaving) && !recordsError" data-guide-target="empty-records" class="records-empty">
                <RecruitmentGuideHint v-if="guideVisible && guideStep === 'empty-records'" target="empty-records" :message="guideMessage" />
                <strong>{{ !screenshotMode && recordSearch ? '没有找到这位密探的记录' : '还没有抽卡记录' }}</strong>
                <p v-if="!screenshotMode">{{ recordSearch ? '换个名字，或继续加载记录；不需要重复登记。' : practice ? '点击上方 UP 密探头像或「其他密探」登记出货；仅更新保底可以直接修改上方进度并保存。' : '点击上方 UP 密探头像或「其他密探」登记出货；仅更新保底可以直接修改上方进度，离开输入框即保存。' }}</p>
              </div>

              <div v-if="visibleHasMore || showPracticeBarLegend" class="records-tail">
                <p v-if="showPracticeBarLegend" class="bar-legend">每个头像代表一次出货。</p>
                <button v-if="visibleHasMore" type="button" class="load-more" :disabled="busy || recordsLoading" @click="$emit('load-more')">继续加载记录</button>
              </div>
            </section>

            <p v-if="orderChanged && (practice || saveFailed)" class="change-note" role="status">{{ practice ? '历史顺序待保存；两种视图使用同一顺序，抽数与保底不随移动变化。' : '历史顺序还没保存上，点上方「重试」。' }}</p>
            <p v-if="deletedIds.length && (practice || saveFailed)" class="change-note">{{ practice ? `保存后将移除 ${deletedIds.length} 条已有出货，并从总抽数中扣除这些记录的已知抽数。相邻记录与当前垫抽不变。` : `还有 ${deletedIds.length} 条删除没保存上，点上方「重试」完成删除。` }}</p>

          </div>

          <RecruitmentGuideHint v-if="guideVisible && guideStep === 'save-changes'" target="save-changes" :message="guideMessage" />
          <footer v-if="practice" data-guide-target="save-changes" v-show="!screenshotMode && (!dailyMode || pendingCount || readOnly) && (dailyMode !== 'progress' || recordPendingCount > 0) && (!guideVisible || !['views', 'guide-record', 'empty-records'].includes(guideStep) || pendingCount || activeRow)">
            <p class="footer-state" aria-live="polite">
              <strong v-if="pendingCount">{{ pendingCount }} 项未保存</strong>
              <span v-if="activeRow">{{ originals.has(activeRow.event_id) ? '完成单条编辑后统一保存' : '本条加入后可统一保存' }}</span>
              <span v-else-if="pendingCount">仅在当前窗口，保存后写入档案</span>
              <span v-else>{{ unverifiedSave ? '保存结果尚未确认，请重新核对' : receiptVerified ? '已保存并核对' : '暂无修改' }}</span>
            </p>
            <div class="footer-actions">
              <button type="button" :disabled="busy" @click="close">取消</button>
              <button class="primary" type="submit" :disabled="dragging || busy || readOnly || recordsLoading || !!recordsError || !!unverifiedSave || !initialized || !!activeRow || !pendingCount">
                {{ busy ? '保存中…' : '保存修改' }}
              </button>
            </div>
          </footer>
        </form>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { recordBarClass, recordSpanWidth } from './recruitmentRecordPresentation.js'
import { TUTORIALS_ENABLED } from "../../config/features.js";
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, shallowRef, useId, watch } from 'vue'
import { Camera, Check, GripVertical, Minus, Pencil, Plus, Search, Trash2, X } from '@lucide/vue'
import RecruitmentGuideChoice from './RecruitmentGuideChoice.vue'
import RecruitmentGuideHint from './RecruitmentGuideHint.vue'
import OperatorAvatar from '../../components/operator/OperatorAvatar.vue'
import { useRecordDrag } from './useRecordDrag.js'
import { createRecruitmentId } from './createRecruitmentId.js'
import { resolveOperatorPortrait } from '../../utils/operatorPortrait.js'
import { recruitmentPoolDateLabel } from '../../data/recruitmentPoolTypes.js'
import { AGENT_PROFS } from '../../data/inventory/catalog.js'
import { matchesOperatorSearch, matchesProfSubFilter, subProfOptions as deriveSubProfOptions, tokens } from '../../utils/operatorFilters.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { usePersistedTab } from '../../utils/persistedTab.js'
import { dialog } from '../../utils/dialog.js'
import { entryInput, MAX_EVENT_PULLS, poolAgentOptions, progressFromRemaining, recruitmentPoolCatalog, resolveRecruitmentAgent } from './rules.js'

const props = defineProps({ open: Boolean, pool: Object, poolSummary: Object, records: { type: Array, default: () => [] }, recordsLoading: Boolean, recordsError: String, recordsRevision: Number, hasMore: Boolean, agents: { type: Array, default: () => [] }, catalog: { type: Array, default: () => [] }, busy: Boolean, readOnly: Boolean, canRecord: Boolean, serverError: String, requestVersion: Number, guided: Boolean, practice: Boolean, practiceResult: Boolean, saveReceipt: Object })
const editorId = 'recruitment-editor-' + useId()
const emit = defineEmits(['close', 'save', 'load-more', 'load-all', 'retry', 'guide-dismiss', 'guide-start', 'practice'])
const panel = ref(null), editorBody = ref(null), entryComposer = ref(null), errorSummary = ref(null), error = ref(''), rows = ref([]), remaining = ref(''), initialRemaining = ref(''), activeRow = ref(null), choosingAgent = ref(false), agentSearch = ref(''), agentSearchInput = ref(null), agentProfFilter = ref('all'), agentSubProfFilter = ref('all'), pullSpanInput = ref(null), remainingInput = ref(null), initialized = ref(false), deletedIds = ref([]), recordView = ref('progress')
const originals = reactive(new Map())
const wishAgentIds = ref(['', '']), initialWishes = ref([])
const wishesChanged = computed(() => JSON.stringify(wishAgentIds.value.filter(Boolean)) !== JSON.stringify(initialWishes.value))
const cumulativeChoices = pool => pool?.cumulative_choice_agent_ids?.length ? pool.cumulative_choice_agent_ids : pool?.cumulative_choice_agent_id ? [pool.cumulative_choice_agent_id] : []
const cumulativeChoiceAgentIds = ref([]), initialCumulativeChoices = ref([]), cumulativeChoicePicker = ref(null)
const cumulativeChoiceChanged = computed(() => JSON.stringify(cumulativeChoiceAgentIds.value) !== JSON.stringify(initialCumulativeChoices.value))
const editingPool = computed(() => ({ ...props.pool, wish_agent_ids: wishAgentIds.value.filter(Boolean) }))
const wishOptions = computed(() => props.agents.filter(agent => Number(agent.rarity) === 5))
const wishPickerIndex = ref(null)
let wishReturn = null
const orderIds = ref(null), orderRevision = ref(null)
const entryError = ref(''), progressError = ref('')
const mobileMedia = typeof window === 'undefined' ? null : window.matchMedia?.('(max-width: 699px)')
const coarsePointerMedia = typeof window === 'undefined' ? null : window.matchMedia?.('(pointer: coarse)')
const agentPicker = ref(null)
const mobileViewport = ref(mobileMedia?.matches ?? false)
const mobileEditor = computed(() => mobileViewport.value && !props.practice)
const progressCard = ref(null), progressEditing = ref(false), headerScrolled = ref(false)
const progressSaved = ref(false)
let progressSavedTimer
let revealProgressOnTop = false
const screenshotMode = ref(false), screenshotEntry = ref(null), screenshotExit = ref(null)
let screenshotScrollTop = 0
const progressExpanded = computed(() => progressEditing.value || !!progressError.value || guideVisible.value || props.practice)
async function revealProgress() {
  if (mobileEditor.value && !screenshotMode.value && editorBody.value) {
    editorBody.value.scrollTop = 0
    headerScrolled.value = false
  }
  progressEditing.value = true
  await nextTick()
  remainingInput.value?.focus({ preventScroll: true })
}
function toggleProgress() {
  if (progressEditing.value) progressEditing.value = false
  else revealProgress()
}
function revealCompactProgress() {
  const body = editorBody.value
  if (!body) return
  if (body.scrollTop <= 0 || window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches) {
    revealProgress()
    return
  }
  revealProgressOnTop = true
  body.scrollTo({ top: 0, behavior: 'smooth' })
}
function onEditorScroll(event) {
  if (!mobileEditor.value || screenshotMode.value) return
  const body = event.currentTarget
  if (body.scrollTop <= 0) {
    headerScrolled.value = false
    if (revealProgressOnTop) {
      revealProgressOnTop = false
      revealProgress()
    }
  } else if (!headerScrolled.value && !viewportChanging && progressCard.value && progressCard.value.getBoundingClientRect().bottom <= body.getBoundingClientRect().top) {
    headerScrolled.value = true
  }
}
watch(mobileEditor, () => { headerScrolled.value = false; revealProgressOnTop = false })

const preservedProgress = ref(null)
const naturalRows = computed(() => {
  const byId = new Map(rows.value.map(row => [row.event_id, row]))
  const visibleIds = new Set(props.records.map(event => event.event_id))
  return props.records.map(event => byId.get(event.event_id)).filter(Boolean).concat(rows.value.filter(row => !visibleIds.has(row.event_id)))
})
const orderedRows = computed(() => {
  if (!orderIds.value) return naturalRows.value
  const byId = new Map(rows.value.map(row => [row.event_id, row]))
  const ids = new Set(orderIds.value)
  return orderIds.value.map(id => byId.get(id)).filter(Boolean).concat(naturalRows.value.filter(row => !ids.has(row.event_id)))
})
const missingRecordIds = computed(() => {
  if (!recordsReady.value || props.hasMore || unverifiedSave.value) return []
  const live = new Set(props.records.map(event => event.event_id))
  return [...new Set(rows.value.filter(row => originals.has(row.event_id)).map(row => row.event_id).concat(deletedIds.value))].filter(id => !live.has(id))
})
async function discardMissingRecords() {
  const ids = missingRecordIds.value.slice(), session = editorSession, revision = props.recordsRevision
  if (!ids.length || props.busy) return
  const discard = await dialog.confirm({ title: '移除已失效记录的本地草稿？', message: `这 ${ids.length} 笔旧记录已被其他设备删除。只丢弃这些记录尚未保存的修改，其余草稿保留；随后请重新调整顺序。`, type: 'danger', confirmText: '移除失效草稿', cancelText: '继续核对' })
  if (!discard || !props.open || props.busy || session !== editorSession || revision !== props.recordsRevision) return
  const missing = new Set(ids)
  rows.value = rows.value.filter(row => !missing.has(row.event_id))
  deletedIds.value = deletedIds.value.filter(id => !missing.has(id))
  ids.forEach(id => originals.delete(id))
  if (orderIds.value) orderIds.value = orderIds.value.filter(id => !missing.has(id))
  orderRevision.value = null
  if (missing.has(activeRow.value?.event_id)) { activeRow.value = null }
  error.value = ''
}
const orderChanged = computed(() => !!orderIds.value && JSON.stringify(orderIds.value) !== JSON.stringify(naturalRows.value.map(row => row.event_id)))

const dailyMode = ref('record'), recordSearch = ref('')
const recordSearchExpanded = ref(false), recordSearchInput = ref(null)
const canCollapseRecordSearch = computed(() => mobileEditor.value && rows.value.length <= 12 && !props.hasMore && !recordSearch.value)
const showPracticeBarLegend = computed(() => props.practice && rows.value.length > 0 && recordView.value === 'agents' && !screenshotMode.value)
async function openRecordSearch() {
  recordSearchExpanded.value = true
  await nextTick()
  focusInBody(recordSearchInput.value)
}
const progressLabel = props.practice ? ref('已抽') : usePersistedTab('yh_recruitment_progress_input_mode', '已抽', ['已抽', '已垫'])
const progressInput = computed({
  get: () => remaining.value === '' ? '' : progressLabel.value === '已垫' ? 40 - Number(remaining.value) : remaining.value,
  set: value => { remaining.value = value === '' ? '' : String(progressLabel.value === '已垫' ? 40 - Number(value) : value) },
})
const guideVisible = ref(false), guidePicker = ref(false), pullsReviewed = ref(false), progressReviewed = ref(false), viewedRecords = ref(false)
const recordsReady = computed(() => initialized.value && !props.recordsLoading && !props.recordsError)
const pointerGuide = ref('')
let pointerReleaseTimer = 0
const guideStep = computed(() => pointerGuide.value || observedGuideStep.value)
// 输入失焦与点击属于同一手势，提示不能在鼠标松开前挪动保存按钮。
function holdGuideHint() { if (guideVisible.value) { window.clearTimeout(pointerReleaseTimer); pointerGuide.value = observedGuideStep.value } }
function releaseGuideHint() { if (pointerGuide.value) pointerReleaseTimer = window.setTimeout(() => { pointerGuide.value = '' }, 0) }
const observedGuideStep = computed(() => {
  if (props.practiceResult) return 'practice-result'
  if (!recordsReady.value || props.busy || props.serverError || error.value) return 'read-state'
  if (unverifiedSave.value) return 'readback'
  if (!activeRow.value && !pendingCount.value && receiptVerified.value) return props.saveReceipt.entries.length ? (displayRows.value.some(row => row.event_id === props.saveReceipt.entries[0].event_id) ? 'guide-record' : 'empty-records') : 'saved-progress'
  if (activeRow.value?.agent_id) return !pullsReviewed.value ? 'pulls' : !progressReviewed.value && (props.practice || remaining.value !== '') ? 'progress' : 'save-record'
  if (choosingAgent.value) return agentSearch.value.trim() && filteredPickerAgents.value.length ? 'agent-results' : 'agent-search'
  if (recordPendingCount.value) return !progressReviewed.value && (props.practice || remaining.value !== '') ? 'progress' : 'save-changes'
  if (viewedRecords.value || props.readOnly) return viewedRecords.value ? (displayRows.value.length ? 'guide-record' : 'empty-records') : 'views'
  if (!props.canRecord && dailyMode.value !== 'progress') return 'read-only'
  if (dailyMode.value === 'record') return 'agents'
  if (dailyMode.value === 'progress') return progressReviewed.value && pendingCount.value ? 'save-progress' : 'progress'
  return 'result'
})
const guideMessage = computed(() => {
  switch (guideStep.value) {
    case 'result': return '这次出了绝密吗？按你的实际结果点这里；没有新抽卡也可以直接查看下方已有记录。'
    case 'agents': return '点你实际抽到的 UP 头像；其他绝密点「其他密探」搜索。'
    case 'agent-search': return filteredPickerAgents.value.length ? '在这里输入这次出货的密探名字。' : '没有符合条件的密探，换个关键词或点「重置」筛选；不要选别人代替。'
    case 'agent-results': return '点搜索结果中实际抽到的那位密探。'
    case 'pulls': return props.practice ? '练习：示例这次是上次绝密之后第20抽出货，请自己填20；也可以选择记不清。' : '填两次绝密之间的抽数，例如上次出货后20抽又出就填20。首条只填能确认的间隔，记不清就保留未知。'
    case 'progress': return props.practice ? `练习：示例游戏已垫7抽，还差33抽保底；当前选择「${progressLabel.value === '已抽' ? '距保底' : '已垫'}」，请填${progressLabel.value === '已垫' ? 7 : 33}。` : `当前保底选填，留空保留原进度；${progressLabel.value === '已垫' ? '填写时填已经抽了几次，例如7' : '填写时填还差几抽保底，例如33'}，不是本次出货间隔。`
    case 'save-record': return props.practice
      ? editingStoredRecord.value ? '点「完成」只更新这条草稿，之后仍要保存修改。' : '点「查看练习结果」，只展示临时示例。'
      : editingStoredRecord.value ? '点「保存」直接更新这条记录。' : '点「记录」直接保存到档案。'
    case 'save-progress': return props.practice ? '点「查看练习结果」，不会写入账号。' : '点「保存保底进度」，不会新增密探记录。'
    case 'save-changes': return props.practice ? '核对后点底部保存修改；完成单条编辑还没有保存到服务器。' : '还有修改没保存上，点上方「重试」。'
    case 'saved-progress': return '新的保底进度在这里。以后抽了没出绝密，就回来这个池更新。'
    case 'guide-record': return receiptVerified.value ? '刚才这笔记在这里。头像旁是本次出货抽数，未知仍是未知；下次抽完再来这个池继续记。' : '这是你已有的记录：头像旁数字是这次出货的间隔，未知不等于0。切换视图不会改动或保存资料。'
    case 'views': return '可以亲自切换这两种视图看已有记录，不需要为了学习再记一笔。'
    case 'empty-records': return recordSearch.value ? '当前名字筛选隐藏了记录，清空「查找已有记录」即可查看；不需要重复登记。' : '本池没有可展示的记录；换池查看，或从使用教程进入隔离练习。'
    case 'read-only': return '此池暂不能新增出货。已有记录可切换视图查看，保底是否可改以真实状态为准；也可以先练习。'
    case 'readback': return '结果尚未读回确认，请点重新核对本笔；不用再新建一条。'
    case 'practice-result': return '已经熟悉怎么记录；需要时到自己的卡池里记一笔。这里仅是练习结果。'
    default: return props.busy ? '正在处理真实请求；退出教程不会取消保存。' : props.recordsError ? '本池记录读取失败，请重新读取；失败不代表没有记录。' : props.serverError || error.value ? '尚未保存成功，草稿保留。请处理这里的错误，不要重复登记。' : unverifiedSave.value ? '结果尚未读回确认，请重新核对本笔；不需要再新建一条。' : '正在读取本池记录，读完后继续。'
  }
})
function dismissGuide() {
  const focused = document.activeElement
  const taskFocus = panel.value?.contains(focused) && !focused.matches('.guide-exit, .guide-choice button') ? focused : agentPickerFocusTarget() || pullSpanInput.value || remainingInput.value || panel.value?.querySelector('.daily-choices button:not(:disabled), .record-view-switch button')
  pointerGuide.value = ''; window.clearTimeout(pointerReleaseTimer)
  guideVisible.value = false; guidePicker.value = false; emit('guide-dismiss')
  nextTick(() => { if (props.open && taskFocus?.isConnected) taskFocus.focus({ preventScroll: true }) })
}
function openGuide() { if (!TUTORIALS_ENABLED) return; guidePicker.value = !guidePicker.value }
function startGuide() {
  if (!TUTORIALS_ENABLED) return
  guidePicker.value = false
  guideVisible.value = true
  // The ordinary editor opens directly in record mode; an explicitly started
  // walkthrough still begins by asking about this real draw unless a draft exists.
  if (!props.practice && !activeRow.value && !pendingCount.value) dailyMode.value = ''
  emit('guide-start')
}
function openPractice() { if (TUTORIALS_ENABLED && !props.busy) { dismissGuide(); emit('practice') } }
function chooseDailyMode(mode) { dailyMode.value = mode; viewedRecords.value = false; progressReviewed.value = false }
function switchRecordView(view) { recordView.value = view; if (guideVisible.value && !activeRow.value && !pendingCount.value) viewedRecords.value = true }
function reviewPulls() {
  if (!activeRow.value || activeRow.value.pull_span === '') return
  try { rowInput(activeRow.value); pullsReviewed.value = true } catch { pullsReviewed.value = false }
}
function onPullInput(event) { entryError.value = ''; pullsReviewed.value = false; limitPullSpan(event) }
function stepPullSpan(delta) {
  if (!activeRow.value || props.busy || props.readOnly || props.recordsLoading) return
  activeRow.value.pull_span = String(Math.min(MAX_EVENT_PULLS, Math.max(1, (Number(activeRow.value.pull_span) || 0) + delta)))
  entryError.value = ''; pullsReviewed.value = false
}
function markPullsUnknown() {
  if (!activeRow.value || props.busy || props.readOnly) return
  activeRow.value.pull_span = ''; entryError.value = ''; pullsReviewed.value = true
  if (!props.practice) {
    const target = entryComposer.value?.querySelector('.composer-actions > .primary:not(:disabled)') || pullSpanInput.value
    target?.focus({ preventScroll: true })
  }
}
function reviewProgress() {
  // When an already-focused progress field loses focus before the player has
  // finished selecting an agent, that incidental blur is not tutorial review.
  if (guideVisible.value && dailyMode.value === 'record' && !pullsReviewed.value) return
  try { progressFromRemaining(remaining.value); progressReviewed.value = true } catch { progressReviewed.value = false }
}
function onProgressBlur() {
  reviewProgress()
  if (remaining.value !== initialRemaining.value && !autosaving.value) scheduleAutosave(300)
}
function onProgressEnter(event) {
  if (props.practice) return
  event.preventDefault()
  scheduleAutosave(0)
}
function isGuideRow(row) { return receiptVerified.value ? row.event_id === props.saveReceipt.entries[0]?.event_id : row.event_id === displayRows.value[0]?.event_id }
if (TUTORIALS_ENABLED) watch(() => props.guided, active => { guideVisible.value = active }, { immediate: true })
function entryMatches(event, entry) {
  return event && !event.deleted_at && event.pool_id === props.pool?.pool_id && event.event_id === entry.event_id && event.agent_snapshot.agent_id === entry.agent_id && event.pull_span === entry.pull_span && (entry.up_status === 'unknown' || event.up_status === entry.up_status) && (event.acquired_date || null) === entry.acquired_date && (event.note || null) === entry.note
}
const rebasedReceipt = shallowRef(null)
const receiptVerified = computed(() => {
  const receipt = props.saveReceipt
  if (receipt && receipt === rebasedReceipt.value) return true
  if (receipt?.wish_agent_ids && JSON.stringify(props.pool?.wish_agent_ids) !== JSON.stringify(receipt.wish_agent_ids)) return false
  if (receipt?.cumulative_choice_agent_ids !== undefined && JSON.stringify(cumulativeChoices(props.pool)) !== JSON.stringify(receipt.cumulative_choice_agent_ids)) return false
  return !!receipt && recordsReady.value && !props.busy && !props.serverError && Number.isInteger(receipt.revision) && props.recordsRevision >= receipt.revision && receipt.pool_id === props.pool?.pool_id && props.pool.progress === (receipt.remaining_pulls == null ? preservedProgress.value : 40 - receipt.remaining_pulls) && receipt.entries.every(entry => props.records.some(event => entryMatches(event, entry))) && (!receipt.deleted_event_ids.length || !props.hasMore) && receipt.deleted_event_ids.every(id => !props.records.some(event => event.event_id === id && !event.deleted_at)) && (!receipt.ordered_event_ids || !props.hasMore && JSON.stringify(props.records.filter(event => !event.deleted_at).map(event => event.event_id)) === JSON.stringify(receipt.ordered_event_ids))
})
const unverifiedSave = computed(() => props.saveReceipt && !receiptVerified.value)
const autosaving = computed(() => !props.practice && (props.busy || props.recordsLoading && !!unverifiedSave.value))
const visibleHasMore = computed(previous => autosaving.value ? previous ?? props.hasMore : props.hasMore)
const editingStoredRecord = computed(() => !!activeRow.value && originals.has(activeRow.value.event_id))
const editingRecordId = computed(() => !props.practice && !screenshotMode.value && editingStoredRecord.value ? activeRow.value.event_id : null)
const composerAction = computed(() => {
  if (props.practice) {
    if (editingStoredRecord.value) return { label: '完成编辑当前记录', text: props.busy ? '处理中…' : '完成' }
    return { label: '查看练习结果', text: !activeRow.value ? '加入' : props.busy ? '处理中…' : '查看练习结果' }
  }
  const label = editingStoredRecord.value ? '保存这条记录的修改' : '记录这次出货'
  return { label, text: autosaving.value ? '保存中…' : editingStoredRecord.value ? '保存' : '记录' }
})
const pendingRecordLabel = computed(() => props.practice ? '待保存' : autosaving.value ? '保存中' : '未保存')
const isSavedRow = row => receiptVerified.value && !isChanged(row) && props.saveReceipt.entries.some(entry => entry.event_id === row.event_id)
watch([() => props.saveReceipt, receiptVerified], ([receipt, verified]) => {
  if (!verified || receipt === rebasedReceipt.value) return
  rebasedReceipt.value = receipt
  if (props.saveReceipt.wish_agent_ids) initialWishes.value = [...props.saveReceipt.wish_agent_ids]
  if (props.saveReceipt.cumulative_choice_agent_ids !== undefined) initialCumulativeChoices.value = [...props.saveReceipt.cumulative_choice_agent_ids]
  for (const entry of props.saveReceipt.entries) {
    const event = props.records.find(event => entryMatches(event, entry))
    const row = { ...entry, up_status: event.up_status, pull_span: entry.pull_span ?? '', batch_id: event.batch_id }
    originals.set(entry.event_id, row)
    const index = rows.value.findIndex(item => item.event_id === entry.event_id)
    // UP 状态采用服务端读回值；后续用户修改的其它字段仍须保留。
    if (index >= 0 && sameEntry({ ...rows.value[index], up_status: entry.up_status }, entry)) rows.value.splice(index, 1, row)
  }
  for (const id of props.saveReceipt.deleted_event_ids) originals.delete(id)
  deletedIds.value = deletedIds.value.filter(id => !props.saveReceipt.deleted_event_ids.includes(id))
  if (props.saveReceipt.ordered_event_ids) {
    const byId = new Map(rows.value.map(row => [row.event_id, row]))
    rows.value = props.saveReceipt.ordered_event_ids.map(id => byId.get(id)).filter(Boolean)
    orderIds.value = null; orderRevision.value = null
  }
  const savedRemaining = props.saveReceipt.remaining_pulls ?? (Number.isInteger(preservedProgress.value) && preservedProgress.value >= 0 && preservedProgress.value < 40 ? 40 - preservedProgress.value : null)
  if (!props.practice && receipt.remaining_pulls != null && String(savedRemaining) !== String(initialRemaining.value)) {
    clearTimeout(progressSavedTimer)
    progressSaved.value = true
    progressSavedTimer = setTimeout(() => { progressSaved.value = false }, 2000)
  }
  if (props.saveReceipt.remaining_pulls == null && remaining.value === '' && savedRemaining != null) remaining.value = String(savedRemaining)
  initialRemaining.value = savedRemaining == null ? '' : typeof remaining.value === 'number' ? savedRemaining : String(savedRemaining)
})
let requestId = ''
let viewportFrame = 0
let viewportSettleTimer = 0
let viewportChanging = false
const KEYBOARD_INSET_THRESHOLD = 80
const ENTRY_VISIBLE_TOP_GAP = 16
const ENTRY_VISIBLE_BOTTOM_GAP = 24
const poolName = computed(() => recruitmentPoolCatalog(props.pool, props.catalog)?.name || props.pool?.mapped_snapshot?.name || props.pool?.snapshot.name)
const poolDefinition = computed(() => recruitmentPoolCatalog(editingPool.value, props.catalog) || props.pool?.mapped_snapshot || props.pool?.snapshot)
const options = computed(() => {
  const values = poolAgentOptions(editingPool.value, props.catalog, props.agents)
  for (const event of props.records) if (!values.some(agent => agent.id === event.agent_snapshot.agent_id)) values.push(resolveRecruitmentAgent(event, props.pool, props.catalog, props.agents))
  return values
})
const selectedAgent = row => options.value.find(agent => agent.id === row.agent_id)
const isFourStar = row => {
  const original = props.records.find(event => event.event_id === row.event_id && event.agent_snapshot.agent_id === row.agent_id)
  return Number(original?.agent_snapshot.rarity ?? selectedAgent(row)?.rarity) === 4
}
const rowInput = row => entryInput({ ...row, pull_span: isFourStar(row) ? null : row.pull_span }, originals.get(row.event_id)?.pull_span)
const quickUpAgents = computed(() => options.value.filter(agent => agent.poolSlot))
const shortcutAgents = computed(() => poolDefinition.value.allow_custom_up ? [0, 1].map(index => quickUpAgents.value.find(agent => (agent.operator_id || agent.id) === wishAgentIds.value[index]) || null) : quickUpAgents.value)
const recordEntryDisabled = computed(() => dragging.value || props.busy || props.readOnly || props.recordsLoading || !!props.recordsError || !!unverifiedSave.value || !initialized.value || (!props.canRecord && (!activeRow.value || !originals.has(activeRow.value.event_id))) || (!activeRow.value && newCount.value >= 120))
const wishEntryDisabled = computed(() => dragging.value || props.busy || props.readOnly || !props.canRecord || !recordsReady.value || !!unverifiedSave.value || !poolDefinition.value.allow_custom_up)
const cumulativeChoiceEntryDisabled = computed(() => dragging.value || props.busy || props.readOnly || !props.canRecord || !recordsReady.value || !!unverifiedSave.value)
const cumulativeChoiceSlots = computed(() => {
  const count = poolDefinition.value.allow_cumulative_choice ? Math.min(3, cumulativeChoiceAgentIds.value.length + 1) : cumulativeChoiceAgentIds.value.length
  return Array.from({ length: count }, (_, index) => {
    const id = cumulativeChoiceAgentIds.value[index], agent = wishOptions.value.find(agent => agent.id === id)
    return { index, id, agent, name: agent?.name || id, pulls: (index + 1) * 300 }
  })
})
const pickerAgents = computed(() => cumulativeChoicePicker.value !== null || wishPickerIndex.value !== null ? wishOptions.value : options.value)
const selectedOtherAgent = computed(() => activeRow.value?.agent_id && !quickUpAgents.value.some(agent => agent.id === activeRow.value.agent_id) ? selectedAgent(activeRow.value) : null)
const goldOrder = computed(previous => {
  const ranks = new Map()
  if (autosaving.value && previous) return previous
  if (!recordsReady.value) return ranks
  const loadedIds = new Set(props.records.map(event => event.event_id))
  let rank = 0
  for (const row of orderedRows.value) {
    // 分页从最早记录开始读取；尚未读完时，最新草稿的完整序号仍未知。
    if ((props.hasMore && !loadedIds.has(row.event_id)) || isFourStar(row)) continue
    ranks.set(row.event_id, ++rank)
  }
  return ranks
})
function agentAvatar(agent) {
  if (!agent) return ''
  const operatorId = agent.operator_id || agent.id
  return agent.avatar || agent.avatar_url || resolveOperatorPortrait(operatorId, agent)
}
const agentProfOptions = computed(() => {
  const present = new Set(pickerAgents.value.flatMap(agent => tokens(agent.prof)))
  return AGENT_PROFS.filter(prof => present.has(prof)).concat([...present].filter(prof => !AGENT_PROFS.includes(prof)))
})
const agentSubProfOptions = computed(() => deriveSubProfOptions(pickerAgents.value))
const filteredPickerAgents = computed(() => {
  return pickerAgents.value
    .filter(agent => matchesProfSubFilter(agent, agentProfFilter.value, agentSubProfFilter.value))
    .filter(agent => matchesOperatorSearch(agent, agentSearch.value))
    .slice()
    .reverse()
})
const hasAgentFilters = computed(() => !!agentSearch.value.trim() || agentProfFilter.value !== 'all' || agentSubProfFilter.value !== 'all')
const PROF_ICON_FILES = Object.freeze({ 阳: 'yang.webp', 阴: 'yin.webp', 火: 'fire.webp', 风: 'wind.webp', 水: 'water.webp', 地: 'earth.webp', 混沌: 'chaos.webp' })
function profIcon(prof) {
  const file = PROF_ICON_FILES[String(prof || '').split('、')[0]]
  return file ? (import.meta.env.BASE_URL || '/') + 'assets/prof-icons/' + file : ''
}
function resetAgentFilters() { agentSearch.value = ''; agentProfFilter.value = 'all'; agentSubProfFilter.value = 'all' }
const newCount = computed(() => rows.value.filter(row => !originals.has(row.event_id)).length)
async function enterScreenshot() {
  if (props.busy || !recordsReady.value || unverifiedSave.value || dragging.value || props.practice || guideVisible.value || confirmPending.value) return
  if (hasDraft() || activeRow.value) {
    confirmPending.value = true
    try {
      await dialog.alert({ title: '请先处理未保存修改', message: '请完成或取消当前录入，处理未保存修改后再进入截图模式。', confirmText: '返回编辑' })
    } finally { confirmPending.value = false }
    return
  }
  screenshotScrollTop = editorBody.value?.scrollTop || 0
  screenshotMode.value = true
  await nextTick()
  if (editorBody.value) editorBody.value.scrollTop = 0
  screenshotExit.value?.focus({ preventScroll: true })
}
async function exitScreenshot() {
  screenshotMode.value = false
  await nextTick()
  if (editorBody.value) editorBody.value.scrollTop = screenshotScrollTop
  screenshotEntry.value?.focus({ preventScroll: true })
}
const confirmPending = ref(false)
const closeAfterSave = shallowRef(null)
let editorSession = 0
function canSaveOnClose() {
  if (props.practice || saveBlocked.value || choosingAgent.value || pullSpanInput.value?.validity.badInput) return false
  try {
    return !prepareSave(activeRow.value).progressProblem
  } catch { return false }
}
async function close() {
  if (screenshotMode.value) { exitScreenshot(); return }
  if (!props.open || props.busy || confirmPending.value || closeAfterSave.value) return
  if (!hasDraft()) { clearAutosave(); emit('close'); return }
  const canSave = canSaveOnClose()
  if (canSave && !activeRow.value) { submit({ automatic: true, closeOnSave: true }); return }
  const session = editorSession, pool = props.pool
  confirmPending.value = true
  try {
    let action
    if (canSave) {
      const choice = await dialog.choose({
        title: '如何处理这条出货？',
        message: '这条出货尚未保存。你可以记录后关闭，或放弃未保存的修改。',
        choices: [
          { value: 'record', label: '记录并关闭', tone: 'primary' },
          { value: 'discard', label: '放弃并关闭' },
          { value: 'continue', label: '继续编辑', tone: 'quiet' },
        ],
      })
      action = choice.value
    } else {
      const discard = await dialog.confirm({ title: '放弃未保存修改？', message: '还有修改未保存，关闭后将丢弃。', type: 'danger', confirmText: '放弃并关闭', cancelText: '继续编辑' })
      action = discard ? 'discard' : 'continue'
    }
    if (!props.open || props.busy || editorSession !== session || props.pool !== pool) return
    if (action === 'discard') {
      clearAutosave()
      emit('close')
    } else if (action === 'record') {
      clearAutosave()
      if (activeRow.value && canSaveOnClose()) saveRecord({ closeOnSave: true })
    }
  } finally { confirmPending.value = false }
}
defineExpose({ startGuide, openGuide, hasDraft })
const displayRows = computed(() => orderedRows.value.slice().reverse().filter(row => matchesOperatorSearch(selectedAgent(row) || { name: row.agent_id }, screenshotMode.value ? '' : recordSearch.value)))
const recordList = ref(null), sortAnnouncement = ref('')
const sortBlocked = computed(() => {
  if (screenshotMode.value) return '截图模式下不能调整顺序。'
  if (props.readOnly) return '当前仅可查看记录，不能调整顺序。'
  if (props.busy) return '正在处理请求，请稍后调整顺序。'
  if (activeRow.value) return props.practice ? '先加入或完成当前记录，再拖动记录调整位置。' : '先记录或保存当前这条，再拖动调整位置。'
  if (unverifiedSave.value) return '保存结果尚未确认，请先重新核对。'
  if (props.recordsLoading) return '正在读取本池记录，请稍后调整顺序。'
  if (!recordsReady.value) return '本池记录读取失败或尚未就绪，请重新读取后排序。'
  if (props.hasMore) return '需要读取本池全部记录后才能拖动排序。'
  if (rows.value.length > 20000) return '历史排序最多支持本池20000条记录，请先导出备份核对。'
  if (recordSearch.value.trim()) return '请清除搜索后拖动排序，避免只调整部分历史。'
  if (missingRecordIds.value.length) return '请先核对失效草稿，再调整顺序。'
  if (orderChanged.value && orderRevision.value !== props.recordsRevision) return '档案版本已变化，顺序草稿保留；请恢复保存前顺序后重新拖动或用上下键调整。'
  if (rows.value.length < 2) return '至少两条记录才能调整顺序。'
  return ''
})
const visibleSortHelp = computed(previous => autosaving.value ? previous ?? '' : sortBlocked.value)
function announceOrder(message) { sortAnnouncement.value = message }
function applyDisplayOrder(ids) {
  if (sortBlocked.value) return
  const current = displayRows.value.map(row => row.event_id)
  const set = new Set(ids)
  if (ids.length !== current.length || set.size !== ids.length || current.some(id => !set.has(id))) return
  if (ids.every((id, index) => id === current[index])) return
  orderIds.value = ids.slice().reverse()
  orderRevision.value = props.recordsRevision
  return true
}
const { dragging, cancelDrag, isDragClick } = useRecordDrag(recordList, sortBlocked,
  () => `${editorSession}:${props.pool?.pool_id}:${props.recordsRevision}:${props.requestVersion}`,
  ids => {
    if (!applyDisplayOrder(ids)) return
    announceOrder(props.practice ? '记录位置已调整，历史顺序待保存' : '记录位置已调整')
    scheduleAutosave(0)
  }, announceOrder)
function handleLabel(row) { return `${recordLabel(row)}；拖动调整位置，上下键移动` }
function moveByKey(event, row) {
  if (!['ArrowUp', 'ArrowDown'].includes(event.key) || sortBlocked.value || dragging.value) return
  event.preventDefault()
  const handle = event.currentTarget
  const ids = displayRows.value.map(item => item.event_id), index = ids.indexOf(row.event_id)
  const target = index + (event.key === 'ArrowUp' ? -1 : 1)
  if (target < 0 || target >= ids.length) return
  ids.splice(index, 1); ids.splice(target, 0, row.event_id)
  if (!applyDisplayOrder(ids)) return
  announceOrder(`${selectedAgent(row)?.name || row.agent_id}已移到第${target + 1}条，共${ids.length}条${props.practice ? '，待保存' : ''}`)
  nextTick(() => focusInBody(handle))
  scheduleAutosave(1000)
}
function resetOrder() {
  orderIds.value = null; orderRevision.value = null
  announceOrder('已恢复保存前顺序，新增、编辑和删除草稿仍保留')
}

const tailProgress = computed(() => Number.isInteger(Number(remaining.value)) && Number(remaining.value) >= 1 && Number(remaining.value) <= 40 ? 40 - Number(remaining.value) : null)
const displayedProgress = computed(() => tailProgress.value == null ? null : progressLabel.value === '已抽' ? 40 - tailProgress.value : tailProgress.value)
const barClass = row => recordBarClass(row.pull_span, isFourStar(row))
const spanWidth = row => recordSpanWidth(row.pull_span, isFourStar(row))
function sameEntry(row, original) {
  return original && row.agent_id === original.agent_id && String(row.pull_span ?? '') === String(original.pull_span ?? '') &&
    (row.up_status || 'unknown') === (original.up_status || 'unknown') &&
    (row.acquired_date || null) === (original.acquired_date || null) && (row.note || null) === (original.note || null)
}
const isChanged = row => !sameEntry(row, originals.get(row.event_id))
function recordLabel(row) {
  const agent = selectedAgent(row)
  const pulls = isFourStar(row) ? '4星计次，不影响保底' : row.pull_span === '' ? '抽数未知' : row.pull_span + '抽出货'
  const status = row.up_status === 'non_up' ? '，非UP' : (row.up_status === 'up' || agent?.poolSlot && (!poolDefinition.value.allow_custom_up || !originals.has(row.event_id))) ? '，UP' : ''
  const rank = goldOrder.value.get(row.event_id)
  const pending = !props.practice && isChanged(row) ? '，' + pendingRecordLabel.value : ''
  const saved = isSavedRow(row) && !screenshotMode.value ? '，本笔已保存' : ''
  return (screenshotMode.value ? '' : '编辑') + (agent?.name || row.agent_id) + '，' + pulls + status + (rank ? `，本池已记录第${rank}个金` : '') + pending + saved
}
const recordPendingCount = computed(() => rows.value.filter(row => isChanged(row)).length + deletedIds.value.length + (orderChanged.value ? 1 : 0))
const pendingCount = computed(() => recordPendingCount.value + (remaining.value !== initialRemaining.value ? 1 : 0) + (wishesChanged.value ? 1 : 0) + (cumulativeChoiceChanged.value ? 1 : 0))
const showSaveRetry = computed(() => !props.practice && pendingCount.value > 0 && !autosaving.value)
const saveRetryDisabled = computed(() => props.readOnly || !recordsReady.value || !!unverifiedSave.value || !!activeRow.value || choosingAgent.value || dragging.value)
const saveFailed = computed(() => showSaveRetry.value && !unverifiedSave.value && !!(props.serverError || error.value || progressError.value))
const saveBlocked = computed(() => !props.open || !props.pool || screenshotMode.value || dragging.value || props.busy || props.readOnly || !recordsReady.value || !!unverifiedSave.value)
const autosaveBlocked = computed(() => props.busy || !recordsReady.value || !!unverifiedSave.value || !!activeRow.value || choosingAgent.value || dragging.value || confirmPending.value)
let autosaveTimer, autosavePending = false
function clearAutosave() {
  clearTimeout(autosaveTimer)
  autosavePending = false
}
function scheduleAutosave(delayMs) {
  if (props.practice || !props.open || closeAfterSave.value) return
  clearAutosave()
  const session = editorSession
  autosaveTimer = setTimeout(() => {
    if (!props.open || session !== editorSession) return
    if (autosaveBlocked.value) { autosavePending = true; return }
    submit({ automatic: true })
  }, delayMs)
}
watch([autosaveBlocked, () => props.serverError], ([blocked, serverError]) => {
  if (serverError) autosavePending = false
  if (blocked || !autosavePending) return
  autosavePending = false
  if (pendingCount.value) submit({ automatic: true })
}, { flush: 'post' })
function hasDraft() {
  if (!props.open || props.practiceResult) return false
  if (!props.practice && (unverifiedSave.value || remainingInput.value?.validity.badInput || pullSpanInput.value?.validity.badInput)) return true
  if (pendingCount.value) return true
  const row = activeRow.value
  if (!row) return false
  if (!originals.has(row.event_id)) return !!(row.agent_id || row.pull_span !== '' || row.acquired_date || row.note)
  return isChanged(row)
}
watch([closeAfterSave, () => props.pool?.pool_id, () => props.busy, () => props.serverError, error, progressError], ([closing, poolId, busy, serverError, formError, invalidProgress]) => {
  if (!closing) return
  const canClose = props.open && closing.session === editorSession && closing.poolId === poolId && !serverError && !formError && !invalidProgress
  if (canClose && busy) return
  closeAfterSave.value = null
  clearAutosave()
  if (canClose && receiptVerified.value && props.saveReceipt.requestId === closing.requestId && !hasDraft()) emit('close')
}, { flush: 'post' })
function updateKeyboardInset() {
  if (typeof window === 'undefined') return 0
  const viewport = window.visualViewport
  const layoutHeight = window.innerHeight || document.documentElement?.clientHeight || 0
  let inset = 0
  if (viewport && (viewport.scale == null || Math.abs(viewport.scale - 1) < 0.01)) {
    const rawInset = layoutHeight - (viewport.offsetTop + viewport.height)
    if (rawInset > KEYBOARD_INSET_THRESHOLD) inset = Math.round(rawInset)
  }
  panel.value?.style.setProperty('--keyboard-inset', inset + 'px')
  panel.value?.parentElement?.style.setProperty('--keyboard-inset', inset + 'px')
  return inset
}
function ensureEntryVisible() {
  if (typeof window === 'undefined') return
  updateKeyboardInset()
  if (mobileEditor.value && document.activeElement === remainingInput.value) {
    focusInBody(remainingInput.value)
    return
  }
  if (!props.open || !editorBody.value || !entryComposer.value?.contains(document.activeElement)) return
  const viewport = window.visualViewport
  const visibleTop = Math.max(viewport?.offsetTop || 0, editorBody.value.getBoundingClientRect().top, panel.value?.querySelector('.editor-header')?.getBoundingClientRect().bottom || 0) + ENTRY_VISIBLE_TOP_GAP
  const focusedField = panel.value?.contains(document.activeElement) && document.activeElement.matches('input, select, textarea, button') ? document.activeElement : null
  const actions = activeRow.value ? entryComposer.value?.querySelector('.composer-actions') : panel.value?.querySelector('.progress-actions')
  const actionsRect = actions?.getBoundingClientRect()
  const visibleBottom = Math.min(editorBody.value.getBoundingClientRect().bottom, viewport ? viewport.offsetTop + viewport.height : window.innerHeight) - ENTRY_VISIBLE_BOTTOM_GAP
  const bounds = (focusedField || entryComposer.value).getBoundingClientRect()
  const rect = { top: bounds.top, bottom: bounds.bottom, height: bounds.height }
  const availableHeight = Math.max(0, visibleBottom - visibleTop)
  if (focusedField && focusedField === agentSearchInput.value) {
    const firstResult = entryComposer.value.querySelector('.agent-choice, .agent-picker-empty')?.getBoundingClientRect()
    if (firstResult && firstResult.bottom > rect.bottom) {
      rect.bottom = firstResult.bottom
      rect.height = rect.bottom - rect.top
    }
  }
  const currentHint = panel.value?.querySelector('.guide-hint')
  const hintTarget = currentHint && panel.value?.querySelector(`[data-guide-target="${currentHint.dataset.guideFor}"]`)
  const hintRect = currentHint?.getBoundingClientRect()
  if (focusedField && hintTarget?.contains(focusedField) && hintRect && rect.bottom - hintRect.top <= availableHeight) { rect.top = Math.min(rect.top, hintRect.top); rect.height = rect.bottom - rect.top }
  if (!activeRow.value && actionsRect && actionsRect.bottom >= rect.bottom && actionsRect.bottom - rect.top <= availableHeight) {
    rect.bottom = actionsRect.bottom
    rect.height = rect.bottom - rect.top
  }
  if (rect.top >= visibleTop && rect.bottom <= visibleBottom) return
  let delta = 0
  if (rect.height > availableHeight) delta = rect.top - visibleTop
  else if (rect.bottom > visibleBottom) delta = rect.bottom - visibleBottom
  else if (rect.top < visibleTop) delta = rect.top - visibleTop
  if (Math.abs(delta) > 1) editorBody.value.scrollBy?.({ top: delta, behavior: 'auto' })
}
function scheduleEntryVisibility() {
  if (typeof window === 'undefined') return
  if (viewportFrame) window.cancelAnimationFrame(viewportFrame)
  viewportFrame = window.requestAnimationFrame(() => {
    viewportFrame = 0
    ensureEntryVisible()
  })
  if (viewportSettleTimer) window.clearTimeout(viewportSettleTimer)
  viewportSettleTimer = window.setTimeout(() => {
    viewportSettleTimer = 0
    ensureEntryVisible()
    viewportChanging = false
  }, 180)
}
function resetKeyboardAvoidance() {
  panel.value?.style.setProperty('--keyboard-inset', '0px')
  panel.value?.parentElement?.style.setProperty('--keyboard-inset', '0px')
  if (typeof window === 'undefined') return
  if (viewportFrame) window.cancelAnimationFrame(viewportFrame)
  if (viewportSettleTimer) window.clearTimeout(viewportSettleTimer)
  viewportFrame = 0
  viewportSettleTimer = 0
  viewportChanging = false
}
function onViewportChange() {
  mobileViewport.value = mobileMedia?.matches ?? false
  if (props.open) {
    viewportChanging = true
    updateKeyboardInset()
    scheduleEntryVisibility()
  }
}
function agentPickerFocusTarget() { return coarsePointerMedia?.matches ? agentPicker.value : agentSearchInput.value }
function focusEntry(preferPulls = false) {
  const session = editorSession
  nextTick(() => {
    if (!props.open || session !== editorSession || (!activeRow.value && !choosingAgent.value)) return
    const target = preferPulls ? (pullSpanInput.value?.disabled ? null : pullSpanInput.value) || entryComposer.value?.querySelector('.composer-actions .primary') : agentPickerFocusTarget() || entryComposer.value?.querySelector('.agent-choice')
    target?.focus({ preventScroll: true })
    scheduleEntryVisibility()
  })
}
function focusInBody(target) {
  if (!props.open || !target?.isConnected || target.disabled) return
  target.focus({ preventScroll: true })
  const body = editorBody.value, bounds = body?.getBoundingClientRect(), rect = target.getBoundingClientRect()
  if (!bounds || !body.contains(target)) return
  const viewport = window.visualViewport
  const top = Math.max(bounds.top, viewport?.offsetTop || 0) + 16
  const bottom = Math.min(bounds.bottom, viewport ? viewport.offsetTop + viewport.height : window.innerHeight) - 16
  if (rect.top >= top - 16 && rect.bottom <= bottom + 16) return
  const delta = rect.top < top ? rect.top - top : rect.bottom > bottom ? rect.bottom - bottom : 0
  if (Math.abs(delta) > 1) body.scrollBy?.({ top: delta, behavior: 'auto' })
}
let entryReturn = null, focusAfterSave = null
watch(autosaving, saving => {
  if (saving || !focusAfterSave) return
  const restore = focusAfterSave
  focusAfterSave = null
  nextTick(() => {
    if (document.activeElement === document.body || document.activeElement === panel.value) restore()
  })
})
function rememberEntry(target, id = null) {
  entryReturn = { target, id, top: target?.getBoundingClientRect().top, scrollTop: editorBody.value?.scrollTop || 0, handle: target?.matches('.record-handle') }
}
function restoreEntry(id = entryReturn?.id) {
  const anchor = entryReturn, session = editorSession
  entryReturn = null
  const restore = () => {
    if (!props.open || session !== editorSession || activeRow.value) return
    const row = Array.from(recordList.value?.children || []).find(node => node.dataset.eventId === id)
    const opener = anchor?.target?.isConnected && !anchor.target.disabled ? anchor.target : null
    const target = row?.querySelector(anchor?.handle ? '.record-handle' : '.record-detail, .agent-record-detail') || opener || panel.value?.querySelector('.add-record:not(:disabled)') || panel.value?.querySelector('.record-view-switch button')
    if (anchor && editorBody.value) {
      editorBody.value.scrollTop = anchor.scrollTop
      if (row && anchor.id && anchor.top != null) editorBody.value.scrollTop += target.getBoundingClientRect().top - anchor.top
    }
    focusInBody(target)
  }
  nextTick(() => {
    if (autosaving.value) focusAfterSave = restore
    else restore()
  })
}
function add(agentId = '', event) {
  if (screenshotMode.value || props.busy || props.readOnly || !recordsReady.value || unverifiedSave.value || (!props.canRecord && (!activeRow.value || !originals.has(activeRow.value.event_id)))) return
  if (!activeRow.value) rememberEntry(event?.currentTarget || panel.value?.querySelector('.add-record'))
  wishPickerIndex.value = null; cumulativeChoicePicker.value = null; wishReturn = null
  dailyMode.value = 'record'
  pullsReviewed.value = false; progressReviewed.value = false; viewedRecords.value = false
  recordSearch.value = ''
  error.value = ''; entryError.value = ''
  if (!activeRow.value) { activeRow.value = { event_id: createRecruitmentId(), agent_id: '', pull_span: '', up_status: 'unknown', acquired_date: null, note: null } }
  if (agentId) {
    activeRow.value.agent_id = agentId
    choosingAgent.value = false
    focusEntry(true)
    return
  }
  resetAgentFilters()
  choosingAgent.value = true
  focusEntry(false)
}
function cancelAgentPicker() {
  if (wishPickerIndex.value !== null || cumulativeChoicePicker.value !== null) {
    const target = wishReturn, session = editorSession
    wishPickerIndex.value = null; cumulativeChoicePicker.value = null; wishReturn = null; choosingAgent.value = false
    resetAgentFilters()
    nextTick(() => { if (session === editorSession) focusInBody(target?.isConnected ? target : panel.value?.querySelector('.cumulative-choice-tag:not(:disabled), .add-record:not(:disabled)')) })
    return
  }
  if (!activeRow.value?.agent_id) { cancelEntry(); return }
  choosingAgent.value = false
  resetAgentFilters()
  focusEntry(true)
}
function chooseOtherAgent(agentId) {
  if (cumulativeChoicePicker.value !== null) {
    if (cumulativeChoiceEntryDisabled.value || !poolDefinition.value.allow_cumulative_choice || !wishOptions.value.some(agent => agent.id === agentId)) return
    cumulativeChoiceAgentIds.value[cumulativeChoicePicker.value] = agentId
    cancelAgentPicker()
    scheduleAutosave(0)
    return
  }
  if (wishPickerIndex.value !== null) {
    if (wishEntryDisabled.value || !wishOptions.value.some(agent => agent.id === agentId) || wishAgentIds.value[1 - wishPickerIndex.value] === agentId) return
    wishAgentIds.value[wishPickerIndex.value] = agentId
    cancelAgentPicker()
    if (wishAgentIds.value[0] && wishAgentIds.value[1]) scheduleAutosave(0)
    return
  }
  if (!activeRow.value) return
  activeRow.value.agent_id = agentId
  choosingAgent.value = false
  resetAgentFilters()
  focusEntry(true)
}
function openWishPicker(index, event) {
  if (screenshotMode.value || wishEntryDisabled.value) return
  wishReturn = event.currentTarget
  wishPickerIndex.value = index; cumulativeChoicePicker.value = null; choosingAgent.value = true
  resetAgentFilters()
  focusEntry(false)
}
function openCumulativeChoicePicker(index, event) {
  if (screenshotMode.value || cumulativeChoiceEntryDisabled.value) return
  wishReturn = event.currentTarget
  wishPickerIndex.value = null; cumulativeChoicePicker.value = index; choosingAgent.value = true
  resetAgentFilters()
  focusEntry(false)
}
function clearCumulativeChoice() {
  if (cumulativeChoiceEntryDisabled.value || cumulativeChoicePicker.value === null) return
  cumulativeChoiceAgentIds.value.splice(cumulativeChoicePicker.value, 1)
  cancelAgentPicker()
  scheduleAutosave(0)
}
function edit(row, event) { if (screenshotMode.value || isDragClick() || props.busy || props.readOnly || props.recordsLoading || activeRow.value) return; rememberEntry(event?.currentTarget, row.event_id); pullsReviewed.value = false; progressReviewed.value = false; viewedRecords.value = false; error.value = ''; entryError.value = ''; activeRow.value = { ...row }; choosingAgent.value = false; wishPickerIndex.value = null; cumulativeChoicePicker.value = null; wishReturn = null; focusEntry(true) }
function isStoredRow(row) { return !!row && rows.value.some(item => item.event_id === row.event_id) }
function limitPullSpan(event) {
  if (!activeRow.value) return
  const raw = event.target.value
  if (raw === '') return
  const number = Number(raw)
  if (!Number.isFinite(number) || (number >= 1 && number <= MAX_EVENT_PULLS)) return
  const limited = number > MAX_EVENT_PULLS ? MAX_EVENT_PULLS : 1
  event.target.value = String(limited)
  activeRow.value.pull_span = String(limited)
}
function cancelEntry() { entryError.value = ''; activeRow.value = null; choosingAgent.value = false; wishPickerIndex.value = null; cumulativeChoicePicker.value = null; wishReturn = null; resetAgentFilters(); restoreEntry() }
function saveRecord({ closeOnSave = false } = {}) {
  if (props.practice && !editingStoredRecord.value) { submit(); return }
  if (confirmRecord() && !props.practice) submit({ closeOnSave })
}
function validateRecord(row) {
  const entry = rowInput(row)
  if (!options.value.some(agent => agent.id === entry.agent_id)) throw new Error('请选择本池 UP 或本游戏4星/5星密探')
  return entry
}
function confirmRecord() {
  if (!activeRow.value || props.busy || props.readOnly || props.recordsLoading) return false
  error.value = ''; entryError.value = ''
  try {
    const entry = validateRecord(activeRow.value)
    const index = rows.value.findIndex(row => row.event_id === entry.event_id)
    const row = { ...activeRow.value, pull_span: entry.pull_span ?? '' }
    if (index < 0) {
      rows.value.push(row)
      if (orderIds.value) orderIds.value = [...orderIds.value, row.event_id]
    } else rows.value.splice(index, 1, row)
    activeRow.value = null
    choosingAgent.value = false
    restoreEntry(index < 0 ? null : row.event_id)
    return true
  } catch (err) { entryError.value = err.message; nextTick(() => { focusInBody(pullSpanInput.value || agentSearchInput.value); scheduleEntryVisibility() }); return false }
}
async function remove(row) {
  const stored = originals.has(row.event_id)
  if (!props.practice && stored) {
    if (confirmPending.value) return
    const session = editorSession, poolId = props.pool?.pool_id
    confirmPending.value = true
    try {
      const confirmed = await dialog.confirm({ title: '删除这条出货？', message: '删除后会从本池记录和已知总抽数中移除，不能恢复。', type: 'danger', confirmText: '删除', cancelText: '保留' })
      if (!confirmed || !props.open || session !== editorSession || poolId !== props.pool?.pool_id || activeRow.value !== row || props.busy || props.readOnly || props.recordsLoading) return
    } finally { confirmPending.value = false }
  }
  const index = displayRows.value.findIndex(item => item.event_id === row.event_id)
  const neighbor = displayRows.value[index + 1] || displayRows.value[index - 1]
  if (orderIds.value) orderIds.value = orderIds.value.filter(id => id !== row.event_id)
  if (activeRow.value?.event_id === row.event_id) {
    activeRow.value = null
    choosingAgent.value = false
    resetAgentFilters()
  }
  if (stored && !deletedIds.value.includes(row.event_id)) deletedIds.value.push(row.event_id)
  rows.value = rows.value.filter(item => item.event_id !== row.event_id)
  restoreEntry(neighbor?.event_id)
  if (!props.practice && stored) submit({ automatic: true })
}
watch(() => props.open, open => {
  editorSession++
  closeAfterSave.value = null
  clearAutosave()
  clearTimeout(progressSavedTimer)
  progressSaved.value = false
  rebasedReceipt.value = null
  focusAfterSave = null
  screenshotMode.value = false
  revealProgressOnTop = false; recordSearchExpanded.value = false
  progressEditing.value = false; headerScrolled.value = false
  entryReturn = null
  sortAnnouncement.value = ''
  if (!open) {
    if (guideVisible.value) dismissGuide()
    guidePicker.value = false
    resetKeyboardAvoidance()
    return
  }
  guideVisible.value = TUTORIALS_ENABLED && props.guided
  pullsReviewed.value = false; progressReviewed.value = false; viewedRecords.value = false
  orderIds.value = null; orderRevision.value = null
  rows.value = []; activeRow.value = null; choosingAgent.value = false; wishPickerIndex.value = null; wishReturn = null; resetAgentFilters(); deletedIds.value = []; originals.clear(); initialized.value = false; error.value = ''; entryError.value = ''; progressError.value = ''; requestId = ''; dailyMode.value = props.practice || guideVisible.value ? '' : 'record'; recordSearch.value = ''
  const progress = props.pool?.progress
  remaining.value = Number.isInteger(progress) && progress >= 0 && progress < 40 ? String(40 - progress) : ''
  initialRemaining.value = remaining.value
  initialWishes.value = [...(props.pool?.wish_agent_ids || [])]
  wishAgentIds.value = initialWishes.value.length ? [...initialWishes.value] : ['', '']
  initialCumulativeChoices.value = [...cumulativeChoices(props.pool)]
  cumulativeChoiceAgentIds.value = [...initialCumulativeChoices.value]
  cumulativeChoicePicker.value = null
  nextTick(scheduleEntryVisibility)
}, { immediate: true })
watch([() => props.records, () => props.recordsRevision, () => props.open, () => props.recordsLoading], () => {
  if (!props.open || props.recordsLoading || props.recordsRevision == null) return
  const unverifiedEntries = new Set(unverifiedSave.value ? props.saveReceipt.entries.map(entry => entry.event_id) : [])
  for (const event of props.records) {
    if (originals.has(event.event_id) || unverifiedEntries.has(event.event_id)) continue
    const row = { event_id: event.event_id, agent_id: event.agent_snapshot.agent_id, pull_span: event.pull_span ?? '', up_status: event.up_status, acquired_date: event.acquired_date, note: event.note, batch_id: event.batch_id }
    originals.set(event.event_id, row)
    if (!rows.value.some(item => item.event_id === row.event_id)) rows.value.push(row)
  }
  initialized.value = true
}, { immediate: true })
watch(() => props.pool?.wish_agent_ids, ids => {
  if (!props.open || wishesChanged.value) return
  initialWishes.value = [...(ids || [])]
  wishAgentIds.value = initialWishes.value.length ? [...initialWishes.value] : ['', '']
}, { deep: true })
watch(() => cumulativeChoices(props.pool), ids => {
  if (!props.open || cumulativeChoiceChanged.value) return
  initialCumulativeChoices.value = [...ids]
  cumulativeChoiceAgentIds.value = [...initialCumulativeChoices.value]
}, { deep: true })
watch([rows, orderIds, activeRow, deletedIds, remaining, wishAgentIds, cumulativeChoiceAgentIds, () => props.requestVersion], () => { requestId = '' }, { deep: true, flush: 'sync' })
onMounted(() => {
  const viewport = window.visualViewport
  viewport?.addEventListener('resize', onViewportChange)
  viewport?.addEventListener('scroll', onViewportChange)
  window.addEventListener('resize', onViewportChange)
  if (TUTORIALS_ENABLED) {
    window.addEventListener('pointerup', releaseGuideHint)
    window.addEventListener('pointercancel', releaseGuideHint)
  }
  if (props.open) scheduleEntryVisibility()
})
onBeforeUnmount(() => {
  editorSession++
  closeAfterSave.value = null
  clearAutosave()
  clearTimeout(progressSavedTimer)
  const viewport = window.visualViewport
  viewport?.removeEventListener('resize', onViewportChange)
  viewport?.removeEventListener('scroll', onViewportChange)
  window.removeEventListener('resize', onViewportChange)
  window.removeEventListener('pointerup', releaseGuideHint)
  window.removeEventListener('pointercancel', releaseGuideHint)
  window.clearTimeout(pointerReleaseTimer)
  resetKeyboardAvoidance()
})
useBodyScrollLock(() => props.open && !!props.pool)
useModalFocus(computed(() => props.open), panel, { preventScroll: true, preventRestoreScroll: true, initialFocus: () => panel.value?.querySelector('.remaining-field input:not(:disabled), .record-view-switch button'), onEscape: () => { if (!cancelDrag()) choosingAgent.value ? cancelAgentPicker() : guideVisible.value || guidePicker.value ? dismissGuide() : close() } })
function prepareSave(record = null) {
  if (cumulativeChoiceChanged.value && cumulativeChoiceAgentIds.value.length) {
    if (!props.canRecord) throw new Error('该卡池暂不能修改累抽自选密探')
    if (!poolDefinition.value.allow_cumulative_choice) {
      let index = 0
      for (const id of initialCumulativeChoices.value) {
        if (index < cumulativeChoiceAgentIds.value.length && cumulativeChoiceAgentIds.value[index] === id) index++
      }
      if (index !== cumulativeChoiceAgentIds.value.length) throw new Error('该卡池未开放累抽自选；关闭后仅允许删除已有选择')
    }
  }
  if (cumulativeChoiceChanged.value && cumulativeChoiceAgentIds.value.length > 3) throw new Error('累抽自选最多3位')
  if (cumulativeChoiceChanged.value && cumulativeChoiceAgentIds.value.some(id => !wishOptions.value.some(agent => agent.id === id))) throw new Error('累抽自选只能选择绝密密探')
  if (wishesChanged.value && (!poolDefinition.value.allow_custom_up || !props.canRecord)) throw new Error('该卡池暂不能修改心愿密探')
  if (wishesChanged.value && (wishAgentIds.value.length !== 2 || new Set(wishAgentIds.value).size !== 2 || wishAgentIds.value.some(id => !wishOptions.value.some(agent => agent.id === id)))) throw new Error('请选择两位不同的绝密心愿密探')
  if (missingRecordIds.value.length) throw new Error('旧记录已在其他设备删除，请先核对并移除失效草稿；其余修改仍保留')
  const draftRows = record ? rows.value.filter(row => row.event_id !== record.event_id).concat({ ...record, pull_span: validateRecord(record).pull_span ?? '' }) : rows.value
  if (orderChanged.value) {
    if (props.hasMore || !recordsReady.value) throw new Error('请读完本池全部记录后保存顺序')
    const expected = props.records.filter(event => !event.deleted_at && !deletedIds.value.includes(event.event_id)).map(event => event.event_id).concat(draftRows.filter(row => !originals.has(row.event_id)).map(row => row.event_id))
    const orderedIds = record && !isStoredRow(record) ? [...orderIds.value, record.event_id] : orderIds.value
    const intended = new Set(orderedIds)
    if (orderRevision.value !== props.recordsRevision || expected.length !== orderedIds.length || expected.some(id => !intended.has(id))) throw new Error('档案已变化，顺序草稿已保留；请恢复保存前顺序，重新调整并核对完整记录后保存')
  }
  try {
    if (!props.practice && remainingInput.value?.validity.badInput) throw new Error(progressLabel.value === '已垫' ? '已垫次数须为 0–39 的整数' : '距保底须为 1–40 的整数')
    if (remaining.value !== '' && progressLabel.value === '已垫' && tailProgress.value == null) throw new Error('已垫次数须为 0–39 的整数')
    if (remaining.value !== '') progressFromRemaining(remaining.value)
  } catch (err) { return { progressProblem: err.message } }
  const entries = draftRows.filter(isChanged).map(row => {
    const input = validateRecord(row)
    if (!originals.has(row.event_id)) {
      if (!props.canRecord) throw new Error('此卡池暂不能新增出货')
      const definition = poolDefinition.value
      input.up_status = selectedAgent(row)?.poolSlot ? 'up' : definition.up_status === 'verified' && definition.up_agent_ids?.length && !definition.unmapped_up_agent_names?.length ? 'non_up' : 'unknown'
    }
    return input
  })
  if (entries.length > 120 || deletedIds.value.length > 120) throw new Error('每次最多维护120条出货，请分次保存')
  return { entries }
}
async function submit({ automatic = false, closeOnSave = false } = {}) {
  clearAutosave()
  if (saveBlocked.value || closeAfterSave.value) return
  if (activeRow.value) {
    if (!props.practice || !confirmRecord()) return
  }
  if (!pendingCount.value) return
  error.value = ''; progressError.value = ''
  try {
    const { entries, progressProblem } = prepareSave()
    if (progressProblem) {
      progressError.value = progressProblem
      await nextTick(); remainingInput.value?.focus({ preventScroll: true })
      return
    }
    preservedProgress.value = props.pool.progress
    if (!requestId) requestId = createRecruitmentId()
    const focused = document.activeElement
    if (!props.practice && focused?.matches('.record-handle, .remaining-input input, .quick-up-button, .wish-edit, .cumulative-choice-tag') && panel.value?.contains(focused)) {
      const session = editorSession
      focusAfterSave = () => { if (editorSession === session) focusInBody(focused) }
    }
    if (closeOnSave) closeAfterSave.value = { session: editorSession, poolId: props.pool.pool_id, requestId }
    emit('save', { requestId, revision: props.recordsRevision, operation: 'pool_records_save', data: { pool_id: props.pool.pool_id, entries, deleted_event_ids: deletedIds.value.slice(), remaining_pulls: remaining.value === '' ? null : Number(remaining.value), ...(wishesChanged.value ? { wish_agent_ids: wishAgentIds.value.slice() } : {}), ...(cumulativeChoiceChanged.value ? { cumulative_choice_agent_ids: cumulativeChoiceAgentIds.value.slice() } : {}), ...(orderChanged.value ? { ordered_event_ids: orderIds.value.slice() } : {}) } })
  } catch (err) {
    if (closeOnSave) closeAfterSave.value = null
    error.value = err.message
    if (!automatic) { await nextTick(); focusInBody(errorSummary.value) }
  }
}
const backdropClose = useBackdropClose(close, { busy: () => props.busy || screenshotMode.value || guideVisible.value || guidePicker.value })
</script>

<style scoped src="./recruitmentRecordColors.css"></style>
<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.mobile-copy, .progress-edit, .compact-progress { display: none; }
.wish-edit { border-color: var(--line); border-radius: 50%; color: var(--ink); background: var(--surface); }
.screenshot-entry { display: inline-flex; align-items: center; justify-content: center; gap: 5px; }
.pool-editor .screenshot-exit { border-color: transparent; background: transparent; color: var(--ink-60); }
.is-screenshot .record-handle:disabled, .is-screenshot .record-detail:disabled, .is-screenshot .agent-record-detail:disabled { opacity: 1; cursor: default; }
.is-screenshot .gacha-record:hover { background: transparent; }
.pool-editor {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
}
.editor-header {
  background: linear-gradient(105deg, var(--cream), var(--surface));
}
.editor-eyebrow { color: var(--theme-accent-text, var(--accent-strong)); }
.pool-confirmation { color: var(--ink-60); }
.close-button { border-radius: 50%; }
.progress-card {
  border-block: 1px solid var(--line);
  background: color-mix(in srgb, var(--paper) 23%, var(--surface));
}
.progress-card h3 { color: var(--ink-60); }
.progress-number small { color: var(--ink-60); }
.progress-rail { background: var(--line); border-radius: 2px; }
.progress-rail > span { background: var(--editor-green); }
.progress-error { color: var(--theme-danger-text, var(--rouge)); }
.remaining-field > label { font: inherit; }
.progress-saved { color: var(--editor-green); font-size: 12px; white-space: nowrap; }
.progress-saved-leave-active { transition: opacity .2s var(--ease); }
.progress-saved-leave-to { opacity: 0; }
.pool-editor:not([data-practice]) .remaining-input input { appearance: textfield; }
.pool-editor:not([data-practice]) .remaining-input input::-webkit-inner-spin-button,
.pool-editor:not([data-practice]) .remaining-input input::-webkit-outer-spin-button { -webkit-appearance: none; }
.entry-section { border: 1px solid var(--line); border-radius: 12px; background: color-mix(in srgb, var(--cream) 35%, var(--surface)); }
.quick-up-button, .add-record {
  border-color: transparent;
  background: transparent;
}
.cumulative-choice-label { color: var(--ink-60); }
.cumulative-choice-tag.is-empty { border-style: dashed; }
.other-agent-placeholder { border: 1px dashed var(--line); border-radius: 8px; }
.quick-up-mark { border-radius: 3px; background: var(--tea); color: var(--on-strong); }
.quick-up-check, .record-saved-check { border-radius: 50%; background: var(--theme-success-control, var(--editor-green)); color: var(--on-surface); }
.record-saved-check { position: absolute; padding: 2px; box-sizing: content-box; pointer-events: none; }
:where(.pool-editor[data-practice]) :is(.quick-up-button, .add-record, .cumulative-choice-tag).is-selected { border-color: var(--editor-green); background: color-mix(in srgb, var(--theme-success-control, var(--editor-green)) 7%, var(--surface)); }
.pool-editor:not([data-practice]) :is(.quick-up-button, .add-record, .cumulative-choice-tag).is-selected { border-color: var(--theme-focus, var(--tea)); background: var(--theme-highlight, var(--cream)); }
.pull-stepper { border: 1px solid var(--line); border-radius: 8px; background: var(--surface); }
.pull-stepper button { border: 0; background: transparent; }
.pull-stepper input { border: 0; border-radius: 0; appearance: textfield; }
.pull-stepper input::-webkit-inner-spin-button { -webkit-appearance: none; }
.pool-editor:not([data-practice]) .pull-stepper:focus-within {
  border-color: var(--theme-focus, var(--tea));
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--theme-focus, var(--tea)) 22%, transparent);
}
.pool-editor:not([data-practice]) .pull-stepper input:focus { outline: none; }
.unknown-pulls { color: var(--ink-60); }
.unknown-pulls[aria-pressed="true"] { border-color: var(--tea); background: var(--cream); color: var(--theme-strong-text, var(--tea)); }
.pool-editor .pull-count-heading .set-unknown {
  position: relative;
  min-width: 0;
  min-height: 0;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--ink-60);
  font-size: 12px;
  line-height: 18px;
  text-decoration: underline;
  text-underline-offset: 3px;
  white-space: nowrap;
}
.set-unknown::after { content: ''; position: absolute; inset: -16px 0 -6px; }
.composer-note, .unknown-progress-note { color: var(--ink-60); }
.entry-cancel, .entry-delete { background: transparent; }
.entry-delete { border-color: transparent; color: var(--theme-danger-text, var(--rouge)); }
.records-heading h3 span { color: var(--ink-60); }
.record-search svg { color: var(--ink-60); }
.record-view-switch { border: 1px solid var(--line); border-radius: 8px; background: var(--cream); }
.record-view-switch button { border-color: transparent; border-radius: 5px; background: transparent; color: var(--ink-60); }
.record-view-switch button.is-selected { color: var(--theme-strong-text, var(--tea)); background: var(--surface); border-color: var(--line); }
.progress-label-switch { border-color: var(--ink-35); }
.progress-label-switch button { color: var(--theme-strong-text, var(--tea)); }
.progress-label-switch button.is-selected { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.progress-label-switch button.is-selected:not(:disabled):hover { border-color: var(--tea); background: color-mix(in srgb, var(--tea) 90%, var(--surface)); }
.sort-help { color: var(--ink-60); }
.sort-help button { background: transparent; }
.record-feed { border-top: 1px solid var(--line); }
.gacha-record { border-bottom: 1px solid var(--line); }
.record-handle { position: relative; border: 0; background: transparent; cursor: grab; user-select: none; }
.record-handle[data-sort-disabled="true"] { cursor: default; }
.record-handle :deep(img) { pointer-events: none; }
.drag-grip { color: var(--ink-60); }
.record-detail { border: 0; border-radius: 7px; background: transparent; }
.record-detail:not(:disabled):hover { background: transparent; }
.pull-result small { color: color-mix(in srgb, var(--on-surface) 88%, transparent); }
.pending-mark { border-radius: 999px; }
.pool-editor[data-practice] :is(.pending-mark, .agent-record-flag.is-pending) { background: var(--yellow); color: var(--theme-strong-text, var(--tea)); }
.pool-editor:not([data-practice]) :is(.pending-mark, .agent-record-flag.is-pending) { border: 1px solid currentColor; background: transparent; color: var(--theme-danger-text, var(--rouge)); }
.pool-editor.is-autosaving :is(.pending-mark, .agent-record-flag.is-pending) { border-color: transparent; color: var(--ink-60); }
.gacha-record.is-sortable, .gacha-record.is-sortable .record-detail { cursor: grab; user-select: none; }
@media (hover: hover) and (pointer: fine) {
  .gacha-record:hover { background: var(--cream); }
}
.gacha-record.is-editing, .agent-record-card.is-editing { background: var(--theme-highlight, var(--cream)); box-shadow: inset 3px 0 var(--theme-focus, var(--tea)); }
.is-editing > button:disabled { opacity: 1; }
.agent-record-grid { border-top: 1px solid var(--line); }
.agent-non-up { background: var(--surface); }
.agent-record-detail { border-color: transparent; background: transparent; }
.agent-record-flag { color: var(--ink-60); }
.agent-record-flag.is-pending { border-radius: 3px; }
.records-empty { border-block: 1px dashed var(--line); }
.records-empty p { color: var(--ink-60); }
.bar-legend { color: var(--ink-60); }
footer { border-top: 1px solid var(--line); background: var(--cream); }
.footer-state { color: var(--ink-60); }
.footer-state strong { color: var(--theme-strong-text, var(--tea)); }
button { border: 1px solid var(--line); border-radius: 8px; color: var(--ink); background: var(--surface); cursor: pointer; }
button:not(:disabled):hover { border-color: var(--ink-35); background: var(--cream); }
.primary { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.primary:not(:disabled):hover { border-color: var(--tea); background: color-mix(in srgb, var(--tea) 90%, var(--surface)); }
input { border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); }
input[aria-invalid="true"] { border-color: var(--rouge); }
button:disabled, input:disabled { cursor: not-allowed; opacity: .55; }
.is-autosaving :is(button, input):disabled:not(.primary, .entry-placeholder *) { opacity: 1; cursor: progress; }
.is-autosaving .composer-actions > .primary:disabled { padding-inline: 0; font-size: 12px; cursor: progress; }
button:focus-visible, input:focus-visible, summary:focus-visible, [tabindex]:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.form-error { color: var(--theme-danger-text, var(--rouge)); }
.pool-editor .save-retry { border-color: transparent; background: transparent; color: inherit; font-size: inherit; text-decoration: underline; }
.state-note, .change-note, .save-result { border: 1px solid var(--line); border-radius: 8px; background: var(--cream); }
.save-result p, .daily-entry p { color: var(--ink-60); }
.is-saved { background: color-mix(in srgb, var(--yellow) 16%, var(--surface)); }
.daily-choices button[aria-pressed="true"] { background: var(--tea); color: var(--on-strong); }
:deep([data-guide-active]) { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
.sr-only, .sort-announcement { border: 0; }
/* 避免 disabled 按钮吞掉松手事件，让容器接收拖动结束。 */
.pool-editor.is-dragging button, .pool-editor.is-dragging input { pointer-events: none; }
.record-drag-chosen { background: var(--cream); }
.record-drag-gap { outline: 2px dashed var(--theme-focus, var(--accent)); outline-offset: -2px; background: var(--cream); }
.record-drag-gap > * { opacity: .22; }
.record-drag-floating { pointer-events: none; border-radius: 8px; background: var(--surface); box-shadow: 0 8px 24px color-mix(in srgb, var(--ink) 22%, transparent); opacity: .95 !important; }

.agent-picker {
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  box-shadow: 0 8px 20px color-mix(in srgb, var(--ink) 12%, transparent);
}
.agent-picker:focus:not(:focus-visible) { outline: none; }

.agent-filter-head {
  color: var(--ink-60);
}

.agent-filter-head b {
  color: var(--theme-accent-text, var(--accent-strong));
}

.agent-filter-reset {
  border-radius: 7px;
  color: var(--ink-60);
}

.agent-picker-cancel {
  border-color: color-mix(in srgb, var(--tea) 24%, var(--line));
}

.agent-filter-label {
  color: var(--theme-strong-text, var(--tea));
}

.agent-filter-options {
  border-radius: 9px;
  background: color-mix(in srgb, var(--tea) 7%, transparent);
}

.agent-filter-options button {
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
}

.agent-filter-options button.on {
  background: var(--surface);
  color: var(--theme-accent-text, var(--accent-strong));
  box-shadow: 0 1px 4px color-mix(in srgb, var(--tea) 18%, transparent);
}

.agent-picker-empty {
  color: var(--ink-60);
}


@media (min-width: 431px) {
  .pool-editor { border-radius: 18px; }
}
@media (prefers-reduced-motion: reduce) {
  .pool-editor *, .pool-editor *::before, .pool-editor *::after { transition: none; animation: none; }
}
</style>
<style scoped src="./recruitmentPoolEditorDesktop.css"></style>
<style scoped src="./recruitmentPoolEditorMobile.css"></style>
