<template>
  <MobileHeader :pinned="menuOpen" v-on="linkIntent" @keydown.esc.prevent="closeMenu">
    <button
      ref="menuToggle"
      class="mobile-menu-button touch-target"
      type="button"
      aria-controls="mobile-main-nav"
      :aria-expanded="menuOpen"
      :aria-label="menuOpen ? '关闭导航' : '打开导航'"
      @click="toggleMenu"
    >
      <Menu :size="21" aria-hidden="true" />
    </button>

    <div class="mobile-page-context" aria-live="polite">
      <span class="mobile-page-title">{{ mobileTitle }}</span>
    </div>

    <router-link
      v-if="isLoggedIn"
      class="mobile-header-action"
      :class="{ active: $route.path === '/notifications' }"
      to="/notifications"
      :aria-label="unreadCount > 0 ? `通知，${unreadCount > 99 ? '99+' : unreadCount} 条未读` : '通知'"
    >
      <Bell :size="20" aria-hidden="true" />
      <span v-if="unreadCount > 0" class="mobile-header-badge">{{
        unreadCount > 99 ? "99+" : unreadCount
      }}</span>
    </router-link>
    <router-link v-else class="mobile-header-action" to="/login" aria-label="登录">
      <LogIn :size="20" aria-hidden="true" />
    </router-link>
  </MobileHeader>

  <Transition name="mobile-drawer">
    <div
      v-if="menuOpen"
      class="mobile-drawer-layer"
      @keydown.esc.stop.prevent="closeMenu"
    >
      <div class="mobile-drawer-scrim" aria-hidden="true" v-on="navBackdropClose"></div>
      <aside
        id="mobile-main-nav"
        ref="menuPanel"
        class="mobile-drawer"
        v-on="linkIntent"
        aria-label="YuanHub 导航"
        tabindex="-1"
      >
        <header class="mobile-drawer-head">
          <router-link class="mobile-drawer-brand" to="/" aria-label="返回 YuanHub 首页">
            <img class="brand-mark" src="/brand/yuanhub-logo.webp" alt="" aria-hidden="true" />
            <span><strong>YuanHub</strong><small>鸢鸢相抱 · Beta</small></span>
          </router-link>
          <button class="mobile-drawer-close" type="button" aria-label="关闭导航" @click="closeMenu">
            <X :size="20" aria-hidden="true" />
          </button>
        </header>

        <nav ref="navEl" class="mobile-drawer-nav" :class="{ 'has-more-below': navHasMore }" aria-label="全部导航" @scroll.passive="updateNavFade">
          <section class="mobile-drawer-section" :aria-label="showBetaEnrollmentEntry ? '站点入口' : '首页'">
            <router-link
              v-if="showBetaEnrollmentEntry" class="beta-enrollment-link" :to="betaEnrollmentTarget"
              :class="{ active: betaEnrollmentActive }" :aria-current="betaEnrollmentActive ? 'page' : undefined"
            >
              <Ticket :size="20" aria-hidden="true" /><span>{{ betaEnrollmentLabel }}</span>
            </router-link>
            <router-link to="/" :class="{ active: $route.path === '/' || $route.path === '/today' }" :aria-current="($route.path === '/' || $route.path === '/today') ? 'page' : undefined">
              <House :size="20" aria-hidden="true" /><span>今日一览</span>
            </router-link>
          </section>
          <section v-for="group in shownNavGroups" :key="group.id" class="mobile-drawer-section" :aria-labelledby="`mobile-${group.id}`">
            <h2 :id="`mobile-${group.id}`" class="nav-group-label">{{ group.label }}</h2>
            <router-link v-for="item in group.items" :key="item.to" :to="item.to"
              :class="{ active: item.active, 'calendar-nav-link': item.id === 'calendar' }" :aria-current="item.active ? 'page' : undefined">
              <component :is="item.icon" :size="20" aria-hidden="true" /><span>{{ item.label }}</span>
              <small v-if="item.contribution" class="contribution-nav-tag" :class="{ 'is-last': contributionWindow.daysLeft === 1 }">{{ contributionWindow.tag }}</small>
            </router-link>
          </section>

          <section v-if="showManagement" class="mobile-drawer-section mobile-management" aria-labelledby="mobile-management-label">
            <h2 id="mobile-management-label" class="nav-group-label">管理</h2>
            <router-link to="/manage" :class="{ active: workbenchActive }" :aria-current="workbenchActive ? 'page' : undefined">
              <LayoutDashboard :size="20" aria-hidden="true" /><span>管理工作台</span>
            </router-link>
            <template v-if="pinnedTools.length">
              <span class="admin-pins-label">常用管理</span>
              <router-link v-for="tool in pinnedTools" :key="tool.key" :to="tool.to"
                :class="{ active: pinnedActive(tool) }" :aria-current="pinnedActive(tool) ? 'page' : undefined">
                <component :is="tool.icon" :size="20" aria-hidden="true" /><span>{{ tool.label }}</span>
              </router-link>
            </template>
          </section>
          <div class="mobile-nav-utilities">
            <button v-if="isLoggedIn" class="nav-customize-button" type="button" aria-haspopup="dialog"
              :aria-label="navCustomizeLabel" @click="openNavPreferences">
              <SlidersHorizontal :size="20" aria-hidden="true" /><span>自定义导航</span>
              <small v-if="hiddenNavCount > 0" class="nav-hidden-count">隐藏 {{ hiddenNavCount }}</small>
            </button>
            <details class="mobile-more" :open="moreActive" @toggle="updateNavFade">
              <summary class="mobile-drawer-link" :class="{ 'in-current-section': moreActive }" aria-controls="mobile-service-nav" aria-label="更多">
                <MoreHorizontal :size="20" aria-hidden="true" /><span>更多</span>
                <ChevronDown :size="16" class="more-chevron" aria-hidden="true" />
              </summary>
              <div id="mobile-service-nav" class="mobile-drawer-section" aria-label="YuanHub 服务">
                <router-link v-if="isLoggedIn" to="/help" :class="{ active: helpActive }" :aria-current="helpActive ? 'page' : undefined">
                  <CircleHelp :size="20" aria-hidden="true" /><span>帮助中心</span>
                </router-link>
                <router-link v-if="isLoggedIn" to="/developers" :class="{ active: $route.path.startsWith('/developers') }" :aria-current="($route.path.startsWith('/developers')) ? 'page' : undefined">
                  <BookOpen :size="20" aria-hidden="true" /><span>开发者中心</span>
                </router-link>
                <router-link v-if="isLoggedIn" to="/changelog" :class="{ active: $route.path === '/changelog' }" :aria-current="($route.path === '/changelog') ? 'page' : undefined">
                  <ScrollText :size="20" aria-hidden="true" /><span>更新日志</span>
                </router-link>
                <router-link to="/install" :class="{ active: $route.path === '/install' }" :aria-current="($route.path === '/install') ? 'page' : undefined">
                  <Download :size="20" aria-hidden="true" /><span>安装到桌面</span>
                </router-link>
                <button v-if="showBetaCommunityEntry" type="button" class="mobile-drawer-link" @click="openBetaCommunity">
                  <UsersRound :size="20" aria-hidden="true" /><span>内测交流群</span>
                </button>
              </div>
            </details>
          </div>
          <section class="mobile-drawer-section mobile-appearance" aria-labelledby="mobile-appearance-label">
            <h2 id="mobile-appearance-label" class="nav-group-label">外观</h2>
            <ThemeSelector class="mobile-theme-selector" />
          </section>
        </nav>

        <footer class="mobile-drawer-foot">
          <router-link
            class="mobile-account-link"
            :class="{ active: $route.path === '/user/profile' }"
            :to="isLoggedIn ? '/user/profile' : '/login'"
          >
            <span class="mobile-account-avatar" aria-hidden="true">
              <template v-if="isLoggedIn">{{ [...userName][0] }}</template>
              <UserRound v-else :size="16" />
            </span>
            <span class="mobile-account-copy">
              <strong>{{ isLoggedIn ? userName : "登录 / 注册" }}</strong>
              <small>{{ isLoggedIn ? "账号与连接码" : "同步并管理你的数据" }}</small>
            </span>
            <ChevronRight :size="16" class="mobile-account-arrow" aria-hidden="true" />
          </router-link>
          <button
            v-if="isLoggedIn"
            type="button"
            class="mobile-drawer-logout"
            @click="onLogout"
          >
            <LogOut :size="18" aria-hidden="true" /><span>退出</span>
          </button>
          <span class="foot-version" :title="buildInfoLine">YuanHub {{ productVersionLabel }}</span>
        </footer>
      </aside>
    </div>
  </Transition>

  <aside class="island" aria-label="主要导航" v-on="linkIntent">
    <router-link class="brand" to="/" aria-label="返回首页">
      <img class="brand-mark" src="/brand/yuanhub-logo.webp" alt="" aria-hidden="true" />
      <div class="brand-txt">
        <div class="brand-line">
          <span>YuanHub</span><span class="beta">Beta</span>
        </div>
        <b>鸢鸢相抱 <Heart :size="12" aria-hidden="true" /></b>
      </div>
    </router-link>
    <nav class="nav" aria-label="全部导航">
      <router-link
        v-if="showBetaEnrollmentEntry" class="beta-enrollment-link" :to="betaEnrollmentTarget"
        :class="{ active: betaEnrollmentActive }" :aria-current="betaEnrollmentActive ? 'page' : undefined"
      >
        <Ticket :size="20" aria-hidden="true" /><span>{{ betaEnrollmentLabel }}</span>
      </router-link>
      <router-link
        to="/"
        :class="{ active: $route.path === '/' || $route.path === '/today' }"
        :aria-current="($route.path === '/' || $route.path === '/today') ? 'page' : undefined"
      >
        <House :size="20" aria-hidden="true" /><span>今日一览</span>
      </router-link>
      <template v-for="group in shownNavGroups" :key="group.id">
        <h2 class="nav-group-label">{{ group.label }}</h2>
        <router-link v-for="item in group.items" :key="item.to" :to="item.to"
          :class="{ active: item.active, 'calendar-nav-link': item.id === 'calendar' }" :aria-current="item.active ? 'page' : undefined">
          <component :is="item.icon" :size="20" aria-hidden="true" /><span>{{ item.label }}</span>
          <small v-if="item.contribution" class="contribution-nav-tag" :class="{ 'is-last': contributionWindow.daysLeft === 1 }">{{ contributionWindow.tag }}</small>
        </router-link>
      </template>
      <h2 v-if="showManagement" class="nav-group-label">{{ pinnedTools.length ? '常用管理' : '管理' }}</h2>
      <template v-if="showManagement">
        <router-link v-for="tool in pinnedTools" :key="tool.key" :to="tool.to"
          :class="{ active: pinnedActive(tool) }" :aria-current="pinnedActive(tool) ? 'page' : undefined">
          <component :is="tool.icon" :size="20" aria-hidden="true" /><span>{{ tool.label }}</span>
        </router-link>
        <router-link class="management-nav-link" to="/manage" :class="{ active: workbenchActive }" :aria-current="workbenchActive ? 'page' : undefined"><LayoutDashboard :size="20" aria-hidden="true" /><span>管理工作台</span></router-link>
      </template>
      <div class="sidebar-nav-utilities" :class="{ 'has-customize': isLoggedIn }">
        <button v-if="isLoggedIn" class="nav-customize-button" type="button" aria-haspopup="dialog"
          :aria-label="navCustomizeLabel" @click="openNavPreferences">
          <SlidersHorizontal :size="18" aria-hidden="true" /><span>自定义导航</span>
          <small v-if="hiddenNavCount > 0" class="nav-hidden-count">隐藏 {{ hiddenNavCount }}</small>
        </button>
        <details ref="desktopMore" class="sidebar-more" :open="moreActive" @keydown.esc.stop.prevent="closeDesktopMore(true)">
          <summary class="sidebar-more-trigger" :class="{ 'in-current-section': moreActive }" aria-controls="desktop-service-nav" aria-label="更多">
            <MoreHorizontal :size="20" aria-hidden="true" /><span>更多</span>
            <ChevronDown :size="16" class="more-chevron" aria-hidden="true" />
          </summary>
          <div id="desktop-service-nav" class="sidebar-more-panel" role="group" aria-label="YuanHub 服务">
            <router-link v-if="isLoggedIn" to="/help" :class="{ active: helpActive }" :aria-current="helpActive ? 'page' : undefined">
              <CircleHelp :size="20" aria-hidden="true" /><span>帮助中心</span>
            </router-link>
            <router-link v-if="isLoggedIn" to="/developers" :class="{ active: $route.path.startsWith('/developers') }" :aria-current="($route.path.startsWith('/developers')) ? 'page' : undefined">
              <BookOpen :size="20" aria-hidden="true" /><span>开发者中心</span>
            </router-link>
            <router-link v-if="isLoggedIn" to="/changelog" :class="{ active: $route.path === '/changelog' }" :aria-current="($route.path === '/changelog') ? 'page' : undefined">
              <ScrollText :size="20" aria-hidden="true" /><span>更新日志</span>
            </router-link>
            <router-link to="/install" :class="{ active: $route.path === '/install' }" :aria-current="($route.path === '/install') ? 'page' : undefined">
              <Download :size="20" aria-hidden="true" /><span>安装到桌面</span>
            </router-link>
            <button v-if="showBetaCommunityEntry" type="button" @click="openBetaCommunity">
              <UsersRound :size="20" aria-hidden="true" /><span>内测交流群</span>
            </button>
          </div>
        </details>
      </div>
    </nav>
    <div class="island-foot">
      <div class="sidebar-utilities">
        <router-link
          class="sidebar-account"
          :class="{ active: $route.path === '/user/profile' }"
          :to="isLoggedIn ? '/user/profile' : '/login'"
        >
          <span class="sidebar-account-avatar" aria-hidden="true">
            <template v-if="isLoggedIn">{{ [...userName][0] }}</template>
            <UserRound v-else :size="16" />
          </span>
          <span class="sidebar-account-copy">
            <strong>{{ isLoggedIn ? userName : "登录 / 注册" }}</strong>
            <small>{{ isLoggedIn ? "账号与连接码" : "同步并管理你的数据" }}</small>
          </span>
          <ChevronRight :size="16" class="sidebar-account-arrow" aria-hidden="true" />
        </router-link>
        <router-link v-if="isLoggedIn" class="sidebar-notifications" to="/notifications" :class="{ active: $route.path === '/notifications' }" :aria-label="unreadCount > 0 ? `通知，${unreadCount > 99 ? '99+' : unreadCount} 条未读` : '通知'">
          <Bell :size="20" aria-hidden="true" />
          <span v-if="unreadCount > 0" class="sidebar-badge">{{ unreadCount > 99 ? "99+" : unreadCount }}</span>
        </router-link>
      </div>
      <div class="sidebar-account-tools">
        <ThemeSelector variant="icons" />
        <button v-if="isLoggedIn" class="sidebar-logout" type="button" @click="onLogout">
          <LogOut :size="15" aria-hidden="true" /><span>退出</span>
        </button>
      </div>
      <p class="sidebar-footer-version" :title="buildInfoLine">YuanHub {{ productVersionLabel }}</p>
    </div>
  </aside>
  <NavPreferencesPanel v-if="navPreferencesOpen" :preferences="navPreferences" :groups="editableNavGroups" @close="navPreferencesOpen = false" />
