<template>
  <div class="page-cart">
    <IslandSidebar />

    <main id="main-content" class="cart-main">
      <CompactToolHeader class="cart-header" mobile-context mobile-description title="礼包计算器" description="作者：binary · 独立创作">
        <template #account>
          <div class="cth-context">
            <DataAccountContextBar v-if="auth.isLoggedIn" compact
              :accounts="accounts" :account-id="accountId" :game="account?.game || ''" :is-logged-in="auth.isLoggedIn"
              :loading="accountsLoading" :error="accountError" :switch-disabled="planSaving" switch-disabled-reason="正在保存方案，请等待完成后再切换账号。" />
            <div v-else class="ver-switch" role="group" aria-label="游戏版本切换">
              <button type="button" class="ver-btn" :class="{ on: version === 'daihao' }"
                :aria-pressed="version === 'daihao'" @click="setVersion('daihao')">
                代号鸢 <span v-if="daihaoCount" class="ver-count">{{ daihaoCount }}</span>
              </button>
              <button type="button" class="ver-btn" :class="{ on: version === 'ru' }"
                :aria-pressed="version === 'ru'" @click="setVersion('ru')">
                如鸢 <span v-if="ruCount" class="ver-count">{{ ruCount }}</span>
              </button>
            </div>
            <button type="button" class="plan-status" :class="{ 'is-dirty': isDirty }"
              :title="isDirty ? '有修改尚未保存，刷新或切换账号前请先保存。点击打开我的方案' : '点击打开我的方案'"
              aria-haspopup="dialog" @click="$event.currentTarget.focus({ preventScroll: true }); openPlanList()">
              <span class="plan-status-dot" aria-hidden="true"></span>
              <span class="plan-status-name">{{ currentPlan.name || '未命名草稿' }}</span>
              <span v-if="isDirty" class="plan-status-tag">未保存</span>
              <span v-else-if="currentPlan.id" class="plan-status-tag is-saved">已保存</span>
            </button>
          </div>
        </template>
        <template #actions>
          <div class="popover-anchor is-grow">
            <button ref="pricingTriggerRef" type="button" class="pricing-trigger" :aria-expanded="pricingOpen"
              aria-haspopup="dialog" :aria-label="`计价设置：${pricingBadgeText}`" @click="pricingOpen ? closePricing() : pricingOpen = true">
              <Calculator :size="14" aria-hidden="true" />
              <span class="pricing-trigger-text">{{ pricingBadgeText }}</span>
              <ChevronDown :size="13" class="pricing-trigger-chev" aria-hidden="true" />
            </button>
            <Teleport to="body">
              <div v-if="pricingOpen" ref="pricingPopRef" class="pricing-pop-wrap">
                <PricingPopover :pricing="currentPricing" :usd-rate="exchangeRate" :legacy-usd="version === 'daihao'"
                  :usd-draft="String(rateDraft)" :usd-error="version === 'daihao' ? rateError : ''"
                  @update:pricing="pricingByVersion[version] = $event" @update:usd-rate="updateRateDraft" @close="closePricing" />
              </div>
            </Teleport>
          </div>
          <div class="popover-anchor">
            <button ref="planTriggerRef" type="button" class="plan-trigger"
              :aria-expanded="planMenuOpen" @click="planMenuOpen ? closePlanMenu() : planMenuOpen = true">
              <FolderOpen :size="14" aria-hidden="true" />方案<ChevronDown :size="13" aria-hidden="true" />
            </button>
            <Teleport to="body">
              <div v-if="planMenuOpen" ref="planDropRef" class="plan-dropdown" role="group" aria-label="方案操作">
                <button type="button" class="plan-drop-item is-strong" :disabled="!!pricingMessage" @click="closePlanMenu(); openPlanSave()">
                  <Save :size="14" />保存方案<span v-if="isDirty" class="plan-drop-dot" aria-hidden="true"></span>
                </button>
                <button v-if="currentPlan.id" type="button" class="plan-drop-item" :disabled="!!pricingMessage" @click="closePlanMenu(); openPlanSave(true)">
                  <Copy :size="14" />另存为…
                </button>
                <button type="button" class="plan-drop-item" @click="closePlanMenu(); resetPlan()"><Plus :size="14" />新建空白方案</button>
                <button type="button" class="plan-drop-item" :disabled="!allPackagesReady" @click="closePlanMenu(); resetPlan('all')">
                  <Gift :size="14" />用全部礼包新建<span class="plan-drop-hint">按限购放满</span>
                </button>
                <button type="button" class="plan-drop-item" :disabled="!!remainingReason" @click="closePlanMenu(); resetPlan('remaining')">
                  <Gift :size="14" />按剩余可购新建
                </button>
                <p v-if="remainingReason" class="purchase-menu-hint">{{ remainingReason }}</p>
                <button v-if="purchaseStatus === 'error'" type="button" class="plan-drop-item" @click="closePlanMenu(); reloadPurchases()">重试读取已购</button>
                <div class="plan-drop-sep" role="separator"></div>
                <button type="button" class="plan-drop-item" @click="closePlanMenu(); openPlanList()"><FolderOpen :size="14" />我的方案</button>
              </div>
            </Teleport>
          </div>
        </template>
      </CompactToolHeader>

      <!-- ==================== 双栏主体工作区 ==================== -->
      <section class="cart-workspace">
        <div class="wrap cart-wrap">
          <div ref="cartLayout" class="ws-grid">
            <!-- 左栏：高密度选品目录 -->
            <div class="catalog-panel">
              <!-- 工具栏：搜索 + 排序 + 筛选 + 自定义 -->
              <div class="catalog-toolbar">
                <div class="toolbar-top">
                  <div class="search-box">
                    <Search :size="15" aria-hidden="true" />
                    <input
                      v-model.trim="query"
                      type="search"
                      placeholder="搜索礼包、恋念或角色名…"
                      aria-label="搜索礼包名称"
                    />
                    <button
                      v-if="query"
                      type="button"
                      class="search-clear"
                      aria-label="清除搜索"
                      @click="query = ''"
                    >
                      <X :size="13" />
                    </button>
                  </div>

                  <div class="toolbar-controls">
                    <label class="sort-select-wrap">
                      <ArrowUpDown :size="13" aria-hidden="true" />
                      <select v-model="sortMode" aria-label="排序方式">
                        <option v-for="(label, value) in sortLabels" :key="value" :value="value">{{ label }}</option>
                      </select>
                    </label>

                    <button
                      type="button"
                      class="filter-pill"
                      :class="{ on: selectedOnly }"
                      :aria-pressed="selectedOnly"
                      @click="selectedOnly = !selectedOnly"
                    >
                      仅看已选
                    </button>

                    <button
                      type="button"
                      class="filter-pill"
                      :class="{ on: drawsOnly }"
                      :aria-pressed="drawsOnly"
                      @click="drawFilter = drawsOnly ? 'all' : 'hasDraws'"
                    >
                      含抽数
                    </button>

                    <button
                      type="button"
                      class="add-custom-btn"
                      @click="$event.currentTarget.focus({ preventScroll: true }); openCustom()"
                    >
                      <Plus :size="14" aria-hidden="true" />
                      <span>自定义</span>
                    </button>
                  </div>
                </div>

                <!-- 分类快速切换条 -->
                <div class="catalog-category-row">
                  <div class="cat-strip" role="group" aria-label="礼包分类快速切换">
                    <button
                      type="button"
                      class="cat-pill"
                      :aria-pressed="activeCategory === '全部'"
                      @click="selectCategory('全部')"
                    >
                      <span>全部</span>
                      <span class="cat-num">{{ allPackagesCount }}</span>
                    </button>
                    <button
                      v-for="cat in categoryStats"
                      :key="cat.name"
                      type="button"
                      class="cat-pill"
                      :aria-pressed="activeCategory === cat.name"
                      @click="selectCategory(cat.name)"
                    >
                      <span>{{ cat.name }}</span>
                      <span class="cat-num">{{ cat.total }}</span>
                      <span v-if="cat.selectedTypes > 0" class="cat-sel-dot">{{ cat.selectedTypes }}</span>
                    </button>
                  </div>
                  <button ref="filterTriggerRef" type="button" class="filter-more" aria-label="更多筛选" title="更多筛选"
                    :aria-expanded="filterOpen" :class="{ on: currentPricing.custom_only || drawFilter === 'noDraws' }"
                    @click="filterOpen ? closeFilter() : filterOpen = true">
                    <SlidersHorizontal :size="14" />
                  </button>
                  <Teleport to="body">
                    <div v-if="filterOpen" ref="filterPopRef" class="plan-dropdown catalog-filter-pop" role="group" aria-label="更多筛选">
                      <label>礼包来源<select v-model="currentPricing.custom_only" aria-label="礼包来源">
                        <option :value="false">全部礼包</option><option :value="true">仅自定义</option>
                      </select></label>
                      <label>抽数<select v-model="drawFilter" aria-label="礼包抽数">
                        <option value="all">全部</option><option value="hasDraws">含抽数</option><option value="noDraws">无抽数</option>
                      </select></label>
                    </div>
                  </Teleport>
                </div>
              </div>

              <div v-if="catalogLoading || catalogMessage" class="cart-catalog-status">
                <p :role="catalogError ? 'alert' : 'status'">{{ catalogLoading ? '正在读取公共目录…' : catalogMessage }}</p>
                <button v-if="catalogError" type="button" class="btn ghost" :disabled="catalogLoading" @click="loadPublicCatalog">重试读取目录</button>
              </div>

              <PlanStartStrip
                :empty="cartItems.length === 0" :all-ready="allPackagesReady" :remaining-reason="remainingReason"
                :purchase-status="purchaseUiStatus" :purchased-count="purchasedPackages.length" :verified-purchased-count="verifiedPurchasedCount"
                @start="resetPlan" @retry="reloadPurchases"
              />

              <!-- 桌面/平板列头标尺（与 CatalogRow 严格对齐：常规 5 列；1200–1399 合并单价/每抽为 4 列） -->
              <div class="catalog-colhead" aria-hidden="true">
                <span class="colhead-qty">数量</span>
                <span>礼包名称 / 积分 · 抽数 · 限购</span>
                <span class="is-r colhead-cost">每抽成本</span>
                <span class="is-r colhead-price-full">单价 / 原币</span>
                <span class="is-r colhead-price-merged">单价 / 每抽</span>
                <span></span>
              </div>

              <!-- 列表内容 -->
              <div class="catalog-body">
                <!-- 空筛选态 -->
                <div v-if="filteredFlatList.length === 0" class="catalog-empty" role="status">
                  <p>{{ selectedOnly ? '当前条件下还没有已选礼包。' : '没有找到匹配的礼包。' }}</p>
                  <button type="button" class="reset-filter-btn" @click="resetFilters">清除筛选条件</button>
                </div>

                <!-- 情况 A：全局排序模式（每抽最低 / 价格最低） -->
                <template v-else-if="sortMode !== 'grouped'">
                  <div class="group-bar is-sort-banner">
                    <span class="group-bar-title">
                      {{ sortMode === 'drawCost' ? '按每抽成本从低到高' : '按单价从低到高' }}
                    </span>
                    <span class="group-bar-meta">共 {{ filteredFlatList.length }} 款 · 点上方分类可缩小范围</span>
                  </div>
                  <div class="row-list">
                    <CatalogRow
                      v-for="pkg in filteredFlatList"
                      :key="pkg.id"
                      :pkg="pkg"
                      :qty="currentCart[pkg.id] || 0"
                      :currency="currentPricing.currency"
                      :discount-active="discountActive"
                      :is-custom="isCustomPkg(pkg.id)"
                      :is-best-value="pkg.id === bestPerDrawId"
                      show-category
                      :category-label="pkgCategory(pkg)"
                      :menu-open="openRowMenuId === pkg.id"
                      :purchase="purchaseInfo(pkg.id)"
                      @set-qty="setQty(pkg, $event)"
                      @limit="showLimit"
                      @toggle-menu="openRowMenuId = $event"
                      @close-menu="openRowMenuId = null"
                      @toggle-discount="setPackageDiscount($event, $event.discountEligible === false)"
                      @copy-custom="openCustom($event)"
                      @edit-custom="openCustom($event, true)"
                      @delete-custom="deleteCustom($event.id)"
                      @edit-purchase="editPurchase"
                      @clear-purchase="clearPurchase"
                      @quick-purchase="quickPurchase"
                      @purchase-blocked="showResult($event, true)"
                    />
                  </div>
                </template>

                <!-- 情况 B：按分类分组（默认视图，恋念按期折叠） -->
                <template v-else>
                  <div
                    v-for="group in groupedCatalog"
                    :key="group.name"
                    class="cat-group"
                  >
                    <!-- 分组头 -->
                    <div class="group-bar">
                      <button
                        type="button"
                        class="group-toggle"
                        :aria-expanded="!collapsedGroups[group.name]"
                        @click="toggleGroup(group.name)"
                      >
                        <ChevronRight
                          :size="14"
                          class="group-arrow"
                          :class="{ open: !collapsedGroups[group.name] }"
                          aria-hidden="true"
                        />
                        <span class="group-bar-title">{{ group.name }}</span>
                        <span class="group-bar-count">
                          {{ group.name === '恋念' ? `${group.liannianSeries.length} 期 · ${group.items.length} 款` : `${group.items.length} 款` }}
                        </span>
                      </button>

                      <div class="group-bar-right">
                        <span v-if="group.selectedQty > 0" class="group-selected-tag">
                          已选 {{ group.selectedQty }} 件 · {{ formatMoney(group.subtotal, currentPricing.currency) }}
                        </span>

                        <!-- 恋念组：全部展开/收起 -->
                        <button
                          v-if="group.name === '恋念' && !collapsedGroups[group.name]"
                          type="button"
                          class="group-mini-action"
                          @click="toggleAllLiannian(group.liannianSeries)"
                        >
                          {{ areAllLiannianExpanded(group.liannianSeries) ? '收起全部期' : '展开全部期' }}
                        </button>
                      </div>
                    </div>

                    <!-- 恋念分组：按男主快速筛 + 19 期折叠列表 -->
                    <template v-if="group.name === '恋念' && !collapsedGroups[group.name]">
                      <div v-if="liannianCharacters.length > 1" class="liannian-char-bar">
                        <button
                          type="button"
                          class="char-chip"
                          :class="{ on: liannianCharFilter === '全部' }"
                          :aria-pressed="liannianCharFilter === '全部'"
                          @click="liannianCharFilter = '全部'"
                        >
                          全部男主
                        </button>
                        <button
                          v-for="ch in liannianCharacters"
                          :key="ch"
                          type="button"
                          class="char-chip"
                          :class="{ on: liannianCharFilter === ch }"
                          :aria-pressed="liannianCharFilter === ch"
                          @click="liannianCharFilter = ch"
                        >
                          {{ ch }}
                        </button>
                      </div>

                      <div class="liannian-list">
                        <div
                          v-for="series in visibleLiannianSeries(group.liannianSeries)"
                          :key="series.key"
                          class="series-block"
                          :class="{ 'has-sel': series.selectedQty > 0, 'is-open': isSeriesExpanded(series) }"
                        >
                          <button
                            type="button"
                            class="series-head"
                            :aria-expanded="isSeriesExpanded(series)"
                            @click="toggleSeries(series)"
                          >
                            <ChevronRight
                              :size="14"
                              class="series-arrow"
                              :class="{ open: isSeriesExpanded(series) }"
                              aria-hidden="true"
                            />
                            <span class="series-title">{{ series.title }}</span>
                            <span v-if="series.extraTopic" class="series-extra">{{ series.extraTopic }}</span>
                            <span class="series-tiers">{{ series.items.length }} 档</span>
                            <span class="series-right">
                              <template v-if="series.selectedQty > 0">
                                <span class="series-sel-badge">
                                  已选 {{ series.selectedQty }} · {{ formatMoney(series.subtotal, currentPricing.currency) }}
                                </span>
                              </template>
                              <template v-else-if="series.minPrice != null">
                                <span class="series-min-price">{{ formatMoney(series.minPrice, currentPricing.currency) }} 起</span>
                              </template>
                            </span>
                          </button>

                          <div v-if="isSeriesExpanded(series)" class="series-rows">
                            <CatalogRow
                              v-for="pkg in series.items"
                              :key="pkg.id"
                              :pkg="pkg"
                              :short-name="nestedLiannianName(pkg)"
                              :qty="currentCart[pkg.id] || 0"
                              :currency="currentPricing.currency"
                              :discount-active="discountActive"
                              :is-custom="isCustomPkg(pkg.id)"
                              :is-best-value="pkg.id === bestPerDrawId"
                              nested
                              :menu-open="openRowMenuId === pkg.id"
                              :purchase="purchaseInfo(pkg.id)"
                              @set-qty="setQty(pkg, $event)"
                              @limit="showLimit"
                              @toggle-menu="openRowMenuId = $event"
                              @close-menu="openRowMenuId = null"
                              @toggle-discount="setPackageDiscount($event, $event.discountEligible === false)"
                              @copy-custom="openCustom($event)"
                              @edit-custom="openCustom($event, true)"
                              @delete-custom="deleteCustom($event.id)"
                              @edit-purchase="editPurchase"
                              @clear-purchase="clearPurchase"
                              @quick-purchase="quickPurchase"
                              @purchase-blocked="showResult($event, true)"
                            />
                          </div>
                        </div>
                      </div>
                    </template>

                    <!-- 普通分类：紧凑行 -->
                    <div v-else-if="!collapsedGroups[group.name]" class="row-list">
                      <CatalogRow
                        v-for="pkg in group.items"
                        :key="pkg.id"
                        :pkg="pkg"
                        :qty="currentCart[pkg.id] || 0"
                        :currency="currentPricing.currency"
                        :discount-active="discountActive"
                        :is-custom="isCustomPkg(pkg.id)"
                        :is-best-value="pkg.id === bestPerDrawId"
                        :menu-open="openRowMenuId === pkg.id"
                        :purchase="purchaseInfo(pkg.id)"
                        @set-qty="setQty(pkg, $event)"
                        @limit="showLimit"
                        @toggle-menu="openRowMenuId = $event"
                        @close-menu="openRowMenuId = null"
                        @toggle-discount="setPackageDiscount($event, $event.discountEligible === false)"
                        @copy-custom="openCustom($event)"
                        @edit-custom="openCustom($event, true)"
                        @delete-custom="deleteCustom($event.id)"
                        @edit-purchase="editPurchase"
                        @clear-purchase="clearPurchase"
                        @quick-purchase="quickPurchase"
                        @purchase-blocked="showResult($event, true)"
                      />
                    </div>
                  </div>
                </template>

                <!-- 列表尾极轻自定义入口 -->
                <button type="button" class="catalog-tail-add" @click="$event.currentTarget.focus({ preventScroll: true }); openCustom()">
                  <Plus :size="15" aria-hidden="true" />
                  <span>没找到想要的礼包？新建自定义礼包</span>
                </button>
              </div>
            </div>

            <ReceiptWorkspace :drawer="!isDesktop" :open="showReceipt && !isDesktop"
              @close="showReceipt = false" @focus-trigger="receiptTrigger?.focus({ preventScroll: true })">
              <ReceiptWorkbench
                v-bind="workbenchProps" :style="{ '--wb-top': wbTopOffset + 'px' }" :drawer="!isDesktop" :is-dirty="isDirty" :export-busy="exportBusy"
                :all-packages-ready="allPackagesReady" :remaining-reason="remainingReason"
                :remaining-meta="remainingMeta" :purchase-status="purchaseUiStatus"
                @close="showReceipt = false" @set-qty="setReceiptQty" @limit="showLimit"
                @update-initial="setInitialPoints" @save-plan="openPlanSave()"
                @export="exportReceipt" @clear="clearCart"
                @start-all="startFromReceipt('all')" @start-remaining="startFromReceipt('remaining')" @retry-purchases="reloadPurchases"
              />
            </ReceiptWorkspace>
          </div>
        </div>
      </section>

      <SiteFooter>
        <template #big>广陵账房<br /><span>精打细算 · 运筹帷幄</span></template>
        <template #fine>
          <b>YuanHub</b> · 礼包计算器<br />
          作者：<b>binary</b> · 著作权归作者所有<br />
          数据仅供参考，请以游戏内商店为准
        </template>
      </SiteFooter>
    </main>

    <div class="mobile-bar" role="region" aria-label="预算汇总底栏">
      <button type="button" class="mobile-bar-sum" data-receipt-trigger aria-haspopup="dialog" :aria-expanded="showReceipt" @click="openReceipt">
        <span class="mobile-bar-top">
          <strong class="mobile-bar-total" :class="{ 'is-empty': !cartItems.length }">
            {{ budgetTotalStatus || formatMoney(totalAmount, currentPricing.currency) }}
          </strong>
          <span class="mobile-bar-meta">{{ formatDraws(totalDraws) }}抽 · {{ formatCompactNumber(totalPoints) }}分</span>
        </span>
        <span v-if="activeCampaign" class="mobile-bar-goal">
          <span class="mobile-bar-dot" aria-hidden="true"></span>
          <template v-if="activeCampaign.nextTier">
            差 {{ formatCompactNumber(activeCampaign.remaining) }} 分达 {{ formatCompactNumber(activeCampaign.nextTier.points) }} 档
          </template>
          <template v-else>{{ activeCampaign.name }} 已全解锁</template>
        </span>
      </button>

      <div class="mobile-bar-btns">
        <button type="button" class="mobile-bar-save" :disabled="!!pricingMessage"
          @click="$event.currentTarget.focus({ preventScroll: true }); openPlanSave()"><Save :size="14" aria-hidden="true" />保存</button>
        <button ref="receiptTrigger" type="button" class="mobile-bar-open" :class="{ 'is-empty': !cartItems.length }"
          data-receipt-trigger aria-haspopup="dialog" :aria-expanded="showReceipt" @click="openReceipt">
          <Receipt :size="15" aria-hidden="true" />清单 · {{ version === 'daihao' ? daihaoCount : ruCount }}
        </button>
      </div>
    </div>

    <div v-if="operationMessage && operationUndo && !modalFocusState.active" class="purchase-toast-wrap">
      <div class="purchase-toast">
        <span class="purchase-toast-msg" role="status">{{ operationMessage }}</span>
        <button type="button" class="purchase-undo" :disabled="purchaseStatus === 'saving'" @click="operationUndo()">撤销</button>
      </div>
    </div>
    <p v-else-if="operationMessage && !operationUndo" class="cart-operation-message" :role="operationError ? 'alert' : 'status'">{{ operationMessage }}</p>

    <Teleport to="body">
      <div v-if="exportSnapshot" class="cart-export-view" data-theme="light" aria-hidden="true" inert>
        <ReceiptPanel ref="exportPanel" v-bind="exportSnapshot" export-only />
      </div>
    </Teleport>

    <CustomPackageModal
      :show="showCustomForm"
      :version="version"
      :initial-package="customSeed"
      :editing="editingCustomId !== null"
      @close="showCustomForm = false"
      @submit="addCustomPackage"
    />

    <PurchaseQuantityDialog
      v-if="purchaseEditor"
      :pkg="purchaseEditor.pkg"
      :quantity="purchaseEditor.qty"
      :busy="purchaseStatus === 'saving'"
      :error="purchaseEditorError"
      @close="purchaseEditor = null"
      @save="savePurchaseEditor"
    />

    <PlanSaveDialog
      v-if="showPlanSave"
      :name="currentPlan.name"
      :as-new="saveAsNew"
      :existing="!!currentPlan.id && !saveAsNew"
      :saving="planSaving"
      :logged-in="auth.isLoggedIn"
      :account="account"
      @close="showPlanSave = false"
      @save="onConfirmSave"
    />

    <PlanListDialog
      v-if="showPlanList"
      :plans="myPlans"
      :guest-plans="account ? guestPlans.filter(plan => plan.version === version) : guestPlans"
      :logged-in="auth.isLoggedIn"
      :account-id="accountId"
      :loading="planLoading"
      :writing="planListWrites > 0"
      @close="showPlanList = false"
      @load="loadPlan"
      @load-guest="loadGuestPlan"
      @rename="renamePlan"
      @remove="removePlan"
      @remove-guest="removeGuestPlan"
      @rename-guest="renameGuestPlan"
      @login="goLogin"
    />
  </div>
