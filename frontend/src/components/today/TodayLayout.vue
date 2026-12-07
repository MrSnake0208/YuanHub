<template>
  <div class="today-page">
    <IslandSidebar />
    <main id="main-content" class="today-main">
      <slot name="lobby" />
      <section class="today-content" :data-tour="showOverview ? undefined : 'today-overview'">
        <div class="wrap today-wrap">
          <slot name="recent-update" />
          <slot name="status" />
          <slot name="onboarding" />
          <div v-if="showOverview" v-show="!hideOverview" :inert="hideOverview ? '' : undefined" class="today-overview" data-tour="today-overview">
            <div id="today-reminders" class="today-reminders-target"><slot name="highlights" /></div>
            <div class="today-workspace">
              <div v-for="(column, index) in columns" :key="index" class="today-column" :class="index === 0 ? 'today-primary' : 'today-secondary'">
                <template v-for="id in column" :key="id">
                  <slot :name="id" />
                </template>
              </div>
            </div>
          </div>
        </div>
      </section>
    </main>
  </div>
</template>

<script setup>
import IslandSidebar from '../IslandSidebar.vue'
defineProps({ columns: { type: Array, required: true }, showOverview: Boolean, hideOverview: Boolean })
</script>

<style scoped>
.today-page { color: var(--ink); }
</style>
<style scoped src="./todayLayoutDesktop.css"></style>
<style scoped src="./todayLayoutMobile.css"></style>
