<template>
  <header class="adm-head">
    <div class="adm-title">
      <RouterLink v-if="!workbench" class="adm-crumb" to="/manage">
        管理工作台 <ChevronRight :size="14" aria-hidden="true" />
      </RouterLink>
      <h1>{{ title }}</h1>
      <span v-if="$slots.context" class="adm-context"><slot name="context" /></span>
    </div>
    <div v-if="$slots.actions" class="adm-actions"><slot name="actions" /></div>
  </header>
</template>

<script setup>
import { ChevronRight } from '@lucide/vue'
import '@/styles/admin-page.css'

defineProps({ title: { type: String, required: true }, workbench: Boolean })
</script>
