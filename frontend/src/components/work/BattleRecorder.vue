<template>
  <section ref="recorder" class="battle-recorder" aria-label="战斗操作记录">
    <div v-if="mobile" class="battle-action-legend">
      <span class="battle-legend-symbols"><span class="battle-legend-prefix">操作符号：</span><b>数字=出手顺序</b><b v-for="item in legendActions" :key="item.type">{{ item.symbol }} {{ item.label }}</b><b>{{ BATTLE_INTERACTION.symbol }} {{ BATTLE_INTERACTION.label }}</b></span>
      <span class="battle-legend-targets">
        · 未标注={{ targetName(usage.main) }}<template v-if="legendTargets.length"> · </template>
        <span v-for="index in legendTargets" :key="index"><i :class="{ 'is-plain': targetPlain(index) }" :style="targetPlain(index) ? null : { background: TARGET_COLORS[index] }" aria-hidden="true"></i>{{ targetName(index) }}</span>
      </span>
    </div>
    <Teleport v-if="!mobile" defer :to="tabTools" :disabled="!tabTools">
      <span class="battle-tab-target-label">目标</span>
      <div class="battle-tab-targets">
        <span v-for="index in legendTargets" :key="index" class="battle-target-badge" :class="{ 'is-plain': targetPlain(index) }" :style="targetBadgeStyle(index)" :title="targetName(index)">
          <span>{{ targetName(index) }}</span><small v-if="targetPlain(index)">默认</small>
        </span>
      </div>
      <div ref="desktopEnemy" class="battle-enemy-settings-anchor">
        <button ref="desktopEnemyButton" type="button" class="battle-target-rename" :aria-expanded="renaming" :aria-controls="renaming ? 'battle-target-fields' : undefined" @click="renaming ? closeEnemySettings() : openEnemySettings()">
          <Pencil :size="13" aria-hidden="true" />敌方设置
        </button>
      </div>
    </Teleport>
    <p v-if="operators.length > BATTLE_STARTER_SLOTS" class="battle-hint battle-starter-hint">只记录前 5 位；替补出手请在配队表与首发互换位置</p>
    <Teleport v-if="renaming && (!mobile || expanded)" defer :to="mobile ? '#battle-mobile-panel-body' : desktopEnemy">
    <div id="battle-target-fields" class="battle-target-fields" role="group" aria-label="敌方设置">
      <h3 ref="enemyHeading" tabindex="-1">敌方设置</h3>
      <p class="battle-hint">{{ mobile ? '关掉不在场的位置，也可以改名' : '名称显示在操作图的目标色块上；表中没标目标的动作算主位。' }}</p>
      <div v-for="(_, index) in targets" :key="index" class="battle-target-field">
        <label>
          <template v-if="mobile">{{ TARGET_POSITIONS[index] }}</template>
          <span v-else class="battle-target-badge" :class="{ 'is-plain': targetPlain(index) }" :style="targetBadgeStyle(index)">{{ TARGET_POSITIONS[index] }}</span>
          <input v-model="targets[index]" maxlength="20" :disabled="absentTargets.includes(index)" :aria-label="`敌方${index + 1}名称（${TARGET_POSITIONS[index]}）`">
        </label>
        <label v-if="index !== BATTLE_MAIN_TARGET" class="battle-target-presence">
          <input type="checkbox" :checked="!absentTargets.includes(index)" :disabled="!absentTargets.includes(index) && targetCounts[index] > 0" :aria-label="`${TARGET_POSITIONS[index]}在场`" @change="setTargetPresent(index, $event.target.checked)">
          <template v-if="mobile">在场</template>
          <span v-if="!absentTargets.includes(index) && targetCounts[index] > 0">已有 {{ targetCounts[index] }} 步</span>
          <template v-else-if="!mobile">在场</template>
        </label>
        <span v-else-if="!mobile" class="battle-target-default">默认目标</span>
      </div>
      <button type="button" :class="mobile ? 'battle-note-done' : 'battle-primary'" @click="closeEnemySettings">完成</button>
    </div>
    </Teleport>
    <div ref="workspace" class="battle-record-workspace">
      <div class="battle-record-table">
        <div ref="scroller" class="battle-table-scroll" role="region" :aria-label="overflowing ? '回合操作表，左右滑动查看' : '回合操作表'" tabindex="0">
          <table class="battle-matrix battle-action-matrix" :class="{ 'has-merged-slot': displayColumns.some(column => column.merged) }">
            <caption class="sr-only">回合行动表，数字为{{ hasSplit ? '各行' : '全队' }}出手顺序，背景色与文字为目标</caption>
            <colgroup v-if="!mobile" :style="{ '--battle-slot-count': displayColumns.length, '--battle-filled-count': filledColumnCount }">
              <col class="battle-leading-column">
              <col v-for="column in displayColumns" :key="column.slots[0]" class="battle-slot-column" :class="{ 'is-filled-slot': column.name }">
            </colgroup>
            <thead ref="tableHead"><tr><th scope="col">回合</th>
              <th v-for="column in displayColumns" :key="column.slots[0]" scope="col" :class="{ 'is-active-column': mobile ? expanded && activeSlot === column.slots[0] : editingColumn === column.slots[0], 'is-empty-slot': !column.name, 'is-merged-slot': column.merged }">
                <span class="battle-slot-number">{{ column.position }}号位</span>
                <div v-if="column.merged" class="battle-record-identity battle-pair-identity">
                  <span class="battle-pair-portraits">
                    <button v-for="(member, index) in column.operators" :key="column.slots[index]" type="button" :aria-label="`更换${column.slots[index] + 1}号位密探（当前：${member.name}）`" aria-haspopup="dialog" @click="emit('pick-member', column.slots[index], $event.currentTarget)">
                      <img v-if="portraits[column.slots[index]]" :src="portraits[column.slots[index]]" alt="">
                      <span v-else aria-hidden="true">{{ member.name.slice(-1) }}</span>
                    </button>
                  </span>
                  <strong>{{ column.name }}</strong>
                </div>
                <button v-else type="button" class="battle-record-identity" :aria-label="column.name ? `更换${column.position}号位密探（当前：${column.name}）` : `选择${column.position}号位密探`" aria-haspopup="dialog" @click="emit('pick-member', column.slots[0], $event.currentTarget)">
                  <img v-if="portraits[column.slots[0]]" :src="portraits[column.slots[0]]" alt="">
                  <Plus v-if="!mobile && !column.name" :size="18" class="battle-slot-plus" aria-hidden="true" />
                  <strong>{{ column.name || (isTablet ? '选择' : '选择密探') }}</strong>
                </button>
              </th>
            </tr>
            </thead>
            <tbody v-for="({ start, end }, groupIndex) in groups" :key="groupIndex">
              <template v-for="(row, lineIndex) in rows.slice(start, end)" :key="lineIndex">
                <tr :data-battle-row="row.index" :class="{
                  'battle-row-current': (!mobile || expanded) && current === row.index,
                  'battle-row-source': !mobile && copyOpen && row.round >= copy.from && row.round <= copy.to,
                  'is-alt': row.round % 2 === 0,
                  'is-split': row.lineCount > 1,
                }">
                  <!-- 回合号跨本组的动作行和备注带。 -->
                  <th v-if="row.line === 1" class="battle-round-number" :scope="row.lineCount > 1 || (!mobile && (row.label || row.remark)) ? 'rowgroup' : 'row'" :rowspan="row.lineCount > 1 || (!mobile && (row.label || row.remark)) ? groupRowSpan(start, end) : undefined">
                    <button type="button" :aria-label="`编辑${rowName(row)}`" :aria-expanded="panelOpen && current === row.index" @click="selectCell(row.index, slot, $event)">{{ row.round }}</button>
                  </th>
                  <td v-for="(column, index) in displayColumns" :key="column.slots[0]" :class="{
                    'is-target-cell': mobile && expanded && current === row.index && activeSlot === column.slots[0],
                    'is-empty-slot': !column.name && !isEmptyRowEntry(row, index),
                  }">
                    <component :is="mobile || !row.entries[index].length ? 'button' : 'div'" class="battle-cell-button battle-action-cell"
                      v-bind="mobile || !row.entries[index].length ? {
                        type: 'button', disabled: !column.name && !isEmptyRowEntry(row, index),
                        'aria-label': isEmptyRowEntry(row, index) ? `编辑${rowName(row)}` : `编辑${rowName(row)}${column.position}号位${column.merged ? column.name : ''}动作`,
                        'aria-expanded': panelOpen && current === row.index, 'aria-controls': 'battle-action-detail',
                      } : null" @click="selectCell(row.index, column.slots[0], $event)">
                      <span v-if="!row.entries[index].length" :class="column.name || isEmptyRowEntry(row, index) ? 'battle-cell-empty' : 'battle-empty-value'">{{ column.name || isEmptyRowEntry(row, index) ? '+' : '—' }}</span>
                      <template v-for="action in row.entries[index]" :key="action.order">
                        <component :is="mobile ? 'span' : 'button'" class="battle-action-mark" :data-order="action.order"
                          :class="{ 'is-box': action.box, 'is-plain': !action.box && targetPlain(action.target), 'is-picked': !mobile && current === row.index && editing === action.order - 1 }"
                          :style="action.box || targetPlain(action.target) ? null : { background: TARGET_COLORS[action.target], '--mark-color': TARGET_COLORS[action.target] }"
                          v-bind="mobile ? null : {
                            type: 'button', 'aria-label': `${rowName(row)}第${action.order}步：${stepText(rounds[row.index].actions[action.order - 1])}，点按修改`,
                            'aria-pressed': current === row.index && editing === action.order - 1,
                            onClick: event => selectMark(row.index, column.slots[0], action.order - 1, event),
                          }"><b>{{ action.order }}{{ action.symbol }}</b><span v-if="!action.box && !targetPlain(action.target)" class="sr-only">打{{ targetName(action.target) }}</span></component>
                      </template>
                    </component>
                  </td>
                </tr>
                <tr v-if="row.label || row.remark" class="battle-remark-row" :class="{ 'battle-row-current': (!mobile || expanded) && current === row.index, 'is-alt': row.round % 2 === 0 }">
                  <td :colspan="displayColumns.length + (mobile && row.lineCount === 1 ? 1 : 0)">
                    <button type="button" class="battle-remark-band" :class="{ 'has-label': row.label }" :aria-label="`${rowName(row)}${row.label ? `：${row.label}${row.remark ? '；备注：' : ''}` : '备注：'}${row.remark}，点按编辑`" @click="selectCell(row.index, slot, $event, !mobile || row.lineCount > 1)">
                      <strong v-if="row.label" class="battle-line-label">{{ row.label }}</strong>{{ mobile && row.label && row.remark ? '｜' : '' }}{{ row.remark }}
                    </button>
                  </td>
                </tr>
              </template>
            </tbody>
          </table>
        </div>
        <p v-if="overflowing" class="battle-scroll-hint">左右滑动查看五位密探；点击单元格开始记录。</p>
        <div class="battle-round-toolbar">
          <button type="button" :disabled="atCapacity" :title="limitReason" @click="addRound"><Plus :size="16" aria-hidden="true" />新增回合</button>
          <div v-if="!mobile" class="battle-round-symbols">
            <span>符号</span> <span><b>数字</b> 出手顺序</span>
            <span v-for="item in legendActions" :key="item.type"> · <b>{{ item.symbol }}</b> {{ item.label }}</span>
            <span> · <b>{{ BATTLE_INTERACTION.symbol }}</b> {{ BATTLE_INTERACTION.label }}</span>
          </div>
          <span v-if="hasSplit || rounds.length >= LIMIT_HINT">{{ limitReason || capacityText(groups.length, rounds.length) }}</span>
        </div>
      </div>
      <!-- 面板不锁页面滚动，仍可点表格其它回合直接切换。 -->
      <div v-if="panelOpen" ref="panel" class="battle-record-panel" :class="{ 'battle-mobile-panel': mobile }" :role="mobile ? undefined : 'region'" :aria-label="mobile ? undefined : '录入面板'">
        <div :id="mobile ? 'battle-mobile-panel-body' : undefined" class="battle-record-panel-body">
          <section id="battle-action-detail" :key="current" :ref="setSection" class="battle-inline-editor" :aria-label="`编辑${rowName(currentRow)}`">
            <header class="battle-inline-heading">
              <h3 :ref="setHeading" tabindex="-1">{{ rowName(currentRow, true) }}</h3>
            </header>

            <Teleport defer to="#battle-desktop-sequence" :disabled="mobile">
            <div v-show="!panelForm" class="battle-sequence">
              <div class="battle-sequence-head">
                <span v-if="!mobile || round.actions.length !== 1" :class="{ 'has-drag-hint': round.actions.length >= 2 }">
                  出手顺序<small v-if="!mobile || round.actions.length >= 2">{{ round.actions.length }} 步</small>
                  <small v-if="round.actions.length >= 2">{{ mobile ? '长按拖动' : '可拖动排序' }}</small>
                </span>
                <div class="battle-round-tools" role="group" aria-label="回合操作">
                  <button type="button" data-round-tool="undo" aria-label="撤回最后一步" title="撤回最后一步" :disabled="!round.actions.length" @click="undoLast"><Undo2 :size="mobile ? 18 : 15" aria-hidden="true" /><template v-if="!mobile">撤回</template></button>
                  <button type="button" data-round-tool="interaction" :aria-label="`${BATTLE_INTERACTION.label}（${BATTLE_INTERACTION.symbol}）`" :aria-pressed="editingAction ? isBattleInteraction(editingAction) : undefined" :disabled="!editingAction && round.actions.length >= 50" @click="recordInteraction"><template v-if="mobile">{{ BATTLE_INTERACTION.symbol }}</template><template v-else><b aria-hidden="true">{{ BATTLE_INTERACTION.symbol }}</b>{{ BATTLE_INTERACTION.label }}</template></button>
                  <button v-if="mobile" :ref="setNoteButton" type="button" :aria-label="currentRow.lineCount > 1 ? '编辑行标题与备注' : round.remark ? '编辑备注（已有备注）' : '编辑备注'" :title="currentRow.lineCount > 1 ? '编辑行标题与备注' : '编辑备注'" @click="openNote()"><NotebookPen :size="18" aria-hidden="true" /><i v-if="currentRow.label || currentRow.remark" aria-hidden="true"></i></button>
                </div>
              </div>
              <ol v-if="round.actions.length" class="battle-sequence-chips" :class="{ 'is-reordering': draggedStep !== null }" :aria-label="currentRow.lineCount > 1 ? '本行出手顺序' : '本回合出手顺序'"
                @pointerdown="startStepDrag" @pointermove="moveStepDrag" @pointerup="endStepDrag" @pointercancel="cancelStepPointer" @lostpointercapture="cancelStepPointer" @pointerleave="leaveStepList"
                @touchmove="onStepTouchMove" @contextmenu="onStepContextMenu" @click.capture="suppressStepClick">
                <li v-for="(action, index) in round.actions" :key="index" :class="{
                  'is-lifted': index === draggedStep,
                  'is-insert-before': index === stepDestination && index < draggedStep,
                  'is-insert-after': index === stepDestination && index > draggedStep,
                }">
                  <button type="button" :class="{ 'is-targeted': !isBattleInteraction(action) && !targetPlain(action.target) }" :style="!isBattleInteraction(action) && !targetPlain(action.target) ? { background: TARGET_COLORS[action.target], '--mark-color': TARGET_COLORS[action.target] } : null" :aria-pressed="editing === index" :aria-label="`第${index + 1}步：${stepText(action)}，点按修改`" @click="toggleEdit(index)">
                    <b>{{ index + 1 }}</b><template v-if="isBattleInteraction(action)"><span>{{ BATTLE_INTERACTION.label }}</span><strong>{{ BATTLE_INTERACTION.symbol }}</strong></template>
                    <template v-else><span>{{ actorName(action.slot) }}</span><strong>{{ actionSymbol(action.type) }}</strong></template>
                  </button>
                </li>
              </ol>
              <p v-else-if="!mobile" class="battle-hint">先选目标，再点上面的动作键</p>
              <span class="sr-only" role="status">{{ stepMoveNotice }}</span>
              <div v-if="editingAction" class="battle-step-tools" role="group" :aria-label="`修改第${editing + 1}步：${mobile ? '下方选择' : '选择目标或动作'}会直接改这一步`">
                <span>修改第 {{ editing + 1 }} 步</span>
                <button type="button" :disabled="editing === 0" :aria-label="`第${editing + 1}步提前`" :title="`第${editing + 1}步提前`" @click="moveEditing(-1)"><ArrowLeft :size="15" aria-hidden="true" /></button>
                <button type="button" :disabled="editing === round.actions.length - 1" :aria-label="`第${editing + 1}步延后`" :title="`第${editing + 1}步延后`" @click="moveEditing(1)"><ArrowRight :size="15" aria-hidden="true" /></button>
                <button type="button" class="battle-step-delete" :aria-label="`删除第${editing + 1}步`" :title="`删除第${editing + 1}步`" @click="removeAction(editing)"><Trash2 :size="15" aria-hidden="true" />删除</button>
                <button type="button" class="battle-step-done" @click="editing = null">完成</button>
              </div>
              <p v-if="removedHere" class="battle-hint battle-undo-note" role="status">已删除第 {{ removed.index + 1 }} 步。<button type="button" class="battle-link-button" @click="restoreRemoved">撤销删除</button></p>
            </div>
            </Teleport>

            <div v-show="!panelForm" class="battle-composer">
              <div class="battle-composer-row battle-composer-ring">
                <div class="battle-enemy-controls">
                  <span class="battle-composer-label">目标</span>
                  <strong v-if="!mobile" :title="targetName(activeTarget ?? target)">{{ targetName(activeTarget ?? target) }}</strong>
                  <label v-if="!mobile" class="battle-keep-target"><input v-model="keepTarget" type="checkbox">保持目标</label>
                  <button v-if="!mobile" ref="collapseButton" type="button" class="battle-collapse" @click="close">收起<ChevronDown :size="15" aria-hidden="true" /></button>
                  <button v-if="mobile" :ref="setEnemyButton" type="button" class="battle-enemy-settings" :aria-expanded="renaming" aria-controls="battle-target-fields" @click="openEnemySettings">敌方设置</button>
                </div>
                <BattleTargetRing :names="targets.map((_, i) => targetName(i))" :present="presentTargets" :active="activeTarget ?? target" :plain-index="usage.main" :disabled="activeSlot === BOX" @select="pickTarget" />
              </div>
              <div class="battle-composer-row battle-composer-grid" :style="{ '--battle-slot-count': displayColumns.length }" role="group" :aria-label="editingAction ? `修改第${editing + 1}步动作` : '记录动作'">
                <span class="battle-composer-label" aria-hidden="true"></span>
                <span v-for="column in displayColumns" :key="column.slots[0]" class="battle-grid-heading" :class="{ 'is-active': !mobile && editingColumn === column.slots[0] }">
                  <span v-if="column.merged" class="battle-pair-portraits" aria-hidden="true">
                    <span v-for="(member, index) in column.operators" :key="column.slots[index]">
                      <img v-if="portraits[column.slots[index]]" :src="portraits[column.slots[index]]" alt="">
                      <span v-else>{{ member.name.slice(-1) }}</span>
                    </span>
                  </span>
                  <img v-else-if="portraits[column.slots[0]]" :src="portraits[column.slots[0]]" alt="">
                  <span>{{ column.name || `${column.position}号位` }}</span>
                </span>
                <template v-for="item in matrixActions" :key="item.type">
                  <span class="battle-composer-label">{{ item.label.slice(0, 2) }}</span>
                  <template v-for="column in displayColumns" :key="column.slots[0]">
                    <button v-if="item.type !== 'sp' || columnHasSpecial(column)" v-bind="actionButtonAttrs(column, item)" type="button" @click="recordCell(column, item.type)"><b aria-hidden="true">{{ item.symbol }}</b></button>
                    <span v-else aria-hidden="true"></span>
                  </template>
                </template>
              </div>
              <p v-if="!editingAction && !hasStarters" class="battle-hint">请先在配队表选择密探，再记录动作。</p>
              <p v-else-if="!editingAction && round.actions.length >= 50" class="battle-hint">{{ currentRow.lineCount > 1 ? '本行' : '本回合' }}已达 50 个动作上限。</p>
            </div>

            <div v-show="!mobile" id="battle-desktop-sequence"></div>
            <div v-show="!mobile || noteMode" class="battle-round-note" @focusin="keepNoteInputVisible">
              <label v-if="currentRow.lineCount > 1" class="battle-line-field">{{ mobile ? '行标题' : `第 ${currentRow.line} 行标题` }}<input v-model="round.label" data-round-tool="label" :maxlength="BATTLE_ROUND_LABEL_MAX_LENGTH" placeholder="选填，如 回溯前、情况A"></label>
              <label>{{ mobile ? `${rowName(currentRow, true)}备注` : currentRow.lineCount > 1 ? '本行备注' : '备注' }}<textarea v-model="round.remark" data-round-tool="remark" :aria-label="`${rowName(currentRow)}备注`" :rows="mobile ? 2 : 3" maxlength="2000" placeholder="控血、重开条件，或需要特别注意的操作"></textarea></label>
            </div>
            <button v-if="mobile && noteMode" type="button" class="battle-note-done" @click="finishNote">完成</button>
          </section>
        </div>
        <div v-if="!mobile" class="battle-round-manage" role="group" :aria-label="`${rowName(currentRow)}操作`">
          <button type="button" aria-haspopup="dialog" :aria-expanded="copyOpen" :aria-controls="copyOpen ? 'battle-copy-form' : undefined" :disabled="atCapacity" :title="limitReason" @click="copyOpen ? closeCopy() : openCopy($event)"><Copy :size="14" aria-hidden="true" />复制回合…</button>
          <button type="button" :disabled="atCapacity" :title="limitReason" @click="addRoundLine"><Plus :size="14" aria-hidden="true" />本回合加一行</button>
          <button type="button" class="battle-round-delete" :disabled="rounds.length === 1" @click="removeRound"><Trash2 :size="14" aria-hidden="true" />{{ deleteLabel }}</button>
          <p v-if="atCapacity" class="battle-hint" role="status">{{ limitReason }}</p>
        </div>
        <div v-show="!panelForm" class="battle-round-dock" role="group" aria-label="回合切换">
          <button type="button" :aria-label="prevLabel" :title="prevLabel" :disabled="current === 0" @click="dockNav(-1)"><ChevronLeft :size="mobile ? 16 : 15" aria-hidden="true" /><span v-if="!mobile">{{ prevLabel }}</span></button>
          <button v-if="mobile" ref="roundMenuButton" type="button" class="battle-round-dock-title" aria-haspopup="menu" :aria-expanded="roundMenuOpen" :aria-label="`更多：${rowName(currentRow)}操作，${dockDetail}`" @click="roundMenuOpen = !roundMenuOpen">
            <b aria-live="polite">第 {{ currentRow.round }} 回合</b><small>{{ dockDetail }}</small><span class="battle-round-more">更多</span>
          </button>
          <div v-else class="battle-round-dock-title" aria-live="polite">
            <b>{{ rowName(currentRow, true) }}</b><small>{{ round.actions.length }} 步</small>
          </div>
          <button type="button" :class="{ 'battle-round-dock-add': atLast }" :aria-label="atLast ? '新回合' : nextLabel" :title="atLast ? limitReason || '新回合' : nextLabel" :disabled="atLast && atCapacity" @click="dockNav(1)"><span v-if="!mobile">{{ atLast ? '新回合' : nextLabel }}</span><component :is="atLast ? Plus : ChevronRight" :size="mobile ? 16 : 15" aria-hidden="true" /><span v-if="mobile && atLast">新回合</span></button>
          <button v-if="mobile" type="button" class="battle-round-dock-close" aria-label="返回表格" @click="close"><ChevronDown :size="18" aria-hidden="true" /><span>返回<span class="battle-round-dock-close-detail">表格</span></span></button>
          <button v-if="mobile" type="button" class="battle-primary battle-round-export" aria-label="生成操作图" :disabled="exportDisabled" @click="emit('export', $event.currentTarget)"><Download :size="16" aria-hidden="true" />生成图</button>
          <div v-if="mobile && roundMenuOpen" ref="roundMenu" class="battle-round-menu" role="menu" :aria-label="`${rowName(currentRow)}操作`">
            <button type="button" role="menuitem" aria-haspopup="dialog" :disabled="atCapacity" @click="openCopy">复制回合…</button>
            <button type="button" role="menuitem" :disabled="atCapacity" @click="addRoundLine">本回合加一行</button>
            <button type="button" role="menuitem" class="battle-round-delete" :disabled="rounds.length === 1" @click="removeRound">{{ deleteLabel }}</button>
            <p v-if="atCapacity" class="battle-hint" role="status">{{ limitReason }}</p>
          </div>
        </div>
      </div>
      <button v-else-if="!mobile" ref="resumeButton" type="button" class="battle-record-resume" @click="resumeRecording">{{ rowName(currentRow, true) }} · 继续录入<ChevronUp :size="15" aria-hidden="true" /></button>
    </div>
    <Teleport v-if="copyOpen" :to="mobile ? '#battle-mobile-panel-body' : recorder">
      <form id="battle-copy-form" ref="copyForm" class="battle-copy-form" :class="{ 'battle-copy-popover': !mobile }" role="dialog" aria-labelledby="battle-copy-title" :style="mobile ? null : copyPosition" @submit.prevent="copyRounds">
        <h3 id="battle-copy-title" ref="copyHeading" tabindex="-1">复制回合</h3>
        <div class="battle-copy-field">
          <span>复制</span>
          <div class="battle-copy-range">
            第 <select :value="copy.from" aria-label="起始回合" @change="alignCopyRange('from', $event)"><option v-for="n in groups.length" :key="n" :value="n">{{ n }}</option></select>
            至 <select :value="copy.to" aria-label="结束回合" @change="alignCopyRange('to', $event)"><option v-for="n in groups.length" :key="n" :value="n">{{ n }}</option></select> 回合
          </div>
        </div>
        <div class="battle-copy-field">
          <span>重复</span>
          <div class="battle-copy-repeat">
            <div class="battle-copy-stepper">
              <button type="button" class="touch-target" aria-label="减少一次" :disabled="copy.times <= 1" @click="copy.times--">−</button>
              <output>{{ copy.times }}</output>
              <button type="button" class="touch-target" aria-label="增加一次" :disabled="copy.times >= copyMaxTimes" @click="copy.times++">+</button>
            </div>
            <small>次{{ copySpan > 1 ? `（每遍 ${copySpan} 回合）` : '' }}</small>
          </div>
        </div>
        <div v-if="!atLastRound" class="battle-copy-field">
          <span>放到</span>
          <div class="battle-copy-placement" role="group" aria-label="放到">
            <button type="button" class="touch-target" :aria-pressed="!copy.atEnd" @click="copy.atEnd = false">第 {{ currentRow.round }} 回合后</button>
            <button type="button" class="touch-target" :aria-pressed="copy.atEnd" @click="copy.atEnd = true">末尾</button>
          </div>
        </div>
        <label class="battle-copy-check"><input v-model="copy.remarks" type="checkbox">同时复制备注</label>
        <p class="battle-copy-summary" :class="{ 'is-error': copyError }" role="status">
          <template v-if="copyError">{{ copyError }}</template>
          <template v-else>将在{{ copy.atEnd ? '末尾' : `第 ${currentRow.round} 回合后` }}新增 <b>{{ roundRange(copyAfter, copyCount) }}</b><template v-if="copyRowCount > copyCount">（{{ copyRowCount }} 行）</template>，共 {{ capacityText(groups.length + copyCount, rounds.length + copyRowCount) }}</template>
        </p>
        <div class="battle-copy-actions">
          <button type="button" class="touch-target" @click="closeCopy">取消</button>
          <button ref="copyConfirm" type="submit" class="battle-primary touch-target" :disabled="!!copyError">{{ copyCount > 1 ? `复制 ${copyCount} 回合` : '复制' }}</button>
        </div>
      </form>
    </Teleport>
    <Teleport v-if="canUndoCopy && mobile && expanded && !panelForm" to="#battle-mobile-panel-body">
      <p class="battle-hint battle-undo-note battle-copy-note" role="status">{{ copyNotice }}。<button type="button" class="battle-link-button" @click="undoCopy">撤销</button></p>
    </Teleport>
    <div v-if="canUndoCopy && !(mobile && expanded) && !modalFocusState.active" class="battle-undo-anchor">
      <div class="battle-undo-toast" role="status"><span>{{ copyNotice }}</span><button type="button" @click="undoCopy">撤销</button></div>
    </div>
  </section>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ArrowLeft, ArrowRight, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Copy, Download, NotebookPen, Pencil, Plus, Trash2, Undo2 } from '@lucide/vue'
