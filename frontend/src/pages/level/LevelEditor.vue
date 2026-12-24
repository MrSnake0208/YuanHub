<template>
  <form id="adm-level-form" class="adm-form" :class="{ 'adm-form-busy': busy }" novalidate @submit.prevent="$emit('save')">
    <fieldset class="adm-fieldset" :disabled="busy">
      <legend>基础与分类</legend>
      <div class="adm-level-main-fields">
        <label class="adm-field"><span>名称</span><input v-model.trim="form.name" name="name" autocomplete="off" /></label>
        <label class="adm-field"><span>游戏</span><select v-model="form.game"><option v-for="game in games" :key="game">{{ game }}</option></select></label>
        <label class="adm-field"><span>排序值<em>小的在前</em></span><input v-model.number="form.sortOrder" type="number" min="0" step="1" /></label>
      </div>
      <div class="adm-grid-3">
        <label class="adm-field"><span>一级分类</span><input v-model.trim="form.catOne" autocomplete="off" /></label>
        <label class="adm-field"><span>二级分类</span><input v-model.trim="form.catTwo" autocomplete="off" /></label>
        <label class="adm-field"><span>三级分类</span><input v-model.trim="form.catThree" autocomplete="off" placeholder="无" /></label>
      </div>
      <!-- 各游戏共用一份日历分类，保存时写入每个游戏的日程。 -->
      <div v-if="showCalendar && form.catOne === '活动'" class="adm-grid-3">
        <label class="adm-field adm-level-subtype">
          <span>日历分类</span>
          <select v-model="form.calendarSubtype">
            <option value="LARGE_EVENT">{{ CALENDAR_SUBTYPES.LARGE_EVENT.label }}</option>
            <option value="SIGN_IN">{{ CALENDAR_SUBTYPES.SIGN_IN.label }}</option>
          </select>
        </label>
      </div>
    </fieldset>
    <fieldset class="adm-fieldset" :disabled="busy">
      <legend>标识与开放</legend>
      <div class="adm-grid-2">
        <label class="adm-field"><span>Stage ID</span><input v-model.trim="form.stageId" class="adm-mono" autocomplete="off" spellcheck="false" /></label>
        <label class="adm-field"><span>Level ID</span><input v-model.trim="form.levelId" class="adm-mono" autocomplete="off" spellcheck="false" /></label>
      </div>
      <div class="adm-grid-2">
        <div class="adm-field">
          <span>开放状态</span>
          <div class="adm-seg adm-level-open" role="group" aria-label="开放状态">
            <button type="button" :aria-pressed="form.isOpen" @click="form.isOpen = true">开放</button>
            <button type="button" :aria-pressed="!form.isOpen" @click="form.isOpen = false">未开放</button>
          </div>
        </div>
        <label class="adm-field">
          <span>关卡结束时间<em v-if="!autoEnd">可空，需带时区</em></span>
          <input v-if="autoEnd" disabled placeholder="按下方日历时间自动计算" />
          <input v-else v-model.trim="form.endTime" class="adm-mono" autocomplete="off" placeholder="2026-09-07T23:59:59+08:00" />
        </label>
        <label v-if="isNew" class="adm-field"><span>目录状态</span><select v-model="form.status"><option value="ACTIVE">有效</option><option value="ARCHIVED">已归档</option></select></label>
      </div>
    </fieldset>
    <fieldset v-if="showCalendar" class="adm-fieldset" :disabled="busy">
      <legend>日历时间 <span class="adm-level-legend-hint">北京时间，两端日期都留空即取消</span></legend>
      <fieldset v-for="(schedule, index) in schedules" :key="schedule.game" class="adm-fieldset adm-level-schedule">
        <legend>
          {{ schedule.game }}
          <button v-if="schedules.length === 2" type="button" class="adm-btn adm-btn-sm" :disabled="!schedule.startDate"
            @click="copySchedule(schedule, schedules[1 - index])">复制到{{ schedules[1 - index].game }}</button>
        </legend>
        <div class="adm-grid-4">
          <label class="adm-field"><span>开始日期</span><input v-model="schedule.startDate" type="date" max="9999-12-31" /></label>
          <label class="adm-field"><span>开始时间</span><input :value="schedule.startTime ?? '05:00'" type="time" @input="schedule.startTime = $event.target.value" /></label>
          <label class="adm-field"><span>结束日期</span><input v-model="schedule.endDate" type="date" max="9999-12-31" :min="schedule.startDate || undefined" /></label>
          <label class="adm-field"><span>结束时间</span><input :value="schedule.endTime ?? defaultScheduleEnd" type="time" @input="schedule.endTime = $event.target.value" /></label>
        </div>
      </fieldset>
      <p v-if="form.catOne === '白鹄'" class="adm-level-legend-hint">未设置日历时间时，按关卡名称中的年月生成当月日历。</p>
    </fieldset>
  </form>
</template>

<script setup>
import { computed } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { CALENDAR_SUBTYPES } from '../../data/activityCalendarTypes.js'

const props = defineProps({
  form: Object,
  isNew: Boolean,
  busy: Boolean,
  games: Array,
  showCalendar: Boolean,
  schedules: Array,
  defaultScheduleEnd: String,
  beforeLeave: { type: Function, required: true }
})
defineEmits(['save'])

const autoEnd = computed(() => props.showCalendar && props.schedules.some(schedule => schedule.endDate))
function copySchedule(source, target) {
  for (const key of ['startDate', 'startTime', 'endDate', 'endTime']) target[key] = source[key]
}

// Register when a draft exists, after the startup router callback has finished mounting the app.
onBeforeRouteLeave(() => props.beforeLeave())
</script>

<style scoped>
.adm-level-main-fields { display: grid; grid-template-columns: minmax(0, 2fr) repeat(2, minmax(0, 1fr)); gap: 12px; }
.adm-level-legend-hint { color: var(--ink-60); font-size: 13px; font-weight: 400; }
.adm-level-schedule > legend { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 6px; width: 100%; margin-bottom: 8px; }
.adm-level-subtype { max-width: 240px; }
.adm-level-open { align-self: flex-start; }
.adm-level-open button { min-width: 64px; }

@container (max-width: 560px) {
  .adm-level-main-fields { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .adm-level-main-fields > :first-child { grid-column: 1 / -1; }
}
@media (max-width: 767px) {
  .adm-level-main-fields { grid-template-columns: minmax(0, 1fr); }
}
</style>
