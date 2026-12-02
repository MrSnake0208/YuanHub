<template>
  <section v-if="editableStars.length" class="star-breakthrough" aria-label="星石突破记录">
    <strong>星石突破</strong>
    <div class="breakthrough-fields">
      <div v-for="{ star, label, options } in editableStars" :key="star.instance_id" class="breakthrough-field" :data-quality="star.quality">
        <span class="breakthrough-name" :title="label">
          <span class="breakthrough-stone">{{ star.name }}</span>
          <span class="breakthrough-level">{{ star.level }}级</span>
        </span>
        <PlannerSelect
          :model-value="value(star)"
          :options="options"
          :label="label + '突破状态'"
          :disabled="saving"
          :menu-width="68"
          compact
          soft
          manual-commit
          @update:model-value="change(star, $event)"
        />
      </div>
    </div>
    <button v-if="Object.keys(changes).length" class="btn small" type="button" :disabled="saving" @click="save">{{ saving ? '保存中…' : '保存星石突破' }}</button>
    <p class="action-feedback" v-if="message" role="status">{{ message }}</p>
  </section>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import PlannerSelect from './PlannerSelect.vue'
import { patchCurrentStarState } from '../../api/starState.js'
import { STAR_QUALITY_LABELS } from '../../data/starDiscs.js'
import { starBreakthroughOptions, starBreakthroughPatch } from '../../domain/starBreakthrough.js'

const props = defineProps({ accountId: { type: String, required: true }, state: Object, loadout: Object })
const emit = defineEmits(['saved'])
const changes = ref({}), saving = ref(false), message = ref('')
const stateKey = state => JSON.stringify([props.accountId, state?.generation, state?.revision])
const scope = computed(() => stateKey(props.state))
let savedScope = null
const editableStars = computed(() => {
  const ids = new Set(Object.values(props.loadout || {}).filter(Boolean))
  return (props.state?.inventory || []).flatMap(star => {
    if (!ids.has(star.instance_id)) return []
    const [unbroken, broken] = starBreakthroughOptions(star)
    if (broken === undefined) return []
    const label = `${star.name} ${star.level}级，${STAR_QUALITY_LABELS[star.quality]}色星石`
    return [{ star, label, options: [
      { value: broken, label: '已突破' },
      { value: unbroken, label: '未突破' },
    ] }]
  })
})
watch(scope, key => {
  changes.value = {}
  if (key !== savedScope) message.value = ''
  savedScope = null
  saving.value = false
})
function value(star) {
  return (Object.hasOwn(changes.value, star.instance_id) ? changes.value[star.instance_id] : star.breakthrough_stage) ?? ''
}
function change(star, stage) {
  changes.value[star.instance_id] = stage
  message.value = ''
  void save()
}
async function save() {
  if (saving.value || !props.state) return
  const key = scope.value
  const selected = Object.fromEntries(editableStars.value
    .map(({ star }) => star.instance_id)
    .filter(id => Object.hasOwn(changes.value, id))
    .map(id => [id, changes.value[id]]))
  if (!Object.keys(selected).length) return
  saving.value = true
  try {
    const response = await patchCurrentStarState(props.accountId, starBreakthroughPatch(props.state, selected))
    if (scope.value !== key) return
    changes.value = {}
    savedScope = stateKey(response.state)
    message.value = '星石突破已保存'
    emit('saved', response.state)
  } catch (error) {
    if (scope.value === key) message.value = error.status === 409 ? '星石档案已变化，请重新打开编辑器后核对' : '保存失败，请重试'
  } finally {
    if (scope.value === key) saving.value = false
  }
}
</script>

<style scoped>
.star-breakthrough { margin-block-start: 5px; }
.star-breakthrough > .btn { margin-block-start: 4px; }
.star-breakthrough p { font-size: 12px; margin: 4px 0 0; }
.breakthrough-fields {
  display: grid;
  grid-template-columns: repeat(var(--operator-star-grid-columns, 3), minmax(0, 1fr));
  gap: var(--operator-star-grid-gap, 6px);
  margin: 4px 0 0;
}
.breakthrough-field {
  display: grid;
  grid-template-columns: minmax(0, 1fr) max-content;
  align-items: center;
  gap: 2px;
  min-width: 0;
  --breakthrough-quality: var(--ink-60, #8c8077);
}
.breakthrough-field[data-quality="orange"] { --breakthrough-quality: var(--theme-accent-text, #ad5b19); }
.breakthrough-field[data-quality="purple"] { --breakthrough-quality: var(--theme-purple-text, #785fa1); }
.breakthrough-field[data-quality="blue"] { --breakthrough-quality: var(--theme-info-text, #4f729c); }
.breakthrough-field[data-quality="green"] { --breakthrough-quality: var(--theme-success-text, #557955); }
.breakthrough-name {
  display: flex;
  align-items: baseline;
  gap: 2px;
  min-width: 0;
  padding-inline-start: 3px;
  font-size: 11px;
  font-weight: 700;
  white-space: nowrap;
}
.breakthrough-name::before {
  flex: 0 0 5px;
  align-self: center;
  height: 5px;
  margin-inline-end: 2px;
  border-radius: 50%;
  background: var(--breakthrough-quality);
  content: '';
}
.breakthrough-stone { overflow: hidden; text-overflow: ellipsis; }
.breakthrough-level { flex: none; color: var(--ink-60); font-size: 10px; }
.breakthrough-field :deep(.planner-select) { width: auto; }
.breakthrough-field :deep(.planner-select.compact .planner-select-trigger) {
  grid-template-columns: auto 9px;
  gap: 2px;
  min-height: 28px;
  padding: 2px;
  border-width: 1px;
  border-radius: 7px;
  font-size: 11px;
  white-space: nowrap;
}
.breakthrough-field :deep(.planner-select-trigger > svg) { width: 9px; height: 9px; }
.breakthrough-field :deep(.planner-select-menu.is-soft) {
  padding: 3px;
  border-radius: 7px;
  font-size: 11px;
  line-height: 1.4;
}
.breakthrough-field :deep(.planner-select-menu.is-soft .planner-select-option) {
  grid-template-columns: minmax(0, 1fr) 10px;
  gap: 3px;
  min-height: 28px;
  padding: 3px 4px;
  border-radius: 5px;
  white-space: nowrap;
}
.breakthrough-field :deep(.planner-select-option > svg) { width: 10px; height: 10px; }
</style>
