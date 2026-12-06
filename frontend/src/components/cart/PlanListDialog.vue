<template>
  <Teleport to="body">
    <div class="modal-mask is-raised" v-on="backdropClose">
      <div ref="panel" class="modal plan-modal" role="dialog" aria-modal="true" aria-labelledby="cart-plans-title" tabindex="-1">
        <div class="modal-head">
          <h3 id="cart-plans-title">我的方案</h3>
          <button ref="closeButton" type="button" aria-label="关闭方案列表弹窗" @click="$emit('close')"><X :size="20" /></button>
        </div>

        <div class="plan-body">
          <p v-if="!loggedIn" class="guest-banner">
            <LogIn :size="14" />
            <span>游客模式：仅显示本机暂存方案</span>
            <button type="button" class="banner-login" @click="$emit('login')">去登录</button>
          </p>

          <template v-if="loggedIn">
          <div v-for="group in cloudGroups" :key="group.title" class="plan-sec">
            <div class="sec-head">
              <Cloud :size="14" /><span>{{ group.title }}</span><span class="cnt">{{ group.plans.length }}</span>
            </div>
            <div v-if="loading" class="plan-empty"><Loader2 :size="16" class="spin" />加载中…</div>
            <div v-else-if="group.plans.length === 0" class="plan-empty">还没有云端方案，点「保存方案」创建一份吧</div>
            <div v-else class="plan-list">
              <div v-for="p in group.plans" :key="p.id" class="plan-item">
                <template v-if="renamingId === p.id">
                  <input
                    v-model="renameDraft"
                    class="rename-input"
                    maxlength="50"
                    aria-label="新方案名"
                    placeholder="新方案名"
                    @keyup.enter="commitRename(p)"
                    @keyup.esc="cancelRename"
                  />
                  <button type="button" class="pbtn ok" title="确认重命名" @click="commitRename(p)"><Check :size="14" /></button>
                  <button type="button" class="pbtn" title="取消" @click="cancelRename"><X :size="14" /></button>
                </template>
                <template v-else>
                  <button type="button" class="plan-main" @click="$emit('load', p)">
                    <b>{{ p.name }}</b>
                    <span class="meta">
                      {{ p.version === 'daihao' ? '代号鸢' : '如鸢' }}
                      <template v-if="p.summary"> · {{ formatMoney(p.summary.total_amount ?? p.summary.total_cny ?? 0, p.summary.currency || 'CNY') }} · {{ p.summary.total_draws || 0 }} 抽</template>
                    </span>
                  </button>
                  <button type="button" class="pbtn plan-load" :aria-label="`加载方案「${p.name}」`" @click="$emit('load', p)">加载</button>
                  <button type="button" class="pbtn" title="重命名" @click="startRename(p)"><Pencil :size="14" /></button>
                  <button type="button" class="pbtn danger" title="删除" @click="$emit('remove', p)"><Trash2 :size="14" /></button>
                </template>
              </div>
            </div>
          </div>
          </template>

          <div class="plan-sec">
            <div class="sec-head">
              <HardDrive :size="14" /><span>本机暂存</span><span class="cnt">{{ guestPlans.length }}</span>
            </div>
            <div v-if="guestPlans.length === 0" class="plan-empty">暂无本地暂存方案</div>
            <div v-else class="plan-list">
              <div v-for="p in guestPlans" :key="p._localId" class="plan-item">
                <template v-if="renamingId === p._localId">
                  <input
                    v-model="renameDraft"
                    class="rename-input"
                    maxlength="50"
                    aria-label="新方案名"
                    placeholder="新方案名"
                    @keyup.enter="commitRename(p)"
                    @keyup.esc="cancelRename"
                  />
                  <button type="button" class="pbtn ok" title="确认重命名" @click="commitRename(p)"><Check :size="14" /></button>
                  <button type="button" class="pbtn" title="取消" @click="cancelRename"><X :size="14" /></button>
                </template>
                <template v-else>
                  <button type="button" class="plan-main" @click="$emit('load-guest', p)">
                    <b>{{ p.name }}</b>
                    <span class="meta">{{ p.version === 'daihao' ? '代号鸢' : '如鸢' }} · 本机暂存</span>
                  </button>
                  <button type="button" class="pbtn plan-load" :aria-label="`加载本机方案「${p.name}」`" @click="$emit('load-guest', p)">加载</button>
                  <button type="button" class="pbtn" title="重命名" @click="startRename(p)"><Pencil :size="14" /></button>
                  <button type="button" class="pbtn danger" title="删除" @click="$emit('remove-guest', p)"><Trash2 :size="14" /></button>
                </template>
              </div>
            </div>
          </div>

          <p v-if="loggedIn && guestPlans.length > 0" class="upload-hint">
            想把本机暂存同步到云端？在列表中加载它 → 点「保存方案」即可上传为云端方案。
          </p>
        </div>

        <div class="modal-foot">
          <button type="button" class="btn ghost" @click="$emit('close')">关闭</button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, nextTick, ref } from 'vue'
