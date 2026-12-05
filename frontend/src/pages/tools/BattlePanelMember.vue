<template>
  <article class="bp-panel-card" :aria-label="'编辑 ' + pos + ' 号位 ' + operator.name">
    <header class="bp-panel-card-head">
      <img v-if="portrait" :src="portrait" alt="" class="bp-panel-face" width="60" height="60" />
      <span v-else class="bp-panel-face bp-panel-portrait-fallback" aria-hidden="true">{{ operator.name.slice(0, 1) }}</span>
      <div class="bp-panel-who">
        <span class="bp-panel-pos">{{ pos === 1 ? '1 号位 · 队长' : pos + ' 号位' }}</span>
        <h3>{{ operator.name }}</h3>
        <small>{{ operator.profession_label }} · {{ operator.element_label }}</small>
      </div>
    </header>
    <div class="bp-panel-actions">
      <button type="button" class="bp-panel-btn" aria-haspopup="dialog" @click="$emit('pick', $event)"><Repeat2 :size="15" aria-hidden="true" />更换</button>
      <label v-if="teamSize > 1" class="bp-panel-swap">
        <ArrowLeftRight :size="15" aria-hidden="true" />
        <select :value="pos" aria-label="与目标站位互换" @change="$emit('swap', +$event.target.value - 1)">
          <option v-for="p in teamSize" :key="p" :value="p">{{ p === pos ? '换位' : '与 ' + p + ' 号位互换' }}</option>
        </select>
      </label>
      <button type="button" class="bp-panel-btn is-danger-text" :aria-label="'撤下' + operator.name" @click="$emit('remove')">撤下</button>
    </div>

    <div class="bp-panel-out is-mobile-only" :class="{ 'is-invalid': missing }">
      <template v-if="result">
        <div class="bp-panel-stat"><span>生命</span><strong>{{ fmt(result.current_hp) }}</strong><small v-if="result.current_hp !== result.max_hp">/ {{ fmt(result.max_hp) }}</small></div>
        <div class="bp-panel-stat"><span>攻击</span><strong>{{ fmt(result.attack) }}</strong></div>
        <div class="bp-panel-mini"><span>护盾 {{ fmt(result.shield) }}</span><span>能量 {{ energy }}</span></div>
        <div v-if="result.statuses.length" class="bp-panel-tags">
          <span v-for="(status, i) in result.statuses" :key="i">{{ battlePanelStatusLabel(status) }}</span>
        </div>
      </template>
      <template v-else-if="calculating">
        <div class="bp-panel-stat"><span>生命</span><span class="skeleton-fill bp-row-skel" aria-hidden="true"></span></div>
        <div class="bp-panel-stat"><span>攻击</span><span class="skeleton-fill bp-row-skel is-short" aria-hidden="true"></span></div>
      </template>
      <p v-else-if="missing"><CircleAlert :size="14" aria-hidden="true" />{{ missing === 'potential' ? '补全修为后试算' : '补全后试算' }}</p>
      <p v-else>—</p>
    </div>

    <div class="bp-panel-build">
      <p v-if="memberImport?.missing.length" class="bp-panel-notice" role="alert">
        图鉴词条「{{ memberImport.missing.join('、') }}」未能对应，请在下方核对上阵命盘。
        <button type="button" class="bp-panel-link" :data-bp-missing="missing === 'discs' ? '' : undefined" @click="$emit('accept-discs')">按已选词条试算</button>
      </p>
      <div class="bp-panel-source">
        <span>
          <template v-if="memberImport?.training"><BookCheck :size="13" aria-hidden="true" />已带入图鉴养成</template>
          <template v-else><PencilLine :size="13" aria-hidden="true" />手动填写</template>
          <button v-if="savedMember" type="button" class="bp-panel-link" :disabled="sourcePending" @click="$emit('reimport')">重新带入</button>
        </span>
        <div v-if="savedMember" class="bp-panel-seg" role="group" aria-label="图鉴命盘">
          <button v-for="(loadout, i) in savedMember.discLoadouts" :key="i" type="button" :aria-pressed="savedDiscIndex === i" @click="$emit('use-discs', i)">{{ loadout.name }}</button>
        </div>
      </div>
      <p v-if="memberImport?.training" class="bp-panel-hint">此处修改只用于试算，不写回图鉴。{{ memberImport.notes.join(' ') }}</p>
      <p v-if="member.base_override" class="bp-panel-notice">已使用手动填写的基础值。在「战斗基础与能量」取消勾选，即可按养成重算。</p>
      <div class="bp-panel-fields">
        <label :class="{ 'is-missing': missing === 'level' }">等级
          <input v-model.number="member.level" type="number" min="1" max="100" inputmode="numeric" :aria-invalid="missing === 'level' || undefined" @input="changeLevel($event.target.value)" />
        </label>
        <label :class="{ 'is-missing': missing === 'breakthrough' }">等级突破
          <select v-model="member.breakthrough" :disabled="!isLevelBreakthroughBoundary(member.level) && missing !== 'breakthrough'"
            :aria-invalid="missing === 'breakthrough' || undefined">
            <option v-if="isLevelBreakthroughBoundary(member.level) || member.breakthrough == null" :value="null">请选择</option>
            <option v-for="n in validBreaks" :key="n" :value="n">{{ n }} 次</option>
          </select>
        </label>
        <label :class="{ 'is-missing': missing === 'potential' }">修为
          <select v-model="member.potential" :aria-invalid="missing === 'potential' || undefined">
            <option v-if="member.potential == null" :value="null">请选择</option>
            <option v-for="n in maxElite + 1" :key="n" :value="n - 1">+{{ n - 1 }}</option>
          </select>
        </label>
        <label :class="{ 'is-missing': missing === 'star' }">化极
          <select v-model="member.star" :aria-invalid="missing === 'star' || undefined" @change="member.awakened = member.star === 25 && member.awakened">
            <option v-if="member.star == null" :value="null">请选择</option>
            <option v-for="s in operator.stages" :key="s" :value="s">{{ starLabel(s) }}</option>
          </select>
        </label>
        <label v-if="operator.can_awaken && member.star === 25" :class="{ 'is-missing': missing === 'awakened' }">觉醒
          <select v-model="member.awakened" :aria-invalid="missing === 'awakened' || undefined">
            <option :value="null">请选择</option><option :value="false">未觉醒</option><option :value="true">已觉醒</option>
          </select>
        </label>
      </div>
      <fieldset class="bp-panel-discs">
        <legend>上阵命盘 <small>{{ member.discs.length }} / 3</small></legend>
        <label v-for="(name, id) in operator.discs" :key="id" :class="{ 'is-on': member.discs.includes(+id) }">
          <input v-model="member.discs" type="checkbox" :value="+id" :disabled="member.discs.length >= 3 && !member.discs.includes(+id)" />{{ name }}
        </label>
      </fieldset>
    </div>

    <details class="bp-panel-fold" :open="missing === 'oddities' || missing === 'stones' || odditiesMissing || stonesMissing || undefined">
      <summary>奇闻与星石<small>{{ odditySummary }}星石 {{ member.stones.length }}</small></summary>
      <p>手动选人时未填奇闻按 0 试算；图鉴中缺失的奇闻请补录。星石达到整十级时可区分突破前后。</p>
      <div class="bp-panel-fields">
        <label v-for="(max, id) in operator.oddity_max" :key="id" :class="{ 'is-missing': oddityMissing(id) }">{{ oddityLabel(id) }}
          <input :value="member.oddities[id]" type="number" inputmode="numeric" min="0" :max="max" :placeholder="'0 – ' + max"
            :aria-invalid="oddityMissing(id) || undefined" @input="setOddity(id, $event.target.value)" />
        </label>
      </div>
      <p v-if="!catalog.stones.length">当前规则缺少星石数值，可在下方填写已知战斗基础。</p>
      <template v-for="(stone, i) in member.stones" :key="i">
        <p v-if="starConflicts[i]" class="bp-panel-notice" :id="'bp-star-conflict-' + i" role="status">{{ starConflicts[i] }}</p>
        <div class="bp-panel-stone bp-panel-fields">
          <label :class="{ 'is-missing': !stone.id || starConflicts[i] }">星石
            <select v-model="stone.id" :aria-invalid="Boolean(!stone.id || starConflicts[i]) || undefined"
              :aria-describedby="starConflicts[i] ? 'bp-star-conflict-' + i : undefined" @change="stone.level = 1; stone.breakthrough = 0">
              <option :value="null" disabled>选择星石与品质</option>
              <option v-if="starConflicts[i]" :value="stone.id" disabled>{{ stonesById.get(stone.id).name }} · {{ qualities[stonesById.get(stone.id).quality] }}（待修正）</option>
              <optgroup v-for="kind in [1, 2]" :key="kind" :label="kind === 1 ? '主星' : '辅星'">
                <option v-for="option in allowedStones.filter(s => s.kind === kind)" :key="option.id" :value="option.id">{{ option.name }} · {{ qualities[option.quality] }}</option>
              </optgroup>
            </select>
          </label>
          <label :class="{ 'is-missing': !stone.level }">等级
            <input v-model.number="stone.level" type="number" min="1" :max="stoneMax(stone)" inputmode="numeric"
              :aria-invalid="!stone.level || undefined" @input="changeStoneLevel(stone, $event.target.value)" />
          </label>
          <label :class="{ 'is-missing': stone.breakthrough == null }">已突破
            <select v-model="stone.breakthrough" :aria-invalid="stone.breakthrough == null || undefined">
              <option v-if="stoneBreaks(stone).length > 1" :value="null">请选择</option>
              <option v-for="n in stoneBreaks(stone)" :key="n" :value="n">{{ n }} 次</option>
            </select>
          </label>
          <button type="button" class="bp-panel-btn" :aria-label="'卸下第' + (i + 1) + '颗星石'" @click="member.stones.splice(i, 1)">卸下</button>
        </div>
      </template>
      <button v-if="catalog.stones.length && member.stones.length < 6" type="button" class="bp-panel-btn" @click="member.stones.push({ id: null, level: 1, breakthrough: 0 })">添加星石</button>
    </details>
    <details class="bp-panel-fold" :open="member.base_override != null || undefined">
      <summary>战斗基础与能量<small>入场 {{ member.entry_energy === '' ? '—' : member.entry_energy ?? '—' }} 能量</small></summary>
      <div class="bp-panel-fields">
        <label>默认入场能量<input v-model.number="member.entry_energy" type="number" min="0" max="20" inputmode="numeric" /></label>
        <label>能量上限（可校正）<input :value="member.energy_cap" type="number" min="1" max="20" inputmode="numeric" :placeholder="operator.energy_cap_override != null ? '默认 ' + operator.energy_cap_override + ' 格' : operator.energy_cost > 0 ? '图鉴参考 ' + operator.energy_cost : '未知或特殊资源'" @input="member.energy_cap = nullable($event.target.value)" /></label>
      </div>
      <p v-if="operator.energy_source">{{ operator.energy_hint || '普通能量条暂以图鉴技能消耗为参考。' }} <a :href="operator.energy_source" target="_blank" rel="noopener noreferrer">查看图鉴</a></p>
      <label class="bp-panel-check"><input type="checkbox" :checked="member.base_override != null" @change="toggleOverride" /> 手动填写战斗基础</label>
      <template v-if="member.base_override">
        <p>请填开场效果生效前的基础值，不要直接填名册攻血。不确定时，按养成试算。</p>
        <div class="bp-panel-fields">
          <label v-for="{ id, label } in catalog.base_fields" :key="id" :class="{ 'is-missing': !Number.isInteger(member.base_override[id]) }">{{ label }}
            <input v-model.number="member.base_override[id]" type="number" min="0" max="1000000" inputmode="numeric"
              :aria-invalid="!Number.isInteger(member.base_override[id]) || undefined" />
          </label>
        </div>
      </template>
    </details>
    <details v-if="result" class="bp-panel-fold is-mobile-only">
      <summary>数值明细<small>来源 · 天赋</small></summary>
      <BattlePanelResultDetails :result="result" :energy="energy" />
    </details>
  </article>
