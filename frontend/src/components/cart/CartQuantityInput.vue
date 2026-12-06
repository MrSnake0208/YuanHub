<template>
  <input type="text" inputmode="numeric" pattern="[0-9]*"
    :value="draft" @focus="$event.target.select()" @input="edit"
    @blur="commit" @keydown.enter.prevent="$event.target.blur()"
    @keydown.up.prevent="step(1)" @keydown.down.prevent="step(-1)" />
</template>

<script setup>
import { ref, watch } from 'vue'

const props = defineProps({
  qty: { type: Number, required: true },
  limit: { type: Number, required: true },
})
const emit = defineEmits(['set-qty', 'limit'])
const draft = ref(String(props.qty))
watch(() => props.qty, qty => { draft.value = String(qty) })

function edit(event) {
  const input = event.target
  const raw = input.value
  if (/^\d+$/.test(raw) && Number(raw) > props.limit) {
    input.value = String(props.limit)
    emit('limit', props.limit)
  }
  draft.value = input.value
}

function commit(event) {
  const parsed = /^\d+$/.test(draft.value) ? Number(draft.value) : null
  const next = parsed === null ? props.qty : Math.min(props.limit, parsed)
  if (parsed !== null && parsed > props.limit) emit('limit', props.limit)
  event.target.value = draft.value = String(next)
  if (next !== props.qty) emit('set-qty', next)
}

function step(delta) {
  const next = Math.max(0, Math.min(props.limit, props.qty + delta))
  draft.value = String(next)
  if (next !== props.qty) emit('set-qty', next)
}
</script>
