<template>
  <section class="pcs-config-panel" aria-labelledby="pcs-config-title">
    <form @submit.prevent="save">
      <fieldset class="pcs-config-form" :disabled="busy">
        <!-- 1. 活动窗口与添加密探 -->
        <section class="pcx-card pcs-config-top-card">
          <header class="pcs-section-head">
            <h2 id="pcs-config-title">征集窗口与名单</h2>
            <span class="pcx-muted">共 {{ entries.length }} 位密探 · 当前版本 r{{ overview.revision }}</span>
          </header>

          <div class="pcs-config-row">
            <label class="pcs-field">
              <span>开始（北京时间）</span>
              <input v-model="startsAt" type="datetime-local" max="9999-12-31T23:59" required />
            </label>
            <label class="pcs-field">
              <span>结束（北京时间）</span>
              <input v-model="endsAt" type="datetime-local" max="9999-12-31T23:59" required />
            </label>
            <label class="pcs-field">
              <span>默认游戏</span>
              <select v-model="game" @change="newGame = game">
                <option v-for="g in GAMES" :key="g" :value="g">{{ g }}</option>
              </select>
            </label>
          </div>

          <button v-if="!initialRevision && !entries.length" class="pcx-btn is-secondary is-sm pcs-recommend" type="button" @click="recommend">使用推荐名单</button>
          <div class="pcs-config-add-bar">
            <label class="pcs-field pcs-field-search">
              <span>搜索图鉴添加密探</span>
              <input v-model.trim="search" type="search" placeholder="密探名、简拼或编号" />
            </label>
            <label class="pcs-field pcs-field-game">
              <span>添加到</span>
              <select v-model="newGame">
                <option v-for="g in GAMES" :key="g" :value="g">{{ g }}</option>
              </select>
            </label>
          </div>

          <ul v-if="search && candidates.length" class="pcs-candidate-list">
            <li v-for="op in candidates" :key="op.id">
              <button type="button" class="pcx-btn is-secondary is-sm" @click="add(op)">
                + {{ op.name }}（{{ newGame }}）
              </button>
            </li>
          </ul>
          <p v-else-if="search" class="pcx-muted pcs-search-empty">没有找到可添加的密探。</p>
        </section>

        <!-- 2. 征集密探列表：自定义勾选改为 GroupGrid 格子形式 -->
        <ol class="pcs-config-entries">
          <li
            v-for="(entry, index) in entries"
            :key="`${entry.game}:${entry.operator_id}`"
            class="pcx-card pcs-config-entry"
          >
            <header class="pcs-entry-head">
              <div class="pcs-entry-identity">
                <OperatorAvatar
                  class="pcx-av-36"
                  :avatar="operatorOf(entry)?.avatar || ''"
                  :name="nameOf(entry)"
                  :rarity="operatorOf(entry)?.rarity ?? 3"
                />
                <div class="pcs-entry-title">
                  <strong>{{ nameOf(entry) }}</strong>
                  <span class="pcx-muted">{{ entry.game }} · 已选 {{ entry.target_ids.length }} 项</span>
                </div>
              </div>

              <div class="pcs-entry-controls">
                <div class="pcs-preset-inline">
                  <select v-model="entry.preset" :aria-label="'目标预设 · ' + nameOf(entry)" @change="setPreset(entry)">
                    <option v-for="preset in PRESETS" :key="preset.id" :value="preset.id">
                      {{ preset.label }}
                    </option>
                  </select>
                </div>
                <button
                  type="button"
                  class="pcx-btn is-secondary is-sm"
                  :aria-label="`上移 ${nameOf(entry)}`"
                  :disabled="index === 0"
                  @click="move(index, -1)"
                >上移</button>
                <button
                  type="button"
                  class="pcx-btn is-secondary is-sm"
                  :aria-label="`下移 ${nameOf(entry)}`"
                  :disabled="index === entries.length - 1"
                  @click="move(index, 1)"
                >下移</button>
                <button
                  type="button"
                  class="pcx-btn is-secondary is-sm"
                  @click="remove(entry)"
                >移除</button>
              </div>
            </header>

            <!-- 自定义预设：复用格子选择器，支持分组全选与 Shift 连选 -->
            <div v-if="entry.preset === 'custom'" class="pcs-entry-custom">
              <div class="pcs-entry-custom-head">
                <span class="pcx-muted">点选格子配置本密探征集范围（按住 Shift 可连选区间）</span>
                <span class="pcs-picked-summary">已选 {{ entry.target_ids.length }} 项</span>
              </div>
              <ReviewTargetGrid
                v-model="entry.target_ids"
                :groups="configGroupsFor(entry)"
                mode="config"
              />
            </div>
          </li>
        </ol>

        <!-- 3. 底部保存条 -->
        <footer class="pcx-card pcs-config-foot">
          <p v-if="error" class="pcx-inline-note is-danger" role="alert">{{ error }}</p>
          <p v-else-if="dirty" class="pcx-muted pcs-config-status">有未保存的名单修改</p>
          <button type="submit" class="pcx-btn is-primary">{{ busy ? '正在保存…' : '保存征集名单' }}</button>
        </footer>
      </fieldset>
    </form>
  </section>
