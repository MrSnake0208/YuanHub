<template>
  <div class="page-skeleton star-skeleton" aria-hidden="true">
    <div v-if="view === 'import'" class="upload-layout">
      <div class="skeleton-panel">
        <div class="skeleton-fill skeleton-title"></div>
        <div class="upload-zone">
          <div class="skeleton-fill upload-icon"></div>
          <div class="skeleton-fill skeleton-line skeleton-short"></div>
        </div>
        <div class="skeleton-fill skeleton-line skeleton-short"></div>
      </div>
      <div class="skeleton-panel">
        <div class="skeleton-fill skeleton-title"></div>
        <div class="skeleton-fill skeleton-line skeleton-short"></div>
        <div class="skeleton-fill skeleton-line"></div>
      </div>
    </div>
    <div v-else-if="view === 'plan'" class="plan-layout">
      <div class="skeleton-panel">
        <div class="filters">
          <div v-for="field in 4" :key="field" class="skeleton-fill skeleton-control"></div>
        </div>
        <div class="skeleton-fill skeleton-title"></div>
        <div v-for="stone in 5" :key="stone" class="skeleton-fill skeleton-control"></div>
      </div>
      <div class="skeleton-panel">
        <div class="skeleton-fill skeleton-title"></div>
        <div class="skeleton-fill skeleton-line"></div>
        <div v-for="plan in 3" :key="plan" class="plan-card">
          <div class="skeleton-fill skeleton-control"></div>
          <div class="plan-lines">
            <div class="skeleton-fill skeleton-line"></div>
            <div class="skeleton-fill skeleton-line skeleton-short"></div>
          </div>
        </div>
      </div>
    </div>
    <template v-else>
      <div class="skeleton-panel filters">
        <div v-for="field in 4" :key="field" class="skeleton-fill skeleton-control"></div>
      </div>
      <div class="skeleton-panel">
        <div class="skeleton-fill skeleton-title"></div>
        <div class="bag-regions">
          <div v-for="kind in 2" :key="kind" class="bag-region">
            <div class="skeleton-fill skeleton-line skeleton-short"></div>
            <div class="stone-grid">
              <div v-for="stone in 12" :key="stone" class="skeleton-fill stone"></div>
            </div>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<script setup>
defineProps({ view: { type: String, required: true } })
</script>

<style scoped>
.star-skeleton { padding-block-start: 16px; }
.filters, .upload-layout, .plan-layout, .bag-regions, .bag-region, .stone-grid, .plan-card, .plan-lines {
  display: grid;
  gap: 8px;
}
.filters { grid-template-columns: repeat(2, minmax(0, 1fr)); }
.bag-region { container-type: inline-size; }
.stone-grid { grid-template-columns: repeat(4, minmax(0, 1fr)); }
.stone { aspect-ratio: 1; }
.plan-card {
  grid-template-columns: 34px minmax(0, 1fr);
  align-items: center;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: 8px;
}
.upload-layout { grid-template-columns: repeat(auto-fit, minmax(min(100%, 360px), 1fr)); }
.upload-zone {
  display: grid;
  align-content: center;
  justify-items: center;
  gap: 8px;
  min-height: 94px;
  border: 1px dashed var(--line);
  border-radius: 8px;
}
.upload-icon { width: 24px; height: 24px; }

@container (min-width: 360px) { .stone-grid { grid-template-columns: repeat(5, minmax(0, 1fr)); } }
@container (min-width: 440px) { .stone-grid { grid-template-columns: repeat(6, minmax(0, 1fr)); } }

@media (max-width: 767px) {
  .bag-region:nth-child(2) { display: none; }
  .upload-zone { min-height: 82px; }
}

@media (min-width: 768px) {
  .filters { grid-template-columns: minmax(0, 1fr) minmax(0, 3fr) repeat(2, minmax(0, 2fr)); }
  .bag-regions { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; }
}

@media (min-width: 1200px) {
  .plan-layout { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
}
</style>
