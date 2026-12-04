<template>
  <section ref="sheet" class="battle-sheet" :class="['is-' + kind, { 'is-wide': wideTeam }]" :style="wideTeam ? { '--team-columns': model.operators.length } : null" data-theme="light">
    <img class="sheet-bamboo" :src="decorationUrl('bamboo')" alt="" aria-hidden="true" />
    <img class="sheet-mountains" :src="decorationUrl('mountains')" alt="" aria-hidden="true" />
    <header class="sheet-heading">
      <img class="sheet-logo" :src="brandLogoUrl" alt="YuanHub" width="64" height="64" />
      <div class="sheet-category"><span>{{ model.game }}</span><i aria-hidden="true">·</i><span>{{ kind === 'team' ? '上阵密探' : '战斗操作' }}</span></div>
      <h1>{{ model.title || (kind === 'team' ? '配队方案' : '战斗操作记录') }}</h1>
      <p v-if="model.author">攻略作者 / {{ model.author }}</p>
      <div v-if="kind === 'actions'" class="sheet-action-key">
        <span><b class="action-order">1</b>出手顺序</span>
        <span v-for="item in usedActions" :key="item.type"><i class="action-symbol" :class="ARROW_CLASS[item.symbol]" aria-hidden="true"><template v-if="ARROW_CLASS[item.symbol]"><span class="arrow-shaft"></span><span class="arrow-head"></span></template><template v-else>{{ item.symbol }}</template></i>{{ item.label }}</span>
        <template v-if="multiTarget">
          <i class="sheet-action-sep" aria-hidden="true"></i>
          <div class="sheet-target-ring" role="group" aria-label="敌方站位">
            <span v-for="index in presentTargets" :key="index" class="sheet-target" :data-position="index" :class="{ 'is-main': index === mainTarget, 'is-unused': index !== mainTarget && !targetUsage.used.includes(index) }" :style="targetUsage.used.includes(index) && index !== mainTarget ? targetStyle(index) : null">
              <span v-if="index === mainTarget || targetUsage.used.includes(index)" :title="model.targets[index]">{{ battleTargetShortName(model.targets[index]) }}</span>
            </span>
          </div>
        </template>
      </div>
    </header>
    <div class="team-board" :class="{ 'action-board': kind === 'actions', 'is-simple': simple }" :style="boardStyle">
      <div v-if="kind === 'actions'" class="team-board-label action-corner">回合</div>
      <template v-if="remarksOnRight">
        <div class="team-card" :style="{ gridColumn: remarkColumn }" aria-hidden="true"></div>
        <div class="team-board-label action-corner action-remark-head" :style="{ gridColumn: remarkColumn }">备注<i class="action-remark-head-line" aria-hidden="true"></i></div>
      </template>
      <article v-for="(column, index) in displayColumns" :key="'card-' + column.slots[0]" class="team-card" :class="{ 'is-empty': !column.name, 'is-idle': idleSlots[index] }" :style="{ gridColumn: index + 2 }" :data-prof="column.operators[0].prof" :data-slot="column.slots[0]">
        <ExportCardFrame class="team-card-frame" />
      </article>
      <header v-for="(column, index) in displayColumns" :key="'head-' + column.slots[0]" class="team-card-head" :class="{ 'is-empty': !column.name, 'is-idle': idleSlots[index], 'is-merged': column.merged }" :style="{ gridColumn: index + 2 }" :data-prof="column.operators[0].prof" :data-slot="column.slots[0]">
        <template v-if="!simple">
          <div v-for="(operator, portraitIndex) in column.operators" :key="portraitIndex" class="box-image-portrait" data-battle-portrait aria-hidden="true">
            <img v-if="portraitUrls.has(operator.id)" :src="portraitUrls.get(operator.id)" data-battle-optional alt="" width="391" height="285" />
            <span class="team-card-initial">{{ operator.name ? Array.from(operator.name)[0] : '空' }}</span>
          </div>
        </template>
        <img v-if="kind === 'team' && profIcon(column.operators[0].prof)" class="team-card-prof" :src="profIcon(column.operators[0].prof)" :alt="column.operators[0].prof + '属性'" width="26" height="26" />
        <h3 v-if="simple" class="action-card-name">{{ column.name || '未指定' }}</h3>
        <h3 v-else class="team-card-name" :class="nameClass(column.name)" :aria-label="column.name || '未指定'"><span v-for="(char, i) in Array.from(column.name || '未指定')" :key="i" aria-hidden="true">{{ char }}</span></h3>
      </header>
      <template v-if="kind === 'team'"><template v-for="(row, rowIndex) in teamRows" :key="row.key">
        <div v-if="row.type !== 'stat'" class="team-stack-row" :class="{ 'is-last': rowIndex === teamRows.length - 1 }" :style="{ gridRow: rowIndex + 2, '--stack-row': rowIndex + 2, '--stack-lines': row.lines }">
          <div class="team-board-label" :class="row.key"><span>{{ row.label }}</span></div>
          <div v-for="(operator, index) in model.operators" :key="index" class="team-card-cell" :class="[row.key, { 'is-alt': rowIndex % 2 }]" :style="{ gridColumn: index + 2 }" :data-slot="index" :data-stat="row.key">
            <div v-if="row.type === 'huaji'" class="team-stack-content">
              <template v-if="operator.huajiProgress">
                <span class="team-card-stars" role="img" :aria-label="operator.huajiProgress.stars + '星'"><ExportStar v-for="star in operator.huajiProgress.stars" :key="star" /></span>
                <small v-if="operator.huajiProgress.awakened" class="team-card-awakened">觉醒</small>
                <small v-else-if="operator.huajiProgress.nodes != null">{{ operator.huajiProgress.nodes }} 节点</small>
              </template>
              <span v-else-if="operator.huaji" class="team-card-note">{{ operator.huaji }}</span>
            </div>
            <div v-else-if="row.type === 'disc'" class="team-stack-content"><em v-for="term in operator.discTerms[row.key]" :key="term.name" class="box-image-term" :class="discClass[term.color]"><span>{{ term.label }}</span></em></div>
            <div v-else class="team-stack-content">
              <span v-if="operator.starStones[row.key].some(Boolean)" class="team-card-stones"><template v-for="(stone, slot) in operator.starStones[row.key].filter(Boolean)" :key="slot"><em class="team-card-stone">{{ stone.name }}</em><small>{{ stone.label.length > stone.name.length ? stone.label.slice(stone.name.length) + '级' : '' }}</small></template></span>
              <span v-if="row.key === 'support' && operator.starStones.other.length" class="team-card-note">{{ operator.starStones.other.join('\n') }}</span>
            </div>
          </div>
        </div>
        <template v-else>
          <div class="team-board-label" :style="{ gridRow: rowIndex + 2 }">{{ row.label }}</div>
          <div v-for="(operator, index) in model.operators" :key="index" class="team-card-cell" :class="[row.key, { 'is-alt': rowIndex % 2 }]" :style="{ gridColumn: index + 2, gridRow: rowIndex + 2 }" :data-slot="index" :data-stat="row.key"><strong class="team-card-value">{{ operator[row.key] }}</strong></div>
        </template>
      </template></template>
      <template v-else><template v-for="(item, rowIndex) in actionRows" :key="item.key">
        <div v-if="item.labelSpan" class="team-board-label action-round-label" :class="{ 'is-alt': item.alt, 'is-signed': item.signed, 'is-wide-number': item.signed && item.row.round >= 10 }" :style="{ gridRow: `${rowIndex + 2} / span ${item.labelSpan}` }"><strong>{{ item.row.round }}</strong></div>
        <!-- 拆行回合：备注在下时，每行在回合号列右缘贴一个圈码，与该行等高居中；标题和备注按编号收在回合末尾。 -->
        <span v-if="item.type === 'round' && item.sign" class="action-line-sign" :style="{ gridRow: rowIndex + 2 }">{{ item.sign }}</span>
        <template v-if="item.type === 'round'">
          <div v-for="(entries, columnIndex) in item.entries" :key="columnIndex" class="team-card-cell action-cell" :class="{ 'is-alt': item.alt, 'is-last': item.last, 'is-joined': item.row.line > 1 }" :style="{ gridColumn: columnIndex + 2, gridRow: rowIndex + 2 }">
            <span v-for="entry in entries" :key="entry.order" class="action-chip" :class="{ 'is-plain': plainEntry(entry) }" :style="plainEntry(entry) ? null : targetStyle(entry.target)"><b class="action-order">{{ entry.order }}</b><i class="action-symbol" :class="ARROW_CLASS[entry.symbol]"><template v-if="ARROW_CLASS[entry.symbol]"><span class="arrow-shaft"></span><span class="arrow-head"></span></template><template v-else>{{ entry.symbol }}</template></i></span>
          </div>
          <div v-if="remarksOnRight" class="team-card-cell action-cell action-remark-cell" :class="{ 'is-alt': item.alt, 'is-last': item.last, 'is-joined': item.row.line > 1, 'has-label': item.row.label }" :style="{ gridColumn: remarkColumn, gridRow: rowIndex + 2 }"><strong v-if="item.row.label" :class="{ 'action-note-title': item.row.lineCount > 1 }">{{ item.row.label }}</strong><span v-if="item.row.remark" :class="{ 'action-note-body': item.row.lineCount > 1 }">{{ item.row.remark }}</span></div>
        </template>
        <template v-else>
          <div v-if="item.notes" class="action-remark is-group" :class="{ 'is-alt': item.alt, 'is-last': item.last }" :style="{ gridRow: rowIndex + 2 }">
            <template v-for="note in item.notes" :key="note.sign"><strong class="action-note-title"><i class="action-line-sign">{{ note.sign }}</i>{{ note.label }}</strong><span class="action-note-body">{{ note.remark }}</span></template>
          </div>
          <p v-else class="action-remark" :class="{ 'is-alt': item.alt, 'is-last': item.last }" :style="{ gridRow: rowIndex + 2 }"><span>{{ item.row.label || '备注' }}</span>{{ item.row.remark }}</p>
          <div v-for="columnNumber in displayColumns.length" :key="columnNumber" class="action-remark-rail" :class="{ 'is-last': item.last, 'is-before-joined': item.row.line < item.row.lineCount }" :style="{ gridColumn: columnNumber + 1, gridRow: rowIndex + 2 }" aria-hidden="true"></div>
        </template>
      </template></template>
    </div>
    <p v-if="kind === 'actions' && partial && rows.length" class="range">第 {{ rows[0].round }}—{{ rows.at(-1).round }} 回合</p>
    <div v-if="model.note" class="sheet-note"><strong>打法说明</strong><p>{{ model.note }}</p></div>
    <div class="sheet-spacer" aria-hidden="true"></div>
    <footer><strong>鸢鸢相抱 · YuanHub</strong></footer>
  </section>