</template>

<script setup>
import { ref, reactive, toRefs, computed, watch, nextTick, onMounted, onBeforeUnmount } from "vue";
import {
  Plus,
  Receipt,
  Calculator,
  ChevronDown,
  Search,
  SlidersHorizontal,
  Save,
  FolderOpen,
  Gift, ArrowUpDown, ChevronRight, Copy, X,
} from "@lucide/vue";
import CompactToolHeader from "../../components/CompactToolHeader.vue";
import IslandSidebar from "../../components/IslandSidebar.vue";
import SiteFooter from "../../components/SiteFooter.vue";
import CatalogRow from "../../components/cart/CatalogRow.vue";
import PlanStartStrip from "../../components/cart/PlanStartStrip.vue";
import PricingPopover from "../../components/cart/PricingPopover.vue";
import ReceiptWorkbench from "../../components/cart/ReceiptWorkbench.vue";
import { useCartPopover } from "../../components/cart/useCartPopover.js";
import {
  CATEGORY_ORDER, formatMoney, formatDraws, formatCompactNumber, groupLiannianSeries, parseLiannianMeta, savedDrafts,
} from "../../components/cart/cartUtils.js";
import ReceiptPanel from "../../components/cart/ReceiptPanel.vue";
import ReceiptWorkspace from "../../components/cart/ReceiptWorkspace.vue";
import CustomPackageModal from "../../components/cart/CustomPackageModal.vue";
import PurchaseQuantityDialog from "../../components/cart/PurchaseQuantityDialog.vue";
import PlanSaveDialog from "../../components/cart/PlanSaveDialog.vue";
import PlanListDialog from "../../components/cart/PlanListDialog.vue";
import { useReceiptExport } from "../../composables/useReceiptExport.js";
import { useViewportTier } from "../../composables/useViewportTier.js";
import { modalFocusState } from "../../composables/useModalFocus.js";
import { mergePackageSnapshots, parseReferenceRate } from "../../utils/cartBudget.js";
import { getLedgerCatalog } from "../../api/ledgerCatalog.js";
import { bundledLedgerCatalog, normalizeLedgerCatalog, ledgerCampaignProgress, LEDGER_CACHE_KEY } from "../../utils/ledgerCatalog.js";
import {
  createPlan,
  updatePlan,
  getPlan,
  listPlans,
  deletePlan,
} from "../../api/ledger.js";
import { auth } from "../../store/auth.js";
import { defaultPricing, ledgerCurrencies, finiteNumber, packagePrice, pricePackage, referenceRate, pricingError, pricingPayload } from "../../utils/ledgerPricing.js";
import { selectCartDraftAccount, useCartDraft } from "../../store/cartDraft.js";
import { useCartPurchases } from "../../store/cartPurchases.js";
import DataAccountContextBar from "../../components/DataAccountContextBar.vue";
import { listAccounts } from "../../api/accounts.js";
import { activeAccount } from "../../store/activeAccount.js";
import { useAccountListUpdates } from "../../store/accountList.js";
import { dialog } from "../../utils/dialog.js";

