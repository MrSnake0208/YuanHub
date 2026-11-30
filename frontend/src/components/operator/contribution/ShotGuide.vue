<template>
  <figure class="pcx-shot pcx-example is-marked">
    <div class="pcx-shot-screen" role="img" :aria-label="title + '截图示意'">
      <p class="pcx-shot-title"><span class="pcx-shot-mark">{{ title }}</span></p>
      <div class="pcx-shot-cols" :class="{ 'is-single': single }">
        <div class="pcx-shot-col">
          <span class="pcx-shot-head">当前</span>
          <span class="pcx-shot-lv">{{ lv.before }}</span>
          <span class="pcx-shot-row"><i>生命</i><b class="pcx-shot-mark">—</b></span>
          <span class="pcx-shot-row"><i>攻击</i><b class="pcx-shot-mark">—</b></span>
        </div>
        <template v-if="!single">
          <span class="pcx-shot-arrow" aria-hidden="true">›</span>
          <div class="pcx-shot-col is-after">
            <span class="pcx-shot-head">{{ afterHead }}</span>
            <span class="pcx-shot-lv">{{ lv.after }}</span>
            <span class="pcx-shot-row"><i>生命</i><b class="pcx-shot-mark">—</b></span>
            <span class="pcx-shot-row"><i>攻击</i><b class="pcx-shot-mark">—</b></span>
          </div>
        </template>
      </div>
      <span v-if="button" class="pcx-shot-btn">{{ button }}</span>
    </div>
    <figcaption>示意图。请拍到框出的标题和数值。</figcaption>
  </figure>
</template>

<script setup>
defineProps({
  title: { type: String, required: true },
  lv: { type: Object, required: true },
  single: Boolean,
  afterHead: String,
  button: String
})
</script>