import { X, Cloud, HardDrive, LogIn, Loader2, Pencil, Trash2, Check } from '@lucide/vue'
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { useModalFocus } from '../../composables/useModalFocus.js'
import { formatMoney } from '../../utils/ledgerPricing.js'

const props = defineProps({
  plans: { type: Array, default: () => [] },
  guestPlans: { type: Array, default: () => [] },
  loggedIn: { type: Boolean, default: false },
  loading: { type: Boolean, default: false },
  writing: Boolean,
  accountId: { type: String, default: '' }
})

const cloudGroups = computed(() => {
  if (!props.accountId) return [{ title: '云端方案', plans: props.plans }]
  const groups = [{ title: '当前账号方案', plans: props.plans.filter(plan => plan.account_id === props.accountId) }]
  const legacy = props.plans.filter(plan => plan.account_id == null)
  if (legacy.length) groups.push({ title: '未归属账号的旧方案（保存后归入当前账号）', plans: legacy })
  return groups
})

const emit = defineEmits(['close', 'load', 'load-guest', 'rename', 'rename-guest', 'remove', 'remove-guest', 'login'])
const panel = ref(null)
const closeButton = ref(null)
useModalFocus(ref(true), panel, { initialFocus: () => closeButton.value, onEscape: () => {
  if (renamingId.value !== null) cancelRename()
  else emit('close')
} })

// ---- 行内重命名 ----
const renamingId = ref(null)
const renameDraft = ref('')
let initialName = ''
const backdropClose = useBackdropClose(() => emit('close'), {
  dirty: () => renamingId.value !== null && renameDraft.value !== initialName,
  busy: () => props.writing,
})

function startRename(p) {
  renamingId.value = p._localId ?? p.id
  renameDraft.value = initialName = p.name
  nextTick(() => panel.value?.querySelector(".rename-input")?.focus())
}
function cancelRename() {
  renamingId.value = null
  renameDraft.value = ''
}
function commitRename(p) {
  const name = (renameDraft.value || '').trim()
  cancelRename()
  if (!name || name === p.name) return
  emit(p._localId ? 'rename-guest' : 'rename', p, name)
}
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
/* 游客引导条：蜜黄底棕字（分类标签同款配色） */
.guest-banner{background:var(--yellow);
  border:1px solid var(--yellow-deep);border-radius:12px;color:var(--ink);
}
.guest-banner svg{color:var(--theme-accent-text, var(--accent-strong))}
.guest-banner .banner-login{border:none;background:var(--tea);color:var(--on-strong);
  border-radius:999px;cursor:pointer;transition:background .3s var(--ease);
}
.guest-banner .banner-login:hover{background:var(--accent)}
.sec-head{color:var(--ink);
}
.sec-head svg{color:var(--theme-accent-text, var(--accent))}
.sec-head .cnt{background:var(--paper);border:1px solid var(--line);
  border-radius:999px;color:var(--ink-60);
}

.plan-empty{
  background:var(--paper);border:1px dashed var(--line);border-radius:14px;color:var(--ink-60);
}
.spin{animation:pspin 1s linear infinite}
@keyframes pspin{to{transform:rotate(360deg)}}
.plan-item{
  background:var(--surface);border:1px solid var(--line);border-radius:14px;transition:border-color .3s var(--ease);
}
.plan-item:hover{border-color:var(--yellow-deep)}
.plan-main{
  background:none;border:none;cursor:pointer;
}
.plan-main b{color:var(--ink);
}
.plan-main:hover b{color:var(--theme-accent-text, var(--accent-strong))}
.plan-main .meta{color:var(--ink-60)}
.pbtn{border-radius:9px;
  background:var(--paper);border:1px solid var(--line);color:var(--ink-60);
  cursor:pointer;transition:color .25s var(--ease),background-color .25s var(--ease),border-color .25s var(--ease);
}
.pbtn:hover{color:var(--ink);border-color:var(--ink)}
.pbtn.ok{background:var(--yellow);border-color:var(--yellow-deep);color:var(--ink)}
.pbtn.danger:hover{color:var(--theme-danger-text, var(--rouge));border-color:var(--rouge);background:var(--theme-danger-wash, rgba(166,81,74,.08))}
.rename-input{border:1.5px solid var(--line);border-radius:9px;color:var(--ink);
  background:var(--paper);outline:none;
}
.rename-input:focus{border-color:var(--theme-focus, var(--accent))}

.upload-hint{
  background:var(--cream);border:1px dashed var(--line);border-radius:12px;color:var(--ink-60);
}
</style>
<style scoped src="./planListDialogDesktop.css"></style>
<style scoped src="./planListDialogMobile.css"></style>
