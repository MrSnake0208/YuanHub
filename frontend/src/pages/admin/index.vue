<template>
  <div>
    <IslandSidebar />
    <main id="main-content" class="adm-main adm-workbench">
      <div class="adm-wrap">
        <AdminPageHeader title="管理工作台" workbench>
          <template v-if="!permissionLoading && !auth.adminAccessError && canManage" #context>
            <b>{{ toolCount }}</b> 个工具<span class="adm-context-sep">·</span>已固定 <b>{{ pinnedTools.length }}</b> 个到侧栏
          </template>
        </AdminPageHeader>

        <div v-if="permissionLoading">
          <p class="adm-sr-only" role="status">正在读取管理权限</p>
          <section v-for="(count, index) in [3, 6, 3]" :key="index" class="adm-wb-group" aria-hidden="true">
            <div class="adm-wb-skeleton-title skeleton-fill skeleton-line" />
            <ul class="adm-wb-grid">
              <li v-for="n in count" :key="n" class="adm-wb-tool">
                <i class="adm-wb-icon skeleton-fill" />
                <span><i class="adm-wb-skeleton skeleton-fill skeleton-line" /><i class="adm-wb-skeleton skeleton-fill skeleton-line" /></span>
              </li>
            </ul>
          </section>
        </div>
        <div v-else-if="auth.adminAccessError || !canManage" class="adm-empty adm-wb-state" role="alert">
          <ShieldAlert :size="28" aria-hidden="true" />
          <strong>{{ auth.adminAccessError ? '管理权限读取失败' : '当前账号没有管理权限' }}</strong>
          <span>{{ auth.adminAccessError || '需要管理员为你分配角色后才能使用。' }}</span>
          <RouterLink class="adm-btn" to="/user/profile">返回个人中心</RouterLink>
        </div>
        <template v-else>
          <p v-if="storageError" class="adm-alert adm-wb-alert" role="alert">
            <TriangleAlert :size="16" aria-hidden="true" /><span>{{ storageError }}</span>
          </p>
          <section v-for="group in toolGroups" :key="group.key" class="adm-wb-group" :aria-labelledby="'adm-wb-' + group.key">
            <h2 :id="'adm-wb-' + group.key">{{ group.label }} <span>{{ group.tools.length }}</span></h2>
            <ul class="adm-wb-grid">
              <li v-for="tool in group.tools" :key="tool.key" class="adm-wb-tool">
                <span class="adm-wb-icon"><component :is="tool.icon" :size="18" aria-hidden="true" /></span>
                <span class="adm-wb-copy">
                  <RouterLink class="adm-wb-link adm-trunc" :to="tool.to" :aria-label="tool.label + '：' + tool.description">{{ tool.label }}</RouterLink>
                  <small class="adm-trunc" :title="tool.description">{{ tool.description }}</small>
                </span>
                <button
                  class="adm-wb-pin touch-target" type="button" :aria-pressed="isPinned(tool.key)"
                  :aria-label="(isPinned(tool.key) ? '取消固定：' : '固定到导航：') + tool.label"
                  :title="isPinned(tool.key) ? '已固定到侧栏，点击取消' : '固定到侧栏'"
                  @click="togglePin(tool.key)"
                >
                  <Pin :size="15" aria-hidden="true" /><span v-if="isPinned(tool.key)">已固定</span>
                </button>
              </li>
            </ul>
          </section>
        </template>
      </div>
    </main>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { Pin, ShieldAlert, TriangleAlert } from '@lucide/vue'
import AdminPageHeader from '@/components/admin/AdminPageHeader.vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import { useAdminNavPins } from '../../composables/useAdminNavPins.js'
import { auth } from '../../store/auth.js'
import { getVisibleAdminToolGroups, hasManagementCapability } from '../../utils/adminTools.js'

const { pinnedTools, storageError, togglePin } = useAdminNavPins()
const isPinned = key => pinnedTools.value.some(tool => tool.key === key)
const permissionLoading = computed(() => auth.adminAccessLoading || !auth.adminAccessLoaded)
const canManage = computed(() => hasManagementCapability(auth.adminAccess))
const toolGroups = computed(() => getVisibleAdminToolGroups(auth.adminAccess))
const toolCount = computed(() => toolGroups.value.reduce((sum, group) => sum + group.tools.length, 0))
</script>

<style scoped>
.adm-workbench .adm-wrap { padding-bottom: 40px; }
.adm-wb-alert { margin-bottom: 14px; }
.adm-wb-group + .adm-wb-group { margin-top: 22px; }
.adm-wb-group h2 { display: flex; align-items: baseline; gap: 8px; margin-bottom: 10px; font-size: 14px; font-weight: 700; }
.adm-wb-group h2 span { font: 600 12px var(--font-d); color: var(--ink-35); }
.adm-wb-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(max(260px, calc((100% - 16px) / 3)), 1fr)); gap: 8px; list-style: none; }
.adm-wb-tool {
  position: relative; display: grid; grid-template-columns: 36px minmax(0, 1fr) auto; align-items: center; gap: 12px;
  min-height: 68px; padding: 12px 8px 12px 14px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface);
}
.adm-wb-icon {
  display: grid; place-items: center; width: 36px; height: 36px; border: 1px solid var(--line);
  border-radius: 8px; background: var(--cream); color: var(--ink);
}
.adm-wb-icon.skeleton-fill { background: var(--paper); border-color: transparent; }
.adm-wb-copy { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.adm-wb-copy small { font-size: 13px; color: var(--ink-60); }
.adm-wb-link { font-size: 15px; font-weight: 700; color: var(--ink); text-decoration: none; }
.adm-wb-link::after { content: ''; position: absolute; inset: 0; border-radius: 10px; }
.adm-workbench .adm-wb-link:focus-visible { outline: none; }
.adm-wb-link:focus-visible::after { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.adm-wb-pin {
  position: relative; z-index: 1; display: inline-flex; align-items: center; justify-content: center; gap: 4px;
  height: var(--control-h-sm); min-width: var(--control-h-sm); padding: 0 8px; border: 1px solid transparent;
  border-radius: 6px; background: transparent; color: var(--ink-35); font: inherit; font-size: 12px;
  font-weight: 600; cursor: pointer; white-space: nowrap;
}
.adm-wb-pin[aria-pressed="true"] {
  border-color: color-mix(in srgb, var(--accent) 40%, transparent); border-radius: 999px;
  background: var(--theme-wash-strong, color-mix(in srgb, var(--accent) 12%, transparent));
  color: var(--theme-accent-text, var(--accent-strong));
}
.adm-wb-skeleton-title { width: 84px; margin-bottom: 10px; }
.adm-wb-skeleton { display: block; width: 40%; }
.adm-wb-skeleton + .adm-wb-skeleton { width: 75%; margin-top: 8px; }
.adm-wb-state { min-height: 50vh; }
</style>
<style scoped src="./adminWorkbenchDesktop.css"></style>
<style scoped src="./adminWorkbenchMobile.css"></style>
