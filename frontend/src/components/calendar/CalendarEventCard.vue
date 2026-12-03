<template>
  <article class="calendar-event" :class="{ 'is-ending': ending, 'is-detail': variant === 'detail', 'is-day': variant === 'day', 'is-personal': personal, 'is-subscription-completed': item.completedForAccount }" :style="display.style" :data-type-color="display.color" :data-event-id="item.id">
    <div class="calendar-event-heading">
      <div class="calendar-event-identity">
        <div class="calendar-badges"><span class="calendar-game">{{ item.game }}</span><span class="calendar-category" :class="{ 'is-muted': variant !== 'card' && display.label === '类型未标注', 'is-untyped': display.label === '类型未标注' }">{{ display.path }}</span></div>
        <component :is="variant === 'day' ? 'h3' : headingTag" v-if="variant !== 'detail'" class="calendar-event-title" :aria-label="item.completedForAccount ? `${item.title}，本期已完成` : undefined" tabindex="-1">
          <Check v-if="item.completedForAccount" :size="15" class="calendar-completed-check" aria-hidden="true" />
          <button v-if="openable && !privateItem" type="button" class="calendar-event-title-link" aria-haspopup="dialog" :aria-label="`查看详情：${item.title}`" @click="$emit('open-detail', $event)">{{ item.title }}</button>
          <template v-else>{{ item.title }}</template>
        </component>
        <p v-if="item.source_type === 'RECRUITMENT_POOL' && item.category === 'RECRUITMENT' && item.up_agent_names?.length" class="calendar-description calendar-up-agents">UP 密探：{{ item.up_agent_names.join('、') }}</p>
      </div>
      <div class="calendar-event-status">
        <span v-for="status in statuses" :key="status" class="calendar-state">{{ status }}</span>
        <strong v-if="deadline" class="calendar-deadline">{{ deadline }}</strong>
      </div>
    </div>
    <p class="calendar-range"><Repeat2 v-if="item.recurrence === 'MONTHLY'" :size="15" aria-label="每月固定" /><Clock3 :size="15" aria-hidden="true" /> {{ calendarRangeLabel(item) }}</p>
    <p v-if="variant === 'card' && !privateItem && !item.end_time" class="calendar-hint">具体时间未提供</p>
    <p v-if="item.description" class="calendar-description">{{ item.description }}</p>
    <p v-if="display.association" class="calendar-hint calendar-association">{{ display.association }}</p>
    <div class="calendar-event-foot">
      <span class="calendar-hint">{{ privateItem ? '仅自己可见' : sourceLabel }}</span>
      <a v-if="item.source_url" :href="item.source_url" target="_blank" rel="noopener noreferrer">查看来源 <ExternalLink :size="15" aria-hidden="true" /></a>
    </div>
    <CalendarRewardChecklist v-if="variant === 'detail' && !privateItem" :event="item" />
    <div v-if="privateItem && privateContext" class="calendar-private-actions">
      <button type="button" :disabled="!!privateContext.busyId.value" @click="privateContext.open(item)">编辑事项</button>
      <button type="button" :disabled="!!privateContext.busyId.value" @click="privateContext.remove(item)">{{ privateContext.busyId.value === item.id ? '处理中…' : '删除事项' }}</button>
    </div>
    <CalendarSubscriptionControls v-else-if="!privateItem" :key="item.id" :item="item" :variant="variant" :show-rewards="variant === 'card' && showRewards" />
    <TodayRedeemCodes v-if="redeemEnabled && variant === 'detail' && !privateItem"
      :key="JSON.stringify([item.id, item.game, redeemUserId, redeemAccountId])"
      :game="item.game" :event-id="item.id" :account-id="redeemAccountId" :user-id="redeemUserId" />
  </article>
</template>

<script setup>
import { computed, inject } from 'vue'
import CalendarRewardChecklist from './CalendarRewardChecklist.vue'
import CalendarSubscriptionControls from './CalendarSubscriptionControls.vue'
import TodayRedeemCodes from '@/components/today/TodayRedeemCodes.vue'
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'
import { CALENDAR_SUBSCRIPTIONS } from '@/data/activityCalendarSubscriptions.js'
import { CALENDAR_PRIVATE_ITEMS, isPrivateCalendarItem } from '@/data/calendarPrivateItems.js'
import { Check, Repeat2, Clock3, ExternalLink } from '@lucide/vue'
import { addCalendarDays, calendarDeadline, calendarRangeLabel, calendarStatuses } from '@/data/activityCalendar.js'
import { calendarDisplay } from '@/data/activityCalendarTypes.js'
const props = defineProps({ item: { type: Object, required: true }, today: { type: String, required: true }, variant: { type: String, default: 'card' }, personal: Boolean, headingTag: { type: String, default: 'h4' }, openable: Boolean, showRewards: Boolean })
defineEmits(['open-detail'])
const context = inject(CALENDAR_SUBSCRIPTIONS, null)
const privateContext = inject(CALENDAR_PRIVATE_ITEMS, null)
const privateItem = computed(() => isPrivateCalendarItem(props.item))
const redeemEnabled = isFeatureEnabled(FEATURE_KEYS.REDEEM_CODES)
const redeemUserId = computed(() => context?.identity.value || '')
const redeemAccountId = computed(() => redeemUserId.value && context?.account.value?.game === props.item.game
  ? context.account.value.id : '')
const sourceLabel = computed(() => {
  if (props.item.source_type === 'LEVEL') return '来自关卡'
  if (props.item.source_type === 'RECRUITMENT_POOL') return '来自招募卡池'
  return '手工整理'
})
const display = computed(() => calendarDisplay(props.item))
const statuses = computed(() => calendarStatuses(props.item, props.today, context?.now.value))
const deadline = computed(() => calendarDeadline(props.item, props.today, context?.now.value))
const ending = computed(() => !privateItem.value && props.item.start_date <= props.today && props.item.end_date >= props.today && props.item.end_date <= addCalendarDays(props.today, 2))
</script>

<style scoped>
.calendar-event-title-link {
  min-height: 0;
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  font: inherit;
  text-align: start;
  text-decoration: underline;
  text-decoration-color: var(--ink-35);
  text-underline-offset: 3px;
  overflow-wrap: anywhere;
  cursor: pointer;
}
@media (hover: hover) {
  .calendar-event-title-link:hover { text-decoration-color: currentColor; }
}
</style>