const cloudIdentity = () => auth.isLoggedIn ? String(auth.userInfo?.id || "authenticated") : "";
const {
  version, exchangeRate, rateDraft, rateError, rateOwned,
  cartDaihao, cartRu, initialPointsDaihao, initialPointsRu,
  customPackagesDaihao, customPackagesRu, plansByVersion, builtinSnapshots, pricingByVersion,
} = toRefs(useCartDraft(cloudIdentity()));
const currentPricing = computed(() => pricingByVersion.value[version.value]);
const customSeed = ref(null);
const editingCustomId = ref(null);
const publicCatalog = ref(bundledLedgerCatalog);
const catalogLoading = ref(false);
const allPackagesReady = computed(() => !catalogLoading.value && publicCatalog.value.packages[version.value].length > 0);
const catalogMessage = ref("正在更新礼包信息，暂用备用资料，价格可能不是最新。");
const catalogError = ref(false);
let catalogSequence = 0;
let catalogHasLive = false;
const showCustomForm = ref(false);
const activeCategory = ref("全部");
const drawFilter = ref("all");
const query = ref("");
const sortMode = ref("grouped");
const selectedOnly = ref(false);
const drawsOnly = computed(() => drawFilter.value === 'hasDraws');
const liannianCharFilter = ref("全部");
const collapsedGroups = reactive({});
const expandedSeries = reactive({});
const openRowMenuId = ref(null);
const showReceipt = ref(false);
const { isDesktop, isPhone } = useViewportTier();
const sortLabels = computed(() => ({
  grouped: isPhone.value ? "按分类" : "按分类分组",
  drawCost: "每抽最低",
  price: "价格最低",
}));
const cartLayout = ref(null);
const receiptTrigger = ref(null);
const wbTopOffset = ref(82);
let layoutObserver;
let layoutFrame = 0;
function syncWorkbenchHeight() {
  layoutFrame = 0;
  const column = cartLayout.value?.querySelector('.cart-receipt-column');
  if (column) wbTopOffset.value = Math.max(14, Math.round(column.getBoundingClientRect().top));
}
function scheduleWorkbenchSync() {
  if (!layoutFrame) layoutFrame = requestAnimationFrame(syncWorkbenchHeight);
}
function openReceipt(event) {
  event.currentTarget.focus({ preventScroll: true });
  showReceipt.value = true;
}
watch(isDesktop, desktop => {
  if (desktop) showReceipt.value = false;
  nextTick(scheduleWorkbenchSync);
});

const pricingOpen = ref(false);
const planMenuOpen = ref(false);
const filterOpen = ref(false);
const { trigger: pricingTriggerRef, panel: pricingPopRef, dismiss: closePricing } =
  useCartPopover(pricingOpen, () => { pricingOpen.value = false; }, true);
const { trigger: planTriggerRef, panel: planDropRef, dismiss: closePlanMenu } =
  useCartPopover(planMenuOpen, () => { planMenuOpen.value = false; });
const { trigger: filterTriggerRef, panel: filterPopRef, dismiss: closeFilter } =
  useCartPopover(filterOpen, () => { filterOpen.value = false; });

const now = ref(Date.now());
const operationMessage = ref("");
const operationError = ref(false);
const operationUndo = ref(null);
let operationTimer;

// ---- 方案管理状态（广陵账房云存储） ----
const currentPlan = computed(() => plansByVersion.value[version.value]);
const saveAsNew = ref(false);
const showPlanSave = ref(false); // 保存对话框开关
const showPlanList = ref(false); // 方案列表抽屉/弹层开关
const myPlans = ref([]); // 云端方案列表（PlanListItemDto[]）
const planLoading = ref(false);
const planSaving = ref(false);
const planListWrites = ref(0);
const currentBuiltins = computed(() => mergePackageSnapshots(
  publicCatalog.value.packages[version.value],
  builtinSnapshots.value[version.value],
));
const guestPlans = ref([]); // 游客本地暂存（读取见改动点 E5）

let timer = null;
let alive = true;
let planLoadSequence = 0;
let cloudGeneration = 0;
const accounts = ref([]);
const accountsLoading = ref(false);
const accountError = ref("");
let accountsLoadSequence = 0;
const account = computed(() => auth.isLoggedIn && !accountError.value
  ? accounts.value.find(item => item.id === activeAccount.id) || accounts.value[0] || null : null);
const accountId = computed(() => account.value?.id || "");
const purchaseScope = computed(() => {
  const game = version.value;
  if (!auth.isLoggedIn) return { key: game, userId: '', game };
  const userId = String(auth.userInfo?.id || '');
  const expectedGame = game === 'daihao' ? '代号鸢' : '如鸢';
  if (!userId || account.value?.game !== expectedGame || !accountId.value) return null;
  return { key: JSON.stringify([userId, accountId.value, game]), userId, accountId: accountId.value, game };
});
const { status: purchaseStatus, reload: reloadPurchases, quantity: purchaseQuantity, setQuantity: setPurchasedQuantity } =
  useCartPurchases(purchaseScope);
