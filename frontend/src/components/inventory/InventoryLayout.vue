<template>
  <div class="page-inventory">
    <main id="main-content" class="inventory-main">
      <slot />
      <slot name="footer" />
    </main>
  </div>
</template>

<script setup>
</script>

<style scoped src="./inventoryLayoutDesktop.css"></style>
<style scoped src="./inventoryLayoutMobile.css"></style>
