<template>
  <div v-if="variant === 'grid'" class="page-skeleton operator-skeleton" aria-hidden="true">
    <div class="backpack catalog-portrait-grid">
      <div v-if="statistics" class="operator-record-note catalog-record-note" aria-hidden="true">
        <p class="skeleton-fill skeleton-statistics">已录入 <b>…</b> / … 位密探</p>
      </div>
      <ul class="slot-grid">
        <li v-for="slot in (statistics ? 40 : 24)" :key="slot" class="slot" :class="{ 'has-growth': statistics }">
          <div class="skeleton-frame"><div class="skeleton-fill"></div></div>
          <span class="slot-name"><span class="skeleton-fill skeleton-name"></span></span>
          <div v-if="statistics" class="slot-growth"><div class="skeleton-fill skeleton-level"></div></div>
        </li>
      </ul>
    </div>
  </div>
  <div v-else class="page-skeleton operator-skeleton skeleton-ledger" aria-hidden="true">
    <div v-for="card in 8" :key="card" class="skeleton-card">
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
defineProps({ variant: { type: String, default: 'grid' }, statistics: Boolean })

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
.skeleton-statistics b { visibility: hidden; }
.skeleton-statistics { width: 150px; color: transparent; }
.skeleton-level { width: 30%; height: 10px; }
.skeleton-name { display: block; width: 46%; height: 12px; margin-inline: auto; }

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

@media (max-width: 767px) {
  .slot:nth-child(n+13) { display: none; }
  .skeleton-card {
    border: 1px solid color-mix(in srgb, var(--accent) 18%, var(--line));
    border-radius: 12px;
  }
}
@media (max-width: 640px) {
  .skeleton-card { min-height: 196px; }
  .skeleton-row:nth-child(n+5) { transform: translateY(-36px); }
}
</style>