const purchaseEditor = ref(null);
const purchaseEditorError = ref('');
const currentPublicPackages = computed(() => new Map(publicCatalog.value.packages[version.value].map(pkg => [pkg.id, pkg])));
const purchaseReason = computed(() => {
  if (purchaseStatus.value === 'unavailable') return accountsLoading.value ? '正在读取游戏子账号…' : '请先选择游戏子账号，才能使用已购记录。';
  if (purchaseStatus.value === 'error') return '已购读取失败，请点方案起点旁的「重试」。';
  if (purchaseStatus.value === 'loading') return '正在读取已购记录…';
  if (purchaseStatus.value === 'saving') return '正在保存已购记录…';
  return '';
});
const purchaseCatalogReason = computed(() => catalogLoading.value ? '正在读取公共礼包目录…'
  : catalogError.value || !catalogHasLive ? '公共礼包目录尚未更新，请重试读取目录。' : '');
const remainingReason = computed(() => purchaseReason.value || purchaseCatalogReason.value ||
  (!allPackagesReady.value ? '当前游戏没有可售的公共礼包。' : ''));
const purchaseUiStatus = computed(() => {
  if (purchaseStatus.value === 'unavailable' && accountsLoading.value) return 'loading';
  if (purchaseStatus.value === 'ready' && purchaseCatalogReason.value) return 'loading';
  return purchaseStatus.value;
});
const purchasedPackages = computed(() => purchaseUiStatus.value === 'ready'
  ? [...currentPublicPackages.value.values()].filter(pkg => purchaseQuantity(pkg) > 0) : []);
const verifiedPurchasedCount = computed(() => purchasedPackages.value.filter(pkg => pkg.limit !== 999 && pkg.quotaBatch).length);
const remainingMeta = computed(() => {
  if (purchaseUiStatus.value === 'unavailable') return '未选子账号';
  if (purchaseUiStatus.value === 'error') return '读取失败';
  if (purchaseUiStatus.value === 'saving') return '保存中';
  if (purchaseUiStatus.value === 'loading') return catalogError.value ? '目录未就绪' : '读取中';
  if (!allPackagesReady.value) return '暂无礼包';
  return verifiedPurchasedCount.value > 0 ? `扣 ${verifiedPurchasedCount.value} 款已购` : '扣除已购';
});
watch(purchaseScope, () => {
  purchaseEditor.value = null;
  if (operationUndo.value) showResult('');
});
function acceptAccounts(next) {
  accounts.value = next;
  activeAccount.syncAccounts(next);
  if (!next.some(item => item.id === activeAccount.id)) activeAccount.set(next[0]?.id || "");
}
useAccountListUpdates(acceptAccounts);
async function loadAccounts() {
  const sequence = ++accountsLoadSequence;
  const identity = cloudIdentity();
  if (!auth.isLoggedIn) return;
  accountsLoading.value = true;
  accountError.value = "";
  try {
    const next = await listAccounts();
    if (!alive || sequence !== accountsLoadSequence || identity !== cloudIdentity()) return;
    acceptAccounts(next);
  } catch (error) {
    if (alive && sequence === accountsLoadSequence && identity === cloudIdentity()) accountError.value = humanErr(error, "子账号加载失败");
  } finally {
    if (alive && sequence === accountsLoadSequence) accountsLoading.value = false;
  }
}
const cloudContext = () => `${cloudGeneration}:${auth.sessionGeneration}:${cloudIdentity()}:${accountId.value}`;
watch([accountId, () => account.value?.game], () => {
  // 账号列表未就绪或加载失败时保持当前草稿，不切到空草稿。
  if (accountId.value) selectCartDraftAccount(accountId.value);
  if (account.value) version.value = account.value.game === "代号鸢" ? "daihao" : "ru";
  cloudGeneration++;
  planLoadSequence++;
  planLoading.value = false;
  myPlans.value = [];
  showPlanList.value = false;
  showPlanSave.value = false;
  showCustomForm.value = false;
  customSeed.value = null;
  editingCustomId.value = null;
}, { immediate: true, flush: "sync" });
watch(cloudIdentity, () => {
  cloudGeneration++;
  planLoadSequence++;
  planLoading.value = false;
  myPlans.value = [];
  showPlanList.value = false;
  showPlanSave.value = false;
  showCustomForm.value = false;
  customSeed.value = null;
  editingCustomId.value = null;
  useCartDraft(cloudIdentity());
  accountsLoadSequence++;
  accounts.value = [];
  accountError.value = "";
  accountsLoading.value = false;
  loadAccounts();
  replaceCatalog(publicCatalog.value);
  showResult("账号已变化，当前草稿已清空；可从「我的方案」重新加载。");
}, { flush: "sync" });
onMounted(() => {
  layoutObserver = new ResizeObserver(scheduleWorkbenchSync);
  layoutObserver.observe(cartLayout.value);
  layoutObserver.observe(cartLayout.value.closest('main').querySelector('.cart-header'));
  window.addEventListener('scroll', scheduleWorkbenchSync, { passive: true });
  window.addEventListener('resize', scheduleWorkbenchSync, { passive: true });
  scheduleWorkbenchSync();
  timer = setInterval(() => {
    now.value = Date.now();
  }, 1000);
  loadPublicCatalog();
  loadAccounts();
  guestPlans.value = readGuestPlans(); // 恢复游客本地暂存（改动点 E5）
});
onBeforeUnmount(() => {
  layoutObserver?.disconnect();
  window.removeEventListener('scroll', scheduleWorkbenchSync);
  window.removeEventListener('resize', scheduleWorkbenchSync);
  cancelAnimationFrame(layoutFrame);
  clearTimeout(operationTimer);
  // 已选预算离页后沿用当时汇率，避免新目录默认值悄悄改变合计。
  if (daihaoCount.value) rateOwned.value = true;
  alive = false;
  planLoadSequence++;
  if (timer) clearInterval(timer);
});

// ---- 版本相关 ----
const currentCart = computed(() =>
  version.value === "daihao" ? cartDaihao.value : cartRu.value,
);
const discountSummary = computed(() => {
  const percent = Number(currentPricing.value.discount_percent);
  if (!Number.isFinite(percent) || percent <= 0 || percent > 100) return "支付比例待修正";
  return percent === 100 ? "不打折" : `支付原价 ${percent}%`;
});
const pricingBadgeText = computed(() => {
  const rate = referenceRate('USD', currentPricing.value, exchangeRate.value);
  return `${currentPricing.value.currency} · ${discountSummary.value} · ${rate === null ? '待填汇率' : '$1=¥' + rate}`;
});
const daihaoCount = computed(() => Object.values(cartDaihao.value).reduce((sum, qty) => sum + qty, 0));
const ruCount = computed(() => Object.values(cartRu.value).reduce((sum, qty) => sum + qty, 0));
function showResult(message, error = false, undo = null) {
  operationMessage.value = message;
  operationError.value = error;
  operationUndo.value = undo;
  clearTimeout(operationTimer);
  if (message && !error) operationTimer = setTimeout(() => {
    operationMessage.value = "";
    operationUndo.value = null;
  }, undo ? 8000 : 3500);
}
const currentInitialPoints = computed(() =>
  version.value === "daihao"
    ? initialPointsDaihao.value
    : initialPointsRu.value,
);
const currentCustoms = computed(() =>
  version.value === "daihao"
    ? customPackagesDaihao.value
    : customPackagesRu.value,
);

// ---- 处理后的礼包（排序逻辑忠实移植） ----
const processedPackages = computed(() => {
  const raw = currentBuiltins.value.concat(currentCustoms.value);
  return raw
    .map(pkg => pricePackage(pkg, version.value, currentPricing.value, exchangeRate.value))
    .sort((a, b) => {
      if (a.sortId !== undefined && b.sortId !== undefined) {
        if (a.sortId !== b.sortId) return a.sortId - b.sortId;
      } else if (a.sortId !== undefined) {
        return -1;
      } else if (b.sortId !== undefined) {
        return 1;
      }
      const isCustomA = currentCustoms.value.some((p) => p.id === a.id);
      const isCustomB = currentCustoms.value.some((p) => p.id === b.id);
      if (isCustomA !== isCustomB) return isCustomA ? 1 : -1;
      if (a.category === "恋念" && b.category === "恋念") return a.id - b.id;
      const priceA = a.draws > 0 && a.calculatedPriceCny != null ? a.calculatedPriceCny / a.draws : Infinity;
      const priceB = b.draws > 0 && b.calculatedPriceCny != null ? b.calculatedPriceCny / b.draws : Infinity;
      if (priceA === priceB) return a.calculatedPriceCny - b.calculatedPriceCny;
      return priceA - priceB;
    });
});

const targetRate = computed(() => referenceRate(currentPricing.value.currency, currentPricing.value, exchangeRate.value));
const discountActive = computed(() => Number(currentPricing.value.discount_percent) < 100);
const allPackages = computed(() => processedPackages.value.map(pkg => {
  const sourceRate = referenceRate(pkg.originalCurrency, currentPricing.value, exchangeRate.value);
  return {
    ...pkg,
    perDraw: pkg.draws > 0 && pkg.calculatedPrice !== null ? pkg.calculatedPrice / pkg.draws : null,
    displayOriginalPrice: sourceRate !== null && targetRate.value ? pkg.originalPrice * sourceRate / targetRate.value : null,
  };
}));
function pkgCategory(pkg) {
  return isCustomPkg(pkg.id) ? (pkg.category || "自定义") : (pkg.category || "其他");
}
function nestedLiannianName(pkg) {
  return parseLiannianMeta(pkg)?.shortLabel || pkg.name;
}
function categoryOrder(category) {
  const index = CATEGORY_ORDER.indexOf(category);
  return index === -1 ? CATEGORY_ORDER.length : index;
}
const listedPackages = computed(() => allPackages.value.filter(pkg => !currentPricing.value.custom_only || isCustomPkg(pkg.id)));
const allPackagesCount = computed(() => listedPackages.value.length);
const categoryStats = computed(() => {
  const stats = new Map();
  for (const pkg of listedPackages.value) {
    const names = new Set([pkgCategory(pkg), ...(isCustomPkg(pkg.id) ? ["自定义"] : [])]);
    for (const name of names) {
      if (!stats.has(name)) stats.set(name, { name, total: 0, selectedTypes: 0 });
      const entry = stats.get(name);
      entry.total++;
      if (currentCart.value[pkg.id] > 0) entry.selectedTypes++;
    }
  }
  return [...stats.values()].sort((a, b) => categoryOrder(a.name) - categoryOrder(b.name));
});
watch(categoryStats, values => {
  if (activeCategory.value !== "全部" && !values.some(value => value.name === activeCategory.value)) activeCategory.value = "全部";
});

const filteredFlatList = computed(() => {
  const needle = query.value.toLowerCase();
  const category = activeCategory.value;
  const list = listedPackages.value.filter(pkg => {
    const cat = pkgCategory(pkg);
    if (category === "自定义" ? !isCustomPkg(pkg.id) : category !== "全部" && cat !== category) return false;
    if (selectedOnly.value && !(currentCart.value[pkg.id] > 0)) return false;
    if (drawFilter.value === "hasDraws" && !(pkg.draws > 0)) return false;
    if (drawFilter.value === "noDraws" && pkg.draws !== 0) return false;
    return !needle || `${pkg.name} ${pkg.extra || ''} ${cat}`.toLowerCase().includes(needle);
  });
  const price = pkg => pkg.calculatedPrice ?? Infinity;
  if (sortMode.value === "price") list.sort((a, b) => price(a) - price(b));
  if (sortMode.value === "drawCost") list.sort((a, b) => {
    const cost = pkg => pkg.perDraw ?? Infinity;
    return (cost(a) - cost(b)) || (price(a) - price(b));
  });
  return list;
});

