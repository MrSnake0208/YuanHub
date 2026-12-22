<template>
  <div class="today-page">
    <main id="main-content" class="today-main" :class="{ 'with-filing': site }">
      <slot name="lobby" />
      <section class="today-content" tabindex="-1" aria-label="今日内容">
        <div class="wrap today-wrap">
          <slot name="year-review" />
          <slot name="recent-update" />
          <slot name="status" />
          <slot name="onboarding" />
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
          <slot name="year-review-bottom" />
        </div>
      </section>
      <footer class="today-info wrap">
        <DocumentLinks v-if="site" />
        <SiteFiling />
      </footer>
    </main>
  </div>
</template>

<script setup>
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
