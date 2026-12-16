<template>
  <div class="today-page">
    <IslandSidebar />
    <main id="main-content" class="today-main" :class="{ 'with-filing': site }">
      <slot name="lobby" />
      <section class="today-content">
        <div class="wrap today-wrap">
          <slot name="recent-update" />
          <slot name="status" />
          <slot name="onboarding" />
          <slot name="year-review" />
          <div v-if="showOverview" v-show="!hideOverview" :inert="hideOverview ? '' : undefined" class="today-overview">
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
      <footer v-if="site" class="today-info wrap">
        <DocumentLinks />
        <SiteFiling />
      </footer>
    </main>
  </div>
</template>

<script setup>
import IslandSidebar from '../IslandSidebar.vue'
import DocumentLinks from '../account/DocumentLinks.vue'
import SiteFiling from '../SiteFiling.vue'
import { site } from '../../config/site.js'
defineProps({ columns: { type: Array, required: true }, showOverview: Boolean, hideOverview: Boolean })
</script>

<style scoped>
.today-page { color: var(--ink); }
.today-main.with-filing { display: flex; flex-direction: column; }
.today-info { margin-top: auto; width: 100%; text-align: center; font-size: 13px; padding-bottom: calc(22px + env(safe-area-inset-bottom)); }
.today-info :deep(.document-links) { justify-content: center; }
</style>
<style scoped src="./todayLayoutDesktop.css"></style>
<style scoped src="./todayLayoutMobile.css"></style>