const bestPerDrawId = computed(() => {
  let best = null;
  for (const pkg of allPackages.value) {
    if (pkg.perDraw !== null && (!best || pkg.perDraw < best.perDraw)) best = pkg;
  }
  return best?.id;
});

const groupedCatalog = computed(() => {
  if (sortMode.value !== "grouped") return [];
  const groups = new Map();
  for (const pkg of filteredFlatList.value) {
    const name = pkgCategory(pkg);
    if (!groups.has(name)) groups.set(name, []);
    groups.get(name).push(pkg);
  }
  return [...groups].sort(([a], [b]) => categoryOrder(a) - categoryOrder(b)).map(([name, items]) => {
    let selectedQty = 0;
    let subtotal = 0;
    for (const pkg of items) {
      const qty = currentCart.value[pkg.id] || 0;
      if (!qty) continue;
      selectedQty += qty;
      subtotal = pkg.calculatedPrice == null || subtotal == null ? null : subtotal + pkg.calculatedPrice * qty;
    }
    return { name, items, selectedQty, subtotal,
      liannianSeries: name === "恋念" ? groupLiannianSeries(items, currentCart.value) : [] };
  });
});
const liannianCharacters = computed(() => [...new Set(
  (groupedCatalog.value.find(group => group.name === "恋念")?.liannianSeries || []).map(series => series.character),
)]);
watch(liannianCharacters, chars => {
  if (sortMode.value === "grouped" && !chars.includes(liannianCharFilter.value)) liannianCharFilter.value = "全部";
});
function visibleLiannianSeries(list) {
  return liannianCharFilter.value === "全部" ? list : list.filter(series => series.character === liannianCharFilter.value);
}
function isSeriesExpanded(series) {
  return expandedSeries[series.key] ?? Boolean(query.value || (selectedOnly.value && series.selectedQty));
}
function toggleSeries(series) {
  expandedSeries[series.key] = !isSeriesExpanded(series);
}
function areAllLiannianExpanded(list) {
  return visibleLiannianSeries(list).every(isSeriesExpanded);
}
function toggleAllLiannian(list) {
  const shouldExpand = !areAllLiannianExpanded(list);
  for (const series of visibleLiannianSeries(list)) expandedSeries[series.key] = shouldExpand;
}
function toggleGroup(name) {
  collapsedGroups[name] = !collapsedGroups[name];
}
function selectCategory(category) {
  if (category === "全部") currentPricing.value.custom_only = false;
  activeCategory.value = category;
  collapsedGroups[category] = false;
}
function resetFilters() {
  currentPricing.value.custom_only = false;
  query.value = "";
  activeCategory.value = "全部";
  liannianCharFilter.value = "全部";
  drawFilter.value = "all";
  sortMode.value = "grouped";
  selectedOnly.value = false;
  for (const key of Object.keys(collapsedGroups)) delete collapsedGroups[key];
  for (const key of Object.keys(expandedSeries)) delete expandedSeries[key];
}
function updateRateDraft(value) {
  rateOwned.value = true;
  rateDraft.value = value;
  const rate = parseReferenceRate(value);
  rateError.value = rate === null ? "请输入有限且不小于 0 的参考汇率" : "";
  if (rate !== null) { exchangeRate.value = rate; currentPricing.value.rates.USD = rate; }
}
function validCurrentRate() {
  if (!budgetError.value && (version.value !== "daihao" || !rateError.value)) return true;
  showResult(budgetError.value || "请先填写有效参考汇率，再保存或导出。", true);
  return false;
}

// ---- 购物车计算 ----
const cartItems = computed(() =>
  allPackages.value.filter((pkg) => currentCart.value[pkg.id] > 0),
);
const isDirty = computed(() => {
  const baseline = savedDrafts.get(currentPlan.value);
  if (baseline !== undefined) return baseline !== draftSignature();
  const pricing = currentPricing.value;
  return Boolean(cartItems.value.length || currentCustoms.value.length || currentInitialPoints.value ||
    pricing.currency !== 'CNY' || pricing.discount_percent !== 100 || Object.keys(pricing.rates).length ||
    (version.value === 'daihao' && rateError.value));
});
function draftSignature() {
  return JSON.stringify([buildPayload(""), version.value === 'daihao' && String(rateDraft.value)]);
}
function markPlanSaved() {
  savedDrafts.set(currentPlan.value, draftSignature());
}
const cartPoints = computed(() =>
  cartItems.value.reduce((s, p) => s + p.points * currentCart.value[p.id], 0),
);
const totalPoints = computed(
  () => cartPoints.value + currentInitialPoints.value,
);
const totalDraws = computed(() =>
  cartItems.value.reduce((s, p) => s + p.draws * currentCart.value[p.id], 0),
);
const budgetError = computed(() => pricingError(currentPricing.value, cartItems.value, version.value, exchangeRate.value, currentCart.value));
const budgetTotalStatus = computed(() => {
  if (!budgetError.value) return "";
  return budgetError.value.includes("参考汇率") ? "待填汇率" : "待修正计价";
});
const pricingMessage = computed(() => budgetError.value || (version.value === 'daihao' ? rateError.value : ''));
const totalCny = computed(() =>
  cartItems.value.some(p => p.calculatedPriceCny === null) ? null : cartItems.value.reduce(
    (s, p) => s + p.calculatedPriceCny * currentCart.value[p.id],
    0,
  ),
);
const priceForDraws = computed(() =>
  cartItems.value.some(p => p.draws > 0 && p.calculatedPriceCny === null) ? null : cartItems.value.reduce(
    (s, p) =>
      p.draws > 0 ? s + p.calculatedPriceCny * currentCart.value[p.id] : s,
    0,
  ),
);
const totalUsd = computed(() => cartItems.value.reduce(
  (sum, pkg) => sum + (pkg.originalCurrency === 'USD' ? pkg.originalPrice * currentCart.value[pkg.id] : 0), 0,
));

const totalAmount = computed(() => totalCny.value === null || !targetRate.value ? null : totalCny.value / targetRate.value);
const originalTotal = computed(() => {
  let total = 0;
  for (const pkg of cartItems.value) {
    const rate = referenceRate(pkg.originalCurrency, currentPricing.value, exchangeRate.value);
    if (rate === null || !targetRate.value) return null;
    total += pkg.originalPrice * rate * currentCart.value[pkg.id] / targetRate.value;
  }
  return total;
});

// ---- 公共目录 / 动态奖励进度 ----
const campaigns = computed(() => ledgerCampaignProgress(publicCatalog.value.campaigns, version.value, totalPoints.value, now.value));
function replaceCatalog(next) {
  for (const game of ["daihao", "ru"]) {
    const cart = game === "daihao" ? cartDaihao.value : cartRu.value;
    const selected = mergePackageSnapshots(publicCatalog.value.packages[game], builtinSnapshots.value[game]).filter(p => cart[p.id] > 0);
    builtinSnapshots.value[game] = mergePackageSnapshots(builtinSnapshots.value[game], selected);
  }
  publicCatalog.value = next;
  if (!rateOwned.value) {
    exchangeRate.value = next.exchangeRate;
    rateDraft.value = String(next.exchangeRate);
  }
}
async function loadPublicCatalog() {
  const sequence = ++catalogSequence;
  catalogLoading.value = true;
  try {
    const raw = await getLedgerCatalog();
    const next = normalizeLedgerCatalog(raw);
    if (!alive || sequence !== catalogSequence) return;
    replaceCatalog(next);
    catalogHasLive = true;
    catalogError.value = false;
    catalogMessage.value = next.packages.daihao.length || next.packages.ru.length ? "" : "管理员尚未发布可售礼包；已选礼包和私人方案仍保留。";
    try { localStorage.setItem(LEDGER_CACHE_KEY, JSON.stringify({ savedAt: new Date().toISOString(), data: raw })); } catch { /* Catalog remains usable when browser storage is full. */ }
  } catch (error) {
    if (!alive || sequence !== catalogSequence) return;
    catalogError.value = true;
    let fallback = catalogHasLive ? "沿用本页已加载的礼包资料" : "使用备用礼包资料，价格可能不是最新";
    if (!catalogHasLive) {
      try {
        const cache = JSON.parse(localStorage.getItem(LEDGER_CACHE_KEY));
        if (cache && Number.isFinite(Date.parse(cache.savedAt))) {
          replaceCatalog(normalizeLedgerCatalog(cache.data));
          fallback = `使用上次加载的礼包资料（${new Date(cache.savedAt).toLocaleString()}，价格可能不是最新）`;
        }
      } catch { /* Invalid cache falls back to the bundled migration data. */ }
    }
    catalogMessage.value = `礼包信息更新失败：${error.message || "网络异常"}；${fallback}。购物车已保留。`;
  } finally {
    if (alive && sequence === catalogSequence) catalogLoading.value = false;
  }
}

const activeCampaigns = computed(() => campaigns.value.filter(campaign => campaign.active).map(campaign => {
  const currentTier = campaign.unlocked.reduce((highest, tier) => !highest || tier.points > highest.points ? tier : highest, null);
  const nextTier = campaign.tiers.find(tier => tier.points === campaign.next);
  const maxPoints = Math.max(0, ...campaign.tiers.map(tier => tier.points));
  return { ...campaign, currentTier, nextTier, maxPoints, allUnlocked: !nextTier,
    remaining: nextTier ? nextTier.points - totalPoints.value : 0,
    percentToNext: nextTier ? Math.min(100, totalPoints.value / nextTier.points * 100) : 100 };
}));
const activeCampaign = computed(() => activeCampaigns.value[0]);
const historyCampaigns = computed(() => campaigns.value.filter(campaign => !campaign.active));

const receiptProps = computed(() => ({
  cartItems: cartItems.value, cart: currentCart.value, initialPoints: currentInitialPoints.value,
  totalDraws: totalDraws.value, priceForDraws: priceForDraws.value,
  cartPoints: cartPoints.value, totalPoints: totalPoints.value,
  totalUsd: totalUsd.value, totalCny: totalCny.value, hasUsdItems: cartItems.value.some(pkg => pkg.originalCurrency === 'USD'),
  campaigns: campaigns.value,
  version: version.value, exchangeRate: exchangeRate.value,
  currency: currentPricing.value.currency, totalAmount: totalAmount.value, originalTotal: originalTotal.value,
  displayDrawCost: priceForDraws.value === null || !targetRate.value ? null : priceForDraws.value / targetRate.value,
  discountPercent: finiteNumber(currentPricing.value.discount_percent),
  referenceRates: pricingPayload(currentPricing.value, exchangeRate.value).rates,
  pricingMessage: pricingMessage.value,
}));
const workbenchProps = computed(() => {
  const { campaigns: _campaigns, version: _version, exchangeRate: _exchangeRate, priceForDraws: _priceForDraws,
    displayDrawCost, ...summary } = receiptProps.value;
  return { ...summary, activeCampaigns: activeCampaigns.value, historyCampaigns: historyCampaigns.value,
    budgetTotalStatus: budgetTotalStatus.value,
    avgDrawCost: displayDrawCost !== null && totalDraws.value > 0 ? displayDrawCost / totalDraws.value : null };
});
const { exportReceipt: captureReceipt, exportBusy, exportSnapshot, exportPanel } = useReceiptExport(receiptProps, showResult);
function exportReceipt() { if (validCurrentRate()) return captureReceipt(); }

