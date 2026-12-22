<template>
  <div class="today-skeleton" :class="{ 'skeleton-space': columns }" aria-hidden="true" inert>
    <div v-if="daily" class="reward-workspace compact-daily home-daily">
      <div class="daily-quick">
        <div class="daily-quick-heading"><strong class="skeleton-fill">今日奖励</strong></div>
        <fieldset>
          <div v-for="option in 3" :key="option" class="daily-quick-option">
            <label class="skeleton-fill"><span><b>…</b><small>…</small></span></label><button type="button" class="quick-edit"></button>
          </div>
        </fieldset>
        <div class="daily-quick-actions">
          <button class="primary-button skeleton-fill" type="button">勾选后记录</button>
          <a class="quick-inventory text-button skeleton-fill">前往库存<ArrowRight :size="13" /></a>
        </div>
      </div>
    </div>
    <div v-if="columns" class="today-workspace">
      <div v-for="(column, index) in columns" :key="index" class="today-column" :class="index ? 'today-secondary' : 'today-primary'">
        <template v-for="id in column" :key="id">
          <TodayKeyResources v-if="id === 'key_resources'" loading />
          <section v-else-if="id === 'checklist'" class="today-subscriptions">
            <header class="todo-heading"><h2 class="skeleton-fill">活动待办</h2><span class="todo-add"></span></header>
            <p class="todo-empty skeleton-fill">…</p>
          </section>
          <section v-else-if="id === 'training'" class="today-training">
            <header class="training-heading">
              <div class="training-heading-copy">
                <h2 class="skeleton-fill">我的养成计划</h2>
                <p class="training-hint skeleton-fill">…</p>
              </div>
            </header>
            <TodayTrainingDailySkeleton heading />
          </section>
          <section v-else-if="id === 'activities'" class="today-activity-summary">
            <header class="activity-heading"><div><h2 class="skeleton-fill">游戏活动</h2><p class="skeleton-fill">…</p></div></header>
            <TodayActivitySkeleton />
          </section>
          <section v-else-if="id === 'recent_harvest'" class="today-recent-harvest">
            <header class="harvest-heading"><h2 class="skeleton-fill">近 7 天收获</h2><a></a></header>
            <p class="skeleton-fill">&nbsp;</p>
          </section>
        </template>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ArrowRight } from '@lucide/vue'
import TodayKeyResources from '../today/TodayKeyResources.vue'
import TodayActivitySkeleton from './TodayActivitySkeleton.vue'
import TodayTrainingDailySkeleton from './TodayTrainingDailySkeleton.vue'
defineProps({ columns: Array, daily: Boolean })
</script>

<style scoped>
.today-skeleton.skeleton-space { min-block-size: 100vh; min-block-size: 100svh; }
.today-skeleton .skeleton-fill { color: transparent; }
.today-skeleton button { margin: 0; }
.today-skeleton .todo-heading h2 { font-size: 19px; }
@media (max-width: 767px) {
  .today-skeleton .todo-heading h2 { font-size: 17px; }
}
.today-column > section { border: 1px solid var(--line); background: var(--surface); }
h2 { font-family: var(--font-s); line-height: 1.5; }
p { line-height: 1.7; }
.today-subscriptions .todo-empty { font-size: 13px; }
.activity-heading p { line-height: 1.6; }
fieldset { border: 0; }
.primary-button { display: inline-flex; border: 1px solid transparent; font: inherit; font-size: 12px; font-weight: 800; }
.daily-quick-option > label { align-self: stretch; }
.daily-quick-option { border: 1px solid var(--line); border-radius: 9px; }
</style>
<style scoped src="../today/todayRecentHarvestDesktop.css"></style>
<style scoped src="../today/todayRecentHarvestMobile.css"></style>
<style scoped src="../today/todayLayoutDesktop.css"></style>
<style scoped src="../today/todayLayoutMobile.css"></style>
<style scoped src="../today/todaySubscriptionDesktop.css"></style>
<style scoped src="../today/todaySubscriptionMobile.css"></style>
<style scoped src="../today/todayTrainingDesktop.css"></style>
<style scoped src="../today/todayTrainingMobile.css"></style>
<style scoped src="../today/todayActivityDesktop.css"></style>
<style scoped src="../today/todayActivityMobile.css"></style>
<style scoped src="../inventory/dailyRewardLayoutDesktop.css"></style>
<style scoped src="../inventory/dailyRewardLayoutMobile.css"></style>
