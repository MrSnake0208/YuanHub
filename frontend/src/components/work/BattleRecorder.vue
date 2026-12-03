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
    <div v-show="outsideMatrix && expanded" class="battle-external-round">
      <div class="battle-external-controls" role="group" :aria-label="`第${current + 1}回合操作`">
        <div id="battle-external-target"><span class="battle-composer-label">目标</span></div>
        <div id="battle-external-actions"></div>
      </div>
      <div id="battle-external-detail"></div>
      <div id="battle-external-remark"></div>
    </div>
    <div ref="scroller" class="battle-table-scroll" role="region" :aria-label="overflowing ? '回合操作表，左右滑动查看' : '回合操作表'" tabindex="0">
      <table class="battle-matrix battle-action-matrix" :class="{ 'has-merged-slot': displayColumns.some(column => column.merged) }">
        <caption class="sr-only">回合行动表，数字为全队出手顺序，背景色与文字为目标</caption>
        <colgroup v-if="!mobile" :style="{ '--battle-slot-count': displayColumns.length, '--battle-filled-count': filledColumnCount }">
          <col class="battle-leading-column">
          <col v-for="column in displayColumns" :key="column.slots[0]" class="battle-slot-column" :class="{ 'is-filled-slot': column.name }">
          <col class="battle-remark-column">
        </colgroup>
        <thead ref="tableHead"><tr><th scope="col">回合</th>
          <th v-for="column in displayColumns" :key="column.slots[0]" scope="col" :class="{ 'is-active-column': expanded && (mobile || editingAction) && activeSlot === column.slots[0], 'is-empty-slot': !column.name, 'is-merged-slot': column.merged }">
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
          <th scope="col">备注</th></tr>
        </thead>
        <tbody>
          <template v-for="(row, rowIndex) in rows" :key="rowIndex">
            <!-- 表内编辑时，回合标题与出手顺序放在当前回合行上方。 -->
            <tr v-if="!mobile && expanded && current === rowIndex" v-show="!outsideMatrix" class="battle-editor-row battle-editor-row-top"><td :colspan="displayColumns.length + 2"><div id="battle-editor-top" class="battle-inline-editor"></div></td></tr>
            <tr v-if="!mobile && expanded && current === rowIndex" v-show="!outsideMatrix" class="battle-record-tools-row">
              <td><span class="battle-composer-label">目标</span></td>
              <td :colspan="displayColumns.length">
                <Teleport defer to="#battle-external-target" :disabled="!outsideMatrix">
                  <BattleTargetRing :names="targets.map((_, i) => targetName(i))" :present="presentTargets" :active="activeTarget ?? target" :plain-index="usage.main" :disabled="activeSlot === BOX" @select="pickTarget" />
                </Teleport>
              </td>
              <td>
                <Teleport defer to="#battle-external-actions" :disabled="!outsideMatrix">
                  <div class="battle-sequence-actions">
                    <button type="button" class="touch-target" data-round-tool="interaction" :aria-label="`${BATTLE_INTERACTION.label}（${BATTLE_INTERACTION.symbol}）`" :aria-pressed="editingAction ? isBattleInteraction(editingAction) : undefined" :disabled="!editingAction && round.actions.length >= 50" @click="recordInteraction"><b aria-hidden="true">{{ BATTLE_INTERACTION.symbol }}</b>{{ BATTLE_INTERACTION.label }}</button>
                    <button type="button" data-round-tool="undo" :disabled="!round.actions.length" @click="undoLast"><Undo2 :size="14" aria-hidden="true" />撤回最后一步</button>
                  </div>
                </Teleport>
              </td>
            </tr>
            <tr :class="{ 'battle-row-current': expanded && current === rowIndex, 'battle-row-source': !mobile && copyOpen && rowIndex >= copy.from - 1 && rowIndex < copy.to, 'is-alt': rowIndex % 2 === 1 }"><th scope="row"><button type="button" :aria-label="`编辑第${rowIndex + 1}回合`" :aria-expanded="expanded && current === rowIndex" @click="selectCell(rowIndex, slot, $event)">{{ rowIndex + 1 }}</button></th>
              <td v-for="(column, index) in displayColumns" :key="column.slots[0]" :class="{ 'is-target-cell': expanded && current === rowIndex && (mobile || editingAction) && activeSlot === column.slots[0], 'is-empty-slot': !column.name }"><button type="button" class="battle-cell-button battle-action-cell" :disabled="!column.name" :aria-label="`编辑第${rowIndex + 1}回合${column.position}号位${column.merged ? column.name : ''}动作`" :aria-expanded="expanded && current === rowIndex" aria-controls="battle-action-detail" @click="selectCell(rowIndex, column.slots[0], $event)"><span v-if="!row.entries[index].length" :class="column.name ? 'battle-cell-empty' : 'battle-empty-value'">{{ column.name ? '+' : '—' }}</span><span v-for="action in row.entries[index]" :key="action.order" class="battle-action-mark" :data-order="action.order" :class="{ 'is-box': action.box, 'is-plain': !action.box && targetPlain(action.target) }" :style="action.box || targetPlain(action.target) ? null : { background: TARGET_COLORS[action.target], '--mark-color': TARGET_COLORS[action.target] }"><b>{{ action.order }}{{ action.symbol }}</b><span v-if="!action.box && !targetPlain(action.target)" class="sr-only">打{{ targetName(action.target) }}</span></span></button></td>
              <td v-if="!mobile && expanded && current === rowIndex" class="battle-remark-editor" :rowspan="matrixActions.length + 1">
                <Teleport defer to="#battle-external-remark" :disabled="!outsideMatrix">
                  <textarea :ref="setRemark" v-model="round.remark" data-round-tool="remark" :aria-label="`第${current + 1}回合备注`" :rows="outsideMatrix ? 2 : matrixActions.length * 2 + 1" maxlength="2000" placeholder="控血、重开条件，或需要特别注意的操作"></textarea>
                </Teleport>
              </td>
              <td v-else><button type="button" class="battle-cell-button battle-remark-cell" :aria-label="`编辑第${rowIndex + 1}回合备注`" @click="selectCell(rowIndex, slot, $event, true)"><span v-if="row.remark">{{ row.remark }}</span><span v-else class="battle-cell-empty">+</span></button></td>
            </tr>
            <template v-if="!mobile && expanded && current === rowIndex">
              <tr v-for="(item, actionIndex) in matrixActions" :key="item.type" class="battle-action-input-row" :class="{ 'is-last': actionIndex === matrixActions.length - 1 }" :aria-label="`${editingAction ? `修改第${editing + 1}步` : '记录'}${item.label}`">
                <td></td>
                <td v-for="column in displayColumns" :key="column.slots[0]" :class="{ 'is-empty-slot': !column.name }"><button v-if="item.type !== 'sp' || columnHasSpecial(column)" v-bind="actionButtonAttrs(column, item)" type="button" class="battle-record-action" @click="recordCell(column, item.type)"><b aria-hidden="true">{{ item.symbol }}</b><span>{{ item.label }}</span></button></td>
              </tr>
            </template>
            <!-- 手机端隐藏备注列，有备注的回合在行下显示一条贯穿整行的备注带（与操作图一致）；桌面端由 CSS 隐藏，仍用备注列。 -->
            <tr v-if="row.remark" class="battle-remark-row" :class="{ 'battle-row-current': expanded && current === rowIndex, 'is-alt': rowIndex % 2 === 1 }"><td :colspan="displayColumns.length + (mobile ? 1 : 2)"><button type="button" class="battle-remark-band" :aria-label="`第${rowIndex + 1}回合备注：${row.remark}，点按编辑`" @click="selectCell(rowIndex, slot, $event)">{{ row.remark }}</button></td></tr>
            <!-- 同一份编辑区随可用宽度移入矩阵外或手机底栏。 -->
            <EditorRow v-if="expanded && current === rowIndex">
            <Teleport defer :to="mobile ? '#battle-mobile-panel-body' : '#battle-external-detail'" :disabled="!mobile && !outsideMatrix">
            <section id="battle-action-detail" :ref="setSection" class="battle-inline-editor battle-inline-footer" aria-label="当前回合编辑">
              <Teleport defer to="#battle-editor-top" :disabled="mobile || outsideMatrix">
              <header class="battle-inline-heading">
                <h3 :ref="setHeading" tabindex="-1">第 {{ current + 1 }} 回合</h3>
              </header>

              <div v-show="!panelForm" class="battle-sequence">
                <div class="battle-sequence-head">
                  <span v-if="!mobile || !round.actions.length">出手顺序</span>
                  <div v-if="mobile" class="battle-round-tools" role="group" aria-label="回合操作">
                    <button type="button" data-round-tool="undo" aria-label="撤回最后一步" title="撤回最后一步" :disabled="!round.actions.length" @click="undoLast"><Undo2 :size="18" aria-hidden="true" /></button>
                    <button type="button" data-round-tool="interaction" :aria-label="`${BATTLE_INTERACTION.label}（${BATTLE_INTERACTION.symbol}）`" :aria-pressed="editingAction ? isBattleInteraction(editingAction) : undefined" :disabled="!editingAction && round.actions.length >= 50" @click="recordInteraction">{{ BATTLE_INTERACTION.symbol }}</button>
                    <button :ref="setNoteButton" type="button" :aria-label="round.remark ? '编辑备注（已有备注）' : '编辑备注'" :title="round.remark ? '编辑备注（已有备注）' : '编辑备注'" @click="openNote"><NotebookPen :size="18" aria-hidden="true" /><i v-if="round.remark" aria-hidden="true"></i></button>
                  </div>
                </div>
                <ol v-if="round.actions.length" class="battle-sequence-chips" aria-label="本回合出手顺序">
                  <li v-for="(action, index) in round.actions" :key="index">
                    <button type="button" :class="{ 'is-targeted': !isBattleInteraction(action) && !targetPlain(action.target) }" :style="!isBattleInteraction(action) && !targetPlain(action.target) ? { background: TARGET_COLORS[action.target], '--mark-color': TARGET_COLORS[action.target] } : null" :aria-pressed="editing === index" :aria-label="`第${index + 1}步：${stepText(action)}，点按修改`" @click="toggleEdit(index)">
                      <b>{{ index + 1 }}</b><template v-if="isBattleInteraction(action)"><span>{{ BATTLE_INTERACTION.label }}</span><strong>{{ BATTLE_INTERACTION.symbol }}</strong></template>
                      <template v-else><span>{{ actorName(action.slot) }}</span><strong>{{ actionSymbol(action.type) }}</strong></template>
                    </button>
                  </li>
                </ol>
                <div v-if="editingAction" class="battle-step-tools" role="group" :aria-label="`修改第${editing + 1}步：下方选择会直接改这一步`">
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
                <div v-if="mobile" class="battle-composer-row battle-composer-ring">
                  <div class="battle-enemy-controls">
                    <span class="battle-composer-label">目标</span>
                    <button v-if="mobile" :ref="setEnemyButton" type="button" class="battle-enemy-settings" :aria-expanded="renaming" aria-controls="battle-target-fields" @click="openEnemySettings">敌方设置</button>
                  </div>
                  <BattleTargetRing :names="targets.map((_, i) => targetName(i))" :present="presentTargets" :active="activeTarget ?? target" :plain-index="usage.main" :disabled="activeSlot === BOX" @select="pickTarget" />
                </div>
                <div v-if="mobile" class="battle-composer-row battle-composer-grid" :style="{ '--battle-slot-count': displayColumns.length }" role="group" :aria-label="editingAction ? `修改第${editing + 1}步动作` : '记录动作'">
                  <span class="battle-composer-label" aria-hidden="true"></span>
                  <span v-for="column in displayColumns" :key="column.slots[0]" class="battle-grid-heading">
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
                <p v-else-if="!editingAction && round.actions.length >= 50" class="battle-hint">本回合已达 50 个动作上限。</p>
              </div>

              <label v-if="mobile" v-show="noteMode" class="battle-round-note">第 {{ current + 1 }} 回合备注<textarea v-model="round.remark" data-round-tool="remark" :aria-label="`第${current + 1}回合备注`" rows="2" maxlength="2000" placeholder="控血、重开条件，或需要特别注意的操作"></textarea></label>
              <button v-if="mobile && noteMode" type="button" class="battle-note-done" @click="finishNote">完成</button>
              <div v-if="!mobile" class="battle-round-nav">
                <button type="button" class="touch-target" :disabled="current === 0" data-nav="prev" @click="goRound(current - 1, 'prev')"><ChevronLeft :size="15" aria-hidden="true" />上一回合</button>
                <button v-if="current < rounds.length - 1" type="button" class="touch-target" data-nav="next" @click="goRound(current + 1, 'next')">下一回合<ChevronRight :size="15" aria-hidden="true" /></button>
                <button v-else type="button" class="touch-target" :disabled="rounds.length >= 50" :title="rounds.length >= 50 ? '已达 50 回合上限' : undefined" @click="addRound">新增下一回合<Plus :size="15" aria-hidden="true" /></button>
                <button type="button" class="battle-collapse" @click="close">收起<ChevronUp :size="15" aria-hidden="true" /></button>
              </div>
              <div v-if="!mobile" class="battle-sequence-tools"><span v-if="round.actions.length >= LIMIT_HINT">{{ round.actions.length }} / 50 个动作</span><button type="button" data-round-tool="copy" aria-haspopup="dialog" :aria-expanded="copyOpen" :aria-controls="copyOpen ? 'battle-copy-form' : undefined" :disabled="rounds.length >= 50" @click="copyOpen ? closeCopy() : openCopy($event)"><Copy :size="14" aria-hidden="true" />复制回合</button><button type="button" :disabled="rounds.length === 1" @click="removeRound"><Trash2 :size="14" aria-hidden="true" />删除本回合</button></div>
            </section>
            </Teleport>
            </EditorRow>
          </template>
        </tbody>
      </table>
    </div>
    <p v-if="overflowing" class="battle-scroll-hint">左右滑动查看五位密探；点击单元格开始记录。</p>
    <div class="battle-round-toolbar">
      <button type="button" :disabled="rounds.length >= 50" @click="addRound"><Plus :size="16" aria-hidden="true" />新增回合</button>
      <div v-if="!mobile" class="battle-round-symbols">
        <span>符号</span> <span><b>数字</b> 出手顺序</span>
        <span v-for="item in legendActions" :key="item.type"> · <b>{{ item.symbol }}</b> {{ item.label }}</span>
        <span> · <b>{{ BATTLE_INTERACTION.symbol }}</b> {{ BATTLE_INTERACTION.label }}</span>
      </div>
      <span v-if="rounds.length >= LIMIT_HINT">{{ rounds.length >= 50 ? '已达 50 回合上限' : `${rounds.length} / 50 回合` }}</span>
    </div>
    <!-- 面板不锁页面滚动，仍可点表格其它回合直接切换。 -->
    <div v-if="expanded" ref="panel" class="battle-mobile-panel">
      <div id="battle-mobile-panel-body"></div>
      <div v-show="!panelForm" class="battle-round-dock" role="group" aria-label="回合切换">
        <button type="button" aria-label="上一回合" title="上一回合" :disabled="current === 0" @click="dockNav(-1)"><ChevronLeft :size="16" aria-hidden="true" /></button>
        <button ref="roundMenuButton" type="button" class="battle-round-dock-title" aria-haspopup="menu" :aria-expanded="roundMenuOpen" :aria-label="`第${current + 1}回合操作`" @click="roundMenuOpen = !roundMenuOpen"><b aria-live="polite">第 {{ current + 1 }} 回合</b><small>{{ round.actions.length }} 步</small><component :is="roundMenuOpen ? ChevronDown : ChevronUp" :size="12" aria-hidden="true" /></button>
        <button type="button" :class="{ 'battle-round-dock-add': atLast }" :aria-label="atLast ? '新回合' : '下一回合'" :title="atLast ? '新回合' : '下一回合'" :disabled="atLast && rounds.length >= 50" @click="dockNav(1)"><component :is="atLast ? Plus : ChevronRight" :size="16" aria-hidden="true" /><span v-if="atLast">新回合</span></button>
        <button type="button" class="battle-round-dock-close" aria-label="返回表格" @click="close"><ChevronDown :size="18" aria-hidden="true" /><span>返回<span class="battle-round-dock-close-detail">表格</span></span></button>
        <button type="button" class="battle-primary battle-round-export" aria-label="生成操作图" :disabled="exportDisabled" @click="emit('export', $event.currentTarget)"><Download :size="16" aria-hidden="true" />生成图</button>
        <div v-if="roundMenuOpen" ref="roundMenu" class="battle-round-menu" role="menu" :aria-label="`第${current + 1}回合操作`">
          <button type="button" role="menuitem" aria-haspopup="dialog" :disabled="rounds.length >= 50" @click="openCopy">复制回合…</button>
          <button type="button" role="menuitem" class="battle-round-delete" :disabled="rounds.length === 1" @click="roundMenuOpen = false; removeRound()">删除本回合</button>
        </div>
      </div>
    </div>
    <Teleport v-if="copyOpen" :to="mobile ? '#battle-mobile-panel-body' : recorder">
      <form id="battle-copy-form" ref="copyForm" class="battle-copy-form" :class="{ 'battle-copy-popover': !mobile }" role="dialog" aria-labelledby="battle-copy-title" :style="mobile ? null : copyPosition" @submit.prevent="copyRounds">
        <h3 id="battle-copy-title" ref="copyHeading" tabindex="-1">复制回合</h3>
        <div class="battle-copy-field">
          <span>复制</span>
          <div class="battle-copy-range">
            第 <select :value="copy.from" aria-label="起始回合" @change="alignCopyRange('from', $event)"><option v-for="n in rounds.length" :key="n" :value="n">{{ n }}</option></select>
            至 <select :value="copy.to" aria-label="结束回合" @change="alignCopyRange('to', $event)"><option v-for="n in rounds.length" :key="n" :value="n">{{ n }}</option></select> 回合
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
        <div v-if="!atLast" class="battle-copy-field">
          <span>放到</span>
          <div class="battle-copy-placement" role="group" aria-label="放到">
            <button type="button" class="touch-target" :aria-pressed="!copy.atEnd" @click="copy.atEnd = false">第 {{ current + 1 }} 回合后</button>
            <button type="button" class="touch-target" :aria-pressed="copy.atEnd" @click="copy.atEnd = true">末尾</button>
          </div>
        </div>
        <label class="battle-copy-check"><input v-model="copy.remarks" type="checkbox">同时复制备注</label>
        <p class="battle-copy-summary" :class="{ 'is-error': copyError }" role="status">
          <template v-if="copyError">{{ copyError }}</template>
          <template v-else>将在{{ copy.atEnd ? '末尾' : `第 ${current + 1} 回合后` }}新增 <b>{{ roundRange(copyAt, copyCount) }}</b>，共 {{ rounds.length + copyCount }} / 50 回合</template>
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
import { computed, h, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ArrowLeft, ArrowRight, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Copy, Download, NotebookPen, Pencil, Plus, Trash2, Undo2 } from '@lucide/vue'
import BattleTargetRing from './BattleTargetRing.vue'
import { BATTLE_ACTIONS, BATTLE_INTERACTION, BATTLE_MAIN_TARGET, BATTLE_STARTER_SLOTS, TARGET_COLORS, battleColumnEntries, battleDisplayColumns, battleOperatorHasSpecial, battleOperatorId, battleRoundRows, battleTargetUsage, isBattleInteraction } from '../../utils/battleImages.js'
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
const current = ref(0), slot = ref(0), target = ref(2), expanded = ref(false), renaming = ref(false)
const { isPhone: mobile, isTablet } = useViewportTier()
const recorder = ref(null), panel = ref(null), noteMode = ref(false)
const copyOpen = ref(false), copyForm = ref(null), copyHeading = ref(null), copyConfirm = ref(null), copyPosition = ref(null)
const copy = ref({ from: 1, to: 1, times: 1, atEnd: false, remarks: false })
const copiedBatch = ref(null)
let copyTrigger, copyUndoTimer
const panelForm = computed(() => mobile.value && (noteMode.value || renaming.value || copyOpen.value))
const enemyHeading = ref(null), desktopEnemy = ref(null), desktopEnemyButton = ref(null)
const roundMenuOpen = ref(false), roundMenu = ref(null), roundMenuButton = ref(null)
const EditorRow = (_, { slots }) => mobile.value ? slots.default() : h('tr', { class: 'battle-editor-row', hidden: outsideMatrix.value }, [h('td', { colspan: displayColumns.value.length + 2 }, slots.default())])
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
// 回合数、动作数接近上限才显示计数，平时不占位置。
const LIMIT_HINT = 40
// 编辑区在 v-for 行内渲染，用函数 ref 取唯一的标题与区块元素。
let headingEl = null, sectionEl = null, noteButton = null, enemyButton = null, remarkEl = null
let noteViewportCleanup = null
function clearNoteViewportListener() {
  noteViewportCleanup?.()
  noteViewportCleanup = null
}
const setHeading = el => { headingEl = el }, setSection = el => { sectionEl = el }, setNoteButton = el => { noteButton = el }
const setEnemyButton = el => { enemyButton = el }
const setRemark = el => { remarkEl = el }
// editing：正在修改的步骤序号；null 表示密探/目标/动作按钮用于追加新动作。
const editing = ref(null), removed = ref(null)
const scroller = ref(null), overflowing = useHorizontalOverflow(scroller)
const tableHead = ref(null)
defineExpose({ tableHead, overflowing, displayColumns, filledColumnCount, portraits })
const outsideMatrix = computed(() => !mobile.value && overflowing.value)
const rows = computed(() => battleRoundRows(props.rounds, starters.value).map(row => ({
  ...row,
  entries: displayColumns.value.map(column => battleColumnEntries(row, column)),
})))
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
const columnHasSpecial = column => column.operators.some(battleOperatorHasSpecial) || (editingAction.value?.type === 'sp' && activeSlot.value === column.slots[0])
const matrixActions = computed(() => ['ultimate', 'attack', 'defense', 'sp'].filter(type => type !== 'sp' || displayColumns.value.some(columnHasSpecial)).map(type => BATTLE_ACTIONS.find(item => item.type === type)))
const legendActions = computed(() => BATTLE_ACTIONS.filter(item => item.type !== 'sp' || starters.value.some(battleOperatorHasSpecial) || props.rounds.some(round => round.actions.some(action => action.type === 'sp'))))
const activeTarget = computed(() => editingAction.value ? editingAction.value.target : target.value)
const removedHere = computed(() => removed.value && removed.value.round === round.value)
const atLast = computed(() => current.value >= props.rounds.length - 1)
const copySpan = computed(() => copy.value.to - copy.value.from + 1)
const copyCount = computed(() => copySpan.value * copy.value.times)
const copyAt = computed(() => copy.value.atEnd ? props.rounds.length : current.value + 1)
const copyRemaining = computed(() => 50 - props.rounds.length)
const copyMaxTimes = computed(() => Math.max(1, Math.floor(copyRemaining.value / copySpan.value)))
const copySource = computed(() => props.rounds.slice(copy.value.from - 1, copy.value.to))
const copyError = computed(() => {
  if (copyCount.value > copyRemaining.value) return `超出 50 回合上限：还能再加 ${Math.max(0, copyRemaining.value)} 回合，请缩小范围${copy.value.times > 1 ? '或减少次数' : ''}`
  if (!copySource.value.some(item => item.actions.length || item.remark?.trim())) return '所选回合是空的'
  return ''
})
const roundRange = (index, count) => `第 ${index + 1}${count > 1 ? `–${index + count}` : ''} 回合`
const copyUndoIndex = computed(() => {
  const batch = copiedBatch.value
  if (!batch) return -1
  const index = props.rounds.indexOf(batch.rounds[0])
  return index >= 0 && batch.rounds.every((item, i) => props.rounds[index + i] === item && JSON.stringify(item) === batch.signatures[i]) ? index : -1
})
const canUndoCopy = computed(() => copyUndoIndex.value >= 0)
const copyNotice = computed(() => copiedBatch.value ? `已新增${roundRange(copiedBatch.value.index, copiedBatch.value.rounds.length)}` : '')
watch(canUndoCopy, valid => { if (!valid) copiedBatch.value = null })
watch(round, () => { editing.value = null; noteMode.value = false; roundMenuOpen.value = false; copyOpen.value = false })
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
  if (!mobile.value) renaming.value = false
  copyOpen.value = false
})
watch([copyOpen, mobile], ([open, phone], _, onCleanup) => {
  if (!open || phone) return
  window.addEventListener('scroll', placeCopy, true)
  window.addEventListener('resize', placeCopy)
  onCleanup(() => {
    window.removeEventListener('scroll', placeCopy, true)
    window.removeEventListener('resize', placeCopy)
  })
})
watch([copySpan, copyError, atLast], placeCopy, { flush: 'post' })
watch(() => round.value?.actions.length, () => { if (editing.value !== null && !editingAction.value) editing.value = null })
watch([mobile, outsideMatrix], async ([phone], [wasPhone]) => {
  const focused = document.activeElement
  const tool = focused?.dataset?.roundTool
  if (phone !== wasPhone) {
    copyOpen.value = false
    noteMode.value = phone && tool === 'remark'
    renaming.value = false
    roundMenuOpen.value = false
    if (phone && expanded.value) recordingScrollY = window.scrollY
  }
  if (!expanded.value || !recorder.value?.contains(focused)) return
  await nextTick()
  if (document.activeElement !== document.body || !expanded.value) return
  const replacement = tool && recorder.value?.querySelector(`[data-round-tool="${tool}"]:not(:disabled)`)
  const target = focused.getClientRects().length ? focused : replacement || headingEl
  target?.focus({ preventScroll: true })
})
watch([() => round.value?.actions.length, editing, current, mobile, expanded], async () => {
  if (!mobile.value || !expanded.value) return
  await nextTick()
  keepCurrentRowVisible()
  const chips = sectionEl?.querySelector('.battle-sequence-chips')
  const chip = editing.value === null ? chips?.lastElementChild : chips?.children[editing.value]
  if (chip) chips.scrollTo?.({ left: chip.offsetLeft, behavior: 'auto' })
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
  if (!expanded.value || !recorder.value || recorder.value.style.display === 'none') return
  if (roundMenuOpen.value) {
    event.preventDefault()
    roundMenuOpen.value = false
    roundMenuButton.value?.focus({ preventScroll: true })
    return
  }
  if (event.repeat) return
  event.preventDefault()
  close()
}
onMounted(() => {
  document.addEventListener('pointerdown', onMenuPointerdown)
  document.addEventListener('keydown', onRecorderKeydown)
  // 桌面编辑区随可见宽度贴左，不跟表格一起滑出视口。
  const el = scroller.value
  if (!el || typeof ResizeObserver !== 'function') return
  viewObserver = new ResizeObserver(() => el.style.setProperty('--battle-view-width', `${el.clientWidth}px`))
  viewObserver.observe(el)
})
// 草稿替换会按 revision 重建本组件，卸载时撤销录入状态，避免页面生成栏一直隐藏。
onBeforeUnmount(() => { alive = false; clearTimeout(copyUndoTimer); clearNoteViewportListener(); document.removeEventListener('pointerdown', onMenuPointerdown); document.removeEventListener('keydown', onRecorderKeydown); viewObserver?.disconnect(); panelObserver?.disconnect(); panelOwner?.style.removeProperty('--battle-panel-height'); if (expanded.value) emit('recording', false) })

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
  current.value = row; slot.value = leftSlot(position); editing.value = null; noteMode.value = false; expanded.value = true
  await nextTick()
  if (!mobile.value && focusRemark) {
    remarkEl?.focus({ preventScroll: true })
    remarkEl?.scrollIntoView?.({ block: 'nearest', inline: 'nearest', behavior: 'auto' })
  } else if (outsideMatrix.value && event) {
    headingEl?.focus({ preventScroll: true })
    scroller.value?.querySelector('tr.battle-row-current')?.scrollIntoView?.({ block: 'nearest', inline: 'nearest', behavior: 'auto' })
  } else revealHeading()
}
function revealHeading(focusEl = headingEl) {
  focusEl?.focus({ preventScroll: true })
  // 手机把当前回合行滚到吸顶表头下方，底部面板保持可见。
  const row = mobile.value && scroller.value?.querySelector('tr.battle-row-current')
  if (row) row.scrollIntoView?.({ block: 'start', behavior: 'auto' })
  else if (!mobile.value) headingEl?.scrollIntoView?.({ block: 'nearest', behavior: 'auto' })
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
  expanded.value = false; editing.value = null; noteMode.value = false; renaming.value = false
  await nextTick()
  if (mobile.value) window.scrollTo(0, recordingScrollY)
  // 备注按钮会被替换，跨档时原入口也可能隐藏。
  const remark = !mobile.value && opener?.classList.contains('battle-remark-cell')
  const fallbackLabel = `编辑第${current.value + 1}回合${remark ? '备注' : ''}`
  const focusEl = opener?.getClientRects().length ? opener : scroller.value?.querySelector(`[aria-label="${fallbackLabel}"]`)
  focusEl?.focus({ preventScroll: true })
}
async function openNote() {
  clearNoteViewportListener()
  noteMode.value = true
  await nextTick()
  if (!alive || !noteMode.value) return
  const textarea = sectionEl?.querySelector('textarea')
  if (!mobile.value) {
    textarea?.focus({ preventScroll: true })
    return
  }
  const viewport = window.visualViewport
  if (viewport && textarea) {
    const onResize = () => {
      clearNoteViewportListener()
      if (textarea.getBoundingClientRect().bottom > viewport.offsetTop + viewport.height) textarea.scrollIntoView({ block: 'nearest' })
    }
    noteViewportCleanup = () => viewport.removeEventListener('resize', onResize)
    viewport.addEventListener('resize', onResize, { once: true })
  }
  textarea?.focus()
}
async function finishNote() {
  noteMode.value = false
  await nextTick(); (noteButton || headingEl || panel.value?.querySelector('button:not(:disabled)'))?.focus({ preventScroll: true })
}
// 换回合时编辑区随行移动，按钮会重建：焦点回到新位置的同一按钮，便于连续翻回合。
async function goRound(index, nav) {
  if (index < 0 || index >= props.rounds.length) return
  current.value = index
  await nextTick()
  revealHeading(sectionEl?.querySelector(`[data-nav="${nav}"]:not(:disabled)`) || headingEl)
}
// 回合栏不随编辑区重建，翻回合后焦点留在栏内同一按钮；最后一回合时“下一回合”变为新增回合。
async function dockNav(offset) {
  const index = current.value + offset
  if (index >= props.rounds.length) { if (props.rounds.length < 50) props.rounds.push({ actions: [], remark: '' }); else return }
  if (index < 0) return
  current.value = index; editing.value = null
  await nextTick()
  const focused = typeof document !== 'undefined' ? document.activeElement : null
  revealHeading(focused?.closest?.('.battle-round-dock') && !focused.disabled ? null : panel.value?.querySelector('.battle-round-dock button:not(:disabled)') || headingEl)
}
function toggleEdit(index) { editing.value = editing.value === index ? null : index }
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
    flashAddedAction()
  }
}
async function flashAddedAction() {
  const addedRound = round.value, order = addedRound.actions.length, action = addedRound.actions[order - 1]
  await nextTick()
  if (!alive || round.value !== addedRound || addedRound.actions[order - 1] !== action || window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches) return
  const mark = scroller.value?.querySelector(`tr.battle-row-current .battle-action-mark[data-order="${order}"]`)
  mark?.animate?.([
    { outline: '2px solid var(--battle-accent)', outlineOffset: '2px' },
    { outline: '2px solid transparent', outlineOffset: '2px' },
  ], { duration: 600, easing: 'ease-out' })
}
function moveEditing(offset) {
  const from = editing.value
  if (from !== null && moveBattleAction(round.value.actions, from, from + offset)) editing.value = from + offset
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
  if (props.rounds.length >= 50) return
  props.rounds.push({ actions: [], remark: '' })
  selectCell(props.rounds.length - 1, slot.value)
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
    right: `${document.documentElement.clientWidth - anchor.right}px`,
    top: opensAbove ? 'auto' : `${Math.max(anchor.bottom, top) + 8}px`,
    bottom: opensAbove ? `${Math.max(0, viewport - anchor.top) + 8}px` : 'auto',
    maxHeight: `${Math.max(0, opensAbove ? above : below)}px`,
  }
}
async function openCopy(event) {
  if (props.rounds.length >= 50) return
  copyTrigger = mobile.value ? roundMenuButton.value : event.currentTarget
  roundMenuOpen.value = false
  copy.value = { from: current.value + 1, to: current.value + 1, times: 1, atEnd: false, remarks: false }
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
  const index = copyAt.value
  const added = Array.from({ length: copy.value.times }, () => copySource.value.map(item => ({
    actions: item.actions.map(action => ({ ...action })),
    remark: copy.value.remarks ? item.remark : '',
  }))).flat()
  props.rounds.splice(index, 0, ...added)
  copiedBatch.value = { index, source: round.value, rounds: props.rounds.slice(index, index + added.length), signatures: added.map(item => JSON.stringify(item)) }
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
  const selected = round.value, signature = JSON.stringify(selected)
  if (!await dialog.confirm({ title: '删除本回合？', message: '本回合动作与备注将删除，后续回合会重新编号。', type: 'danger', confirmText: '删除回合' })) return
  if (!alive || round.value !== selected || JSON.stringify(selected) !== signature) return
  props.rounds.splice(current.value, 1)
  current.value = Math.min(current.value, props.rounds.length - 1)
  await nextTick(); revealHeading()
}
</script>

<style scoped>
@media (hover: none), (pointer: coarse) {
  /* 避免热区覆盖表内的撤回按钮或换行的回合导航。 */
  .battle-record-tools-row .touch-target::after,
  .battle-round-nav .touch-target::after {
    height: max(100%, var(--control-h));
  }
}
</style>