</template>

<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js';
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import MobileHeader from "./MobileHeader.vue";
import NavPreferencesPanel from "./NavPreferencesPanel.vue";
import ThemeSelector from "./ThemeSelector.vue";
import {
  Bell,
  BookUser,
  CalendarDays,
  Camera,
  Calculator,
  BookOpen,
  Castle,
  ChevronDown,
  ChevronRight,
  CircleHelp,
  Download,
  Gem,
  House,
  Images,
  LayoutDashboard,
  LogIn,
  LogOut,
  Map,
  Menu,
  BookCheck,
  Link2,
  MessageSquareText,
  MoreHorizontal,
  PackageOpen,
  ScrollText,
  ShoppingCart,
  SlidersHorizontal,
  Ticket,
  UsersRound,
  UserRound,
  X,
  Heart,
} from "@lucide/vue";
import { auth, logout as doLogout } from "@/store/auth.js";
import { ADMIN_PERMISSIONS, hasPermission } from "@/utils/authPermissions.js";
import { hasManagementCapability, isManagementRoute } from "@/utils/adminTools.js";
import { betaLandingFor } from "@/utils/betaAccess.js";
import { beta } from "@/store/beta.js";
import { FEATURE_KEYS, isFeatureEnabled } from "@/config/features.js";
import { isFeatureAccessible } from "@/utils/featureAccess.js";
import { betaCommunity } from "@/store/betaCommunity.js";
import { useRoute, useRouter } from "vue-router";
import { useSidebarPrefetch } from "@/router/prefetch.js";
import { dialog } from "@/utils/dialog.js";
import { modalFocusState, useModalFocus } from "@/composables/useModalFocus.js";
import { useAdminNavPins } from "@/composables/useAdminNavPins.js";
import { useNavPreferences } from "@/composables/useNavPreferences.js";
import { useViewportTier } from "@/composables/useViewportTier.js";
import { formatBuildInfo, productVersionLabel } from "@/config/buildInfo.js";
import { notificationUnreadState } from "@/store/notificationUnread.js";
import { contributionView, contributionWindow, useContributionWindow } from "@/store/operatorContribution.js";

