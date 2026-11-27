<template>
  <div v-if="variant === 'grid'" class="page-skeleton operator-skeleton" aria-hidden="true">
    <div class="backpack catalog-portrait-grid">
      <ul class="slot-grid">
        <li v-for="slot in 24" :key="slot" class="slot">
          <div class="skeleton-frame"><div class="skeleton-fill"></div></div>
          <div class="slot-name"><div class="skeleton-fill skeleton-name"></div></div>
        </li>
      </ul>
    </div>
  </div>
  <div v-else class="page-skeleton operator-skeleton skeleton-ledger" aria-hidden="true">
    <div v-for="card in 4" :key="card" class="skeleton-card">
      <div class="skeleton-fill skeleton-art"></div>
      <div v-for="([top, width, height], index) in ledgerRows" :key="index" class="skeleton-fill skeleton-row"
        :style="{ top, width, height }"></div>
      <div class="skeleton-fill skeleton-glyph"></div>
      <div class="skeleton-fill skeleton-glyph skeleton-glyph-second"></div>
      <div class="skeleton-fill skeleton-seal"></div>
      <div class="skeleton-fill skeleton-memo"></div>
      <div class="skeleton-fill skeleton-button"></div>
    </div>
  </div>
</template>

<script setup>
defineProps({ variant: { type: String, default: 'grid' } })

const ledgerRows = [
  ['20px', '110px', '12px'],
  ['48px', '110px', '12px'],
  ['76px', '130px', '12px'],
  ['132px', '150px', '24px'],
  ['162px', '120px', '24px'],
]
</script>

<style scoped src="../../pages/operator/operatorPortraitGrid.css"></style>
<style scoped>
.skeleton-frame {
  aspect-ratio: 1 / 1;
  border: 2px solid color-mix(in srgb, var(--accent) 22%, var(--line));
  border-radius: 10px;
  overflow: hidden;
}
.skeleton-frame .skeleton-fill { height: 100%; border-radius: 0; }
.skeleton-name { width: 46%; height: 12px; margin-inline: auto; }

.skeleton-ledger {
  display: grid;
  align-content: start;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 14px;
  padding: 16px;
}
.skeleton-card {
  position: relative;
  min-width: 0;
  min-height: 236px;
  border: 1px solid color-mix(in srgb, var(--accent) 38%, var(--line));
  border-top: 2px solid var(--accent);
  border-radius: 14px;
  background: var(--surface);
  overflow: hidden;
}
.skeleton-card > div { position: absolute; }
.skeleton-art {
  inset: 0 0 0 auto;
  width: 62%;
  border-radius: 0;
  background: color-mix(in srgb, var(--paper) 92%, var(--tea) 8%);
  -webkit-mask-image: linear-gradient(90deg, transparent, currentColor 45%);
  mask-image: linear-gradient(90deg, transparent, currentColor 45%);
}
.skeleton-row { left: 14px; max-width: calc(100% - 90px); }
.skeleton-glyph { top: 16px; right: 46px; width: 28px; height: 28px; border-radius: 5px; }
.skeleton-glyph-second { top: 50px; }
.skeleton-seal { top: 44px; right: 12px; width: 24px; height: 52px; border-radius: 4px; }
.skeleton-memo { bottom: 20px; left: 14px; width: 80px; height: 11px; }
.skeleton-button { right: 12px; bottom: 12px; width: 86px; height: 30px; border-radius: 8px; }

@media (min-width: 768px) {
  /* Let the grid choose its columns and clip every row after the second full row. */
  .catalog-portrait-grid .slot-grid {
    grid-template-rows: repeat(2, max-content);
    grid-auto-rows: 0;
    row-gap: 0;
    overflow: hidden;
  }
  .slot { margin-block-end: 16px; }
}

@media (min-width: 768px) and (max-width: 1199px) {
  .skeleton-ledger { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .skeleton-card:nth-child(n+4) { display: none; }
}

@media (max-width: 767px) {
  .slot:nth-child(n+13) { display: none; }
  .skeleton-ledger { grid-template-columns: 1fr; gap: 12px; padding: 12px; }
  .skeleton-card {
    border: 1px solid color-mix(in srgb, var(--accent) 18%, var(--line));
    border-radius: 12px;
  }
}
</style>