</template>

<script setup>
import { computed, ref } from 'vue'
import { updateContributionConfig } from '@/api/operatorContribution.js'
import OperatorAvatar from '@/components/operator/OperatorAvatar.vue'
import ReviewTargetGrid from './ReviewTargetGrid.vue'
import { dialog } from '@/utils/dialog.js'
import { GAMES, GROUPS, PRESETS, presetTargets, staffTargetGroups } from './model.js'

const props = defineProps({ overview: { type: Object, required: true }, catalog: { type: Array, required: true } })
const emit = defineEmits(['saved'])
const initialRevision = props.overview.revision
const game = ref(props.overview.game || GAMES[0])
const newGame = ref(game.value)
const search = ref('')
const busy = ref(false)
const error = ref('')
const entries = ref(props.overview.operators.map(({ entry }) => ({ ...entry, target_ids: [...entry.target_ids] })))
const startsAt = ref(toLocal(props.overview.window.starts_at))
const endsAt = ref(toLocal(props.overview.window.ends_at))
const roster = computed(() => new Map([
  ...props.catalog.map(op => [op.id, op]),
  ...props.overview.operators.map(op => [op.entry.operator_id, op])
]))
const operatorOf = entry => roster.value.get(entry.operator_id)
const targetIds = GROUPS.flatMap(group => group.items.map(item => item.id))
const configGroups = {
  regular: staffTargetGroups(targetIds),
  threeStar: staffTargetGroups(targetIds, 3)
}
const configGroupsFor = entry => operatorOf(entry)?.rarity === 3 ? configGroups.threeStar : configGroups.regular
const configState = () => JSON.stringify([startsAt.value, endsAt.value, game.value, entries.value])
const savedState = configState()
const dirty = computed(() => configState() !== savedState)
const candidates = computed(() => props.catalog.filter(op => {
  const query = search.value.toLowerCase()
  return !op.spOf && op.games?.includes(newGame.value) && !entries.value.some(entry => entry.game === newGame.value && entry.operator_id === op.id) &&
    [op.id, op.name, op.alias].some(value => String(value || '').toLowerCase().includes(query))
}).slice(0, 8))
const nameOf = entry => operatorOf(entry)?.name || recommendedNames[entry.operator_id] || entry.operator_id

const recommendedNames = {
  char_133_zhudali: '竺大力', char_134_anshigao: '安世高', char_135_gaoshun: '高顺', char_136_feizhi: '肥致',
  char_030_feiyun: '飞云', char_029_xiuqiu: '绣球', char_025_queshi: '雀使', char_020_wudan: '伍丹', char_028_zhouqun: '周群'
}

function toLocal(value) {
  return value ? new Date(Date.parse(value) + 8 * 3600000).toISOString().slice(0, 16) : ''
}

function recommend() {
  game.value = GAMES[0]
  newGame.value = game.value
  startsAt.value ||= '2026-12-01T00:00'
  endsAt.value ||= '2026-12-04T00:00'
  entries.value = Object.keys(recommendedNames).map((operator_id, index) => {
    const preset = index < 4 ? 'full' : index < 6 ? 'custom' : 'max'
    const target_ids = preset === 'custom' ? [...presetTargets('high'), 'current-max-13', 'current-max-19'] : presetTargets(preset)
    return { operator_id, game: game.value, preset, target_ids }
  })
}

function add(op) {
  entries.value.push({ operator_id: op.id, game: newGame.value, preset: 'full', target_ids: presetTargets('full') })
  search.value = ''
}

function move(index, offset) {
  const [entry] = entries.value.splice(index, 1)
  entries.value.splice(index + offset, 0, entry)
}

async function remove(entry) {
  const saved = props.overview.operators.some(op => op.entry.operator_id === entry.operator_id && op.entry.game === entry.game)
  if (saved && !await dialog.confirm({
    title: `移除${nameOf(entry)}？`,
    message: '保存征集名单后，玩家将无法继续投稿。已有投稿和核对记录会保留。',
    confirmText: '移除', cancelText: '保留', type: 'danger'
  })) return
  entries.value = entries.value.filter(value => value !== entry)
}

function setPreset(entry) {
  if (entry.preset !== 'custom') entry.target_ids = presetTargets(entry.preset)
}

async function save() {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    if (entries.value.some(entry => !entry.target_ids.length)) {
      error.value = '请为名单中的每位密探至少选一项。'
      return
    }
    await updateContributionConfig({
      expected_revision: initialRevision,
      starts_at: new Date(startsAt.value + '+08:00').toISOString(),
      ends_at: new Date(endsAt.value + '+08:00').toISOString(),
      game: game.value,
      entries: entries.value
    })
    emit('saved')
  } catch (failure) {
    error.value = failure?.message || '征集名单未保存，请重试。'
  } finally {
    busy.value = false
  }
}
</script>