</template>

<script setup>
import { computed, onMounted, ref } from 'vue'
import ExportCardFrame from '../ExportCardFrame.vue'
import ExportStar from '../ExportStar.vue'
import { BATTLE_ACTIONS, BATTLE_INTERACTION, BATTLE_STARTER_SLOTS, TARGET_ACCENTS, TARGET_COLORS, battleColumnEntries, battleDisplayColumns, battleTargetShortName, battleTargetUsage } from '../../utils/battleImages.js'
const props = defineProps({ model: { type: Object, required: true }, kind: { type: String, required: true }, rows: { type: Array, default: () => [] }, variant: { type: String, default: 'full' }, remarkPosition: { type: String, default: 'below', validator: value => ['below', 'right'].includes(value) }, partial: { type: Boolean, default: false }, portraitUrls: { type: Map, default: () => new Map() } })
// 操作图两种样式：完整款卡头与配队图一致（立绘 + 竖排名），简化款只放横排名字。配队图不受影响。
// 属性图标只在配队图显示；操作图两种样式都不画。
const simple = computed(() => props.kind === 'actions' && props.variant === 'simple')
const wideTeam = computed(() => props.kind === 'team' && props.model.operators.length > BATTLE_STARTER_SLOTS)
const displayColumns = computed(() => battleDisplayColumns(props.model.operators, props.kind === 'actions'))
// 配队图：角色卡按号位成列，数据按字段成行横向对齐；字段名只在左列写一次，未填写直接留白。
// 必须/禁用命盘只要有一人填写才出现；星石同理。命盘与星石共享居中的内容轨道，首行齐平。
const teamRows = computed(() => {
  const operators = props.model.operators
  const rows = [['hp', '生命', 'stat'], ['attack', '攻击', 'stat'], ['level', '等级', 'stat'], ['elite', '修为', 'stat'], ['huaji', '化极', 'huaji'], ['discs', '命盘', 'disc']]
  if (operators.some(operator => operator.requiredDiscs)) rows.push(['requiredDiscs', '必须\n命盘', 'disc'])
  if (operators.some(operator => operator.forbiddenDiscs)) rows.push(['forbiddenDiscs', '禁用\n命盘', 'disc'])
  if (operators.some(operator => operator.stars)) rows.push(['main', '主星', 'stone'], ['support', '辅星', 'stone'])
  return rows.map(([key, label, type]) => {
    const row = { key, label, type }
    if (type === 'huaji') row.lines = 2
    if (type === 'disc') row.lines = Math.max(label.split('\n').length, ...operators.map(operator => operator.discTerms[key].length))
    if (type === 'stone') {
      // shortcut: 备注按原始行数估算，只有需要精确对齐自动折行时才测量文本。
      row.lines = Math.max(1, ...operators.map(({ starStones }) => starStones[key].filter(Boolean).length + (key === 'support' ? starStones.other.length : 0)))
    }
    return row
  })
})
const remarksOnRight = computed(() => props.kind === 'actions' && props.remarkPosition === 'right' && props.rows.some(row => row.label || row.remark.trim()))
const remarkColumn = computed(() => displayColumns.value.length + 2)
const LINE_SIGNS = ['①', '②', '③', '④', '⑤', '⑥', '⑦', '⑧', '⑨', '⑩']
// 回合号跨该回合的所有动作行和备注带；隔行底色按回合交替。
const actionRows = computed(() => {
  const items = []
  let groupStart
  for (const row of props.rows) {
    if (row.line === 1) groupStart = items.length
    const alt = (row.round - props.rows[0].round) % 2 === 1
    const content = { ...row, remark: row.remark.trim() }
    const entries = displayColumns.value.map(column => battleColumnEntries(row, column))
    // 备注在下时，用圈码把回合末尾的标题和备注对应到各行。
    const group = props.remarkPosition === 'below' && row.lineCount > 1 ? props.rows.filter(item => item.round === row.round) : []
    const signed = group.some(item => item.label || item.remark.trim())
    const sign = signed ? LINE_SIGNS[row.line - 1] || String(row.line) : ''
    items.push({ key: `r${row.round}-${row.line}`, type: 'round', row: content, entries, alt, sign, signed })
    if (row.lineCount === 1) {
      if (!remarksOnRight.value && (content.label || content.remark)) items.push({ key: `n${row.round}`, type: 'remark', row: content, alt })
    } else if (row.line === row.lineCount && signed) {
      const notes = group.filter(item => item.label || item.remark.trim()).map(item => ({ sign: LINE_SIGNS[item.line - 1] || String(item.line), label: item.label, remark: item.remark.trim() }))
      items.push({ key: `n${row.round}`, type: 'remark', row: content, notes, alt })
    }
    if (row.line === row.lineCount) items[groupStart].labelSpan = items.length - groupStart
  }
  if (items.length) items.at(-1).last = true
  return items
})
// 本段全程无动作的列淡化立绘；只有存在动作时才收窄空闲列。
const idleSlots = computed(() => displayColumns.value.map(({ slots }) => props.kind === 'actions' && props.rows.length > 0 && props.rows.every(row => slots.every(slot => !row.slots[slot]?.length))))
const boardStyle = computed(() => {
  const style = { '--rows': props.kind === 'team' ? teamRows.value.length : actionRows.value.length }
  if (props.kind === 'actions') {
    if (actionRows.value.some(item => item.sign)) style['--sheet-label-width'] = '84px'
    const narrowIdle = !idleSlots.value.every(Boolean)
    const columns = displayColumns.value.map(({ merged }, index) => {
      const idle = narrowIdle && idleSlots.value[index]
      const width = merged ? (idle ? 1.1 : 1.4) : (idle ? 0.62 : 1)
      return `minmax(0, ${width}fr)`
    })
    if (remarksOnRight.value) columns.push('minmax(0, 1.5fr)')
    style.gridTemplateColumns = ['var(--sheet-label-width)', ...columns].join(' ')
  }
  return style
})
// 动作图例只列本张图实际出现的符号；只打主位时不显示站位图。
const usedEntries = computed(() => props.kind === 'actions' ? props.rows.flatMap(row => row.slots.flat()) : [])
// 箱（关卡互动）挂在紧邻密探格内，无目标，用中性底；用到时图例补一项。
const usedActions = computed(() => [...BATTLE_ACTIONS.filter(item => usedEntries.value.some(entry => !entry.box && entry.symbol === item.symbol)), ...(usedEntries.value.some(entry => entry.box) ? [BATTLE_INTERACTION] : [])])
const targetUsage = computed(() => battleTargetUsage(props.kind === 'actions' ? props.rows : []))
const presentTargets = computed(() => props.model.targets.map((_, index) => index).filter(index => !props.model.absentTargets?.includes(index)))
const multiTarget = computed(() => targetUsage.value.multi)
const mainTarget = computed(() => targetUsage.value.main)
const plainEntry = entry => entry.box || entry.target == null || entry.target === mainTarget.value
const targetStyle = index => ({ background: TARGET_COLORS[index], borderColor: TARGET_ACCENTS[index] })
// 箭头不用字形：系统备用字体画出的箭头粗细和位置不可控，改用两个定位块绘制（不用伪元素，html2canvas 处理更稳）。
const ARROW_CLASS = { '↑': 'is-up', '↓': 'is-down' }
const decorationUrl = name => import.meta.env.BASE_URL + 'assets/operator-box/' + name + '.webp'
const brandLogoUrl = import.meta.env.BASE_URL + 'brand/yuanhub-logo.webp'
const profFiles = { 阳: 'yang', 阴: 'yin', 火: 'fire', 风: 'wind', 水: 'water', 地: 'earth', 混沌: 'chaos' }
const profIcon = prof => profFiles[prof] ? import.meta.env.BASE_URL + 'assets/prof-icons/' + profFiles[prof] + '.webp' : ''
const discClass = { 金: 'rarity-gold', 紫: 'rarity-purple', 蓝: 'rarity-blue' }
const nameClass = name => { const length = Array.from(name || '未指定').length; return { 'is-three-char-name': length === 3, 'is-long-name': length > 4 } }
const sheet = ref(null)
// 数据区用思源宋体 500（不加粗）。全站字体链接只有 600/700/900，这一档只在出图组件挂载时按需加载，不改全站链接。
const BODY_FONT_URL = 'https://fonts.loli.net/css2?family=Noto+Serif+SC:wght@500&display=swap'
onMounted(() => {
  const document = sheet.value?.ownerDocument
  if (!document || document.querySelector(`link[href="${BODY_FONT_URL}"]`)) return
  document.head.append(Object.assign(document.createElement('link'), { rel: 'stylesheet', href: BODY_FONT_URL }))
})
defineExpose({ sheet })
</script>

