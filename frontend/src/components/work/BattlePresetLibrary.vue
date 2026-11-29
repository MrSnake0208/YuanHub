<template>
  <Teleport to="body">
    <div v-if="open" class="page-battle-images battle-tool battle-dialog-mask" v-on="backdropClose" @click.capture="dismissOutside">
      <section id="battle-preset-library" ref="panel" class="battle-dialog battle-preset-dialog" role="dialog" aria-modal="true" aria-labelledby="battle-preset-title" tabindex="-1">
        <header class="battle-dialog-header">
          <h3 id="battle-preset-title" ref="heading" tabindex="-1">
            练度方案<span v-if="!loading && !error && presets.length" class="battle-preset-count">{{ presets.length }} / 50</span>
          </h3>
          <button type="button" class="battle-dialog-close" aria-label="关闭练度方案" @click="close"><X :size="18" aria-hidden="true" /></button>
        </header>
        <div ref="body" class="battle-dialog-body">
          <p v-if="notice" class="battle-preset-status" role="status">{{ notice }}</p>
          <template v-if="loading">
            <p class="battle-preset-status" role="status">正在读取练度方案…</p>
            <div v-for="line in 2" :key="line" class="battle-preset-skeleton" aria-hidden="true"></div>
          </template>
          <p v-else-if="error" class="battle-preset-status" role="alert">{{ error }} <button type="button" :disabled="busy" @click="emit('refresh')">重试</button></p>
          <div v-else-if="!presets.length" class="battle-preset-empty">
            <p>还没有练度方案</p>
            <p>在密探「练度」页点「存为方案」保存单人，<br>或在配队工具栏点「存整队为方案」保存整队。</p>
          </div>
          <template v-else>
            <p v-if="hasSingle" class="battle-preset-status">
              <template v-if="target">单人方案将套用到 <strong>{{ target }}</strong>；整队方案替换整个配队。</template>
              <template v-else>单人方案需要空槽位，或先打开一个槽位的密探编辑。</template>
            </p>
            <template v-for="group in groups" :key="String(group.other)">
              <template v-if="group.rows.length">
                <h4 v-if="group.other" class="battle-preset-group-title">其他游戏的方案（不能套用到当前攻略）</h4>
                <ul class="battle-preset-list">
                  <li v-for="{ preset, names, avatars } in group.rows" :key="preset.id" class="battle-preset-row" :class="{ 'is-other': group.other }">
                    <div class="battle-preset-row-head">
                      <span class="battle-preset-name">{{ preset.name }}</span>
                      <span class="battle-preset-meta">{{ preset.members.length === 1 ? '单人' : preset.members.length + ' 人' }} · <time :datetime="preset.updated_at">{{ formatDate(preset.updated_at) }}</time></span>
                      <span v-if="group.other" class="battle-preset-tag">{{ preset.game }}</span>
                    </div>
                    <div class="battle-preset-team" :title="names">
                      <span class="battle-preset-avatars" aria-hidden="true">
                        <span v-for="({ name, src }, index) in avatars" :key="index" class="battle-preset-avatar">
                          <span>{{ Array.from(name.trim())[0] }}</span>
                          <img v-if="src" :key="src" :src="src" alt="" @error="$event.currentTarget.hidden = true">
                        </span>
                        <span v-if="preset.members.length > 5" class="battle-preset-avatar battle-preset-avatar-count">+{{ preset.members.length - 5 }}</span>
                      </span>
                      <span class="battle-preset-names">{{ names }}</span>
                    </div>
                    <div class="battle-preset-row-actions" @focusout="dismissOnBlur">
                      <button v-if="!group.other" type="button" class="battle-preset-apply" :disabled="busy" :aria-label="`套用${preset.name}`" @click="emit('apply', preset)">套用</button>
                      <button type="button" class="battle-preset-more" :disabled="busy" :aria-label="`${preset.name}的更多操作`" :aria-expanded="menuId === preset.id" :aria-controls="menuId === preset.id ? 'battle-preset-menu' : undefined" @click="toggleMenu(preset.id, $event.currentTarget)"><Ellipsis :size="16" aria-hidden="true" /></button>
                      <div v-if="menuId === preset.id" id="battle-preset-menu" ref="menu" class="battle-preset-menu" :class="{ 'is-above': menuAbove }" role="group" :aria-label="`${preset.name}的更多操作`">
                        <button type="button" :disabled="busy" :aria-label="`重命名${preset.name}`" @click="chooseAction('rename', preset)">重命名</button>
                        <button type="button" class="battle-preset-danger" :disabled="busy" :aria-label="`删除${preset.name}`" @click="chooseAction('remove', preset)">删除…</button>
                      </div>
                    </div>
                  </li>
                </ul>
              </template>
            </template>
          </template>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, nextTick, ref, watch } from 'vue'