import BattleTargetRing from './BattleTargetRing.vue'
import { BATTLE_ACTIONS, BATTLE_INTERACTION, BATTLE_MAIN_TARGET, BATTLE_MAX_ROUND_ROWS, BATTLE_ROUND_LABEL_MAX_LENGTH, BATTLE_STARTER_SLOTS, TARGET_COLORS, battleColumnEntries, battleDisplayColumns, battleOperatorHasSpecial, battleOperatorId, battleRoundGroups, battleRoundRows, battleTargetUsage, isBattleInteraction } from '../../utils/battleImages.js'
import { moveBattleAction } from '../../utils/battleEditor.js'
import { dialog } from '../../utils/dialog.js'
import { resolveOperatorPortrait } from '../../utils/operatorPortrait.js'
import { useHorizontalOverflow } from '../../composables/useHorizontalOverflow.js'
import { useViewportTier } from '../../composables/useViewportTier.js'
import { modalFocusState } from '../../composables/useModalFocus.js'
const props = defineProps({ operators: { type: Array, required: true }, catalog: { type: Array, default: () => [] }, rounds: { type: Array, required: true }, targets: { type: Array, required: true }, absentTargets: { type: Array, required: true }, exportDisabled: Boolean, tabTools: String, active: { type: Boolean, default: true } })
const starters = computed(() => props.operators.slice(0, BATTLE_STARTER_SLOTS))
const displayColumns = computed(() => battleDisplayColumns(starters.value).map(column => ({
  ...column,
  position: column.slots.map(slot => slot + 1).join('–'),
})))
const filledColumnCount = computed(() => displayColumns.value.filter(column => column.name).length)
const hasStarters = computed(() => filledColumnCount.value > 0)
// 两个原号位都指向同一显示列，录入时用该列的左号位。
const columnForSlot = slot => displayColumns.value.find(column => column.slots.includes(slot))
const leftSlot = slot => columnForSlot(slot)?.slots[0] ?? slot
// recording：编辑区是否展开，页面据此在手机端用回合栏替换底部生成栏。
const emit = defineEmits(['recording', 'pick-member', 'export'])
// BOX 仅表示修改箱步骤时的 activeSlot，不是可选的出手位。
const BOX = 5
const current = ref(0), slot = ref(0), target = ref(BATTLE_MAIN_TARGET), expanded = ref(false), renaming = ref(false)
const { isPhone: mobile, isTablet } = useViewportTier()
const recorder = ref(null), workspace = ref(null), panel = ref(null), noteMode = ref(false)
const sidePanel = ref(false), desktopCollapsed = ref(false), keepTarget = ref(true)
const KEEP_TARGET_KEY = 'yuanhub:battle-keep-target'
try { keepTarget.value = localStorage.getItem(KEEP_TARGET_KEY) !== 'false' }
catch { /* 沿用默认目标行为。 */ }
watch(keepTarget, value => {
  try { localStorage.setItem(KEEP_TARGET_KEY, String(value)) }
  catch { /* 保留本次选择。 */ }
})
const panelOpen = computed(() => mobile.value ? expanded.value : sidePanel.value || !desktopCollapsed.value)
const collapseButton = ref(null), resumeButton = ref(null)
const copyOpen = ref(false), copyForm = ref(null), copyHeading = ref(null), copyConfirm = ref(null), copyPosition = ref(null)
const copy = ref({ from: 1, to: 1, times: 1, atEnd: false, remarks: false })
const copiedBatch = ref(null)
let copyTrigger, copyUndoTimer
const panelForm = computed(() => mobile.value && (noteMode.value || renaming.value || copyOpen.value))
const enemyHeading = ref(null), desktopEnemy = ref(null), desktopEnemyButton = ref(null)
const roundMenuOpen = ref(false), roundMenu = ref(null), roundMenuButton = ref(null)
const TARGET_POSITIONS = ['左二', '左一', '主位', '右一', '右二']
const portraits = computed(() => starters.value.map(member => {
  const id = member.id || battleOperatorId(member.name)
  return resolveOperatorPortrait(id, props.catalog.find(agent => agent.id === id))
}))
const presentTargets = computed(() => props.targets.map((_, index) => index).filter(index => !props.absentTargets.includes(index)))
const targetCounts = computed(() => {
  const counts = [0, 0, 0, 0, 0]
  for (const round of props.rounds) {
    for (const action of round.actions) if (!isBattleInteraction(action)) counts[action.target]++
  }
  return counts
})
function setTargetPresent(index, present) {
  if (index === BATTLE_MAIN_TARGET) return
  const absentIndex = props.absentTargets.indexOf(index)
  if (present) {
    if (absentIndex !== -1) props.absentTargets.splice(absentIndex, 1)
  } else if (absentIndex === -1 && !targetCounts.value[index]) {
    props.absentTargets.push(index)
    if (target.value === index) target.value = BATTLE_MAIN_TARGET
  }
}
// 单行回合和动作接近上限才显示计数；拆行后一直显示回合与行的区别。
const LIMIT_HINT = 40
let headingEl = null, sectionEl = null, noteButton = null, enemyButton = null
let noteViewportCleanup = null
function clearNoteViewportListener() {
  noteViewportCleanup?.()
  noteViewportCleanup = null
}
const setHeading = el => { headingEl = el }, setSection = el => { sectionEl = el }, setNoteButton = el => { noteButton = el }
const setEnemyButton = el => { enemyButton = el }
// editing：正在修改的步骤序号；null 表示密探/目标/动作按钮用于追加新动作。
const editing = ref(null), removed = ref(null)
const draggedStep = ref(null), stepDestination = ref(null), stepMoveNotice = ref('')
let stepPointer, stepHoldTimer, stepScrollFrame, suppressPointerClick = false
const scroller = ref(null), overflowing = useHorizontalOverflow(scroller)
const tableHead = ref(null), tableWidth = ref(0)
const groups = computed(() => battleRoundGroups(props.rounds))
const rows = computed(() => battleRoundRows(props.rounds, starters.value).map((row, index) => ({
  ...row, index,
  entries: displayColumns.value.map(column => battleColumnEntries(row, column)),
})))
const currentRow = computed(() => rows.value[current.value])
const rowName = (row, spaced = false) => {
  const name = spaced ? `第 ${row.round} 回合` : `第${row.round}回合`
  return row.lineCount === 1 ? name : `${name} · 第${spaced ? ` ${row.line} ` : row.line}行`
}
const groupRowSpan = (start, end) => rows.value.slice(start, end).reduce((sum, row) => sum + (row.label || row.remark ? 2 : 1), 0)
// 尚未选人时，手机续行仍要能从表格打开编辑。
const isEmptyRowEntry = (row, column) => mobile.value && row.line > 1 && !hasStarters.value && column === 0
// 与出图一致：主位动作无色，其余目标按位置上色。
const usage = computed(() => battleTargetUsage(rows.value))
const legendTargets = computed(() => mobile.value
  ? presentTargets.value.filter(index => index !== usage.value.main && usage.value.used.includes(index))
  : presentTargets.value)