// ---- 操作 ----
function setVersion(v) {
  if (version.value === v || auth.isLoggedIn) return;
  planLoadSequence++;
  version.value = v;
  showCustomForm.value = false;
  openRowMenuId.value = null;
}
function isCustomPkg(id) {
  return currentCustoms.value.some((p) => p.id === id);
}

function pinCartUsdRate(packages) {
  if (currentPricing.value.rates.USD == null && packages.some(pkg => packagePrice(pkg, version.value).currency === 'USD')) {
    currentPricing.value.rates.USD = exchangeRate.value;
    rateOwned.value = true;
  }
}

function setQty(pkg, qty) {
  const cart = version.value === "daihao" ? cartDaihao : cartRu;
  if ((cart.value[pkg.id] || 0) === qty) return;
  const next = { ...cart.value };
  if (qty > 0) {
    pinCartUsdRate([pkg]);
    const snapshots = builtinSnapshots.value[version.value];
    if (!isCustomPkg(pkg.id) && !snapshots.some(p => p.id === pkg.id)) {
      snapshots.push({ ...currentBuiltins.value.find(p => p.id === pkg.id) });
    }
    next[pkg.id] = qty;
  } else {
    delete next[pkg.id];
  }
  cart.value = next;
}
function setReceiptQty(id, qty) {
  const pkg = cartItems.value.find(item => item.id === id);
  if (pkg) setQty(pkg, qty);
}
function showLimit(limit) {
  showResult(`已调至数量上限 ${limit} 件。`);
}

async function clearCart() {
  if (cartItems.value.length === 0) return;
  const identity = cloudContext();
  const selectedVersion = version.value;
  const name = selectedVersion === "daihao" ? "代号鸢" : "如鸢";
  if (!await dialog.confirm({ title: "清空购物车", message: `确定清空「${name}」购物车中的 ${selectedVersion === "daihao" ? daihaoCount.value : ruCount.value} 件礼包吗？`, type: "danger", confirmText: "清空" })) return;
  if (!alive || identity !== cloudContext()) return;
  if (selectedVersion === "daihao") cartDaihao.value = {};
  else cartRu.value = {};
  showResult(`已清空「${name}」购物车。`);
}

function setInitialPoints(v) {
  if (version.value === "daihao") initialPointsDaihao.value = v;
  else initialPointsRu.value = v;
}

function openCustom(pkg = null, editing = false) {
  customSeed.value = pkg ? { ...pkg } : null;
  editingCustomId.value = editing ? pkg.id : null;
  showCustomForm.value = true;
}

function addCustomPackage(form) {
  const price = finiteNumber(form.price);
  const points = finiteNumber(form.points) ?? 0;
  const draws = finiteNumber(form.draws) ?? 0;
  const limit = finiteNumber(form.limit) ?? 999;
  const currency = form.currency || (version.value === 'daihao' ? 'USD' : 'CNY');
  if (!form.name?.trim() || form.name.trim().length > 120 || price === null || price < 0 || price > 1e9 ||
      !ledgerCurrencies.includes(currency) || !Number.isInteger(points) || points < 0 || points > 2147483647 ||
      draws < 0 || draws > 1e9 || !Number.isInteger(limit) || limit < 1 || limit > 9999) {
    showResult('请检查名称、价格、积分、抽数及限购次数。', true);
    return;
  }
  const packages = version.value === 'daihao' ? customPackagesDaihao : customPackagesRu;
  const cart = version.value === 'daihao' ? cartDaihao : cartRu;
  if (editingCustomId.value === null && packages.value.length >= 50) {
    showResult('自定义礼包最多 50 个，请先删除不需要的礼包。', true);
    return;
  }
  if (editingCustomId.value !== null && (cart.value[editingCustomId.value] || 0) > limit) {
    showResult('限购次数不能小于当前已选数量，请先减少清单数量。', true);
    return;
  }
  let id = editingCustomId.value ?? Date.now();
  if (editingCustomId.value === null) {
    const used = new Set(processedPackages.value.map(pkg => pkg.id));
    while (used.has(id)) id++;
  }
  const newPkg = { id, name: form.name.trim(), category: form.category || '自定义', points, draws, limit,
    extra: form.extra || undefined, sortId: form.sortId === '' || form.sortId == null ? undefined : Number(form.sortId),
    priceAmount: price, priceCurrency: currency, discountEligible: form.discountEligible !== false };
  packages.value = editingCustomId.value === null ? [...packages.value, newPkg] : packages.value.map(pkg => pkg.id === id ? newPkg : pkg);
  showCustomForm.value = false;
  showResult(editingCustomId.value === null ? '已添加自定义礼包。' : '已更新自定义礼包，清单金额同步更新。');
}

function setPackageDiscount(pkg, eligible) {
  if (isCustomPkg(pkg.id)) {
    const packages = version.value === 'daihao' ? customPackagesDaihao : customPackagesRu;
    packages.value = packages.value.map(p => p.id === pkg.id ? { ...p, discountEligible: eligible } : p);
  } else {
    const source = currentBuiltins.value.find(p => p.id === pkg.id);
    const snapshots = builtinSnapshots.value[version.value].filter(p => p.id !== pkg.id);
    builtinSnapshots.value[version.value] = [...snapshots, { ...source, discountEligible: eligible }];
  }
}

function purchaseInfo(id) {
  const pkg = currentPublicPackages.value.get(id);
  const reason = purchaseReason.value || purchaseCatalogReason.value || (!pkg ? '此礼包已不在公共目录。' : '');
  return {
    pkg,
    reason,
    qty: pkg && !purchaseCatalogReason.value ? purchaseQuantity(pkg) : null,
    batch: pkg?.quotaBatch,
    limit: pkg?.limit,
  };
}

function editPurchase(row) {
  const { pkg, reason, qty } = purchaseInfo(row.id);
  if (reason) return;
  purchaseEditorError.value = '';
  purchaseEditor.value = { pkg, qty };
}

function quickPurchase(row, qty) {
  const { pkg, reason } = purchaseInfo(row.id);
  if (reason) return showResult(reason, true);
  if (pkg.limit === 1 && pkg.quotaBatch) return savePurchase(pkg, qty);
  return editPurchase(row);
}

function clearPurchase(row) {
  const { pkg, reason } = purchaseInfo(row.id);
  if (!reason) return savePurchase(pkg, 0);
}

function savePurchaseEditor(qty) {
  if (purchaseEditor.value) return savePurchase(purchaseEditor.value.pkg, qty);
}

async function savePurchase(pkg, qty, undoing = false) {
  const selected = purchaseScope.value;
  const editor = purchaseEditor.value;
  const current = purchaseInfo(pkg.id);
  const editorIsOpen = () => editor && purchaseEditor.value === editor;
  function report(message) {
    if (editorIsOpen()) purchaseEditorError.value = message;
    else showResult(message, true);
  }
  if (current.reason) return report(current.reason);
  if (pkg.quotaBatch !== current.pkg.quotaBatch || qty > current.pkg.limit) {
    return report('礼包限购已变化，请关闭窗口后重新记录。');
  }
  if (current.qty === qty) {
    if (editorIsOpen()) purchaseEditor.value = null;
    return;
  }
  purchaseEditorError.value = '';
  try {
    if (!await setPurchasedQuantity(current.pkg, qty) || !alive || purchaseScope.value !== selected) return;
    if (editorIsOpen()) purchaseEditor.value = null;
    let message = `已记录「${pkg.name}」 ${qty} 件。`;
    if (undoing) message = '已撤销本次修改。';
    else if (qty === 0) message = `已清除「${pkg.name}」的已购记录。`;
    else if (current.pkg.limit === 1 && current.pkg.quotaBatch) message = `已标记「${pkg.name}」已购满。`;
    showResult(message, false, undoing ? null : () => {
      if (purchaseScope.value === selected) return savePurchase(pkg, current.qty, true);
    });
  } catch (error) {
    if (!alive || purchaseScope.value !== selected) return;
    if (selected.userId) {
      reloadPurchases();
      if (error.status === 409) loadPublicCatalog();
    }
    report(humanErr(error, '已购记录保存失败'));
  }
}

function startFromReceipt(mode) {
  showReceipt.value = false;
  return resetPlan(mode);
}

async function resetPlan(mode = 'empty') {
  const useAllPackages = mode !== 'empty';
  const remainingOnly = mode === 'remaining';
  if (useAllPackages && !allPackagesReady.value) return;
  if (remainingOnly && remainingReason.value) return;
  const identity = cloudContext();
  const selected = purchaseScope.value;
  const game = version.value;
  const draftState = () => JSON.stringify([buildPayload(currentPlan.value.name), currentPricing.value, rateDraft.value]);
  const before = draftState();
  if (cartItems.value.length || currentCustoms.value.length || currentPlan.value.id || currentInitialPoints.value ||
      currentPricing.value.discount_percent !== 100 || currentPricing.value.currency !== 'CNY' ||
      Object.keys(currentPricing.value.rates).length || (game === 'daihao' && rateDraft.value !== String(publicCatalog.value.exchangeRate))) {
    const title = remainingOnly ? '按剩余可购新建' : useAllPackages ? '用全部礼包新建' : '新建空白方案';
    if (!await dialog.confirm({ title, message: '当前游戏的未保存编辑将清空；已保存方案和另一个游戏不受影响。请先保存需要保留的编辑。', confirmText: title })) return;
  }
  if (!alive || identity !== cloudContext() || version.value !== game || draftState() !== before) return;
  if (useAllPackages && !allPackagesReady.value) {
    showResult('公共目录尚未就绪', true);
    return;
  }
  if (remainingOnly && (purchaseScope.value !== selected || remainingReason.value)) {
    showResult(remainingReason.value || '游戏账号已变更，请重新选择方案操作。', true);
    return;
  }
  const packages = useAllPackages ? publicCatalog.value.packages[game] : [];
  const cart = Object.fromEntries(packages.map(pkg => {
    if (pkg.limit === 999) return [pkg.id, 1];
    const qty = remainingOnly && pkg.quotaBatch ? Math.max(0, pkg.limit - purchaseQuantity(pkg)) : pkg.limit;
    return [pkg.id, qty];
  }).filter(([, qty]) => qty > 0));
  const added = remainingOnly ? packages.filter(pkg => cart[pkg.id] > 0) : packages;
  planLoadSequence++;
  if (game === 'daihao') {
    customPackagesDaihao.value = []; initialPointsDaihao.value = 0;
    exchangeRate.value = publicCatalog.value.exchangeRate; rateDraft.value = String(exchangeRate.value); rateError.value = '';
  } else { customPackagesRu.value = []; initialPointsRu.value = 0; }
  resetFilters();
  pricingByVersion.value[game] = { ...defaultPricing(), custom_only: !useAllPackages };
  builtinSnapshots.value[game] = added.map(pkg => ({ ...pkg }));
  if (useAllPackages) pinCartUsdRate(added);
  if (game === 'daihao') cartDaihao.value = cart;
  else cartRu.value = cart;
  plansByVersion.value[game] = { id: null, name: '', isLocal: false };
  showCustomForm.value = false;
  showPlanSave.value = false;
  if (remainingOnly) {
    const unknown = packages.filter(pkg => pkg.limit !== 999 && !pkg.quotaBatch).length;
    showResult(`已按剩余可购加入 ${added.length} 款礼包。${unknown ? `${unknown} 款周期未核实，未扣减。` : ''}`);
    return;
  }
  showResult(useAllPackages
    ? `已加入全部 ${packages.length} 种礼包，可用行首减号删减。`
    : '已新建空白方案，可添加自定义礼包；需要公共礼包时点「全部」或在更多筛选中切换礼包来源。');
}