// 已登录状态（reactive，随 auth 变化）
const { pinnedTools } = useAdminNavPins();
const { isCompactNav, isPhone } = useViewportTier();
const route = useRoute();
const identity = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : "");
const isLoggedIn = computed(() => (auth.accessToken && auth.userInfo) || false);
const showBetaEnrollmentEntry = computed(() =>
  !!isLoggedIn.value &&
  beta.personalLoaded &&
  !beta.canUseBetaFeatures &&
  beta.campaign?.accessMode === 'BETA' &&
  !beta.personalError &&
  !beta.publicError,
);
const betaEnrollmentLabel = computed(() => beta.mine?.enrollmentStatus === 'WAITING' ? '内测候补中' : '领取内测资格');
const betaEnrollmentActive = computed(() => route.name === 'beta' || route.path === '/beta');
const betaEnrollmentTarget = computed(() => betaEnrollmentActive.value ? '/beta' : betaLandingFor(route.fullPath));
const showManagement = computed(() =>
  !!isLoggedIn.value &&
  auth.adminAccessLoaded &&
  !auth.adminAccessLoading &&
  !auth.adminAccessError &&
  hasManagementCapability(auth.adminAccess),
);
const showCalendar = computed(() => isFeatureEnabled(FEATURE_KEYS.ACTIVITY_CALENDAR));
const showBattleImages = computed(() => isFeatureAccessible(FEATURE_KEYS.BATTLE_IMAGES, auth));
const showBattlePanel = computed(() =>
  isFeatureEnabled(FEATURE_KEYS.BATTLE_PANEL) && hasPermission(auth.adminAccess, ADMIN_PERMISSIONS.OPERATOR_PANEL_USE),
);
const showRecruitment = computed(() => isFeatureEnabled(FEATURE_KEYS.RECRUITMENT_ARCHIVE));
const showAchievement = computed(() => isLoggedIn.value && isFeatureEnabled(FEATURE_KEYS.ACHIEVEMENT_ARCHIVE));
const showBonds = computed(() => isLoggedIn.value && beta.canUseBetaFeatures && isFeatureEnabled(FEATURE_KEYS.BOND_ARCHIVE));
const showBetaCommunityEntry = computed(
  () =>
    !!isLoggedIn.value &&
    beta.campaign?.accessMode === "BETA" &&
    beta.mine?.canUseBetaFeatures === true &&
    (auth.isAdmin || beta.mine?.enrollmentStatus === "ACTIVE"),
);
const userName = computed(() =>
  auth.userInfo && auth.userInfo.user_name ? auth.userInfo.user_name : "用户",
);
// 版本仅作信息展示，完整诊断信息保留在 title 中。
const buildInfoLine = computed(() => formatBuildInfo());
const unreadCount = computed(() => notificationUnreadState.count);
const managementActive = computed(() => isManagementRoute(route.path));
useContributionWindow(route);
const contributionActive = computed(() => contributionView(route));
const showContributionNav = computed(() => isLoggedIn.value && beta.canUseBetaFeatures && contributionWindow.value.phase === 'open');
const operatorNavActive = computed(() => !managementActive.value && !contributionActive.value && route.path.startsWith('/operator') && !route.path.startsWith('/operator/share'));
const navPreferencesOpen = ref(false);
const navLayoutMode = computed(() => isPhone.value ? 'mobile' : 'desktop');
const navPreferences = useNavPreferences(navLayoutMode);
const navGroups = computed(() => {
  const path = route.path.replace(/\/+$/, '');
  return [
    { id: 'player-tools', label: '玩家工具', items: [
      { id: 'operator', to: '/operator', label: '密探名册', icon: BookUser, active: operatorNavActive.value },
      { to: '/operator?contribute=1', label: '面板共建', icon: Camera, active: contributionActive.value, available: showContributionNav.value, contribution: true },
      { id: 'recruitment', to: '/recruitment', label: '招募档案', icon: ScrollText, available: showRecruitment.value },
      { id: 'inventory', to: '/inventory', label: '库存追踪', icon: PackageOpen },
      { id: 'star', to: '/star', label: '星石背包', icon: Gem },
      { id: 'cart', to: '/cart', label: '广陵账房', icon: ShoppingCart },
      { id: 'stronghold', to: '/stronghold', label: '据点速查', icon: Map },
      { id: 'taishan', to: '/taishan', label: '泰山府镇守', icon: Castle },
      { id: 'battle_panel', to: '/tools/battle-panel', label: '入战面板计算器', icon: Calculator, available: showBattlePanel.value },
      { id: 'battle_images', to: '/tools/battle-images', label: '配队与操作图', icon: Images, available: showBattleImages.value },
    ] },
    { id: 'records', label: '资料与记录', items: [
      { id: 'calendar', to: '/calendar', label: '活动日历', icon: CalendarDays, active: !managementActive.value && path.startsWith('/calendar'), available: showCalendar.value },
      { id: 'achievement', to: '/achievement', label: '成就档案', icon: BookCheck, available: showAchievement.value },
      { id: 'bonds', to: '/bonds', label: '羁绊图鉴', icon: Link2, available: showBonds.value },
      { to: '/feedback', label: '反馈中心', icon: MessageSquareText, active: !managementActive.value && path.startsWith('/feedback') },
    ] },
  ].map(group => ({
    ...group,
    items: group.items.filter(item => !('available' in item) || item.available)
      .map(item => ({ ...item, active: item.active ?? (path === item.to) })),
  }));
});
const shownNavGroups = computed(() => navGroups.value.map(group => ({
  ...group,
  items: group.items.filter(item => isLoggedIn.value
    ? !item.id || item.active || navPreferences.shown(item.id)
    : item.id === 'cart' || item.id === 'stronghold'),
})).filter(group => group.items.length));
const prefetchOwner = computed(() => beta.canUseBetaFeatures && beta.userId === identity.value ? identity.value : "");
const linkIntent = useSidebarPrefetch(useRouter(), route, shownNavGroups, prefetchOwner);
const editableNavGroups = computed(() => navGroups.value.map(group => ({
  ...group, items: group.items.filter(item => item.id),
})).filter(group => group.items.length));
const hiddenNavCount = computed(() => editableNavGroups.value.reduce((count, group) =>
  count + group.items.filter(item => !navPreferences.shown(item.id)).length, 0));