const targetPlain = index => index === usage.value.main
const targetBadgeStyle = index => targetPlain(index) ? null : { '--mark-color': TARGET_COLORS[index] }
const round = computed(() => props.rounds[current.value])
const editingAction = computed(() => editing.value === null ? null : round.value?.actions[editing.value] || null)
const activeSlot = computed(() => isBattleInteraction(editingAction.value) ? BOX : leftSlot(editingAction.value?.slot ?? slot.value))
const editingColumn = computed(() => panelOpen.value && editingAction.value && activeSlot.value !== BOX ? activeSlot.value : null)
defineExpose({ tableHead, tableWidth, overflowing, displayColumns, filledColumnCount, portraits, editingColumn })
const columnHasSpecial = column => column.operators.some(battleOperatorHasSpecial) || (editingAction.value?.type === 'sp' && activeSlot.value === column.slots[0])
const matrixActions = computed(() => ['ultimate', 'attack', 'defense', 'sp'].filter(type => type !== 'sp' || displayColumns.value.some(columnHasSpecial)).map(type => BATTLE_ACTIONS.find(item => item.type === type)))
const legendActions = computed(() => BATTLE_ACTIONS.filter(item => item.type !== 'sp' || starters.value.some(battleOperatorHasSpecial) || props.rounds.some(round => round.actions.some(action => action.type === 'sp'))))
const activeTarget = computed(() => editingAction.value ? editingAction.value.target : target.value)
const removedHere = computed(() => removed.value && removed.value.round === round.value)
const atLast = computed(() => current.value >= props.rounds.length - 1)
const atLastRound = computed(() => currentRow.value.round === groups.value.length)
const hasSplit = computed(() => groups.value.length < props.rounds.length)
const copyRemaining = computed(() => BATTLE_MAX_ROUND_ROWS - props.rounds.length)
const atCapacity = computed(() => copyRemaining.value <= 0)
const limitUnit = computed(() => hasSplit.value ? '行' : '回合')
const limitReason = computed(() => atCapacity.value ? `已达 ${BATTLE_MAX_ROUND_ROWS} ${limitUnit.value}上限` : undefined)
const capacityText = (rounds, lines) => lines > rounds ? `${rounds} 回合 · ${lines} / ${BATTLE_MAX_ROUND_ROWS} 行` : `${rounds} / ${BATTLE_MAX_ROUND_ROWS} 回合`
const prevLabel = computed(() => rows.value[current.value - 1]?.round === currentRow.value.round ? '上一行' : '上一回合')
const nextLabel = computed(() => rows.value[current.value + 1]?.round === currentRow.value.round ? '下一行' : '下一回合')
const dockDetail = computed(() => `${currentRow.value.lineCount > 1 ? `第 ${currentRow.value.line} 行 · ` : ''}${round.value.actions.length} 步`)
const deleteLabel = computed(() => currentRow.value.lineCount > 1 ? '删除这一行' : '删除本回合')
const copySpan = computed(() => copy.value.to - copy.value.from + 1)
const copyCount = computed(() => copySpan.value * copy.value.times)
const copyAfter = computed(() => copy.value.atEnd ? groups.value.length : currentRow.value.round)
const copySource = computed(() => {
  const from = groups.value[copy.value.from - 1], to = groups.value[copy.value.to - 1]
  return from && to ? props.rounds.slice(from.start, to.end) : []
})
const copyRowCount = computed(() => copySource.value.length * copy.value.times)
const copyMaxTimes = computed(() => copySource.value.length ? Math.max(1, Math.floor(copyRemaining.value / copySource.value.length)) : 1)
const copyError = computed(() => {
  if (copyRowCount.value > copyRemaining.value) return `超出 ${BATTLE_MAX_ROUND_ROWS} ${limitUnit.value}上限：还能再加 ${copyRemaining.value} ${limitUnit.value}，请缩小范围${copy.value.times > 1 ? '或减少次数' : ''}`
  if (!copySource.value.some(item => item.actions.length || item.remark.trim() || item.label?.trim())) return '所选回合是空的'
  return ''
})
const roundRange = (index, count) => `第 ${index + 1}${count > 1 ? `–${index + count}` : ''} 回合`
const copyUndoIndex = computed(() => {
  const batch = copiedBatch.value
  if (!batch) return -1
  const index = props.rounds.indexOf(batch.rounds[0])
  // 末尾新加的续行也属于复制出的回合，撤销不能把它并到上一回合。
  return index >= 0 && !props.rounds[index + batch.rounds.length]?.joined && batch.rounds.every((item, i) => props.rounds[index + i] === item && JSON.stringify(item) === batch.signatures[i]) ? index : -1
})
const canUndoCopy = computed(() => copyUndoIndex.value >= 0)
const copyNotice = computed(() => canUndoCopy.value ? `已新增${roundRange(rows.value[copyUndoIndex.value].round - 1, copiedBatch.value.count)}` : '')
watch(canUndoCopy, valid => { if (!valid) copiedBatch.value = null })
watch(round, () => { editing.value = null; noteMode.value = false; roundMenuOpen.value = false; copyOpen.value = false })
watch([current, () => round.value?.actions, () => round.value?.actions.length, panelOpen, mobile, sidePanel, panelForm, () => props.active], () => {
  stopStepDrag()
  stepMoveNotice.value = ''
})
watch(noteMode, value => { if (!value) clearNoteViewportListener() }, { flush: 'sync' })
watch(expanded, value => {
  if (!value) {
    roundMenuOpen.value = false
    copyOpen.value = false
  }
  emit('recording', value)
})
watch(() => props.active, active => {
  if (active) return
  if (!mobile.value) {
    renaming.value = false
    roundMenuOpen.value = false
  }
  copyOpen.value = false
})
watch([sidePanel, () => props.active], ([side, active], _, onCleanup) => {
  if (!side || !active) return
  syncPanelTop()
  window.addEventListener('scroll', syncPanelTop, { passive: true })
  onCleanup(() => window.removeEventListener('scroll', syncPanelTop))
}, { flush: 'post' })
watch([copyOpen, mobile], ([open, phone], _, onCleanup) => {
  if (!open || phone) return
  window.addEventListener('scroll', placeCopy, true)
  window.addEventListener('resize', placeCopy)
  onCleanup(() => {
    window.removeEventListener('scroll', placeCopy, true)
    window.removeEventListener('resize', placeCopy)
  })
})
watch([copySpan, copyError, atLastRound], placeCopy, { flush: 'post' })
watch(() => round.value?.actions.length, () => { if (editing.value !== null && !editingAction.value) editing.value = null })
watch(mobile, async phone => {
  const focused = document.activeElement
  const tool = focused?.dataset?.roundTool
  copyOpen.value = false
  noteMode.value = phone && (tool === 'remark' || tool === 'label')
  renaming.value = false
  roundMenuOpen.value = false
  if (phone && expanded.value) recordingScrollY = window.scrollY
  if (!panelOpen.value || !recorder.value?.contains(focused)) return
  await nextTick()
  if (document.activeElement !== document.body || !panelOpen.value) return
  const replacement = tool && recorder.value?.querySelector(`[data-round-tool="${tool}"]:not(:disabled)`)
  const target = focused.getClientRects().length ? focused : replacement || headingEl
  target?.focus({ preventScroll: true })
})
watch([() => round.value?.actions.length, editing, current, mobile, panelOpen], async ([actionCount, selectedStep], [previousCount]) => {
  if (!panelOpen.value || !props.active) return
  await nextTick()
  const chips = panel.value?.querySelector('.battle-sequence-chips')
  if (mobile.value) {
    keepCurrentRowVisible()
    const chip = editing.value === null ? chips?.lastElementChild : chips?.children[editing.value]
    if (chip) chips.scrollTo?.({ left: chip.offsetLeft, behavior: 'auto' })
  } else if (chips && (selectedStep !== null || actionCount > previousCount)) {
    const chip = selectedStep === null ? chips.lastElementChild : chips.children[selectedStep]
    if (!chip) return
    const bounds = chips.getBoundingClientRect(), item = chip.getBoundingClientRect()
    if (item.top < bounds.top) chips.scrollTop += item.top - bounds.top - 2
    else if (item.bottom > bounds.bottom - 2) chips.scrollTop += item.bottom - bounds.bottom + 2
  }
})
watch(panel, el => {
  panelObserver?.disconnect()
  panelOwner?.style.removeProperty('--battle-panel-height')
  panelOwner = el?.closest('.battle-tool')
  if (!el || typeof ResizeObserver !== 'function') return
  panelObserver = new ResizeObserver(() => {
    panelOwner?.style.setProperty('--battle-panel-height', `${el.getBoundingClientRect().height}px`)
    keepCurrentRowVisible()
  })
  panelObserver.observe(el)
}, { flush: 'post' })
let alive = true, opener, viewObserver, panelObserver, panelOwner, recordingScrollY = 0
function onMenuPointerdown(event) {
  if (!roundMenu.value?.contains(event.target) && !roundMenuButton.value?.contains(event.target)) roundMenuOpen.value = false
  if (!mobile.value && renaming.value && !desktopEnemy.value?.contains(event.target)) renaming.value = false
  if (!mobile.value && copyOpen.value && !copyForm.value?.contains(event.target) && !copyTrigger?.contains(event.target)) copyOpen.value = false
}
function onRecorderKeydown(event) {
  if (event.key !== 'Escape' || event.defaultPrevented || event.isComposing || modalFocusState.active) return
  if (stepPointer) {
    event.preventDefault()
    stopStepDrag()
    return
  }
  if (copyOpen.value && props.active) {
    event.preventDefault()
    if (!event.repeat) closeCopy()
    return
  }
  if (!mobile.value && renaming.value && props.active) {
    event.preventDefault()
    if (!event.repeat) closeEnemySettings()
    return
  }
  if (!panelOpen.value || !props.active || !recorder.value || recorder.value.style.display === 'none') return
  if (roundMenuOpen.value) {
    event.preventDefault()
    roundMenuOpen.value = false
    roundMenuButton.value?.focus({ preventScroll: true })
    return
  }
  if (event.repeat || (!mobile.value && sidePanel.value)) return
  event.preventDefault()
  close()
}
onMounted(() => {
  document.addEventListener('pointerdown', onMenuPointerdown)
  document.addEventListener('keydown', onRecorderKeydown)
  function syncLayout() {
    const width = scroller.value.getBoundingClientRect().width
    if (!width) return
    tableWidth.value = width
    sidePanel.value = getComputedStyle(workspace.value).getPropertyValue('--battle-panel-side').trim() === '1'
    if (sidePanel.value) syncPanelTop()
    placeCopy()
  }
  syncLayout()
  if (typeof ResizeObserver !== 'function') return
  viewObserver = new ResizeObserver(syncLayout)
  viewObserver.observe(recorder.value)
  viewObserver.observe(scroller.value)
})
// 草稿替换会按 revision 重建本组件，卸载时撤销录入状态，避免页面生成栏一直隐藏。
onBeforeUnmount(() => { alive = false; stopStepDrag(); clearTimeout(copyUndoTimer); clearNoteViewportListener(); document.removeEventListener('pointerdown', onMenuPointerdown); document.removeEventListener('keydown', onRecorderKeydown); viewObserver?.disconnect(); panelObserver?.disconnect(); panelOwner?.style.removeProperty('--battle-panel-height'); if (expanded.value) emit('recording', false) })