<style scoped>
/* 出图画布不受页面主题和设备宽度影响。五列基准宽 1080，导出放大 4/3 后宽 1440；
   五列配队图保留 3:4 的最小高度，宽配队图与操作图高度随内容增长。 */
.battle-sheet { --sheet-base-width: 1080px; --sheet-inline-padding: 28px; --sheet-label-width: 76px; position: relative; isolation: isolate; box-sizing: border-box; display: flex; flex-direction: column; width: var(--sheet-base-width); min-height: 1440px; padding: 40px; background: #fffdf6; color: #493b2c; font: 22px/1.5 var(--font-b, sans-serif); color-scheme: only light; }
.battle-sheet * { box-sizing: border-box; }
/* 配队图用网格排版：最小高度下配队区吃掉剩余高度，3:4 画布不在底部留白。 */
.battle-sheet.is-team, .battle-sheet.is-actions { padding: 34px var(--sheet-inline-padding) 30px; background: #f8f3e8; }
.battle-sheet.is-actions { min-height: 0; }
.battle-sheet.is-team { display: grid; grid-template-rows: auto 1fr; }
/* 五列总宽扣去左右内边距和字段列，每份正好是一张卡加一个列间距。 */
.battle-sheet.is-team.is-wide { --team-column-step: calc((var(--sheet-base-width) - 2 * var(--sheet-inline-padding) - var(--sheet-label-width)) / 5); display: flex; width: calc(var(--sheet-base-width) + (var(--team-columns) - 5) * var(--team-column-step)); min-height: 0; }
.sheet-bamboo, .sheet-mountains { position: absolute; left: 0; width: 100%; pointer-events: none; z-index: 0; }
.sheet-bamboo { top: 0; height: 160px; } .sheet-mountains { bottom: 0; height: 100px; }
.is-wide :is(.sheet-bamboo, .sheet-mountains) { left: auto; right: 0; width: var(--sheet-base-width); }
.battle-sheet > :not(.sheet-bamboo, .sheet-mountains) { position: relative; z-index: 1; }
.sheet-heading { border-top: 4px solid #5a4633; border-bottom: 1px solid #b9a58b; padding: 22px 0 26px; margin-bottom: 26px; }
/* 标题区下沿用文武线（上粗下细双实线），沿用原分隔色，只强化“标题/正文”分界，不加新色相。 */
:is(.is-team, .is-actions) .sheet-heading { border-top: 0; border-bottom: 2px solid #c9ac79; padding: 0 4px 18px; margin-bottom: 22px; }
:is(.is-team, .is-actions) .sheet-heading::after { content: ''; position: absolute; left: 0; right: 0; bottom: -6px; border-top: 1px solid #c9ac79; }
.sheet-category { display: flex; gap: 10px; font-size: 19px; letter-spacing: 2px; color: #725c43; }
.sheet-category i { font-style: normal; color: #b9a58b; }
h1 { margin: 14px 0 0; font: 900 38px/1.4 var(--font-s, serif); overflow-wrap: anywhere; }
:is(.is-team, .is-actions) h1 { margin-top: 6px; font-size: 40px; }
.sheet-heading p { margin: 12px 0 0; font-size: 19px; color: #725c43; overflow-wrap: anywhere; }
/* 右上角站点 logo（配队图、操作图共用）：压在竹叶装饰上方；分类行和标题右侧让出 logo 宽度，长标题换行而不被遮住。 */
.sheet-logo { position: absolute; top: 0; right: 4px; display: block; width: 64px; height: 64px; }
:is(.is-team, .is-actions) :is(.sheet-category, h1) { padding-right: 84px; }

/* 配队图：上半是角色卡（立绘、竖排名、属性底色、描金框），下半数据行跨卡对齐；
   卡片底板跨满整列，数据格叠在其上，不画表格网格线，只用细金线和极淡的隔行底色分区。
   数据行用 auto 而非 fr：fr 在高度未定时会把每行撑到最高行，auto 只均分剩余高度。 */
.team-board { display: grid; grid-template-columns: var(--sheet-label-width) repeat(var(--team-columns, 5), minmax(0, 1fr)); grid-template-rows: 344px repeat(var(--rows), auto); align-content: stretch; column-gap: 10px; }
.team-card { --portrait-tone: #eee8de; position: relative; grid-row: 1 / -1; min-width: 0; border: 1px solid #b58a45; border-radius: 8px; background: #fffaf0; }
.team-card-head { --portrait-tone: #eee8de; position: relative; grid-row: 1; min-width: 0; overflow: hidden; border-radius: 8px 8px 0 0; }
.team-card[data-prof="风"], .team-card-head[data-prof="风"] { --portrait-tone: #e5ede2; } .team-card[data-prof="水"], .team-card-head[data-prof="水"] { --portrait-tone: #e2eaf0; }
.team-card[data-prof="火"], .team-card-head[data-prof="火"] { --portrait-tone: #f1e4d9; } .team-card[data-prof="阴"], .team-card-head[data-prof="阴"] { --portrait-tone: #ebe4ef; }
.team-card[data-prof="阳"], .team-card-head[data-prof="阳"] { --portrait-tone: #f0e9d6; } .team-card[data-prof="地"], .team-card-head[data-prof="地"] { --portrait-tone: #eae4d8; }
.team-card[data-prof="混沌"], .team-card-head[data-prof="混沌"] { --portrait-tone: #e7e5ed; }
.team-card.is-empty { border-style: dashed; border-color: #cdb894; }
.team-card-frame { position: absolute; z-index: 3; inset: 2px; width: calc(100% - 4px); height: calc(100% - 4px); pointer-events: none; }
/* 数据格与字段名都要定位：html2canvas 按定位层绘制，未定位的格子会被卡片底板盖住。 */
.team-board > .team-card-head, .team-board > .team-card-cell, .team-board > .team-board-label { position: relative; z-index: 1; }
.box-image-portrait { position: absolute; inset: 3px 3px 0; overflow: hidden; border-radius: 5px 5px 0 0; background: var(--portrait-tone); }
.is-merged > .box-image-portrait { right: 50%; border-top-right-radius: 0; }
.is-merged > .box-image-portrait + .box-image-portrait { left: 50%; right: 3px; border-top-left-radius: 0; border-top-right-radius: 5px; }
/* 立绘中心右移到 61%：按 125 张立绘估算，这个裁切下右上角名字区明显偏暗的只有 9 张；回正到 52% 时文丑等人的深色饰物会落到名字后面。 */
.box-image-portrait img { position: absolute; top: 0; left: 61%; display: block; width: auto; max-width: none; height: 100%; transform: translateX(-50%); }
.box-image-portrait img[hidden], .box-image-portrait img:not([hidden]) + .team-card-initial { display: none; }
.box-image-portrait::after { content: ''; position: absolute; inset: 0; background: linear-gradient(180deg, rgba(255, 250, 240, 0) 76%, #fffaf0 98%); }
.team-card-initial { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; font: 900 72px var(--font-s, serif); color: #cdb894; }
/* 卡头只留属性图标和竖排名：号位由列序表达，职业不上图，免得左右两侧都压着立绘。图标自带圆底，不另加框。 */
.team-card-prof { position: absolute; top: 12px; left: 11px; display: block; width: 26px; height: 26px; }
/* 名字直接写在立绘上，不加底色和框；纸色柔光兜住少数右上角偏暗的立绘（html2canvas 导出时柔光半径不随 4/3 放大，比预览略紧）。
   逐字竖排而不用 writing-mode：html2canvas 画不出竖排流。 */
.team-card-name { position: absolute; top: 18px; right: 15px; display: flex; flex-direction: column; align-items: center; gap: 4px; width: 1em; margin: 0; font: 600 26px/1 var(--font-s, serif); color: #3e3023; text-shadow: 0 0 2px #fffaf0, 0 0 5px #fffaf0, 0 0 10px rgba(255, 250, 240, .85); }
.team-card-name > span { display: block; width: 1em; height: 1em; text-align: center; white-space: nowrap; }
.team-card-name.is-three-char-name { font-size: 24px; }
.team-card-name.is-long-name { font-size: 20px; }
.team-card-head.is-empty .team-card-name { color: #a8957a; font-size: 22px; }
/* 多行数据共用中间轨道：最长一格撑开内容区，上下均分留白，字段名与内容首行齐平。 */
.team-stack-row { position: relative; z-index: 1; grid-column: 1 / -1; display: grid; grid-template-columns: subgrid; grid-template-rows: 1fr auto 1fr; min-height: 72px; }
.team-stack-row.is-last { margin-bottom: 18px; }
.team-stack-row > :is(.team-board-label, .team-card-cell) { display: grid; grid-row: 1 / -1; grid-template-columns: minmax(0, 1fr); grid-template-rows: subgrid; min-height: 0; row-gap: 0; padding-block: 8px; align-items: start; }
.team-stack-row > :is(.team-board-label, .team-card-cell) > * { grid-row: 2; }
.team-stack-content { display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 0; }
.team-board-label { grid-column: 1; display: flex; align-items: center; justify-content: center; min-height: 72px; padding: 0 4px; border-top: 1px solid #e0cba2; font: 500 24px/30px var(--font-s, serif); letter-spacing: 2px; color: #5a4633; text-align: center; white-space: pre-line; }
.team-board-label.requiredDiscs, .team-board-label.forbiddenDiscs { font-size: 20px; letter-spacing: 1px; }
.team-board-label.requiredDiscs { color: #315b32; } .team-board-label.forbiddenDiscs { color: #963f35; }
.team-card-cell { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; min-width: 0; min-height: 72px; margin: 0 4px; padding: 8px 4px; border-top: 1px solid #ead9b6; font-family: var(--font-s, serif); text-align: center; }
.team-card-cell.is-alt { background: #f8efdc; }
.team-card-cell.is-last { margin-bottom: 18px; }
.team-card-value { font: 500 32px/1.1 var(--font-s, serif); color: #3e3023; font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
/* 化极在格中居中，觉醒与节点文字同字号同行高。 */
.team-card-cell.huaji > .team-stack-content { align-self: center; }
.team-card-stars { display: inline-flex; align-items: center; gap: 2px; height: 30px; } .team-card-stars svg { display: block; width: 22px; height: 22px; }
.team-card-cell.huaji small { font: 500 19px/26px var(--font-s, serif); letter-spacing: 1px; color: #8a5a2b; }
.team-card-cell.huaji .team-card-awakened { letter-spacing: 3px; color: #8f5f12; }
/* 星石等级与名称同字号、同基线，隔约 1/4 字宽并带“级”（七杀 8级），只用字色区分；缩小后紧贴名称会被读成角标。
   名称与等级分两列：名称左对齐、等级右对齐，整块在格内居中，等级位数不同（8级 / 10级）或缺等级时各行仍对齐。 */
.team-card-stones { display: grid; grid-template-columns: minmax(0, max-content) max-content; justify-content: center; align-items: baseline; column-gap: 6px; width: 100%; min-width: 0; font: 500 22px/30px var(--font-s, serif); color: #3e3023; }
.team-card-stone { min-width: 0; font: inherit; font-style: normal; text-align: left; overflow-wrap: anywhere; }
.team-card-stones > small { font: inherit; color: #8a5a2b; font-variant-numeric: tabular-nums; text-align: right; white-space: nowrap; }
.box-image-term > span { flex: none; display: inline-block; transform-origin: center; }
/* 命盘词条不加底色和描边，只用字色区分金/紫/蓝品质（在两种行底色上都不低于 4.5:1）；图鉴外词条用正文色。 */
.team-card-cell .box-image-term { display: flex; justify-content: center; max-width: 100%; min-width: 0; font: 500 22px/30px var(--font-s, serif); font-style: normal; color: #3e3023; white-space: nowrap; overflow: hidden; }
.team-card-cell .box-image-term.rarity-gold { color: #8f5f12; }
.team-card-cell .box-image-term.rarity-purple { color: #71479b; }
.team-card-cell .box-image-term.rarity-blue { color: #2b6191; }
/* 禁用删除线用伪元素绘制：html2canvas 导出不会画出 text-decoration。 */
.forbiddenDiscs .box-image-term > span { position: relative; }
.forbiddenDiscs .box-image-term > span::after { content: ''; position: absolute; left: -3px; right: -3px; top: 54%; border-top: 2px solid #b0483b; }
.team-card-note { font: 500 17px/1.5 var(--font-s, serif); color: #5d4c3a; white-space: pre-wrap; overflow-wrap: anywhere; }

/* 旧 WebView/X5 不支持 subgrid，数据格直接使用外层网格的行列。 */
@supports not (grid-template-rows: subgrid) {
  .team-stack-row { display: contents; position: static; z-index: auto; }
  .team-stack-row > .team-board-label, .team-stack-row > .team-card-cell { position: relative; z-index: 1; display: grid; grid-row: var(--stack-row); grid-template-columns: minmax(0, 1fr); grid-template-rows: auto; align-items: start; align-content: center; min-height: 72px; padding: 8px 4px; }
  .team-stack-row.is-last > .team-board-label, .team-stack-row.is-last > .team-card-cell { margin-bottom: 18px; }
  .team-stack-row > .team-board-label > span, .team-stack-row > .team-card-cell > .team-stack-content { grid-row: 1; min-height: calc(var(--stack-lines) * 30px + (var(--stack-lines) - 1) * 4px); }
}

/* 操作图：沿用配队图的角色卡与跨卡对齐，左列写回合；完整款卡头与配队图同高，简化款只留名字条。
   动作只写序号与符号，非主目标用底色和描边区分（图例在标题下方），没有动作的格子留白。 */
/* 操作图的信息在动作上：立绘压到 240px 只露半身，回合行和动作块相应加大。 */
.action-board { grid-template-rows: 240px repeat(var(--rows), auto); align-content: start; column-gap: 8px; }
.team-card-head.is-idle .box-image-portrait img { opacity: .5; }
.team-card-head.is-idle .team-card-name { color: #8a7660; }
.action-board.is-simple { grid-template-rows: 76px repeat(var(--rows), auto); }
.is-simple .team-card-head { display: flex; align-items: center; justify-content: center; padding: 0 12px; background: var(--portrait-tone); border-bottom: 1px solid #e0cba2; }
.action-card-name { margin: 0; min-width: 0; font: 600 28px/1.2 var(--font-s, serif); letter-spacing: 2px; color: #3e3023; text-align: center; overflow-wrap: anywhere; }
.is-simple .team-card-head.is-empty .action-card-name { color: #a8957a; font-size: 22px; }
.sheet-action-key { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; margin-top: 14px; font-size: 17px; color: #5d4a36; }
.sheet-action-key > span { display: inline-flex; align-items: center; gap: 6px; }
/* 图例符号与动作块同一画法（Archivo 700、绘制箭头），对照时读作同一个符号。 */
.sheet-action-key .action-symbol { color: #3e3023; }
.sheet-action-key > .sheet-action-sep { width: 1px; height: 36px; background: #c9ac79; }
.sheet-target-ring { position: relative; flex: none; width: 216px; height: 98px; }
.sheet-target { position: absolute; display: flex; align-items: center; justify-content: center; width: 44px; height: 44px; padding: 2px; border: 1.5px solid #c9ac79; border-radius: 50%; color: #3e3023; font: 600 15px/1 var(--font-b, sans-serif); text-align: center; }
.sheet-target > span { min-width: 0; overflow-wrap: anywhere; }
.sheet-target[data-position="0"] { left: 49px; top: 2px; }
.sheet-target[data-position="1"] { left: 4px; top: 33px; }
.sheet-target[data-position="2"] { left: 81px; top: 42px; width: 54px; height: 54px; }
.sheet-target[data-position="3"] { left: 168px; top: 33px; }
.sheet-target[data-position="4"] { left: 123px; top: 2px; }
.sheet-target.is-main { border: 3px solid #9a6a2c; background: #fffaf0; }
.sheet-target.is-unused { border-style: dashed; background: transparent; opacity: .82; }
/* “回合”只在左上角写一次（同配队图字段名只写一次），每行只留回合数字。 */
.action-corner { grid-row: 1; align-items: flex-end; padding-bottom: 14px; border-top: 0; font-size: 18px; color: #725c43; }
/* 完整款的 234px SVG 从第 3px 起绘制，底线中心在卡头底部上方约 4.35px。 */
.action-remark-head-line { position: absolute; right: 5px; bottom: 4px; left: 5px; height: 1px; background: #bd913e; }
.is-simple .action-remark-head-line { right: 1px; bottom: 0; left: 1px; background: #e0cba2; }
.action-round-label { grid-column: 1; flex-direction: column; align-items: center; justify-content: center; gap: 2px; padding: 0; border-top: 0; letter-spacing: 0; }
/* 长卡列：与配队图同一结构，角色卡延伸到表底，卡间露纸色分列，不再画竖线。双数回合在卡内与回合号上加深底色，防抄错行。
   装饰框的 SVG 按卡高拉伸，长卡上切角会变形，所以仍只框住立绘卡头（高度 = 卡头行 - 边框 2px - 内缩 4px）。 */
.action-board .team-card-frame { height: 234px; }
.action-board.is-simple .team-card-frame { height: 70px; }
.action-round-label.is-alt { border-radius: 8px; background: #f0e3c5; }
.action-board .team-card-cell.action-cell { margin: 0 1px; border-top: 0; background: transparent; }
.action-board .team-card-cell.action-cell.is-alt { background: #f0e3c5; }
.action-board .team-card-cell.action-cell.is-joined { border-top: 1px solid #e0cba2; }
.action-board .team-card-cell.action-cell.is-last { margin-bottom: 1px; border-radius: 0 0 7px 7px; }
.action-round-label strong { font: 600 32px/1.1 var(--font-s, serif); color: #3e3023; }
/* 拆行回合：回合号左移给右缘编号签让位；两位数回合号略缩。 */
.action-round-label.is-signed { position: relative; padding-right: 26px; }
/* 回合号与右侧圈码之间一条浅竖线，免得「3 ②」读成一个词。 */
.action-round-label.is-signed::after { content: ""; position: absolute; top: 14px; right: 33px; bottom: 14px; border-right: 1px solid #e0cba2; }
.action-round-label.is-wide-number strong { font-size: 28px; }
.action-line-sign { display: inline-block; color: #8a5a2b; font: 600 22px/1 var(--font-s, serif); font-style: normal; }
.action-board > .action-line-sign { position: relative; z-index: 1; grid-column: 1; justify-self: end; align-self: center; margin-right: 6px; }
.action-remark.is-group { display: grid; grid-template-columns: minmax(0, max-content) minmax(0, 1fr); align-items: baseline; gap: 8px 18px; }
.action-note-title { display: inline-flex; align-items: center; gap: 8px; max-width: 220px; font: 600 18px/1.5 var(--font-s, serif); color: #3e3023; }
.action-note-title > .action-line-sign { flex: none; align-self: center; }
.action-note-body { font: 500 18px/1.5 var(--font-s, serif); color: #5d4a36; }
.action-remark.is-group > .action-note-body { flex-shrink: 1; max-width: none; letter-spacing: 0; font-size: 18px; color: #5d4a36; }
/* 动作块在格内水平、垂直居中换行：多数格只有一个动作，靠左会让每列右半空着。 */
.team-card-cell.action-cell { flex-direction: row; flex-wrap: wrap; align-content: center; justify-content: center; gap: 8px 11px; min-height: 72px; padding: 12px 7px; }
/* 主目标与场景交互只显示文字，其余目标的底色和描边与站位图一致。 */
.action-chip { display: inline-flex; align-items: center; justify-content: center; gap: 1px; min-width: 52px; height: 40px; padding: 0 8px; border: 1.5px solid #c9ac79; border-radius: 6px; color: #3e3023; }
.action-chip.is-plain { min-width: 0; padding: 0; border: 0; }
/* 序号不加底色，直接写在符号前（如“5A”）；字重用导出预加载的 Archivo 700（满表 800 显得压），避免回退字体错位。 */
.action-order { display: block; flex-shrink: 0; height: 28px; color: #3e3023; font: 700 24px/28px var(--font-d, sans-serif); }
/* 符号与序号同用 Archivo 700（“圈”“互”回退到无衬线），避免“1A”一半无衬线一半宋体的拼凑感。
   符号框按字宽收紧，不再固定 24px 居中，序号与符号读作一个词而不是“4 A”。 */
.action-symbol { position: relative; display: block; flex-shrink: 0; min-width: 14px; height: 28px; font: 700 22px/28px var(--font-d, sans-serif); font-style: normal; text-align: center; }
.action-symbol.is-up, .action-symbol.is-down { width: 14px; }
/* 箭头线宽 3px 与数字笔画接近，头部 12px 宽，避免比数字更抢眼；在 14px 框内居中。 */
.arrow-shaft { position: absolute; left: 5.5px; width: 3px; height: 16px; border-radius: 1px; background: #3e3023; }
.arrow-head { position: absolute; left: 1px; width: 0; height: 0; border-left: 6px solid transparent; border-right: 6px solid transparent; }
.is-up .arrow-shaft { top: 9px; } .is-up .arrow-head { top: 3px; border-bottom: 8px solid #3e3023; }
.is-down .arrow-shaft { top: 3px; } .is-down .arrow-head { top: 17px; border-top: 8px solid #3e3023; }
/* 备注是所属回合的下半部分：与回合同底色，长备注只让这一回合变高。每张卡在备注上下用横线连起自己的左右边线，列缝不封。 */
.action-remark { position: relative; z-index: 1; grid-column: 2 / -1; display: flex; align-items: baseline; gap: 12px; margin: 0; padding: 0 17px 14px; border-right: 1px solid #b58a45; border-left: 1px solid #b58a45; background: #fffaf0; font: 500 19px/1.5 var(--font-s, serif); color: #3e3023; white-space: pre-wrap; overflow-wrap: anywhere; }
.action-remark.is-alt { background: #f0e3c5; }
.action-remark.is-last { border-bottom: 1px solid #b58a45; border-radius: 0 0 8px 8px; }
/* 横线占满卡宽，中间透明，露出备注文字与底色；表底由备注自身的下边线收口，避免方角戳出圆角。 */
.action-remark-rail { position: relative; z-index: 2; border-top: 1px solid #b58a45; border-bottom: 1px solid #b58a45; }
.action-remark-rail:is(.is-last, .is-before-joined) { border-bottom: 0; }
.action-remark > span { flex-shrink: 0; max-width: 40%; font-size: 16px; letter-spacing: 2px; color: #8a5a2b; }
.team-card-cell.action-remark-cell { flex-direction: column; flex-wrap: nowrap; align-items: stretch; padding: 12px 16px; font: 500 19px/1.5 var(--font-s, serif); color: #3e3023; text-align: left; white-space: pre-wrap; overflow-wrap: anywhere; }
.action-remark-cell.has-label { justify-content: flex-start; gap: 4px; }
.team-card-cell.action-remark-cell > strong { font-size: 16px; color: #8a5a2b; }
.team-card-cell.action-remark-cell > strong.action-note-title { font-size: 17px; color: #3e3023; }
.legend, .range { font-size: 17px; color: #725c43; margin: 0; }
.range { text-align: right; margin-top: 12px; }
.sheet-note { border-top: 1px solid #d5c7b2; margin-top: 26px; padding-top: 20px; }
:is(.is-team, .is-actions) .sheet-note { margin-top: 18px; padding: 16px 18px; border: 1px solid #d8c5a3; border-radius: 8px; background: #fffaf0; }
.sheet-note strong { font: 600 20px var(--font-s, serif); } .sheet-note p { margin: 8px 0 0; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 19px; }
.is-wide .sheet-note p { max-width: 56em; }
footer { border-top: 1px solid #b9a58b; margin-top: 28px; padding-top: 18px; display: flex; justify-content: space-between; gap: 20px; font-size: 16px; color: #725c43; }
:is(.is-team, .is-actions) footer { margin-top: 20px; padding-top: 12px; border-top-color: #d8c5a3; font-size: 14px; color: #5d4a36; }
/* 操作图不再撑满画布：给底部远山装饰留出位置，避免压住打法说明。 */
.is-actions footer { margin-top: 40px; }
footer strong { font-weight: normal; }
.sheet-spacer { flex: 1 0 0; } .is-team .sheet-spacer { display: none; }
</style>
