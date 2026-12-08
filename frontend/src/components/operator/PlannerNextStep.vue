<template>
  <section class="planner-next-step" :class="{ 'is-compact': action.compact }" aria-label="下一步">
    <div class="next-step-action" :class="{ 'has-extra-actions': $slots.actions }">
      <div class="next-step-copy">
        <p :id="action.descriptionId" class="next-step-message" role="status">{{ action.message }}</p>
        <p v-if="action.detail" class="next-step-help">{{ action.detail }}</p>
      </div>
      <button v-if="action.label" type="button" :disabled="actionDisabled || action.disabled" :aria-describedby="action.descriptionId" :title="action.disabledReason || undefined" @click="$emit('action')">{{ action.label }}</button>
      <slot name="actions" />
    </div>
    <slot />
  </section>
</template>

<script setup>
defineProps({ action: { type: Object, required: true }, actionDisabled: Boolean })
defineEmits(['action'])
</script>

<style scoped>
.planner-next-step { min-width: 0; margin: 12px 0; padding: 16px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); }
.next-step-action { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; }
.next-step-copy { flex: 1 1 220px; min-width: 0; }
.next-step-message { margin: 0; font: 600 15px/1.6 var(--font-b); color: var(--ink); overflow-wrap: anywhere; }
.next-step-action button { min-height: var(--control-h-lg); max-width: 100%; padding: 8px 14px; border: 1px solid var(--tea); border-radius: 8px; background: var(--tea); color: var(--on-strong); font: 600 13px/1.5 var(--font-b); cursor: pointer; }
.next-step-action button:disabled { opacity: .55; cursor: not-allowed; }
.next-step-help { margin: 8px 0 0; color: var(--ink-60); font: 12px/1.6 var(--font-b); }
.planner-next-step.is-compact { margin: 0 0 12px; padding: 8px 12px; background: var(--cream); }
.is-compact .next-step-action { gap: 6px 12px; }
.is-compact .next-step-message { font: 400 14px/1.5 var(--font-b); }
.is-compact .next-step-action button { min-height: var(--control-h-sm); padding: 5px 10px; }
@media (max-width: 767px) {
  .planner-next-step { padding: 12px; }
  .next-step-action:not(.has-extra-actions) .next-step-copy { flex-basis: 100%; }
  .has-extra-actions .next-step-copy { flex-basis: 150px; }
  .is-compact .next-step-action button { margin-inline-start: auto; }
}
</style>