import { Ellipsis, X } from '@lucide/vue'
import { useBackdropClose } from '../../composables/useBackdropClose.js'
import { useBodyScrollLock } from '../../composables/useBodyScrollLock.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { resolveOperatorPortrait } from '../../utils/operatorPortrait.js'

const props = defineProps({ open: Boolean, presets: Array, game: String, catalog: Array, target: String, loading: Boolean, error: String, busy: Boolean, notice: String })
const emit = defineEmits(['update:open', 'refresh', 'apply', 'rename', 'remove'])
const panel = ref(null), heading = ref(null), body = ref(null), menu = ref([])
const menuId = ref(null), menuAbove = ref(false)
let menuTrigger = null
const groups = computed(() => {
  const current = { other: false, rows: [] }, other = { other: true, rows: [] }
  const agents = new Map(props.catalog.map(agent => [agent.id, agent]))
  for (const preset of props.presets) {
    const group = preset.game === props.game ? current : other
    group.rows.push({
      preset,
      names: preset.members.map(member => member.name).join('、'),
      avatars: preset.members.slice(0, 5).map(member => ({
        name: member.name,
        src: resolveOperatorPortrait(member.id, agents.get(member.id)),
      })),
    })
  }
  return [current, other]
})
const hasSingle = computed(() => groups.value[0].rows.some(({ preset }) => preset.members.length === 1))
const timeFormat = new Intl.DateTimeFormat('zh-CN', { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })
function formatDate(value) {
  const date = new Date(value)
  return `${date.getMonth() + 1}/${date.getDate()} ${timeFormat.format(date)}`
}
const close = () => emit('update:open', false)

function closeMenu(restoreFocus = false) {
  if (restoreFocus) menuTrigger?.focus({ preventScroll: true })
  menuId.value = null
  menuTrigger = null
}

async function toggleMenu(id, trigger) {
  if (menuId.value === id) return closeMenu(true)
  menuTrigger = trigger
  menuAbove.value = false
  menuId.value = id
  await nextTick()
  const popover = menu.value[0]
  if (menuTrigger !== trigger || !popover) return
  const viewport = body.value.getBoundingClientRect()
  const row = trigger.closest('.battle-preset-row').getBoundingClientRect()
  const bounds = popover.getBoundingClientRect()
  // 列表底部空间不足时向上展开，避免滚动容器裁掉操作。
  menuAbove.value = bounds.bottom > viewport.bottom && row.top - bounds.height + 4 >= viewport.top
  await nextTick()
  if (menuTrigger !== trigger) return
  popover.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  popover.querySelector('button')?.focus({ preventScroll: true })
}

function dismissOutside(event) {
  const popover = menu.value[0]
  if (popover && !menuTrigger?.contains(event.target) && !popover.contains(event.target)) {
    closeMenu(popover.contains(document.activeElement))
  }
}

function dismissOnBlur(event) {
  if (event.currentTarget.contains(menuTrigger) && !event.currentTarget.contains(event.relatedTarget)) closeMenu()
}

function chooseAction(action, preset) {
  closeMenu(true)
  emit(action, preset)
}

watch(() => [props.open, props.busy], ([open, busy]) => {
  if (!open || busy) closeMenu()
})
const backdropClose = useBackdropClose(close, { busy: () => props.busy && !props.loading })
useBodyScrollLock(() => props.open)
useModalFocus(() => props.open, panel, {
  initialFocus: () => heading.value,
  onEscape: () => menuId.value === null ? close() : closeMenu(true),
  preventRestoreScroll: true,
})
defineExpose({ focusHeading: () => heading.value?.focus({ preventScroll: true }) })
</script>