async function deleteCustom(id) {
  const identity = cloudContext();
  const selectedVersion = version.value;
  const pkg = currentCustoms.value.find((item) => item.id === id);
  if (!pkg) return;
  const qty = currentCart.value[id] || 0;
  const { amount, currency } = packagePrice(pkg, selectedVersion);
  if (!await dialog.confirm({
    title: "删除自定义礼包？",
    target: { label: pkg.name, meta: `${amount} ${currency} · ${pkg.draws} 抽 · ${pkg.points} 分` },
    message: qty ? `购物车中的 ${qty} 件也会移除。` : "礼包将从本游戏的自定义列表中移除。",
    type: "danger",
    confirmText: "删除礼包",
  })) return;
  if (!alive || identity !== cloudContext()) return;
  if (selectedVersion === "daihao") {
    customPackagesDaihao.value = customPackagesDaihao.value.filter(
      (p) => p.id !== id,
    );
    const next = { ...cartDaihao.value };
    delete next[id];
    cartDaihao.value = next;
  } else {
    customPackagesRu.value = customPackagesRu.value.filter((p) => p.id !== id);
    const next = { ...cartRu.value };
    delete next[id];
    cartRu.value = next;
  }
  showResult(`已删除自定义礼包「${pkg.name}」。`);
}

// ================= 方案管理（广陵账房云存储，对照 T3 前端接入指南 改动点 E） =================

// 统一归一化错误信息：message 缺省 / 网络失败 → 友好文案（§3.2）
function humanErr(err, fallback) {
  if (fallback === undefined) fallback = "操作失败，请稍后重试";
  if (!err) return fallback;
  const msg = err.message;
  if (!msg) return fallback; // message 缺省（后端列表/详情 message=null）
  if (/Failed to fetch|NetworkError|fetch/i.test(msg))
    return "暂时无法连接 YuanHub，请检查网络后重试；仍失败时请反馈。";
  return msg;
}

// ---- E1：打包当前「源状态」→ payload（派生量不参与） ----
function snapshotOf(src, isDaihao) {
  return {
    name: src.name,
    category: src.category || "自定义",
    points: src.points,
    draws: src.draws,
    limit: src.limit,
    sort_id: src.sortId,
    extra: src.extra || undefined,
    price_amount: src.priceAmount, price_currency: src.priceCurrency, discount_eligible: src.discountEligible !== false,
    ...(isDaihao ? { price_usd: src.priceUsd } : { price_cny: src.priceCny }),
  };
}

function buildPayload(name) {
  const isDaihao = version.value === "daihao";
  const cart = isDaihao ? cartDaihao.value : cartRu.value;
  const customs = isDaihao
    ? customPackagesDaihao.value
    : customPackagesRu.value;
  const builtin = currentBuiltins.value;
  const builtinIndex = new Map(
    builtin.map(function (p) {
      return [p.id, p];
    }),
  );
  const cartItems = Object.entries(cart)
    .filter(function (e) {
      return e[1] > 0;
    })
    .map(function (e) {
      const contentId = Number(e[0]);
      const quantity = e[1];
      const custom = customs.some(function (p) {
        return p.id === contentId;
      });
      const src = custom
        ? customs.find(function (p) {
            return p.id === contentId;
          })
        : builtinIndex.get(contentId);
      if (!src) return null; // 目录缺失且无快照 → 跳过（理论不出现）
      return {
        content_id: contentId,
        quantity,
        package_snapshot: snapshotOf(src, isDaihao),
      };
    })
    .filter(Boolean);

  const customPackages = customs.map(function (p) {
    return {
      id: p.id,
      name: p.name,
      category: p.category || "自定义",
      points: p.points,
      draws: p.draws,
      limit: p.limit,
      sort_id: p.sortId,
      extra: p.extra || undefined,
      price_amount: p.priceAmount, price_currency: p.priceCurrency, discount_eligible: p.discountEligible !== false,
      ...(isDaihao ? { price_usd: p.priceUsd } : { price_cny: p.priceCny }),
    };
  });

  return {
    pricing: pricingPayload(currentPricing.value, exchangeRate.value),
    name, // 必填 ≤50（对话框里校验非空）
    version: version.value,
    exchange_rate: isDaihao ? exchangeRate.value : null, // 汇率仅 daihao 生效
    initial_points: isDaihao
      ? initialPointsDaihao.value
      : initialPointsRu.value,
    cart_items: cartItems,
    custom_packages: customPackages,
  };
}

// buildPayload/payloadFromDto 输出 snake_case（与后端 DTO 同形）；ledger.js 门面按指南 §2 约定
// 接收 camelCase 入参。调用前做一次顶层 key 转换，避免把 exchangeRate 等解构成 undefined 导致数据丢失。
function toLedgerArgs(body) {
  return {
    name: body.name,
    pricing: body.pricing,
    version: body.version,
    exchangeRate: body.exchange_rate,
    initialPoints: body.initial_points,
    cartItems: body.cart_items,
    customPackages: body.custom_packages,
  };
}

// ---- E2：保存（命名 / 另存为 / 覆盖） ----
async function onConfirmSave(payload) {
  if (planSaving.value || !validCurrentRate()) return;
  const expectedUserId = String(auth.userInfo?.id || "");
  const name = payload.name || "";
  if (!name || !name.trim()) {
    await dialog.alert("请填写方案名（最长 50 字）");
    return;
  }
  if (name.trim().length > 50) {
    await dialog.alert("方案名最长 50 字");
    return;
  }
  const savingVersion = version.value;
  const savingPlan = plansByVersion.value[savingVersion];
  const body = buildPayload(name.trim());
  const overwrite = payload.overwrite;

  // 游客：本地暂存兜底（§5.3），不调接口
  if (!auth.isLoggedIn) {
    try {
      upsertGuestPlan(body, overwrite);
      savingPlan.name = body.name;
      markPlanSaved();
      showPlanSave.value = false;
      showResult(`方案「${body.name}」已暂存在本机浏览器。`);
    } catch (_err) {
      showResult("本机浏览器保存失败，请检查存储空间后重试。", true);
    }
    return;
  }

  planSaving.value = true;
  const identity = cloudContext();
  const savedPlanId = savingPlan.id;
  const sourceState = JSON.stringify(body);
  try {
    // 本地和云端 id 都是 string；用 isLocal 区分，上传本机方案走 POST。
    const args = { ...toLedgerArgs(body), expectedUserId, ...(account.value ? { accountId: accountId.value } : {}) };
    const saved =
      savingPlan.id && overwrite && !savingPlan.isLocal
        ? await updatePlan(savingPlan.id, args) // 覆盖：PUT {id}
        : await createPlan(args); // 新方案 / 另存为 / 本地上传：POST
    if (!alive || cloudContext() !== identity) return;
    // The request succeeded remotely, but a later load/edit must not be replaced
    // by the old response. Unchanged views receive canonical custom IDs.
    if (version.value !== savingVersion || savingPlan.id !== savedPlanId || JSON.stringify(buildPayload(body.name)) !== sourceState) {
      showResult(`方案「${body.name}」已保存到云端；当前编辑内容已保留，请从我的方案加载已保存版本。`);
      return;
    }
    Object.assign(savingPlan, { id: saved.id, isLocal: false, name: saved.name });
    applyPlan(saved);
    markPlanSaved();
    showPlanSave.value = false;
    showResult(`方案「${saved.name}」已保存到云端。`);
  } catch (err) {
    if (alive && cloudContext() === identity) showResult(humanErr(err, "保存失败"), true);
  } finally {
    planSaving.value = false;
  }
}

// ---- E3：加载详情 → 复原页面（核心 applyPlan，只写「源状态」，派生量由 computed 重算） ----
function applyPlan(plan) {
  const isDaihao = plan.version === "daihao";

  // ① 版本（方案绑定单一 version）
  version.value = plan.version;
  showCustomForm.value = false;
  pricingByVersion.value[plan.version] = { ...defaultPricing(), ...plan.pricing, rates: { ...(plan.pricing?.rates || {}) } };

  // ② 汇率：仅在 daihao 生效；缺省回退 6.7
  if (isDaihao)
    updateRateDraft(plan.pricing?.rates?.USD ?? plan.exchange_rate ?? bundledLedgerCatalog.exchangeRate);

  // ③ 自定义礼包：id 以响应为准（服务端已重生成 + 回写引用）
  const customs = (plan.custom_packages || []).map(function (p) {
    const o = {
      id: p.id,
      name: p.name,
      category: p.category || "自定义",
      points: p.points,
      draws: p.draws,
      limit: p.limit,
      sortId: p.sort_id,
      extra: p.extra,
      priceAmount: p.price_amount, priceCurrency: p.price_currency, discountEligible: p.discount_eligible !== false,
    };
    if (isDaihao) o.priceUsd = p.price_usd;
    else o.priceCny = p.price_cny;
    return o;
  });
  if (isDaihao) customPackagesDaihao.value = customs;
  else customPackagesRu.value = customs;

  // ④ 内置目录索引（把 content_id 对到快照，并探测缺失项）
  const builtin = publicCatalog.value.packages[plan.version];
  const builtinIndex = new Map(
    builtin.map(function (p) {
      return [p.id, p];
    }),
  );
  const customIndex = new Map(
    customs.map(function (p) {
      return [p.id, p];
    }),
  );

  // ⑤ Saved built-in snapshots remain authoritative even while catalog IDs exist.
  const cart = {};
  const snapshots = [];
  (plan.cart_items || []).forEach(function (item) {
    const cid = item.content_id;
    const snap = item.package_snapshot || {};
    cart[cid] = item.quantity;
    // 内置礼包按快照恢复，兼容下架 ID 与同 ID 已调价的目录。
    if (!customIndex.has(cid)) {
      const builtin = builtinIndex.get(cid);
      snapshots.push({
        id: cid,
        name: snap.name ?? builtin?.name ?? "存档礼包",
        category: snap.category || builtin?.category || "存档",
        points: snap.points ?? builtin?.points ?? 0,
        draws: snap.draws ?? builtin?.draws ?? 0,
        limit: snap.limit ?? builtin?.limit ?? 999,
        extra: snap.extra ?? builtin?.extra,
        sortId: snap.sort_id ?? builtin?.sortId,
        priceUsd: snap.price_usd ?? builtin?.priceUsd,
        priceCny: snap.price_cny ?? builtin?.priceCny,
        priceAmount: snap.price_amount, priceCurrency: snap.price_currency, discountEligible: snap.discount_eligible !== false,
        _fromSnapshot: true,
      });
    }
  });
  builtinSnapshots.value[plan.version] = snapshots;

  // ⑥ 初始积分（按版本）
  if (isDaihao) initialPointsDaihao.value = plan.initial_points || 0;
  else initialPointsRu.value = plan.initial_points || 0;

  // ⑦ 购物车写回对应版本
  if (isDaihao) cartDaihao.value = cart;
  else cartRu.value = cart;

  // ⑧ 派生量全部由前端 computed 自动重算（cartItems/points/draws/cny/usd/奖档次），无需设置
}

