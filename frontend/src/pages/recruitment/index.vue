<template>
  <div class="recruitment-route">
    <!-- 与全站 RouterView 的 out-in 过渡保持兼容：路由页面必须只有一个元素根节点。 -->
    <RecruitmentWorkspace v-if="enabled && hasAccess" />
    <div v-else class="page-recruitment">
      <IslandSidebar />
      <main id="main-content" class="recruitment-main">
        <CompactToolHeader mobile-context title="招募档案" />
        <div class="wrap">
          <p v-if="!enabled">招募档案暂未开放。</p>
          <template v-else>
            <div class="access-note">
              <p v-if="!identity">登录后可以记录自己的抽卡。</p>
              <router-link v-if="!identity" to="/login?redirect=/recruitment">登录并返回</router-link>
            </div>
          </template>
        </div>
        <SiteFooter />
      </main>
    </div>
  </div>
</template>
<script setup>
import { computed } from 'vue'
import IslandSidebar from '../../components/IslandSidebar.vue'
import SiteFooter from '../../components/SiteFooter.vue'
import CompactToolHeader from '../../components/CompactToolHeader.vue'
import RecruitmentWorkspace from './RecruitmentWorkspace.vue'
import { auth } from '../../store/auth.js'
import { FEATURE_KEYS, isFeatureEnabled } from '../../config/features.js'
const enabled = isFeatureEnabled(FEATURE_KEYS.RECRUITMENT_ARCHIVE)
const identity = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : '')
const hasAccess = computed(() => !!identity.value)
</script>
<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
a{color:var(--ink)}a:focus-visible{outline:2px solid var(--theme-focus, var(--accent));outline-offset:3px}
</style>
<style scoped src="./recruitmentRouteDesktop.css"></style>
<style scoped src="./recruitmentRouteMobile.css"></style>
