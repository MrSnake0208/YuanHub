<template>
  <section class="pcx-card pcx-config" aria-labelledby="pcx-config-title">
    <h3 id="pcx-config-title" class="pcx-card-title">征集名单</h3>
    <form @submit.prevent="save">
      <fieldset :disabled="busy">
        <div class="pcx-state-fields">
          <label>开始（北京时间）<input v-model="startsAt" type="datetime-local" required /></label>
          <label>结束（北京时间）<input v-model="endsAt" type="datetime-local" required /></label>
          <label>默认游戏<select v-model="game" @change="newGame = game"><option v-for="value in GAMES" :key="value">{{ value }}</option></select></label>
        </div>
        <button v-if="!initialRevision && !entries.length" class="btn small" type="button" @click="recommend">使用推荐名单</button>

        <div class="pcx-state-fields">
          <label>搜索图鉴<input v-model.trim="search" type="search" placeholder="密探名或编号" /></label>
          <label>添加到<select v-model="newGame"><option v-for="value in GAMES" :key="value">{{ value }}</option></select></label>
        </div>
        <ul v-if="search && candidates.length" class="pcx-config-list">
          <li v-for="op in candidates" :key="op.id">
            <button class="btn small" type="button" @click="add(op)">{{ op.name }} · 添加</button>
          </li>
        </ul>
        <p v-else-if="search" class="pcx-muted">没有找到可添加的密探。</p>

        <ol class="pcx-config-list">
          <li v-for="(entry, index) in entries" :key="entry.game + ':' + entry.operator_id" class="pcx-card pcx-config-entry">
            <div class="pcx-card-head">
              <strong>{{ nameOf(entry.operator_id) }} · {{ entry.game }}</strong>
              <div class="pcx-review-actions">
                <button type="button" class="btn small" :aria-label="'上移' + nameOf(entry.operator_id)" :disabled="index === 0" @click="move(index, -1)">上移</button>
                <button type="button" class="btn small" :aria-label="'下移' + nameOf(entry.operator_id)" :disabled="index === entries.length - 1" @click="move(index, 1)">下移</button>
                <button type="button" class="btn small" @click="remove(entry)">移除</button>
              </div>
            </div>
            <label class="pcx-config-preset">目标预设
              <select v-model="entry.preset" @change="setPreset(entry)">
                <option v-for="preset in PRESETS" :key="preset.id" :value="preset.id">{{ preset.label }}</option>
              </select>
            </label>
            <div v-if="entry.preset === 'custom'" class="pcx-target-picker">
              <p class="pcx-muted">已选 {{ entry.target_ids.length }} 项</p>
              <details v-for="group in GROUPS" :key="group.key">
                <summary>{{ group.label }} · {{ group.items.filter(item => entry.target_ids.includes(item.id)).length }}/{{ group.items.length }}</summary>
                <label><input type="checkbox" :checked="group.items.every(item => entry.target_ids.includes(item.id))" @change="toggleGroup(entry, group, $event.target.checked)" />全选本组</label>
                <div class="pcx-target-options">
                  <label v-for="item in group.items" :key="item.id"><input v-model="entry.target_ids" type="checkbox" :value="item.id" />{{ item.label }}</label>
                </div>
              </details>
            </div>
          </li>
        </ol>
        <p v-if="error" role="alert" class="pcx-inline-note is-danger">{{ error }}</p>
        <button class="btn" type="submit">{{ busy ? '正在保存…' : '保存征集名单' }}</button>
      </fieldset>
    </form>
  </section>
</template>

<script setup>
import { computed, ref } from 'vue'
import { updateContributionConfig } from '@/api/operatorContribution.js'
import { dialog } from '@/utils/dialog.js'
import { GAMES, GROUPS, PRESETS, presetTargets } from './model.js'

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
const names = computed(() => Object.fromEntries([
  ...props.overview.operators.map(op => [op.entry.operator_id, op.name]),
  ...props.catalog.map(op => [op.id, op.name])
]))
const candidates = computed(() => props.catalog.filter(op => {
  const query = search.value.toLowerCase()
  return !op.spOf && op.games?.includes(newGame.value) && !entries.value.some(entry => entry.game === newGame.value && entry.operator_id === op.id) &&
    [op.id, op.name, op.alias].some(value => String(value || '').toLowerCase().includes(query))
}).slice(0, 8))
const nameOf = id => names.value[id] || recommendedNames[id] || id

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
    title: `移除${nameOf(entry.operator_id)}？`,
    message: '保存征集名单后，玩家将无法继续投稿。已有投稿和核对记录会保留。',
    confirmText: '移除', cancelText: '保留', type: 'danger'
  })) return
  entries.value = entries.value.filter(value => value !== entry)
}

function setPreset(entry) {
  if (entry.preset !== 'custom') entry.target_ids = presetTargets(entry.preset)
}

function toggleGroup(entry, group, include) {
  const ids = group.items.map(item => item.id)
  entry.target_ids = include
    ? [...new Set([...entry.target_ids, ...ids])]
    : entry.target_ids.filter(id => !ids.includes(id))
}

async function save() {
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
