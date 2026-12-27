<template>
  <button type="button" class="editor-disc" :data-color="disc.color"
    :class="{ on: order > 0, full: !order && full }" :aria-pressed="order > 0"
    @pointerenter="$event.pointerType === 'mouse' && emit('describe', $event, description, name)"
    @pointerleave="emit('hide')" @blur="emit('hide')"
    @focus="$event.currentTarget.matches(':focus-visible') && emit('describe', $event, description, name)">
    <span class="disc-order" aria-hidden="true"><slot>{{ order || '' }}</slot></span>
    <span class="disc-text"><b>{{ name }}</b><small v-if="showDescription">{{ description }}</small></span>
  </button>
</template>

<script setup>
import { computed } from 'vue'
import { discNameOf } from '@/utils/operatorDiscLoadouts.js'

const props = defineProps({
  disc: { type: [Object, String], required: true },
  order: Number,
  full: Boolean,
  showDescription: Boolean,
})
const emit = defineEmits(['describe', 'hide'])
const name = computed(() => discNameOf(props.disc))
const description = computed(() => String(props.disc.desp || props.disc.description || props.disc.desc || '').trim())
</script>