const navCustomizeLabel = computed(() => hiddenNavCount.value > 0 ? `自定义导航，已隐藏 ${hiddenNavCount.value} 项` : '自定义导航');
const pinnedActive = tool => route.path.replace(/\/+$/, '') === tool.to;
const workbenchActive = computed(() => managementActive.value && !pinnedTools.value.some(pinnedActive));
const helpActive = computed(() => route.path === '/help' || route.path.startsWith('/help/'));
const moreActive = computed(() => !managementActive.value && (
  helpActive.value || ["/beta", "/changelog", "/roadmap", "/install"].includes(route.path) || route.path.startsWith('/developers')
));
const desktopMore = ref(null);
const menuOpen = ref(false);
const menuToggle = ref(null);
const menuPanel = ref(null);
const navEl = ref(null);
const navHasMore = ref(false);
let menuRoute;
useModalFocus(menuOpen, menuPanel, {
  initialFocus: () => menuPanel.value, onEscape: closeMenu,
  shouldRestoreFocus: () => route.fullPath === menuRoute,
  preventRestoreScroll: true,
});
const mobileTitle = computed(() => contributionActive.value ? '面板共建' : ({ '/star': '星石背包', '/cart': '礼包计算器', '/feedback': '我的反馈' }[route.path] || route.meta?.title?.split(" — ")[0]?.split(" · ").at(-1) || "YuanHub"));