function syncPanelTop() {
  // 首屏从表格顶开始限高；滚到吸顶位置后，面板可用更多视口高度。
  const workspaceTop = Math.max(0, Math.ceil(workspace.value.getBoundingClientRect().top))
  workspace.value.style.setProperty('--battle-workspace-top', `${workspaceTop}px`)
}
const targetName = index => props.targets[index] || `目标${index + 1}`
const actorName = index => columnForSlot(index)?.name || `${index + 1}号位`
const actionSymbol = type => BATTLE_ACTIONS.find(item => item.type === type)?.symbol || '?'
const stepText = action => isBattleInteraction(action) ? `${BATTLE_INTERACTION.label}（${BATTLE_INTERACTION.symbol}）` : `${actorName(action.slot)} ${actionLabel(action.type)} ${targetName(action.target)}`
const actionLabel = type => BATTLE_ACTIONS.find(item => item.type === type)?.label || '未知动作'

function actionButtonAttrs(column, item) {
  return {
    'data-action': item.type,
    'aria-label': `${column.name || `${column.position}号位`} ${item.label}`,
    'aria-pressed': editingAction.value ? activeSlot.value === column.slots[0] && editingAction.value.type === item.type : undefined,
    disabled: !column.name || (!editingAction.value && round.value.actions.length >= 50),
  }
}