// ---- E3b：响应 DTO → 请求体（供重命名等整体回写） ----
function payloadFromDto(dto) {
  const isDaihao = dto.version === "daihao";
  return {
    name: dto.name,
    pricing: dto.pricing,
    version: dto.version,
    exchange_rate: isDaihao ? dto.exchange_rate : null,
    initial_points: dto.initial_points,
    cart_items: (dto.cart_items || []).map(function (it) {
      // 响应快照带 custom 标记（PackageSnapshotDto 独有），回写请求体时剥离，避免未知字段
      const snap = Object.assign({}, it.package_snapshot || {});
      delete snap.custom;
      return {
        content_id: it.content_id,
        quantity: it.quantity,
        package_snapshot: snap,
      };
    }),
    custom_packages: dto.custom_packages || [],
  };
}

// ---- E4：列表加载 / 加载详情 / 重命名 / 删除 ----
async function openPlanList() {
  showPlanList.value = true;
  if (!auth.isLoggedIn) return; // 游客：列表只显示本地暂存
  if (planLoading.value) return;
  planLoading.value = true;
  const identity = cloudContext();
  try {
    const plans = account.value ? await listPlans({ accountId: accountId.value, version: version.value }) : await listPlans();
    if (alive && cloudContext() === identity) myPlans.value = plans;
  } catch (err) {
    if (alive && cloudContext() === identity) showResult(humanErr(err, "加载方案列表失败"), true);
  } finally {
    if (alive && cloudContext() === identity) planLoading.value = false;
  }
}

async function loadPlan(plan) {
  const identity = cloudContext();
  const sequence = ++planLoadSequence;
  const requestedVersion = version.value;
  try {
    const full = await getPlan(plan.id); // 列表是轻量，需再取详情
    if (!alive || identity !== cloudContext() || sequence !== planLoadSequence || version.value !== requestedVersion) return;
    applyPlan(full);
    Object.assign(plansByVersion.value[full.version], { id: full.id, isLocal: false, name: full.name });
    markPlanSaved();
    showPlanList.value = false;
  } catch (err) {
    if (alive && identity === cloudContext() && sequence === planLoadSequence) showResult(humanErr(err, "加载方案失败"), true);
  }
}

// 加载本地暂存方案（本地记录即 payload 形状，直接喂给 applyPlan 同一套复原逻辑）
function loadGuestPlan(rec) {
  planLoadSequence++;
  applyPlan({
    id: rec._localId,
    name: rec.name,
    pricing: rec.pricing,
    version: rec.version,
    exchange_rate: rec.exchange_rate,
    initial_points: rec.initial_points,
    cart_items: rec.cart_items || [],
    custom_packages: rec.custom_packages || [],
    created_at: rec.created_at,
    updated_at: rec.updated_at,
  });
  Object.assign(plansByVersion.value[rec.version], { id: rec._localId, isLocal: true, name: rec.name });
  markPlanSaved();
  showPlanList.value = false;
}

// 重命名：本质 = 读取当前云端方案 → 改名 → PUT 整体替换
async function renamePlan(plan, newName) {
  if (!newName || !newName.trim()) return;
  const expectedUserId = String(auth.userInfo?.id || "");
  const identity = cloudContext();
  planListWrites.value++;
  try {
    const full = await getPlan(plan.id);
    if (!alive || identity !== cloudContext()) return;
    const payload = payloadFromDto(full); // DTO → 请求体
    payload.name = newName.trim();
    await updatePlan(full.id, { ...toLedgerArgs(payload), expectedUserId }); // 整体替换
    if (!alive || identity !== cloudContext()) return;
    const plans = account.value ? await listPlans({ accountId: accountId.value, version: version.value }) : await listPlans();
    if (!alive || identity !== cloudContext()) return;
    myPlans.value = plans;
    const state = plansByVersion.value[full.version];
    if (!state.isLocal && state.id === full.id) state.name = newName.trim();
  } catch (err) {
    if (alive && identity === cloudContext()) showResult(humanErr(err, "重命名失败"), true);
  } finally {
    planListWrites.value--;
  }
}

async function removePlan(plan) {
  const identity = cloudContext();
  if (!await dialog.confirm({
    title: "删除方案？",
    target: { label: plan.name, meta: plan.version === "daihao" ? "代号鸢 · 云端方案" : "如鸢 · 云端方案" },
    message: "删除后无法恢复。",
    type: "danger",
    confirmText: "删除方案",
  }) || !alive || identity !== cloudContext()) return;
  planListWrites.value++;
  try {
    await deletePlan(plan.id);
    if (!alive || identity !== cloudContext()) return;
    myPlans.value = myPlans.value.filter(function (p) {
      return p.id !== plan.id;
    });
    const state = plansByVersion.value[plan.version];
    if (!state.isLocal && state.id === plan.id) Object.assign(state, { id: null, name: "", isLocal: false });
  } catch (err) {
    if (alive && identity === cloudContext()) showResult(humanErr(err, "删除失败"), true);
  } finally {
    planListWrites.value--;
  }
}

function goLogin() {
  location.href = "/login";
}

// ---- E5：游客本地暂存兜底（localStorage key yh_ledger_plans，与云端彻底隔离） ----
const GUEST_KEY = "yh_ledger_plans";
function readGuestPlans() {
  try {
    return JSON.parse(localStorage.getItem(GUEST_KEY)) || [];
  } catch (_e) {
    return [];
  }
}
function writeGuestPlans(list) {
  localStorage.setItem(GUEST_KEY, JSON.stringify(list));
  guestPlans.value = list;
}

function upsertGuestPlan(payload, overwrite) {
  const list = readGuestPlans();
  const state = plansByVersion.value[payload.version];
  if (overwrite && state.id && state.isLocal) {
    // 覆盖：按 _localId 匹配（仅本地方案）
    const localId = String(state.id);
    const idx = list.findIndex(function (p) {
      return String(p._localId) === localId;
    });
    if (idx >= 0) {
      list[idx] = Object.assign({}, list[idx], payload, {
        updated_at: new Date().toISOString(),
      });
      writeGuestPlans(list);
      return;
    }
  }
  const rec = Object.assign({}, payload, {
    _localId: Date.now() + "-" + Math.random().toString(36).slice(2, 7),
    created_at: new Date().toISOString(),
    updated_at: new Date().toISOString(),
  });
  list.unshift(rec);
  writeGuestPlans(list);
  Object.assign(state, { id: rec._localId, isLocal: true });
}

function renameGuestPlan(rec, name) {
  const plans = readGuestPlans();
  const saved = plans.find(plan => plan._localId === rec._localId);
  if (!saved) return;
  try {
    saved.name = name;
    saved.updated_at = new Date().toISOString();
    writeGuestPlans(plans);
    const state = plansByVersion.value[rec.version];
    if (state.isLocal && state.id === rec._localId) state.name = name;
    showResult(`本机方案已重命名为「${name}」。`);
  } catch {
    showResult("本机方案重命名失败，请检查浏览器存储后重试。", true);
  }
}

async function removeGuestPlan(rec) {
  if (!await dialog.confirm({
    title: "删除本机方案？",
    target: { label: rec.name, meta: rec.version === "daihao" ? "代号鸢 · 本机方案" : "如鸢 · 本机方案" },
    message: "删除后无法恢复。",
    type: "danger",
    confirmText: "删除本机方案",
  }) || !alive) return;
  writeGuestPlans(
    readGuestPlans().filter(function (p) {
      return String(p._localId) !== String(rec._localId);
    }),
  );
  const state = plansByVersion.value[rec.version];
  if (state.isLocal && String(state.id) === String(rec._localId)) Object.assign(state, { id: null, name: "", isLocal: false });
}

// ---- G：打开保存对话框（游客时对话框内提示登录 + 本地暂存兜底） ----
function openPlanSave(asNew = false) {
  if (!validCurrentRate()) return;
  saveAsNew.value = asNew;
  showPlanSave.value = true;
}
</script>
<style scoped>
.purchase-menu-hint { padding: 0 9px 5px; color: var(--ink-60); font-size: 12px; }
.purchase-toast-wrap {
  position: fixed;
  bottom: 24px;
  left: 50%;
  transform: translateX(-50%);
  z-index: var(--z-toast);
  width: max-content;
  max-width: calc(100vw - 24px);
  pointer-events: none;
}
.purchase-toast {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 8px 6px 14px;
  border-radius: 10px;
  background: var(--tea);
  color: var(--on-strong);
  font-size: 12.5px;
  font-weight: 600;
  box-shadow: 0 8px 22px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.22);
}
.purchase-toast-msg { line-height: 1.35; overflow-wrap: anywhere; }
.purchase-undo {
  pointer-events: auto;
  flex: none;
  min-height: 28px;
  padding: 0 10px;
  border: 0;
  border-radius: 7px;
  background: var(--cream);
  color: var(--theme-accent-text, var(--accent-strong));
  font-family: var(--font-b);
  font-size: 12px;
  font-weight: 700;
  white-space: nowrap;
  cursor: pointer;
}
@media (hover: hover) {
  .purchase-undo:hover:not(:disabled) { background: var(--yellow); color: var(--ink); }
}
@media (max-width: 1199px) {
  .purchase-toast-wrap { bottom: calc(74px + env(safe-area-inset-bottom)); }
}
</style>
<style src="../../styles/cart-workspace.css"></style>
<style src="../../styles/cart-workspaceDesktop.css"></style>
<style src="../../styles/cart-workspaceMobile.css"></style>
<style scoped src="./cartPageWorkspace.css"></style>