watch([() => route.fullPath, identity], () => {
  cancelSwipe();
  menuOpen.value = false;
  void nextTick(() => {
    if (desktopMore.value) desktopMore.value.open = moreActive.value;
  });
});
watch(menuOpen, (open) => {
  if (typeof document === "undefined") return;
  document.body.classList.toggle("mobile-nav-open", open);
  if (open) {
    window.addEventListener("resize", updateNavFade);
    void nextTick(updateNavFade);
  } else {
    window.removeEventListener("resize", updateNavFade);
  }
});

watch(identity, () => {
  navPreferencesOpen.value = false;
});
watch([identity, navLayoutMode, () => route.fullPath], ([user, mode]) => {
  if (user) void navPreferences.load(mode, { ifStale: true });
}, { immediate: true });
watch([shownNavGroups, showBetaEnrollmentEntry], () => { if (menuOpen.value) void nextTick(updateNavFade); });
watch(isCompactNav, (compact) => {
  cancelSwipe();
  if (!compact) menuOpen.value = false;
});

function updateNavFade() {
  const nav = navEl.value;
  navHasMore.value = !!nav && nav.scrollHeight - nav.scrollTop - nav.clientHeight > 4;
}

async function onLogout() {
  const confirmed = await dialog.confirm({ title: '退出登录？', message: '退出后需要重新登录才能访问个人数据。', confirmText: '退出登录' });
  if (!confirmed) return;
  try {
    await doLogout('/login?loggedOut=1');
  } catch {
    const localOnly = await dialog.confirm({
      title: '暂时无法联系服务器',
      message: '可以恢复网络后重试，也可以先清除这个浏览器的登录信息。服务器上的会话可能仍然有效。',
      confirmText: '仅清除本机登录',
    });
    if (localOnly) await doLogout('/login?loggedOut=1', false);
  }
}

