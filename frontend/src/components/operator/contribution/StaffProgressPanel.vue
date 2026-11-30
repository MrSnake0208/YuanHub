<template>
  <section class="pcs-progress-panel" aria-label="整理进度">
    <section class="pcx-roster-strip" aria-labelledby="pcs-prog-ops-title">
      <div class="pcx-strip-head">
        <h2 id="pcs-prog-ops-title">本轮 {{ operators.length }} 位密探整理进度</h2>
        <span class="pcx-roster-summary">
          总计已确认 <strong>{{ totalDone }}</strong> / {{ totalItems }} 项
        </span>
      </div>
      <p v-if="!operators.length" class="pcx-muted pcx-empty-inline">征集名单还没发布。</p>
      <ul v-else class="pcx-roster-grid">
        <li v-for="op in operators" :key="op.game + ':' + op.id">
          <button
            type="button"
            class="pcx-op-tile"
            :class="{ 'is-active': op === activeOp }"
            :aria-current="op === activeOp ? 'true' : undefined"
            :disabled="organizing"
            @click="$emit('select-operator', op)"
          >
            <OperatorAvatar class="pcx-av-36" :avatar="op.avatar || ''" :name="op.name" :rarity="op.rarity ?? 3" />
            <span class="pcx-op-tile-body">
              <span class="pcx-op-tile-top">
                <strong class="pcx-op-name">{{ op.name }}<small v-if="multipleGames"> · {{ op.game }}</small></strong>
                <span v-if="op.done === op.items.length" class="pcx-status is-accepted">已收齐</span>
                <span v-else class="pcx-muted pcx-op-tail">差 {{ op.items.length - op.done }}</span>
              </span>
              <span class="pcx-op-tile-meter">
                <span class="pcx-meter-track" aria-hidden="true">
                  <i :style="{ width: `${(op.done / op.items.length) * 100}%` }"></i>
                </span>
                <small class="pcx-op-frac">{{ op.done }}/{{ op.items.length }}</small>
              </span>
            </span>
          </button>
        </li>
      </ul>
    </section>

    <header v-if="activeOp" class="pcx-op-banner">
      <div class="pcx-op-identity">
        <OperatorAvatar class="pcx-av-48" :avatar="activeOp.avatar || ''" :name="activeOp.name" :rarity="activeOp.rarity ?? 3" />
        <div class="pcx-op-title-block">
          <div class="pcx-op-name-line">
            <h2>{{ activeOp.name }}</h2>
            <span class="pcx-op-meta">{{ activeOp.game }}<template v-if="activeOp.prof.length"> · {{ activeOp.prof.join(' · ') }}</template></span>
          </div>
          <p class="pcs-prog-sub pcx-muted">
            玩家实拍 {{ activeOp.done - staffCount }} · 站务整理 {{ staffCount }} · 待补 {{ activeOp.items.length - activeOp.done }}
          </p>
        </div>
      </div>
      <div class="pcx-op-progress" :class="{ 'is-full': activeOp.done === activeOp.items.length }">
        <span class="pcx-progress-num">{{ activeOp.done }}<small>/{{ activeOp.items.length }}</small></span>
        <span class="pcx-progress-label">已确认</span>
      </div>
    </header>

    <div v-if="selectedItem" class="pcs-organize-bar">
      <div class="pcs-organize-target">
        <span class="pcs-admin-pill">站务整理</span>
        <strong>{{ selectedItem.label }}</strong>
        <span class="pcs-state-chip" :class="`is-${selectedItem.state}`">{{ STATE_LABEL[selectedItem.state] }}</span>
      </div>
      <div class="pcs-organize-actions">
        <button
          v-if="!isFilled(selectedItem.state)"
          type="button"
          class="pcx-btn is-secondary is-sm"
          :disabled="organizing"
          @click="$emit('organize', [selectedItem.id], true)"
        >标为站务整理</button>
        <button
          v-else-if="selectedItem.state === 'staff'"
          type="button"
          class="pcx-btn is-secondary is-sm"
          :disabled="organizing"
          @click="$emit('organize', [selectedItem.id], false)"
        >撤回整理</button>
        <button
          v-if="unconfirmedInGroup.length"
          type="button"
          class="pcx-btn is-secondary is-sm"
          :disabled="organizing"
          @click="$emit('organize', unconfirmedInGroup, true)"
        >「{{ selectedGroup.label }}」剩余 {{ unconfirmedInGroup.length }} 项标为整理</button>
        <button
          v-if="staffInGroup.length"
          type="button"
          class="pcx-btn is-secondary is-sm"
          :disabled="organizing"
          @click="$emit('organize', staffInGroup, false)"
        >撤回本组 {{ staffInGroup.length }} 项整理</button>
      </div>
    </div>

    <p v-if="error" class="pcx-inline-note is-danger" role="alert">{{ error }}</p>
    <div v-if="activeOp" class="pcs-prog-groups">
      <GroupGrid
        v-for="group in activeOp.groups"
        :key="group.key"
        :group="group"
        :open="openGroups.includes(group.key)"
        :selected-id="selectedItem?.id || ''"
        :disabled="organizing"
        @toggle="$emit('toggle', group.key)"
        @select="$emit('select-item', $event)"
      />
    </div>
  </section>
</template>

<script setup>
import { computed } from 'vue'
import OperatorAvatar from '@/components/operator/OperatorAvatar.vue'
import GroupGrid from './GroupGrid.vue'
import { isFilled } from './model.js'

const props = defineProps({
  operators: { type: Array, required: true },
  activeOp: Object,
  selectedItem: Object,
  openGroups: { type: Array, required: true },
  organizing: Boolean,
  error: String
})
defineEmits(['select-operator', 'select-item', 'toggle', 'organize'])

const STATE_LABEL = { player: '玩家实拍', mine: '玩家实拍', staff: '站务整理', missing: '待补', pending: '待核对', reshoot: '需补拍' }
const selectedGroup = computed(() => props.activeOp?.groups.find(group => group.key === props.selectedItem?.group))
const unconfirmedInGroup = computed(() => selectedGroup.value?.items.filter(item => !isFilled(item.state)).map(item => item.id) || [])
const staffInGroup = computed(() => selectedGroup.value?.items.filter(item => item.state === 'staff').map(item => item.id) || [])
const staffCount = computed(() => props.activeOp?.items.filter(item => item.state === 'staff').length ?? 0)
const totalDone = computed(() => props.operators.reduce((total, op) => total + op.done, 0))
const totalItems = computed(() => props.operators.reduce((total, op) => total + op.items.length, 0))
const multipleGames = computed(() => new Set(props.operators.map(op => op.game)).size > 1)
</script>