</template>

<script setup>
import { computed } from 'vue'
import { ArrowLeftRight, BookCheck, CircleAlert, PencilLine, Repeat2 } from '@lucide/vue'
import BattlePanelResultDetails, { battlePanelStatusLabel, formatBattlePanelNumber as fmt } from './BattlePanelResultDetails.vue'
import { starCardNode, starCardNumber } from '../../utils/operatorStarDisplay.js'
import { battlePanelStarWearReason } from '../../utils/battlePanelAccount.js'
import { getMaxEliteForLevel, inferredLevelBreakthroughStage, isLevelBreakthroughBoundary } from '../../utils/operatorGrowthRules.js'

const props = defineProps({
  member: { type: Object, required: true },
  operator: { type: Object, required: true },
  catalog: { type: Object, required: true },
  pos: Number,
  teamSize: Number,
  portrait: String,
  result: Object,
  calculating: Boolean,
  missing: String,
  energy: String,
  savedMember: Object,
  memberImport: Object,
  savedDiscIndex: Number,
  sourcePending: Boolean,
})
defineEmits(['pick', 'swap', 'remove', 'reimport', 'use-discs', 'accept-discs'])
const qualities = ['', '白', '绿', '蓝', '紫', '橙']
const allowedStones = computed(() => props.catalog.stones.filter(stone =>
  !battlePanelStarWearReason(stone.name, props.operator)))