function toggleMenu() {
  if (menuOpen.value) {
    menuOpen.value = false;
    return;
  }
  menuRoute = route.fullPath;
  menuOpen.value = true;
  void nextTick(() => menuPanel.value?.focus());
}

function closeMenu() {
  if (!menuOpen.value) return;
  menuOpen.value = false;
  void nextTick(() => menuToggle.value?.focus({ preventScroll: true }));
}

let swipeStart = null;

function cancelSwipe() {
  swipeStart = null;
}

function onTouchStart(event) {
  cancelSwipe();
  if (!isCompactNav.value || menuOpen.value || modalFocusState.active || event.defaultPrevented || event.touches.length !== 1) return;
  const touch = event.touches[0];
  // 留出系统返回手势边缘，表单和横向滚动区保留自己的触控行为。
  if (touch.clientX < 24 || touch.clientX > window.innerWidth - 24 || window.getSelection()?.isCollapsed === false) return;
  const target = event.target;
  if (!(target instanceof Element) || target.closest('input, textarea, select, button, a, summary, [contenteditable]:not([contenteditable="false"]), [role="slider"], [role="dialog"], [role="tablist"]')) return;
  for (let node = target; node && node !== document.body; node = node.parentElement) {
    if (node.scrollWidth > node.clientWidth && /auto|scroll/.test(getComputedStyle(node).overflowX)) return;
  }
  swipeStart = { x: touch.clientX, y: touch.clientY, id: touch.identifier, time: Date.now() };
}

