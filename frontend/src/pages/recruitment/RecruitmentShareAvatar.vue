<template>
  <span class="share-avatar" :class="'rarity-' + rarity">
    <img v-if="avatar" crossorigin="anonymous" :src="avatar" :alt="name || '?'" />
    <span v-else>{{ Array.from(name || '?')[0] }}</span>
  </span>
</template>

<script setup>
defineProps({ avatar: String, name: String, rarity: Number })
</script>

<style scoped>
.share-avatar { --frame: #99b5cf; position: relative; display: grid; place-items: center; overflow: hidden; border: 2px solid var(--frame); border-radius: 10px; background: var(--paper); color: var(--ink-35); font: 900 21px var(--font-s); }
.share-avatar.rarity-5 { --frame: var(--accent); }
.share-avatar.rarity-4 { --frame: #8672b2; }
.share-avatar::before { content: ''; position: absolute; inset: 0; background: var(--frame); opacity: .16; }
.share-avatar img { position: absolute; display: block; width: 100%; height: 100%; max-width: none; object-fit: cover; }
</style>