async function selectCell(row, position, event, focusRemark = false) {
  copyOpen.value = false
  if (mobile.value && !expanded.value) recordingScrollY = window.scrollY
  opener = event?.currentTarget || opener
  current.value = row; slot.value = leftSlot(position); editing.value = null; noteMode.value = false
  if (mobile.value) expanded.value = true
  else {
    desktopCollapsed.value = false
    roundMenuOpen.value = false
  }
  await nextTick()
  if (mobile.value && focusRemark) {
    openNote()
  } else if (focusRemark) {
    revealHeading(null)
    sectionEl?.querySelector('[data-round-tool="remark"]')?.focus()
  } else revealHeading()
}
async function selectMark(row, position, index, event) {
  event.stopPropagation()
  const alreadySelected = current.value === row && editing.value === index
  await selectCell(row, position, event)
  if (!alreadySelected) toggleEdit(index)
}
function revealHeading(focusEl = headingEl) {
  focusEl?.focus({ preventScroll: true })
  // 手机保持原来的顶对齐；桌面只在当前行离开可见区域时滚动。
  const row = scroller.value?.querySelector('tr.battle-row-current')
  row?.scrollIntoView?.({ block: mobile.value ? 'start' : 'nearest', inline: 'nearest', behavior: 'auto' })
}
function keepCurrentRowVisible() {
  if (!mobile.value || !expanded.value || !panel.value) return
  const row = scroller.value?.querySelector('tr.battle-row-current')
  if (!row) return
  const rowRect = row.getBoundingClientRect()
  const overlap = rowRect.bottom - panel.value.getBoundingClientRect().top
  if (overlap <= 0) return
  const headerBottom = scroller.value.querySelector('thead')?.getBoundingClientRect().bottom ?? 0
  window.scrollBy(0, Math.min(overlap + 8, Math.max(0, rowRect.top - headerBottom)))
}
async function openEnemySettings() {
  renaming.value = true
  await nextTick()
  const target = mobile.value
    ? enemyHeading.value
    : desktopEnemy.value?.querySelector('input:not([type=checkbox]):not(:disabled)')
  target?.focus({ preventScroll: true })
}
async function closeEnemySettings() {
  renaming.value = false
  await nextTick()
  const trigger = mobile.value ? enemyButton : desktopEnemyButton.value
  trigger?.focus({ preventScroll: true })
}
async function close() {
  if (mobile.value) expanded.value = false
  else {
    desktopCollapsed.value = true
    roundMenuOpen.value = false
    copyOpen.value = false
  }
  editing.value = null; noteMode.value = false; renaming.value = false
  await nextTick()
  if (!mobile.value) {
    resumeButton.value?.focus({ preventScroll: true })
    return
  }
  window.scrollTo(0, recordingScrollY)
  const row = scroller.value?.querySelector(`tr[data-battle-row="${current.value}"]`)
  const fallback = row?.querySelector('button:not(:disabled)')
  const focusEl = opener?.getClientRects().length ? opener : fallback
  focusEl?.focus({ preventScroll: true })
}
async function resumeRecording() {
  desktopCollapsed.value = false
  await nextTick()
  collapseButton.value?.focus({ preventScroll: true })
  revealHeading(null)
}
async function openNote() {
  noteMode.value = true
  await nextTick()
  if (!alive || !noteMode.value) return
  const tool = currentRow.value.lineCount > 1 && !round.value.remark ? 'label' : 'remark'
  sectionEl?.querySelector(`[data-round-tool="${tool}"]`)?.focus()
}
function keepNoteInputVisible(event) {
  clearNoteViewportListener()
  const input = event.target
  const viewport = window.visualViewport
  if (!viewport) return
  const onResize = () => {
    clearNoteViewportListener()
    if (input.getBoundingClientRect().bottom > viewport.offsetTop + viewport.height) input.scrollIntoView({ block: 'nearest' })
  }
  noteViewportCleanup = () => viewport.removeEventListener('resize', onResize)
  viewport.addEventListener('resize', onResize, { once: true })
}
async function finishNote() {
  noteMode.value = false
  await nextTick(); (noteButton || headingEl || panel.value?.querySelector('button:not(:disabled)'))?.focus({ preventScroll: true })
}
// 回合栏不随编辑区重建，翻行后焦点留在栏内同一按钮。
async function dockNav(offset) {
  const index = current.value + offset
  if (index >= props.rounds.length) { if (!atCapacity.value) props.rounds.push({ actions: [], remark: '' }); else return }
  if (index < 0) return
  current.value = index; editing.value = null
  await nextTick()
  const focused = typeof document !== 'undefined' ? document.activeElement : null
  revealHeading(focused?.closest?.('.battle-round-dock') && !focused.disabled ? null : panel.value?.querySelector('.battle-round-dock button:not(:disabled)') || headingEl)
}
function toggleEdit(index) {
  stepMoveNotice.value = ''
  editing.value = editing.value === index ? null : index
}
function recordCell(column, type) {
  if (!column.name || (type === 'sp' && !columnHasSpecial(column))) return
  const index = column.slots[0]
  const action = editingAction.value
  if (action) {
    if (isBattleInteraction(action)) round.value.actions.splice(editing.value, 1, { slot: index, type, target: target.value })
    else { action.slot = index; action.type = type }
    return
  }
  if (round.value.actions.length >= 50) return
  slot.value = index
  round.value.actions.push({ slot: index, type, target: target.value })
  if (!mobile.value && !keepTarget.value) target.value = BATTLE_MAIN_TARGET
  flashAddedAction()
}
function pickTarget(index) {
  if (activeSlot.value === BOX) return
  if (editingAction.value) editingAction.value.target = index
  else target.value = index
}
function recordInteraction() {
  if (editingAction.value) round.value.actions.splice(editing.value, 1, { type: BATTLE_INTERACTION.type })
  else if (round.value.actions.length < 50) {
    round.value.actions.push({ type: BATTLE_INTERACTION.type })
    if (!mobile.value && !keepTarget.value) target.value = BATTLE_MAIN_TARGET
    flashAddedAction()
  }
}
async function flashAddedAction() {
  if (!mobile.value) return
  const addedRound = round.value, order = addedRound.actions.length, action = addedRound.actions[order - 1]
  await nextTick()
  if (!alive || round.value !== addedRound || addedRound.actions[order - 1] !== action || window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches) return
  const mark = scroller.value?.querySelector(`tr.battle-row-current .battle-action-mark[data-order="${order}"]`)
  mark?.animate?.([
    { outline: '2px solid var(--battle-accent)', outlineOffset: '2px' },
    { outline: '2px solid transparent', outlineOffset: '2px' },
  ], { duration: 600, easing: 'ease-out' })
}
function startStepDrag(event) {
  if (!event.isPrimary || event.button !== 0 || stepPointer) return
  suppressPointerClick = false
  const list = event.currentTarget
  const chip = event.target.closest('button')?.parentElement
  if (chip?.parentElement !== list || list.children.length < 2) return
  const { clientX: x, clientY: y, pointerId: id, pointerType } = event
  stepPointer = { list, chip, id, touch: pointerType === 'touch', from: Array.from(list.children).indexOf(chip), x, y, startX: x, startY: y }
  if (stepPointer.touch) stepHoldTimer = setTimeout(liftStep, 450)
}
function liftStep() {
  const { list, id, from } = stepPointer
  list.setPointerCapture(id)
  draggedStep.value = from
  stepMoveNotice.value = ''
  updateStepDestination()
}
function moveStepDrag(event) {
  if (event.pointerId !== stepPointer?.id) return
  const pointer = stepPointer
  pointer.x = event.clientX
  pointer.y = event.clientY
  if (draggedStep.value !== null) updateStepDestination()
  else if (Math.hypot(pointer.x - pointer.startX, pointer.y - pointer.startY) >= 6) {
    if (pointer.touch) stopStepDrag()
    else liftStep()
  }
}
function updateStepDestination() {
  const { list, chip, x, y } = stepPointer
  const { left, right, top, bottom } = list.getBoundingClientRect()
  // 步骤条留出拖动容错；手机仍只按横轴排序，桌面多行先按行再按列。
  const slack = 48
  if (x < left - slack || x > right + slack || y < top - slack || y > bottom + slack) {
    stopStepDrag()
    return
  }
  let to = 0
  for (const item of list.children) {
    if (item === chip) continue
    const bounds = item.getBoundingClientRect()
    if (mobile.value ? x < bounds.left + bounds.width / 2
      : y < bounds.top || (y <= bounds.bottom && x < bounds.left + bounds.width / 2)) break
    to++
  }
  stepDestination.value = to
  const phone = mobile.value
  const scrollAxis = phone ? 'scrollLeft' : 'scrollTop'
  const extent = phone ? list.scrollWidth - list.clientWidth : list.scrollHeight - list.clientHeight
  const start = phone ? left : top, end = phone ? right : bottom, pointer = phone ? x : y
  const edge = Math.min(32, (end - start) / 4)
  const speed = pointer < start + edge ? -8 : pointer > end - edge ? 8 : 0
  const canScroll = speed < 0 ? list[scrollAxis] > 0 : speed > 0 && list[scrollAxis] < extent
  if (!canScroll) {
    cancelAnimationFrame(stepScrollFrame)
    stepScrollFrame = null
  } else if (!stepScrollFrame) {
    stepScrollFrame = requestAnimationFrame(() => {
      stepScrollFrame = null
      const before = list[scrollAxis]
      list[scrollAxis] += speed
      if (list[scrollAxis] !== before) updateStepDestination()
    })
  }
}
function stopStepDrag() {
  clearTimeout(stepHoldTimer)
  cancelAnimationFrame(stepScrollFrame)
  stepScrollFrame = null
  if (!stepPointer) return
  const { list, id } = stepPointer
  stepPointer = null
  suppressPointerClick = draggedStep.value !== null
  draggedStep.value = stepDestination.value = null
  if (list.hasPointerCapture(id)) list.releasePointerCapture(id)
}
function endStepDrag(event) {
  if (event.pointerId !== stepPointer?.id) return
  if (draggedStep.value !== null) moveStepDrag(event)
  const from = draggedStep.value, to = stepDestination.value
  stopStepDrag()
  if (from !== null && to !== null) reorderStep(from, to)
}
function cancelStepPointer(event) {
  // 触摸的隐式捕获从按钮转移到列表时，按钮也会冒泡 lostpointercapture。
  if (event.type === 'lostpointercapture' && event.target !== event.currentTarget) return
  if (event.pointerId === stepPointer?.id) stopStepDrag()
}
function leaveStepList(event) {
  if (draggedStep.value === null) cancelStepPointer(event)
}
function onStepTouchMove(event) {
  // touch-action 在手势开始时就已确定，只在长按拿起后阻止原生滚动。
  if (stepPointer?.touch && draggedStep.value !== null && event.cancelable) event.preventDefault()
}
function onStepContextMenu(event) {
  if (stepPointer?.touch) event.preventDefault()
}
function suppressStepClick(event) {
  if (!suppressPointerClick || event.detail === 0) return
  suppressPointerClick = false
  event.preventDefault()
  event.stopPropagation()
}
function reorderStep(from, to) {
  const actions = round.value.actions
  const selected = editingAction.value
  if (from === to || !moveBattleAction(actions, from, to)) return
  editing.value = selected ? actions.indexOf(selected) : null
  stepMoveNotice.value = `第 ${from + 1} 步已移到第 ${to + 1} 位`
}
function moveEditing(offset) {
  stopStepDrag()
  if (editing.value !== null) reorderStep(editing.value, editing.value + offset)
}
function removeAction(index) {
  const [action] = round.value.actions.splice(index, 1)
  if (action) removed.value = { round: round.value, index, action }
  editing.value = null
}
function undoLast() { if (round.value.actions.length) removeAction(round.value.actions.length - 1) }
function restoreRemoved() {
  const item = removed.value
  if (!item || item.round !== round.value || item.round.actions.length >= 50) return
  const absentIndex = props.absentTargets.indexOf(item.action.target)
  if (absentIndex !== -1) props.absentTargets.splice(absentIndex, 1)
  item.round.actions.splice(Math.min(item.index, item.round.actions.length), 0, item.action)
  removed.value = null
}
function addRound() {
  if (atCapacity.value) return
  props.rounds.push({ actions: [], remark: '' })
  selectCell(props.rounds.length - 1, slot.value)
}
function addRoundLine() {
  if (atCapacity.value) return
  const index = groups.value[currentRow.value.round - 1].end
  roundMenuOpen.value = false
  props.rounds.splice(index, 0, { actions: [], remark: '', joined: true })
  selectCell(index, slot.value)
}
function placeCopy() {
  if (!copyOpen.value || mobile.value || !copyForm.value || !copyTrigger) return
  const anchor = copyTrigger.getBoundingClientRect()
  const sticky = recorder.value?.closest('.battle-tool')?.querySelector('.battle-sticky-bar')
  const top = Math.max(0, sticky?.getBoundingClientRect().bottom ?? 0)
  const viewport = document.documentElement.clientHeight
  const above = Math.min(anchor.top, viewport) - top - 16
  const below = viewport - Math.max(anchor.bottom, top) - 16
  const height = copyForm.value.scrollHeight + 2
  const opensAbove = above >= height || (below < height && above > below)
  copyPosition.value = {
    left: `${Math.max(8, Math.min(anchor.left, document.documentElement.clientWidth - copyForm.value.offsetWidth - 8))}px`,
    top: opensAbove ? 'auto' : `${Math.max(anchor.bottom, top) + 8}px`,
    bottom: opensAbove ? `${Math.max(0, viewport - anchor.top) + 8}px` : 'auto',
    maxHeight: `${Math.max(0, opensAbove ? above : below)}px`,
  }
}
async function openCopy(event) {
  if (atCapacity.value) return
  copyTrigger = mobile.value ? roundMenuButton.value : event.currentTarget
  roundMenuOpen.value = false
  copy.value = { from: currentRow.value.round, to: currentRow.value.round, times: 1, atEnd: false, remarks: false }
  copyPosition.value = null
  copyOpen.value = true
  await nextTick()
  placeCopy()
  await nextTick()
  if (!copyOpen.value) return
  const focus = mobile.value || copyError.value ? copyHeading.value : copyConfirm.value
  focus?.focus({ preventScroll: true })
}
async function closeCopy() {
  copyOpen.value = false
  await nextTick()
  copyTrigger?.focus({ preventScroll: true })
}
function alignCopyRange(field, event) {
  const selection = copy.value
  selection[field] = Number(event.target.value)
  if (selection.from > selection.to) selection[field === 'from' ? 'to' : 'from'] = selection[field]
  selection.times = Math.min(selection.times, copyMaxTimes.value)
}
async function copyRounds() {
  if (!copyOpen.value || copyError.value) return
  const index = groups.value[copyAfter.value - 1].end, count = copyCount.value, source = round.value
  const added = Array.from({ length: copy.value.times }, () => copySource.value.map(item => ({
    ...item,
    actions: item.actions.map(action => ({ ...action })),
    remark: copy.value.remarks ? item.remark : '',
  }))).flat()
  props.rounds.splice(index, 0, ...added)
  copiedBatch.value = { count, source, rounds: props.rounds.slice(index, index + added.length), signatures: added.map(item => JSON.stringify(item)) }
  clearTimeout(copyUndoTimer)
  copyUndoTimer = setTimeout(() => { copiedBatch.value = null }, 6000)
  copyOpen.value = false
  current.value = index
  await nextTick(); revealHeading()
}
async function undoCopy() {
  const index = copyUndoIndex.value
  if (index < 0) return
  const batch = copiedBatch.value
  const selected = batch.rounds.includes(round.value) ? batch.source : round.value
  props.rounds.splice(index, batch.rounds.length)
  current.value = Math.max(0, props.rounds.indexOf(selected))
  copiedBatch.value = null
  clearTimeout(copyUndoTimer)
  await nextTick(); revealHeading()
}
async function removeRound() {
  if (props.rounds.length <= 1) return
  if (roundMenuOpen.value) {
    roundMenuOpen.value = false
    roundMenuButton.value?.focus({ preventScroll: true })
  }
  const selected = round.value, signature = JSON.stringify(selected), row = currentRow.value
  if (!await dialog.confirm({
    title: `${deleteLabel.value}？`,
    message: row.lineCount > 1 ? '这一行的标题、动作和备注将删除，同回合的其他行会保留。' : `本回合${row.label ? '行标题、' : ''}动作与备注将删除，后续回合会重新编号。`,
    type: 'danger',
    confirmText: row.lineCount > 1 ? '删除这一行' : '删除回合',
  })) return
  if (!alive || round.value !== selected || JSON.stringify(selected) !== signature || currentRow.value.lineCount !== row.lineCount) return
  const index = current.value
  if (row.line === 1 && row.lineCount > 1) {
    // 一次替换首行及其接任者，避免同步保存读到未归位的续行。
    props.rounds.splice(index, 2, { ...props.rounds[index + 1], joined: false })
  } else {
    props.rounds.splice(index, 1)
  }
  current.value = row.lineCount > 1 && row.line === row.lineCount ? index - 1 : Math.min(index, props.rounds.length - 1)
  await nextTick(); revealHeading()
}
</script>