const stonesById = computed(() => new Map(props.catalog.stones.map(stone => [stone.id, stone])))
const starConflicts = computed(() => props.member.stones.map(stone => {
  const name = stonesById.value.get(stone.id)?.name
  const reason = battlePanelStarWearReason(name, props.operator)
  return reason ? `「${name}」：${reason}` : ''
}))
const oddityMissing = id => Object.hasOwn(props.member.oddities, id) && !Number.isInteger(props.member.oddities[id])
const odditiesMissing = computed(() => Object.keys(props.member.oddities).some(oddityMissing))
const stonesMissing = computed(() => starConflicts.value.some(Boolean) || props.member.stones.some(stone => !stone.id || stone.breakthrough == null || !stone.level))
const odditySummary = computed(() => {
  const oddities = props.member.oddities
  const fields = Object.entries(props.catalog.oddity_fields)
  const hp = fields.find(([, field]) => field.source === 'hp')?.[0]
  const attack = fields.find(([, field]) => field.source === 'attack')?.[0]
  return Object.hasOwn(oddities, hp) || Object.hasOwn(oddities, attack) ? '奇闻 ' + (oddities[hp] ?? '—') + ' / ' + (oddities[attack] ?? '—') + ' · ' : ''
})
function setOddity(id, raw) {
  if (raw === '') delete props.member.oddities[id]
  else props.member.oddities[id] = Number(raw)
}
const maxElite = computed(() => getMaxEliteForLevel(props.member.level))
const validBreaks = computed(() => {
  const n = props.member.level
  return isLevelBreakthroughBoundary(n) ? [n / 10 - 1, n / 10] : [inferredLevelBreakthroughStage(n)].filter(v => v !== null)
})
const nullable = raw => raw === '' ? null : Number(raw)
function changeLevel(raw) {
  const lv = Number(raw)
  props.member.breakthrough = inferredLevelBreakthroughStage(lv)
  if (lv >= 1 && lv <= 100 && props.member.potential > getMaxEliteForLevel(lv)) props.member.potential = getMaxEliteForLevel(lv)
}
function starLabel(s) {
  const nodes = starCardNode(s)
  return starCardNumber(s) + ' 星' + (nodes ? ' · ' + nodes + ' 节点' : '')
}
function oddityLabel(id) {
  return props.catalog.oddity_fields[id].label
}
const stoneMax = stone => props.catalog.stones.find(s => s.id === stone.id)?.max_level ?? 60
function stoneBreaks(stone) {
  if (!Number.isInteger(stone.level) || stone.level < 1 || stone.level > stoneMax(stone)) return []
  const low = Math.floor((stone.level - 1) / 10)
  return low < Math.min(Math.floor(stone.level / 10), stoneMax(stone) / 10 - 1) ? [low, low + 1] : [low]
}
function changeStoneLevel(stone, raw) {
  const choices = stoneBreaks({ ...stone, level: Number(raw) })
  stone.breakthrough = choices.length === 1 ? choices[0] : null
}
function toggleOverride(e) {
  props.member.base_override = e.target.checked ? Object.fromEntries(props.catalog.base_fields.map(field => [field.id, field.initial])) : null
}
</script>