function onTouchMove(event) {
  if (!swipeStart) return;
  const touch = event.touches[0];
  if (event.touches.length !== 1 || touch.identifier !== swipeStart.id || Math.abs(touch.clientY - swipeStart.y) > 24 || touch.clientX < swipeStart.x - 24) cancelSwipe();
}

function onTouchEnd(event) {
  const start = swipeStart;
  cancelSwipe();
  const touch = event.changedTouches[0];
  if (!start || !touch || event.touches.length || touch.identifier !== start.id || event.defaultPrevented || !isCompactNav.value || menuOpen.value || modalFocusState.active) return;
  const dx = touch.clientX - start.x;
  const dy = Math.abs(touch.clientY - start.y);
  if (Date.now() - start.time <= 600 && dx >= 80 && dy <= 24) toggleMenu();
}

function closeDesktopMore(restoreFocus = false) {
  const details = desktopMore.value;
  if (!details?.open) return;
  details.open = false;
  if (restoreFocus) details.querySelector("summary")?.focus();
}

function openBetaCommunity() {
  closeDesktopMore();
  menuOpen.value = false;
  betaCommunity.open("manual");
}

function openNavPreferences(event) {
  event.currentTarget.focus({ preventScroll: true });
  navPreferencesOpen.value = true;
}

onMounted(function () {
  document.addEventListener("touchstart", onTouchStart, { passive: true });
  document.addEventListener("touchmove", onTouchMove, { passive: true });
  document.addEventListener("touchend", onTouchEnd, { passive: true });
  document.addEventListener("touchcancel", cancelSwipe, { passive: true });
});

onBeforeUnmount(function () {
  window.removeEventListener("resize", updateNavFade);
  document.removeEventListener("touchstart", onTouchStart);
  document.removeEventListener("touchmove", onTouchMove);
  document.removeEventListener("touchend", onTouchEnd);
  document.removeEventListener("touchcancel", cancelSwipe);
  document.body.classList.remove("mobile-nav-open");
});
const navBackdropClose = useBackdropClose(closeMenu);
</script>

<style scoped>
.admin-pins-label { color: var(--ink-60); }
.nav-group-label { color: var(--ink-60); }
.nav-group-label::after { content: ''; background: var(--line); }
.nav > .beta-enrollment-link,
.mobile-drawer-section > .beta-enrollment-link {
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--yellow-deep) 58%, var(--line));
}
.nav > .beta-enrollment-link:not(.active),
.mobile-drawer-section > .beta-enrollment-link:not(.active) {
  color: var(--theme-strong-text, var(--tea));
  background: color-mix(in srgb, var(--yellow) 24%, transparent);
}
.nav > .beta-enrollment-link:not(.active):hover,
.mobile-drawer-section > .beta-enrollment-link:not(.active):hover {
  background: color-mix(in srgb, var(--yellow) 45%, transparent);
}
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.nav-customize-button {
  display: flex;
  width: 100%;
  align-items: center;
  border: 0;
  background: transparent;
  color: var(--ink-60);
  cursor: pointer;
  text-align: left;
}
.nav-customize-button:hover { background: var(--theme-wash-strong, rgba(232,193,91,.22)); color: var(--ink); }
.nav-customize-button > span { white-space: nowrap; }
.nav-hidden-count {
  flex: 0 1 auto;
  min-width: 0;
  margin-left: auto;
  padding: 2px 7px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--theme-wash, rgba(73,59,44,.06));
  color: var(--ink-60);
  font-size: 11px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sidebar-more-trigger {
  border-radius: 10px;
  color: var(--ink-60);
  cursor: pointer;
}
.sidebar-more-trigger:hover { background: var(--theme-wash-strong, rgba(232,193,91,.22)); color: var(--ink); }
.sidebar-more-trigger.in-current-section { color: var(--ink); }
.sidebar-more-panel {
  border-left: 1px solid var(--line);
}
.sidebar-more-panel > a,
.sidebar-more-panel > button {
  border: 0;
  border-radius: 9px;
  background: transparent;
  color: var(--ink-60);
  text-decoration: none;
  cursor: pointer;
}
.sidebar-more-panel > a:hover,
.sidebar-more-panel > button:hover { background: var(--theme-wash-strong, rgba(232,193,91,.22)); color: var(--ink); }
.sidebar-more-panel > a.active { background: var(--yellow); color: var(--ink); }
.more-feedback-badge {
  border-radius: 999px;
  background: var(--rouge);
  color: #fff;
}
.contribution-nav-tag {
  flex: none;
  margin-left: auto;
  padding: 1px 6px;
  border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent);
  border-radius: 999px;
  color: var(--theme-accent-text, var(--accent-strong));
  font: 700 11px/1.5 var(--font-b);
  white-space: nowrap;
}
.contribution-nav-tag.is-last {
  border-color: transparent;
  background: var(--theme-wash);
}
.sidebar-utilities .sidebar-notifications {
  border: 0;
  border-radius: 10px;
}
.sidebar-notifications.active,
.sidebar-notifications:hover { background: var(--yellow); }
:where(.nav a, .nav-customize-button, .sidebar-more-trigger, .sidebar-more-panel > a, .sidebar-more-panel > button, .sidebar-account, .sidebar-notifications, .sidebar-logout, .mobile-drawer-section > a, .mobile-drawer-link, .mobile-account-link, .mobile-drawer-close, .mobile-drawer-logout):focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.sidebar-badge {
  background: var(--rouge);
  color: #fff;
  border-radius: 999px;
}

@media (max-width: 1199px) {
  .mobile-menu-button,
  .mobile-header-action {
    border: 1px solid transparent;
    border-radius: 12px;
    background: transparent;
    color: var(--ink);
    cursor: pointer;
    text-decoration: none;
  }
  .mobile-menu-button:hover,
  .mobile-header-action:hover,
  .mobile-header-action.active {
    border-color: var(--line);
    background: var(--surface);
    color: var(--theme-accent-text, var(--accent-strong));
  }
  .mobile-page-title {
    color: var(--ink);
  }
  .mobile-header-badge {
    border: 2px solid var(--cream);
    border-radius: 999px;
    background: var(--rouge);
    color: #fff;
  }
  .mobile-drawer-scrim {
    background: var(--theme-overlay, rgba(73, 59, 44, .34));
    backdrop-filter: blur(2px);
  }
  .mobile-drawer {
    border-right: 1px solid var(--line);
    background: var(--surface);
    box-shadow: 22px 0 58px -30px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.52);
    outline: 0;
  }
  .mobile-drawer-head {
    border-bottom: 1px solid var(--line);
    background: color-mix(in srgb, var(--cream) 72%, var(--surface));
  }
  .mobile-drawer-brand {
    color: var(--ink);
    text-decoration: none;
  }
  .mobile-drawer-brand .brand-mark {
    border-radius: 11px;
  }
  .mobile-drawer-brand small {
    color: var(--ink-60);
  }
  .mobile-drawer-close {
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--surface);
    color: var(--ink-60);
    cursor: pointer;
  }
  .mobile-drawer .mobile-theme-selector :deep(button) {
    min-height: var(--control-h-sm);
  }
  .mobile-drawer .mobile-theme-selector :deep(button[aria-pressed=true]) {
    background: var(--theme-wash-strong, rgba(232,193,91,.22));
    color: var(--ink);
  }
  .mobile-drawer-section > a,
  .mobile-drawer-link {
    border: 0;
    border-radius: 12px;
    background: transparent;
    color: var(--ink-60);
    text-decoration: none;
    cursor: pointer;
  }
  .mobile-drawer-section > a svg,
  .mobile-drawer-link svg {
    color: var(--theme-strong-text, var(--tea));
  }
  .mobile-drawer-section > a:hover,
  .mobile-drawer-link:hover {
    background: var(--theme-wash-strong, rgba(232,193,91,.22));
    color: var(--ink);
  }
  .mobile-drawer-section > a.active {
    background: var(--yellow);
    color: var(--ink);
  }
  .mobile-drawer-link.in-current-section { color: var(--ink); }
  .mobile-drawer-foot {
    border-top: 1px solid var(--line);
    background: var(--cream);
  }
  .mobile-account-link {
    border-radius: 12px;
    color: var(--ink);
    text-decoration: none;
  }
  .mobile-account-link small {
    color: var(--ink-60);
  }
  .mobile-account-link.active {
    background: color-mix(in srgb, var(--yellow) 55%, var(--surface));
  }
  .mobile-drawer-logout {
    border: 0;
    border-radius: 11px;
    background: transparent;
    color: var(--ink-60);
    cursor: pointer;
  }
  .mobile-drawer-logout:active {
    color: var(--theme-danger-text, var(--rouge));
  }
  .mobile-drawer-enter-active,
  .mobile-drawer-leave-active {
    transition: opacity .18s ease;
  }
  .mobile-drawer-enter-active .mobile-drawer,
  .mobile-drawer-leave-active .mobile-drawer {
    transition: transform .22s cubic-bezier(.25, 1, .5, 1);
  }
  .mobile-drawer-enter-from,
  .mobile-drawer-leave-to {
    opacity: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .mobile-drawer-enter-active,
  .mobile-drawer-leave-active,
  .mobile-drawer-enter-active .mobile-drawer,
  .mobile-drawer-leave-active .mobile-drawer {
    transition: none;
  }
}
</style>
<style scoped src="./islandSidebarDesktop.css"></style>
<style scoped src="./islandSidebarMobile.css"></style>
