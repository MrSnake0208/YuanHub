<template>
  <article
    ref="article"
    class="agent-ledger-card agent-ledger-card--editable"
    :class="[
      {
        'is-batch-selected': selected,
        'is-scan-new': identity.scanEffect === 'new',
        'is-scan-updated': identity.scanEffect === 'updated',
        'is-draft': dirty,
        'is-stat-focused': Boolean(focusedKind),
        'is-submit-success': identity.submitState === 'success',
        'is-popover-open': Boolean(popover),
        'has-portrait': hasPortrait,
        'is-favorite': identity.favorite,
        'is-status-open': statusOpen,
        'is-three-char-name': nameLength === 3,
        'is-long-name': nameLength > 3,
      },
      'rarity-r' + (e.rarity || 3),
      'status-' + identity.status,
      ledgerCardVersionClass,
    ]"
    :aria-busy="identity.submitState === 'submitting' || identity.annotationBusy"
    role="listitem"
  >
    <picture
      v-if="hasPortrait"
      class="ledger-portrait"
      aria-hidden="true"
    >
      <img
        :key="portrait"
        v-batch-image.eager="portrait"
        v-fade-in="true"
        alt=""
        width="480"
        height="350"
        decoding="async"
        @error="emit('portrait-error', e.id)"
      />
    </picture>
    <header class="ledger-card-head" :class="{ 'has-notice': identity.notice }">
      <label
        v-if="batchSelectMode"
        class="ledger-batch-select"
        :aria-label="
          (selected ? '取消选择' : '选择') +
          (e.name || e.id)
        "
      >
        <input
          type="checkbox"
          :checked="selected"
          :disabled="identity.annotationBusy"
          @change="emit('select', e.id, $event)"
        />
      </label>
      <div class="ledger-name-tab">
        <OperatorAvatar fade-in :avatar="identity.catalog?.avatar || ''" :name="e.name || e.id" :rarity="Number(e.rarity) || 3">
          <button
            class="ledger-favorite"
            :class="{ on: identity.favorite }"
            type="button"
            :aria-label="
              identity.favorite
                ? '取消特别关注' + e.name
                : '特别关注' + e.name
            "
            :aria-pressed="identity.favorite"
            :disabled="identity.favoriteDisabled"
            @click="emit('favorite', e)"
          >
            <Star
              :size="14"
              :fill="
                identity.favorite ? 'currentColor' : 'none'
              "
              aria-hidden="true"
            />
          </button>
        </OperatorAvatar>
        <h3
          :class="{
            'is-three-char-name': nameLength === 3,
            'is-long-name': nameLength > 3,
            'is-single-column-name': e.name === '史子眇·赴烛',
          }"
          :title="e.name || e.id"
        ><template v-if="ledgerCardIsV3 && e.name === '陈登·黍王'">陈登·<span class="ledger-name-continuation ledger-name-continuation--natural">黍王</span></template><template v-else-if="ledgerCardIsV3 && e.name === '史子眇·赴烛'">史子眇·<span class="ledger-name-continuation">赴烛</span></template><template v-else>{{ e.name || e.id }}</template></h3>
      </div>
      <div class="ledger-identity">
        <div class="ledger-name-row">
          <h3 :title="e.name || e.id">{{ e.name || e.id }}</h3>
          <span
            v-if="ledgerCardIsV2"
            class="ledger-prof-tab"
            :class="{
              'ledger-prof-tab--fuzhu': e.id === 'char_085_shizimiaosp',
              'ledger-prof-tab--sp': Boolean(e.spOf),
            }"
          >
            <img
              v-if="identity.professionIcon"
              :src="identity.professionIcon"
              :alt="(e.prof || '未知') + '属性'"
              :title="(e.prof || '未知') + '属性'"
            />
            <span v-if="identity.subProfession">{{ identity.subProfession }}</span>
          </span>
          <div v-if="ledgerCardIsV2" class="ledger-name-combat">
            <span v-for="kind in ['attack', 'hp']" :key="kind">
              <Swords v-if="kind === 'attack'" :size="12" aria-hidden="true" />
              <Heart v-else :size="12" aria-hidden="true" />
              <span class="sr-only">{{ kind === 'attack' ? '攻击' : '生命' }}</span>
              <b :title="combat[kind].estimated ? combat[kind].source : undefined">{{ combat[kind].estimated ? '≈' : '' }}{{ combat[kind].value === '' ? '—' : combat[kind].value }}</b>
            </span>
          </div>
          <span class="ledger-mobile-prof"
            ><img
              v-if="identity.professionIcon"
              :src="identity.professionIcon"
              alt=""
              aria-hidden="true"
            />{{ e.prof || "未知" }} ·
            {{ identity.subProfession || "未标注职业" }}</span
          >
          <details
            class="ledger-status-menu"
            @toggle="statusOpen = $event.currentTarget.open"
            :class="'status-' + identity.status"
          >
            <summary
              class="ledger-status-button"
              :aria-label="
                e.name +
                '养成状态：' +
                statusText
              "
            >
              <span>{{ identity.annotationBusy ? "保存中…" : statusText }}</span>
              <ChevronDown v-if="ledgerCardIsV2" class="ledger-status-chevron" :size="14" aria-hidden="true" />
            </summary>
            <div
              class="ledger-status-options"
              role="listbox"
              :aria-label="e.name + '养成状态选项'"
            >
              <button
                v-for="option in OPERATOR_STATUS_OPTIONS"
                :key="option.value"
                type="button"
                role="option"
                :aria-selected="identity.status === option.value"
                :disabled="identity.annotationBusy"
                @click="emit('set-status', e, option.value, $event)"
              >{{ option.label }}</button>
            </div>
          </details>
        </div>
        <span class="ledger-prof" :class="{ 'has-notice': identity.notice }"
          ><span class="ledger-prof-copy"
            ><img
              v-if="identity.professionIcon"
              :src="identity.professionIcon"
              alt=""
              aria-hidden="true"
            />{{ e.prof || "未知" }} ·
            {{ identity.subProfession || "未标注职业" }}</span
          ><small
            v-if="identity.notice"
            class="ledger-notice"
            role="status"
            >{{ identity.notice }}
            <OperatorUpgradeUndo v-if="identity.lastUpgrade" :account-id="accountId" :transaction-id="identity.lastUpgrade.transactionId" :name="e.name" @undone="emit('upgrade-undone', $event)" /></small
          ></span
        >
      </div>
    </header>

    <OperatorOrganizationCard v-if="auth.isLoggedIn" :operator-id="e.id" :name="e.name || e.id"
      :pinned="identity.pinned" :tags="identity.tags" :disabled="!identity.organizationReady"
      @pin="emit('pin', e.id)" @tag="(tagId, add) => emit('tag', [e.id], tagId, add)" />

    <!-- 暂时隐藏漆园蝶完成状态
    <div v-if="oddityCompletions[e.id]" class="ledger-oddity-completion">
      <span class="oddity-completion-badge" :class="'is-' + oddityCompletions[e.id].status">
        <Sparkles aria-hidden="true" />{{ oddityCompletions[e.id].label }}
      </span>
      <small v-if="oddityCompletions[e.id].reason" class="oddity-completion-reason">{{ oddityCompletions[e.id].reason }}</small>
    </div>
    -->

    <ShareCardStats
      :class="{ 'has-growth-popover': popover === 'level' || popover === 'elite' || popover === 'star-edit' || (!e.spOf && popover === 'star') }"
      :enabled="ledgerCardIsV3 && compactStats"
      :name="e.name || e.id"
      editable
      initial-growth
      @change="emit('close-popover')"
    >
      <template #combat>
    <section
      class="ledger-combat"
      aria-label="战斗面板与奇闻属性"
    >
      <div
        v-for="kind in ['attack', 'hp']"
        :key="kind"
        class="ledger-combat-stat"
        :class="{
          'is-manual':
            !ledgerCardIsV2 &&
            !combat[kind].auto,
          'is-stale':
            !ledgerCardIsV2 &&
            observedStale,
          'is-saving': identity.combatSaving,
        }"
      >
        <div class="ledger-combat-head">
          <span
            :aria-label="
              ledgerCardIsV2
                ? kind === 'attack'
                  ? '攻击'
                  : '生命'
                : undefined
            "
            ><Swords
              v-if="kind === 'attack'"
              :size="12"
              aria-hidden="true"
            /><Heart v-else :size="12" aria-hidden="true" /><template
              v-if="!ledgerCardIsV2"
              >{{ kind === "attack" ? "攻击" : "生命" }}</template
            ></span
          >
          <button
            v-if="!ledgerCardIsV2"
            class="ledger-combat-mode"
            type="button"
            :class="{
              'is-auto': combat[kind].auto,
              'is-manual': !combat[kind].auto,
              'is-disabled': !combat[kind].available,
            }"
            :aria-label="combat[kind].modeLabel"
            :title="combat[kind].modeLabel"
            :disabled="
              !combat[kind].available ||
              identity.submitState === 'submitting'
            "
            @click="toggleCombatMode(kind)"
          >
            <Calculator
              v-if="
                combat[kind].auto &&
                combat[kind].available
              "
              :size="12"
              stroke-width="2.2"
              aria-hidden="true"
            />
            <ScanLine
              v-else
              :size="12"
              stroke-width="2.2"
              aria-hidden="true"
            />
          </button>
        </div>
        <span class="ledger-combat-number">
          <input
            class="ledger-combat-value"
            type="text"
            inputmode="numeric"
            :value="combat[kind].fieldValue"
            :placeholder="ledgerCardIsV2 ? '—' : combat[kind].label"
            :aria-label="e.name + (kind === 'attack' ? '攻击力' : '生命力')"
            :disabled="identity.submitState === 'submitting'"
            @focus="focusedKind = kind"
            @blur="focusedKind = ''"
            @input="setCardCombatValue(e, kind, $event)"
          />
          <Calculator
            v-if="ledgerCardIsV3 && combat[kind].auto && combat[kind].value !== ''"
            class="ledger-combat-calculated"
            :size="10"
            role="img"
            :aria-label="combat[kind].estimated ? '自动计算 · 按未突破估算' : '自动计算'"
          />
        </span>
        <small
          v-if="!ledgerCardIsV2"
          class="ledger-combat-source"
          >{{
          identity.submitState === "submitting"
            ? "保存中…"
            : combat[kind].source
        }}</small
        >
        <label class="ledger-oddity"
          :class="{ 'is-full': combat[kind].max > 0 && combat[kind].oddity >= combat[kind].max }"
          ><Sparkles class="ledger-oddity-icon" aria-hidden="true" /><input
            type="number"
            inputmode="numeric"
            step="1"
            min="0"
            :max="
              combat[kind].max === ''
                ? undefined
                : combat[kind].max
            "
            :value="combat[kind].oddity"
            :placeholder="combat[kind].max"
            :aria-label="
              e.name +
              (kind === 'attack'
                ? '奇闻属性攻击力'
                : '奇闻属性生命值')
            "
            :disabled="!catalogReady || identity.submitState === 'submitting'"
            @focus="focusedKind = 'oddity-' + kind"
            @blur="focusedKind = ''"
            @input="setCardOddityValue(e, kind, $event)"
          /><span
            >{{ ledgerCardIsV3 && compactStats ? "最大 " : "/ " }}{{ combat[kind].max || "—" }}</span
          ></label
        >
      </div>
    </section>

      </template>
      <template #growth>
    <section class="ledger-growth" aria-label="核心养成">
      <div class="ledger-growth-row" :class="{ 'has-sync-growth': growth.level < 100 }">
        <span class="ledger-grow-label">等级</span>
        <label class="ledger-inline-field" title="等级"
          ><span class="sr-only">等级</span
          ><input
            class="ledger-editable ledger-inline-input"
            type="number"
            inputmode="numeric"
            min="0"
            max="100"
            :value="growth.level"
            :disabled="identity.submitState === 'submitting'"
            aria-label="等级"
            @input="setGrowthInput(e, 'level', $event)"
            @change="clampCardEliteForLevel(e)"
        /></label>
        <div class="ledger-step-actions" :class="{ 'has-sync-growth': growth.level < 100 }">
          <button
            v-if="growth.level < 100"
            type="button"
            class="ledger-popover-trigger ledger-sync-growth"
            :class="levelAction.className"
            :disabled="!catalogReady || identity.submitState === 'submitting' || isGrowthExecuteBusy(e, 'level')"
            :aria-label="e.name + '等级：' + growthSyncTitle('level', levelAction.label)"
            :title="growthSyncTitle('level', levelAction.label)"
            @click="openGrowthAction(e, 'level')"
          ><span>{{ levelAction.label }}</span></button
          ><button
            v-else
            type="button"
            class="is-complete"
            disabled
            :aria-label="ledgerCardIsV2 ? '等级已满级' : undefined"
            :title="ledgerCardIsV2 ? '等级已满级' : undefined"
          >
            <template v-if="ledgerCardIsV2"
              ><Check :size="14" aria-hidden="true" /><span
                class="sr-only"
                >已满级</span
              ></template
            ><template v-else>已满级</template>
          </button>
        </div>
        <div
          v-if="popover === 'level'"
          class="ledger-popover ledger-upgrade-popover"
          aria-live="polite"
          @keydown.esc.stop="closeGrowthAction(e, 'level')"
        >
          <p class="ledger-upgrade-heading" tabindex="-1">
            <label>
              升至
              <input
                v-bind="growthTargetInput(e, 'level')"
                class="ledger-upgrade-target"
                type="number"
                inputmode="numeric"
                step="1"
                aria-label="游戏里的实际等级"
                :disabled="isGrowthExecuteBusy(e, 'level')"
                @input="changeGrowthTarget(e, 'level', $event)"
                @change="changeGrowthTarget(e, 'level', $event)"
                @keydown.enter.prevent="$event.target.blur()"
              />级
            </label>
            <button type="button" class="ledger-upgrade-cancel" :disabled="isGrowthExecuteBusy(e, 'level')" @click="closeGrowthAction(e, 'level')">取消</button>
          </p>
          <label
            v-if="showLevelBreakthroughOption(e)"
            class="ledger-breakthrough-toggle" :class="{ 'is-checked': breakthroughChecked, 'is-disabled': breakthroughDisabled }"
            ><input
              type="checkbox"
              :checked="breakthroughChecked"
              :disabled="breakthroughDisabled"
              @change="setCardLevelBreakthrough(e, $event)"
            /><span
              >已突破？<small>不计突破材料</small></span
            ></label
          >
          <div
            v-if="isGrowthPreviewBusy(e, 'level')"
            class="ledger-popover-state"
          >
            正在核对库存与养成版本…
          </div>
          <div
            v-else-if="preview?.error"
            class="ledger-popover-state is-error"
          >
            {{ preview?.error
            }}<button
              type="button"
              @click="refreshGrowthAction(e, 'level')"
            >
              重试
            </button>
          </div>
          <template v-else-if="preview?.data"
            ><div class="ledger-material-list">
              <span
                v-for="item in previewRequirements"
                :key="
                  (item.entity_type || item.entityType) +
                  ':' +
                  item.id
                "
                :class="{
                  'is-lack':
                    growthRequirementValue(
                      item,
                      'balance_after',
                    ) < 0,
                }"
                >{{ growthRequirementName(item, e) }} ×{{
                  growthRequirementValue(item, "required")
                }}<small>{{
                  growthRequirementBalanceLabel(item)
                }}</small></span
              ><em
                v-if="
                  !previewRequirements
                    .length
                "
                >无需扣除库存道具</em
              >
            </div>
            <em
              v-for="reason in previewBlockingReasons"
              :key="reason.code + ':' + reason.message"
              class="ledger-popover-blocked"
              >{{ growthReasonMessage(reason) }}</em
            >
            <div
              v-if="preview?.data?.available"
              class="ledger-popover-actions"
            >
              <button
                type="button"
                :disabled="isGrowthExecuteBusy(e, 'level') || growthTargetEdit !== null"
                @click="executeGrowthAction(e, 'level')"
              >
                {{
                  isGrowthExecuteBusy(e, "level")
                    ? "正在提升…"
                    : "确认提升并扣除库存"
                }}
              </button>
            </div>
            <em
              v-else-if="
                !previewBlockingReasons
                  .length &&
                !previewHasGap
              "
              class="ledger-popover-blocked"
              >当前状态无法提升</em
            ></template
          >
        </div>
      </div>
      <div class="ledger-growth-row" :class="{ 'has-sync-growth': growth.elite < maxElite }">
        <span class="ledger-grow-label">修为</span>
        <label class="ledger-inline-field" title="修为"
          ><span class="sr-only">修为</span
          ><input
            class="ledger-editable ledger-inline-input"
            type="number"
            inputmode="numeric"
            min="0"
            :max="
              maxElite
            "
            :value="growth.elite"
            :disabled="identity.submitState === 'submitting'"
            aria-label="修为"
            @input="setGrowthInput(e, 'elite', $event)"
        /></label>
        <button
          class="ledger-smart-action ledger-popover-trigger"
          :class="[
            eliteAction.className,
            { 'ledger-sync-growth': growth.elite < maxElite },
          ]"
          type="button"
          :disabled="
            !catalogReady || identity.submitState === 'submitting' || isGrowthExecuteBusy(e, 'elite') ||
            growth.elite >= maxElite
          "
          :aria-label="growth.elite >= maxElite
            ? '修为已满级' : e.name + '修为：' + growthSyncTitle('elite', eliteAction.label)"
          :title="growth.elite >= maxElite
            ? '修为已满级' : growthSyncTitle('elite', eliteAction.label)"
          @click="openGrowthAction(e, 'elite')"
        >
          <template v-if="growth.elite >= maxElite">
            <template v-if="ledgerCardIsV2"><Check :size="14" aria-hidden="true" /><span class="sr-only">已满级</span></template>
            <template v-else>已满级</template>
          </template>
          <span v-else>{{ eliteAction.label }}</span>
        </button>
        <div
          v-if="popover === 'elite'"
          class="ledger-popover ledger-upgrade-popover"
          aria-live="polite"
          @keydown.esc.stop="closeGrowthAction(e, 'elite')"
        >
          <p class="ledger-upgrade-heading" tabindex="-1">
            <label>
              升至
              <input
                v-bind="growthTargetInput(e, 'elite')"
                class="ledger-upgrade-target"
                type="number"
                inputmode="numeric"
                step="1"
                aria-label="游戏里的实际修为"
                :disabled="isGrowthExecuteBusy(e, 'elite')"
                @input="changeGrowthTarget(e, 'elite', $event)"
                @change="changeGrowthTarget(e, 'elite', $event)"
                @keydown.enter.prevent="$event.target.blur()"
              />
            </label>
            <button type="button" class="ledger-upgrade-cancel" :disabled="isGrowthExecuteBusy(e, 'elite')" @click="closeGrowthAction(e, 'elite')">取消</button>
          </p>
          <div
            v-if="isGrowthPreviewBusy(e, 'elite')"
            class="ledger-popover-state"
          >
            正在核对库存与养成版本…
          </div>
          <div
            v-else-if="preview?.error"
            class="ledger-popover-state is-error"
          >
            {{ preview?.error
            }}<button
              type="button"
              @click="refreshGrowthAction(e, 'elite')"
            >
              重试
            </button>
          </div>
          <template v-else-if="preview?.data"
            ><div class="ledger-material-list">
              <span
                v-for="item in previewRequirements"
                :key="
                  (item.entity_type || item.entityType) +
                  ':' +
                  item.id
                "
                :class="{
                  'is-lack':
                    growthRequirementValue(
                      item,
                      'balance_after',
                    ) < 0,
                }"
                >{{ growthRequirementName(item, e) }} ×{{
                  growthRequirementValue(item, "required")
                }}<small>{{
                  growthRequirementBalanceLabel(item)
                }}</small></span
              ><em
                v-if="
                  !previewRequirements
                    .length
                "
                >无需扣除库存道具</em
              >
            </div>
            <em
              v-for="reason in previewBlockingReasons"
              :key="reason.code + ':' + reason.message"
              class="ledger-popover-blocked"
              >{{ growthReasonMessage(reason) }}</em
            >
            <div
              v-if="preview?.data?.available"
              class="ledger-popover-actions"
            >
              <button
                type="button"
                :disabled="isGrowthExecuteBusy(e, 'elite') || growthTargetEdit !== null"
                @click="executeGrowthAction(e, 'elite')"
              >
                {{
                  isGrowthExecuteBusy(e, "elite")
                    ? "正在提升…"
                    : "确认提升并扣除库存"
                }}
              </button>
            </div>
            <em
              v-else-if="
                !previewBlockingReasons
                  .length &&
                !previewHasGap
              "
              class="ledger-popover-blocked"
              >当前状态无法提升</em
            ></template
          >
        </div>
      </div>
      <div class="ledger-growth-row">
        <span class="ledger-grow-label ledger-milestone-label">化极 <button type="button" class="ledger-history-link" :aria-label="(e.name || e.id) + '的化极历程'" @click="emit('open-milestone', e)">历程</button></span>
        <button
          class="ledger-editable ledger-huaji-value ledger-popover-trigger"
          :class="{ 'is-terminal': savedHuajiAction.kind !== 'upgrade' || growth.star >= maxHuaji, 'has-next-action': showNextHuaji || draftHuajiAction.kind === 'awakening' }"
          type="button"
          :aria-label="'化极：' + huajiLabel"
          title="化极"
          :disabled="!catalogReady"
          :aria-expanded="popover === 'star-edit'"
          @click="openCardPopover(e, 'star-edit')"
        >
          <span v-if="draftHuaji.awakened === true">觉醒</span>
          <template
            v-else-if="starCardHasIcon(growth.star)"
            ><span>{{
              starCardNumber(growth.star, e.spOf)
            }}</span
            ><Star
              :size="12"
              fill="currentColor"
              aria-hidden="true"
            /><span v-if="!e.spOf && growth.star < 25"
              >
              {{ starCardNode(growth.star) }}
              <span class="ledger-node-label">&nbsp;节点</span></span
            ></template
          ><template v-else>{{
            starCardFallback(growth.star)
          }}</template>
        </button>
        <button
          v-if="showNextHuaji"
          class="ledger-next-action ledger-popover-trigger"
          :class="starAction.className"
          type="button"
          :disabled="
            !catalogReady || identity.submitState === 'submitting'
          "
          :aria-label="'化极：' + savedHuajiAction.label"
          :title="savedHuajiAction.label"
          @click="openGrowthAction(e, 'star', 1)"
        >
          <template v-if="ledgerCardIsV2"
            ><span
              v-if="!starAction.ready"
              class="ledger-lack-label"
              aria-hidden="true"
              >{{ starAction.shortage ? '缺' + starAction.shortage : starAction.label }}</span
            /><span v-else class="ledger-upgrade-label" aria-hidden="true"
              >提升</span
            /><span class="sr-only">{{
              starAction.label
            }}</span></template
          ><template v-else
            ><ChevronUp
              v-if="
                starAction.ready
              "
              :size="13"
              aria-hidden="true"
            />{{
              starAction.label
            }}</template
          >
        </button>
        <button
          v-else-if="draftHuajiAction.kind === 'awakening'"
          class="ledger-next-action ledger-heart-stock ledger-popover-trigger"
          type="button"
          :disabled="!catalogReady"
          :class="canUpgradeAwakening ? starAction.className : ''"
          :aria-label="(canUpgradeAwakening ? '快捷觉醒：' : '心纸库存/觉醒参考需求：') + heartLabel + '，查看材料'"
          :title="(canUpgradeAwakening ? '查看觉醒材料并确认扣除库存' : '查看心纸库存与觉醒参考需求') + '：' + heartLabel"
          :aria-expanded="popover === (canUpgradeAwakening ? 'star' : 'star-edit')"
          @click="canUpgradeAwakening ? openGrowthAction(e, 'star', 1) : openCardPopover(e, 'star-edit')"
        >
          <span
            v-if="ledgerCardIsV2"
            :class="heartGap === '觉醒' ? 'ledger-upgrade-label' : 'ledger-lack-label'"
            aria-hidden="true"
          >{{ heartGap }}</span>
          <span v-else class="ledger-action-ratio">{{ heartLabel }}</span>
        </button>
        <div
          v-if="popover === 'star-edit'"
          class="ledger-popover ledger-star-popover"
        >
          <p>
            <CircleAlert
              :size="13"
              aria-hidden="true"
            />校正星级、节点与觉醒
          </p>
          <small v-if="supportsAwakening && draftHuaji.stage === 25" class="star-awakening-hint">
            觉醒需 100 心纸、1 个装金玻璃。此处仅校正游戏内状态，不扣库存；快捷觉醒在材料确认后扣料。
          </small>
          <div class="ledger-star-controls">
            <select
              :value="starGroup"
              aria-label="快捷设置星级与觉醒"
              @change="setStarDraftGroup(e, $event)"
            >
              <option v-if="savedHuaji.owned && savedHuaji.stage == null" value="-1" disabled>化极待确认（历史 {{ e.starLevel }}）</option>
              <option value="0">未拥有</option>
              <option
                v-for="group in [1, 2, 3, 4, 5].filter(value => e.spOf || value < 5 || Number(e.rarity) !== 3)"
                :key="group"
                :value="group"
              >
                {{ group }} 星
              </option>
              <option v-if="supportsAwakening" value="awakening">觉醒</option>
  </select
            ><select
              v-if="
                !e.spOf &&
                starGroup > 0 &&
                6 * (starGroup - 1) + 1 < maxHuaji
              "
              :value="starNode"
              @change="setStarDraftNode(e, $event)"
            >
              <option
                v-for="node in 6"
                :key="node - 1"
                :value="node - 1"
              >
                节点 {{ node - 1 }}
              </option>
            </select>
          </div>
          <div class="ledger-popover-actions">
            <button type="button" @click="emit('close-popover')">
              完成校正
            </button>
          </div>
        </div>
        <div
          v-if="!e.spOf && popover === 'star'"
          class="ledger-popover ledger-upgrade-popover"
          aria-live="polite"
        >
          <p>
            <CircleAlert :size="13" aria-hidden="true" />{{
              growthTargetLabel(e, "star")
            }}
          </p>
          <div
            v-if="isGrowthPreviewBusy(e, 'star')"
            class="ledger-popover-state"
          >
            正在核对库存与养成版本…
          </div>
          <div
            v-else-if="preview?.error"
            class="ledger-popover-state is-error"
          >
            {{ preview?.error
            }}<button
              type="button"
              @click="openGrowthAction(e, 'star', 1)"
            >
              重试
            </button>
          </div>
          <template v-else-if="preview?.data"
            ><div class="ledger-material-list">
              <span
                v-for="item in previewRequirements"
                :key="
                  (item.entity_type || item.entityType) +
                  ':' +
                  item.id
                "
                :class="{
                  'is-lack':
                    growthRequirementValue(
                      item,
                      'balance_after',
                    ) < 0,
                }"
                >{{ growthRequirementName(item, e) }} ×{{
                  growthRequirementValue(item, "required")
                }}<small>{{
                  growthRequirementBalanceLabel(item)
                }}</small></span
              ><em
                v-if="
                  !previewRequirements
                    .length
                "
                >无需扣除库存道具</em
              >
            </div>
            <em
              v-for="reason in previewBlockingReasons"
              :key="reason.code + ':' + reason.message"
              class="ledger-popover-blocked"
              >{{ growthReasonMessage(reason) }}</em
            >
            <div
              v-if="preview?.data?.available"
              class="ledger-popover-actions"
            >
              <button
                type="button"
                :disabled="isGrowthExecuteBusy(e, 'star')"
                @click="executeGrowthAction(e, 'star')"
              >
                {{
                  isGrowthExecuteBusy(e, "star")
                    ? "正在提升…"
                    : quickAwakening ? "确认觉醒并扣除库存" : "确认提升并扣除库存"
                }}
              </button>
            </div>
            <em
              v-else-if="
                !previewBlockingReasons.length &&
                !previewHasGap
              "
              class="ledger-popover-blocked"
              >当前状态无法提升</em
            ></template
          >
        </div>
      </div>
    </section>

      </template>
    </ShareCardStats>

    <div class="ledger-loadouts">
    <div
      class="ledger-destiny fate-trait-style-a"
    >
      <div
        v-for="index in 2"
        :key="index"
        class="ledger-destiny-row ledger-popover-trigger"
        role="button"
        :tabindex="catalogReady ? 0 : -1"
        :aria-disabled="!catalogReady"
        :aria-label="'编辑命盘' + (index === 1 ? '一' : '二')"
        :title="'命盘' + (index === 1 ? '一' : '二')"
        :aria-expanded="
          popover === 'disc-' + (index - 1)
        "
        @click="openCardPopover(e, 'disc-' + (index - 1))"
        @keydown.enter.self.prevent="
          openCardPopover(e, 'disc-' + (index - 1))
        "
        @keydown.space.self.prevent="
          openCardPopover(e, 'disc-' + (index - 1))
        "
      >
        <span>命盘{{ index === 1 ? "一" : "二" }}</span>
        <svg v-if="ledgerCardIsV2" class="ledger-destiny-marker" width="6" height="16" viewBox="0 0 6 16" aria-hidden="true">
          <circle v-for="dot in index" :key="dot" cx="3" :cy="index === 1 ? 8 : dot === 1 ? 5 : 11" r="2" fill="currentColor" />
        </svg>
        <div class="ledger-destiny-values" :class="{ 'has-third-term': ledgerCardIsV2 && loadouts[index - 1].length >= 2 }">
          <template v-if="loadouts[index - 1].length">
            <em
              v-for="disc in loadouts[index - 1]"
              :key="disc"
              class="disc-term"
              :class="[
                discInfo(disc).rarity,
                {
                  'has-description': discInfo(disc).description,
                },
              ]"
              :aria-label="ledgerCardIsV2 ? disc : undefined"
              tabindex="0"
              @mouseenter.stop="
                showDiscTooltip(
                  $event,
                  discInfo(disc).description,
                )
              "
              @mouseleave="hideDiscTooltip"
              @focus="
                showDiscTooltip(
                  $event,
                  discInfo(disc).description,
                )
              "
              @blur="hideDiscTooltip"
              >{{
                ledgerCardIsV2
                  ? discInfo(disc).label
                  : disc
              }}</em>
          </template>
          <em
            v-if="ledgerCardIsV2 ? loadouts[index - 1].length < 3 : !loadouts[index - 1].length"
            class="empty"
            >+ 命盘</em
          >
        </div>
        <div
          v-if="popover === 'disc-' + (index - 1)"
          class="ledger-popover ledger-disc-popover"
          @click.stop
          @keydown.esc.stop="emit('close-popover')"
        >
          <div class="ledger-loadout-editor-head">
            <p>
              <CircleAlert :size="13" aria-hidden="true" />编辑命盘{{ index === 1 ? "一" : "二" }}
              <span class="ledger-loadout-legacy-detail">（最多 3 个）</span>
            </p>
            <span class="ledger-loadout-editor-count" aria-live="polite">
              已选 {{ loadouts[index - 1].length }} / 3
            </span>
            <button
              class="ledger-loadout-editor-close"
              type="button"
              aria-label="关闭命盘编辑"
              @click.stop="emit('close-popover')"
            ><X :size="18" aria-hidden="true" /></button>
          </div>
          <div class="ledger-disc-options">
            <div v-for="disc in discOptions" :key="discKey(disc)" class="disc-option-item">
              <label class="ledger-disc-option" :class="[discColorClass(disc), { 'is-checked': isDiscChecked(index - 1, disc) }]" @click.stop>
                <input
                  type="checkbox"
                  :aria-label="discKey(disc)"
                  :checked="isDiscChecked(index - 1, disc)"
                  @change.stop="toggleCardDisc(e, index - 1, disc, $event)"
                />
                <span
                  class="disc-term-label"
                  tabindex="0"
                  @mouseenter.stop="showDiscTooltip($event, discDescription(disc))"
                  @mouseleave="hideDiscTooltip"
                  @focus="showDiscTooltip($event, discDescription(disc))"
                  @blur="hideDiscTooltip"
                >{{ discInfo(discKey(disc)).label }}</span>
              </label>
              <button
                v-if="discDescription(disc)"
                type="button"
                class="disc-description-trigger"
                :aria-label="`${discKey(disc)}说明`"
                :aria-describedby="discTooltip.visible && discTooltip.text === discDescription(disc) ? 'disc-floating-tooltip' : undefined"
                @click="showDiscTooltip($event, discDescription(disc))"
                @blur="hideDiscTooltip"
              ><CircleAlert :size="16" aria-hidden="true" /></button>
            </div>
          </div>
          <div class="ledger-popover-actions ledger-loadout-editor-actions">
            <span class="ledger-loadout-editor-hint">修改后在卡片保存</span>
            <button
              class="ledger-loadout-editor-done"
              type="button"
              @click.stop="emit('close-popover')"
            >完成</button>
          </div>
        </div>
      </div>
    </div>

    <button v-if="discSummary" class="ledger-disc-target-summary" type="button" aria-haspopup="dialog" :disabled="!catalogReady"
      :aria-label="e.name + '：' + discSummary + '，查看命盘目标'" @click.stop="emit('open-disc-target', e.id)">
      <span v-for="(item, index) in discTargetItems" :key="index"
        class="ledger-disc-target-state" :class="'is-' + item.status">
        <Check v-if="item.status === 'perfect'" :size="11" aria-hidden="true" />
        <RotateCcw v-else :size="11" aria-hidden="true" />
        <span>{{ item.label }}</span>
      </span>
      <ChevronRight class="ledger-disc-target-arrow" :size="11" aria-hidden="true" />
    </button>

    <div class="ledger-stones" aria-label="已装备星石">
      <span class="ledger-stone-row-label" aria-hidden="true">主星</span>
      <span class="ledger-stone-row-label" aria-hidden="true">辅星</span>
      <button
        v-for="(stone, index) in stones"
        :key="index"
        type="button"
        class="stone-slot ledger-popover-trigger"
        :class="{ 'is-empty': !stone }"
        :aria-label="
          stoneSlots[index].label + '，' + (stone
            ? stone.name + '，等级 ' + (stone.level || 0)
            : starStateSnapshot ? '未装备' : '星石尚未同步')
        "
        @click="emit('open-stars', e, stoneSlots[index].type.replace('assist', 'support'))"
      >
        <template v-if="stone"
          ><strong>{{ stone.name || "星石" }}</strong
          ><small>{{ stone.level || 0 }}</small></template
        ><span v-else>{{ starStateSnapshot ? '+' : '—' }}</span>
      </button>
    </div>

    </div>
    <div class="ledger-card-footer">
      <textarea
        :value="operatorRemark(e)"
        rows="2"
        maxlength="1000"
        :aria-label="e.name + '备忘'"
        placeholder="添加备忘…"
        :disabled="
          identity.submitState === 'submitting' ||
          identity.annotationBusy
        "
        @input="setOperatorRemarkDraft(e, $event.target.value)"
      ></textarea>
      <div class="ledger-card-actions" :class="{ 'is-editing': dirty }">
        <template v-if="dirty">
          <button
            class="ledger-card-cancel"
            type="button"
            :disabled="identity.submitState === 'submitting'"
            @click="emit('cancel', e)"
          >
            取消
          </button>
          <button
            class="ledger-card-cancel ledger-popover-trigger"
            type="button"
            aria-label="扣库存保存"
            :disabled="identity.submitState === 'submitting'"
            :aria-disabled="Boolean(upgradeBlock)"
            :title="upgradeBlock ? '扣库存保存：' + upgradeBlock : '保存并扣除库存'"
            :aria-describedby="upgradeBlock ? 'ledger-upgrade-reason-' + e.id : undefined"
            @click="previewOrExplainUpgrade"
            @blur="hideUpgradeReason"
            @keydown.esc="hideUpgradeReason"
          >
            <span>扣库存<span class="ledger-stock-save-suffix">保存</span></span>
          </button>
          <button
            class="ledger-card-save"
            type="button"
            aria-label="保存"
            :title="saveDescription"
            :aria-describedby="'ledger-save-description-' + e.id"
            :disabled="
              !catalogReady || identity.submitState === 'submitting' ||
              identity.annotationBusy
            "
            @click="emit('save', e)"
          >
            <Save :size="13" aria-hidden="true" /><span class="ledger-save-label">保存</span>
          </button>
          <span :id="'ledger-save-description-' + e.id" class="sr-only">{{ saveDescription }}</span>
          <span v-if="upgradeBlock" :id="'ledger-upgrade-reason-' + e.id"
            :class="visibleUpgradeReason === upgradeBlock ? 'ledger-upgrade-reason' : 'sr-only'">{{ upgradeBlock }}</span>
        </template>
        <button
          v-else
          class="ledger-full-edit"
          type="button"
          :disabled="!catalogReady || identity.editorOpening"
          :aria-busy="identity.editorOpening"
          @click.stop="emit('open-editor', e.id)"
        >
          <component :is="identity.editorOpening ? Hourglass : Pencil" :size="14" aria-hidden="true" />
          <span class="ledger-full-edit-label">{{ identity.editorOpening ? "正在读取" : "完整编辑" }}</span>
        </button>
      </div>
    </div>
    <div
      v-if="identity.submitState"
      class="ledger-submit-overlay"
      :class="identity.submitState"
    >
      <div class="ledger-submit-message">
        <div class="ledger-submit-icon">
          <span
            v-if="identity.submitState === 'submitting'"
            class="ledger-submit-spinner"
          ></span
          ><span v-else-if="identity.submitState === 'success'"
            ><Check :size="16" aria-hidden="true" /></span
          ><span v-else><CircleAlert :size="16" aria-hidden="true" /></span>
        </div>
        <strong>{{
          identity.submitState === "submitting"
            ? "正在提交"
            : identity.submitState === "success"
              ? "已保存"
              : "保存失败"
        }}</strong>
        <p>
          {{
            identity.submitState === "submitting"
              ? "正在保存本次修改…"
              : identity.submitState === "success"
                ? "本次修改已更新"
                : identity.notice || "本次修改尚未更新"
          }}
        </p>
        <div
          v-if="identity.submitState === 'error'"
          class="ledger-submit-actions"
        >
          <button type="button" @click="emit('clear-submit', e)">
            继续编辑</button
          ><button
            type="button"
            class="ledger-card-save"
            :disabled="!catalogReady"
            @click="emit('save', e)"
          >
            重试
          </button>
        </div>
      </div>
    </div>
  </article>
</template>

<script setup>
import '../../styles/operator-ledger-card.visibility.css';
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { Calculator, Check, ChevronDown, ChevronRight, ChevronUp, CircleAlert, Heart, Hourglass, Pencil, RotateCcw, Save, ScanLine, Sparkles, Star, Swords, X } from "@lucide/vue";
import OperatorAvatar from "./OperatorAvatar.vue";
import OperatorOrganizationCard from "./OperatorOrganizationCard.vue";
import OperatorUpgradeUndo from "./OperatorUpgradeUndo.vue";
import ShareCardStats from "./ShareCardStats.vue";
import { auth } from "../../store/auth.js";
import { operatorImageFade as vFadeIn } from "../../utils/operatorImageFade.js";
import { batchImageDirective as vBatchImage } from "../../utils/batchImage.js";
import { resolveOperatorPortrait } from "../../utils/operatorPortrait.js";
import { OPERATOR_STATUS_OPTIONS, operatorAnnotationStatusLabel } from "../../utils/operatorAnnotations.js";
import { operatorHuaji, operatorHuajiAction, operatorHuajiDisplayLabel, operatorHuajiMax, operatorAwakeningSupported, operatorAwakeningUpgradeSupported } from "../../utils/operatorHuaji.js";
import { getMaxEliteForLevel, operatorLevelBreakthroughStage } from "../../utils/operatorGrowthRules.js";
import { starCardFallback, starCardHasIcon, starCardNode, starCardNumber } from "../../utils/operatorStarDisplay.js";
import { discTargetSummary, discTargetSummaryItems } from "../../utils/operatorDiscLoadouts.js";

const props = defineProps({
  entry: { type: Object, required: true },
  cardContext: { type: Object, required: true },
});
const emit = defineEmits([
  "register-element", "select", "favorite", "set-status", "pin", "tag", "upgrade-undone",
  "portrait-error", "close-popover", "open-milestone", "open-disc-target", "open-stars", "open-editor",
  "cancel", "preview-upgrade", "save", "clear-submit",
]);
const {
  ledgerCardVersionClass, ledgerCardIsV2, ledgerCardIsV3, compactStats, catalogReady, accountId,
  readCardIdentity, batchSelectMode, isCardSelected, cardHasDraft, cardDraftUpgradeBlock,
  ensureCardDraft, cardCombatPanel, isCombatFieldEdited,
  canUseAutomaticPanel, combatObservedStatus, cardOddityMax, setCardCombatValue, setCardCombatMode, setCardOddityValue,
  cardPopoverKey, openCardPopover, cardHuaji, setGrowthInput, clampCardEliteForLevel,
  growthActionState, growthSyncTitle, cardAwakeningHeartLabel, cardAwakeningHeartGapLabel,
  starDraftGroup, starDraftNode, setStarDraftGroup, setStarDraftNode,
  openGrowthAction, closeGrowthAction, refreshGrowthAction, executeGrowthAction, isGrowthExecuteBusy,
  growthTargetEdit, growthTargetInput, growthTargetLabel, changeGrowthTarget,
  cardLevelBreakthrough, showLevelBreakthroughOption, setCardLevelBreakthrough, isGrowthPreviewBusy,
  growthPreviewFor, growthPreviewDisplayRequirements,
  growthPreviewBlockingReasons, growthRequirementValue, growthRequirementName, growthRequirementBalanceLabel, growthReasonMessage,
  sortDiscsForPicker, discKey, discDescription, discColorClass, discTooltip, showDiscTooltip, hideDiscTooltip, toggleCardDisc,
  stoneSlots, starStateSnapshot, starLoadoutSlotEntry, operatorRemark, setOperatorRemarkDraft,
} = props.cardContext;
const e = computed(() => props.entry);
const article = ref(null);
onMounted(() => emit("register-element", e.value.id, article.value));
onBeforeUnmount(() => emit("register-element", e.value.id, null));

const identity = computed(() => readCardIdentity(e.value));
const portrait = computed(() => resolveOperatorPortrait(e.value.id, identity.value.catalog));
const hasPortrait = computed(() => Boolean(ledgerCardIsV3 && portrait.value && !identity.value.portraitFailed));
const statusOpen = ref(false);
const nameLength = computed(() => Array.from(e.value.name || e.value.id).length);
const selected = computed(() => isCardSelected(e.value.id));
const statusText = computed(() => operatorAnnotationStatusLabel(identity.value.status));
const dirty = computed(() => cardHasDraft(e.value));
const upgradeBlock = computed(() => cardDraftUpgradeBlock(e.value));
const saveDescription = "仅修改养成记录，不扣除库存";
const visibleUpgradeReason = ref("");
let upgradeReasonTimer;
function hideUpgradeReason() {
  clearTimeout(upgradeReasonTimer);
  visibleUpgradeReason.value = "";
}
function previewOrExplainUpgrade() {
  hideUpgradeReason();
  if (upgradeBlock.value) {
    visibleUpgradeReason.value = upgradeBlock.value;
    upgradeReasonTimer = setTimeout(hideUpgradeReason, 3500);
    return;
  }
  emit("preview-upgrade", e.value);
}
onBeforeUnmount(() => clearTimeout(upgradeReasonTimer));
const growth = computed(() => ensureCardDraft(e.value));
const popover = computed(() => {
  const prefix = e.value.id + ":";
  return cardPopoverKey.value.startsWith(prefix) ? cardPopoverKey.value.slice(prefix.length) : "";
});

const focusedKind = ref("");
const panel = computed(() => cardCombatPanel(e.value));
const observedStale = computed(() => combatObservedStatus(e.value) === "stale");
function combatField(kind) {
  const { draft, result, hint } = panel.value;
  const attack = kind === "attack";
  const name = attack ? "攻击力" : "生命力";
  const auto = result.value[kind + "Source"] === "calculated";
  const edited = isCombatFieldEdited(e.value.id, kind);
  const estimated = auto && result.value.assumedFields.length > 0 && !edited;
  const available = attack ? result.value.automaticAttackAvailable : result.value.automaticHpAvailable;
  const manual = draft[kind] ?? "";
  const value = edited ? manual : result.value[kind] ?? "";
  const field = ledgerCardIsV2 ? value : auto ? "" : manual;
  const stale = observedStale.value ? " · 录入值待核对" : "";
  const source = !canUseAutomaticPanel.value ? "手填／采集面板"
    : estimated ? "按未突破估算" + stale
    : auto ? "当前使用自动计算，可切回录入值" + stale
    : available ? (result.value.assumedFields.length ? "可切换为估算值" : "可切换为自动计算值") + stale
      : (hint.value || "自动面板暂无结果") + stale;
  const modeLabel = !canUseAutomaticPanel.value ? name + "使用手填／采集值"
    : !available ? name + "使用手动校正（暂无自动计算）" : (auto ? "切换为手动校正" : "切换为自动计算") + name;
  return {
    auto, estimated, available, value, source, modeLabel,
    fieldValue: field === "" || focusedKind.value === kind ? field : field.toLocaleString("zh-CN"),
    label: attack ? result.value.attackLabel : result.value.hpLabel,
    oddity: attack ? draft.oddityAttack : draft.oddityHp,
    max: cardOddityMax(e.value, kind),
  };
}
const combat = computed(() => ({ attack: combatField("attack"), hp: combatField("hp") }));
function toggleCombatMode(kind) {
  const { auto, available } = combat.value[kind];
  if (auto || available) setCardCombatMode(e.value, kind, auto ? "manual" : "auto");
}

const savedHuaji = computed(() => operatorHuaji(e.value));
const savedHuajiAction = computed(() => operatorHuajiAction(e.value));
const draftHuaji = computed(() => cardHuaji(e.value, growth.value));
const draftEntry = computed(() => ({ ...e.value, huaji: draftHuaji.value }));
const draftHuajiAction = computed(() => operatorHuajiAction(draftEntry.value));
const huajiLabel = computed(() => operatorHuajiDisplayLabel(draftEntry.value));
const supportsAwakening = computed(() => operatorAwakeningSupported(e.value));
const canUpgradeAwakening = computed(() => operatorAwakeningUpgradeSupported(e.value));
const quickAwakening = computed(() => canUpgradeAwakening.value && savedHuajiAction.value.kind === "awakening");
const breakthroughChecked = computed(() => cardLevelBreakthrough(e.value));
const breakthroughDisabled = computed(() => operatorLevelBreakthroughStage(growth.value) != null ||
  isGrowthPreviewBusy(e.value, "level") || isGrowthExecuteBusy(e.value, "level"));
const maxElite = computed(() => getMaxEliteForLevel(growth.value.level));
const maxHuaji = computed(() => operatorHuajiMax(e.value));
const showNextHuaji = computed(() => !e.value.spOf && savedHuajiAction.value.kind === 'upgrade' && growth.value.star < maxHuaji.value);
const starGroup = computed(() => starDraftGroup(e.value));
const starNode = computed(() => starDraftNode(e.value));
const heartLabel = computed(() => cardAwakeningHeartLabel(e.value));
const heartGap = computed(() => cardAwakeningHeartGapLabel(e.value));
const levelAction = computed(() => growthActionState(e.value, "level"));
const eliteAction = computed(() => growthActionState(e.value, "elite"));
const starAction = computed(() => growthActionState(e.value, "star", 1, "下一节点"));
const previewRequirements = computed(() => growthPreviewDisplayRequirements(e.value, popover.value));
const previewBlockingReasons = computed(() => growthPreviewBlockingReasons(e.value, popover.value));
const preview = computed(() => growthPreviewFor(e.value, popover.value));
const previewHasGap = computed(() => previewRequirements.value.some(item => growthRequirementValue(item, "balance_after") < 0));

function isDiscChecked(index, disc) {
  return growth.value.discLoadouts[index]?.discNames.includes(discKey(disc));
}
const discOptions = computed(() => sortDiscsForPicker(identity.value.catalog?.discs));
const DISC_RARITY_CLASS = Object.freeze({
  金: "rarity-gold",
  紫: "rarity-purple",
  蓝: "rarity-blue",
  gold: "rarity-gold",
  purple: "rarity-purple",
  blue: "rarity-blue",
});
const discInfoByName = computed(() => {
  const byName = new Map();
  for (const disc of discOptions.value) {
    const name = discKey(disc);
    if (!byName.has(name)) byName.set(name, {
      label: (typeof disc?.abbreviation === "string" && disc.abbreviation.trim()) || name,
      rarity: DISC_RARITY_CLASS[disc?.color] || "", description: discDescription(disc),
    });
  }
  return byName;
});
function discInfo(name) {
  return discInfoByName.value.get(name) || { label: name, rarity: "", description: "" };
}
const loadouts = computed(() => [0, 1].map(index => growth.value.discLoadouts[index]?.discNames.slice(0, 3) || []));
const discSummary = computed(() => discTargetSummary(growth.value.discLoadouts || e.value.discLoadouts));
const discTargetItems = computed(() => discTargetSummaryItems(growth.value.discLoadouts || e.value.discLoadouts));
const stones = computed(() => stoneSlots.value.map(slot => starLoadoutSlotEntry(e.value.id, slot.type.replace("assist", "support"))));
</script>

<style scoped src="./operatorLedgerCardFields.css"></style>
<style scoped>
@keyframes operator-ledger-card-ring {
  0% {
    opacity: 0;
    transform: scale(0.985);
  }
  32% {
    opacity: 0.9;
  }
  100% {
    opacity: 0;
    transform: scale(1.018);
  }
}
@keyframes operator-ledger-card-sweep {
  0% {
    opacity: 0;
    transform: scaleX(0);
  }
  12% {
    opacity: 1;
  }
  78% {
    opacity: 1;
    transform: scaleX(1);
  }
  100% {
    opacity: 0;
    transform: scaleX(1);
  }
}
@media (prefers-reduced-motion: reduce) {
  .agent-ledger-card.is-scan-new::before,
  .agent-ledger-card.is-scan-new::after,
  .agent-ledger-card.is-scan-updated::before,
  .agent-ledger-card.is-scan-updated::after {
    animation: none;
  }
}
.agent-ledger-card {
  color: var(--ink);
  border: 1px solid var(--line);
  border-top: 2px solid var(--ledger-rarity-accent);
  border-radius: 12px;
  background: linear-gradient(180deg, var(--surface), var(--cream));
  box-shadow:
    0 8px 24px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.18),
    inset 0 1px 0 rgba(var(--theme-shadow-rgb, 255, 255, 255), 0.8);
  transition:
    transform 0.35s var(--ease),
    box-shadow 0.35s var(--ease);
}
.agent-ledger-card:hover {
  box-shadow:
    0 18px 30px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.25),
    inset 0 1px 0 rgba(var(--theme-shadow-rgb, 255, 255, 255), 0.8);
}
.agent-ledger-card.is-scan-new::before,
.agent-ledger-card.is-scan-updated::before {
  border: 1.5px solid color-mix(in srgb, var(--ledger-scan-accent) 72%, var(--surface));
  border-radius: inherit;
  content: "";
  opacity: 0;
  pointer-events: none;
  animation: operator-ledger-card-ring 0.84s cubic-bezier(0.22, 1, 0.36, 1) both;
}
.agent-ledger-card.is-scan-new::after,
.agent-ledger-card.is-scan-updated::after {
  border-radius: 999px;
  background: linear-gradient(
    90deg,
    transparent,
    color-mix(in srgb, var(--ledger-scan-accent) 68%, var(--surface)),
    transparent
  );
  box-shadow: 0 0 12px color-mix(in srgb, var(--ledger-scan-accent) 58%, transparent);
  content: "";
  opacity: 0;
  pointer-events: none;
  animation: operator-ledger-card-sweep 0.72s cubic-bezier(0.2, 0.8, 0.2, 1) both;
}
.agent-ledger-card.is-scan-updated::before {
  animation-duration: 0.68s;
}
.agent-ledger-card.is-scan-updated::after {
  animation-duration: 0.62s;
}
@media (prefers-reduced-motion: reduce) {
  .agent-ledger-card.is-scan-new::before,
  .agent-ledger-card.is-scan-new::after,
  .agent-ledger-card.is-scan-updated::before,
  .agent-ledger-card.is-scan-updated::after {
    animation: none !important;
    opacity: 0;
  }
}
.agent-ledger-card.status-growing {
  border-left: 3px solid var(--theme-success-line, #6f9f76);
}
.agent-ledger-card.status-graduated {
  border-left: 3px solid var(--yellow-deep);
}
.agent-ledger-card.status-inactive {
  border-left: 3px solid var(--theme-line, rgba(73, 59, 44, 0.35));
}
.agent-ledger-card.is-batch-selected {
  border-color: var(--accent);
  box-shadow:
    0 0 0 2px rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.22),
    0 10px 26px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.22),
    inset 0 1px 0 rgba(var(--theme-shadow-rgb, 255, 255, 255), 0.8);
}
.ledger-batch-select {
  cursor: pointer;
}
.ledger-batch-select input {
  accent-color: var(--accent);
  cursor: pointer;
}
.ledger-batch-select input:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 1px;
}
.ledger-avatar {
  border: 2px solid var(--ledger-rarity-accent);
  border-radius: 10px;
  background: color-mix(in srgb, var(--ledger-rarity-accent) 16%, var(--paper));
}
.ledger-avatar img {
  border-radius: 8px;
}
.ledger-avatar > span {
  color: var(--ink-35);
}
.ledger-favorite {
  border: 1px solid var(--line);
  border-radius: 50%;
  background: var(--surface);
  color: var(--ink-35);
  cursor: pointer;
  box-shadow: 0 2px 5px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.18);
}
.ledger-favorite.on {
  color: var(--theme-accent-text, var(--accent));
  border-color: var(--accent);
}
.ledger-favorite:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.ledger-status-menu {
  color: var(--ink);
}
.ledger-status-button {
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--yellow);
  color: var(--ink);
  cursor: pointer;
  user-select: none;
}
.ledger-status-button::after {
  border-right: 1.5px solid currentColor;
  border-bottom: 1.5px solid currentColor;
  content: "";
}
.ledger-status-button:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 1px;
}
.ledger-status-options {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: 0 10px 24px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.22);
}
.ledger-status-options button {
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-60);
  cursor: pointer;
}
.ledger-status-options button:hover,
.ledger-status-options button[aria-selected="true"] {
  border-color: var(--line);
  background: var(--cream);
  color: var(--ink);
}
.ledger-status-options button:first-child[aria-selected="true"] {
  border-color: var(--theme-success-line, rgba(111, 159, 118, 0.45));
  background: var(--theme-success-bg, #bfdcc0);
  color: var(--theme-success-text, #315f38);
}
.ledger-status-options button:nth-child(2)[aria-selected="true"] {
  border-color: var(--theme-line, rgba(239, 210, 142, 0.85));
  background: var(--yellow);
  color: var(--ink);
}
.ledger-status-options button:nth-child(3)[aria-selected="true"] {
  border-color: var(--theme-line, rgba(73, 59, 44, 0.22));
  background: var(--theme-wash, rgba(73, 59, 44, 0.12));
  color: var(--ink-60);
}
.ledger-prof {
  color: var(--ink-60);
}
.ledger-combat-stat {
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
  transition:
    border-color 0.2s,
    box-shadow 0.2s;
}
.ledger-combat-stat.is-saving {
  opacity: 0.72;
}
.ledger-combat-stat.is-saving::after {
  border: 1px solid var(--line);
  border-top-color: var(--accent);
  border-radius: 50%;
  content: "";
  animation: ledger-combat-spin 0.7s linear infinite;
}
@keyframes ledger-combat-spin {
  to {
    transform: rotate(360deg);
  }
}
.ledger-combat-stat:focus-within {
  border-color: var(--theme-focus, var(--accent));
  box-shadow: 0 0 0 2px rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.1);
}
.ledger-combat-stat.is-manual {
  border-color: var(--theme-line, rgba(215, 137, 53, 0.58));
  background: var(--cream);
}
.ledger-combat-stat.is-stale {
  border-color: var(--theme-danger-line, rgba(166, 81, 74, 0.42));
}
.ledger-combat-head {
  color: var(--ink-60);
}
.ledger-combat-mode {
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--ink-35);
  cursor: pointer;
  outline: none;
  transition:
    color 0.18s ease,
    background 0.18s ease;
}
.ledger-combat-mode:hover:not(:disabled) {
  background: var(--theme-wash, rgba(215, 137, 53, 0.12));
  color: var(--theme-accent-text, var(--accent-strong));
}
.ledger-combat-mode.is-auto {
  color: var(--theme-info-text, var(--brand-blue));
}
.ledger-combat-mode.is-manual {
  color: var(--theme-accent-text, var(--accent-strong));
}
.ledger-combat-mode.is-disabled {
  color: var(--ink-35);
  cursor: not-allowed;
  opacity: 0.68;
}
.ledger-combat-mode:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
}
.ledger-combat-number { display: contents; }
.ledger-combat-value {
  font-variant-numeric: tabular-nums;
  border: 0;
  border-bottom: 1px dashed var(--accent);
  outline: none;
  background: transparent;
  color: var(--ink);
}
.ledger-combat-value::placeholder {
  color: var(--ink);
  opacity: 1;
}
.ledger-combat-value:focus::placeholder {
  color: transparent;
}
.ledger-combat-source {
  color: var(--ink-35);
}
.ledger-oddity {
  color: var(--theme-accent-text, var(--accent-strong));
}
.ledger-oddity-icon {
  color: var(--ink-60);
}
.ledger-oddity input {
  border: 0;
  border-bottom: 1px dashed var(--line);
  outline: none;
  background: transparent;
  color: var(--ink-60);
  -moz-appearance: textfield;
}
.ledger-oddity input::-webkit-outer-spin-button,
.ledger-oddity input::-webkit-inner-spin-button {
  -webkit-appearance: none;
}
.ledger-oddity span {
  color: var(--ink-35);
}
.ledger-growth {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--theme-wash-strong, rgba(255, 255, 255, 0.62));
}
.ledger-grow-label {
  color: var(--ink-60);
}
.ledger-editable {
  border: 0;
  border-bottom: 1px dashed var(--accent);
  background: transparent;
  color: var(--ink);
  cursor: pointer;
}
.ledger-editable:hover {
  color: var(--theme-accent-text, var(--accent-strong));
}
.ledger-step-actions button,
.ledger-next-action {
  border: 1px solid var(--line);
  border-radius: 4px;
  background: var(--surface);
  color: var(--ink);
  cursor: pointer;
}
.ledger-step-actions button:hover,
.ledger-next-action:hover:not(:disabled) {
  border-color: var(--accent);
  background: var(--yellow);
}
.ledger-smart-action {
  border: 1px solid var(--theme-success-line, rgba(74, 138, 65, 0.35));
  border-radius: 4px;
  background: var(--theme-success-bg, #e8f4e9);
  color: var(--theme-success-text, #378b3a);
  cursor: pointer;
}
.ledger-step-actions button:disabled,
.ledger-smart-action:disabled,
.ledger-next-action:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.ledger-popover {
  border: 1px solid var(--accent);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: 0 10px 25px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.22);
}
.ledger-popover::before {
  border-left: 1px solid var(--accent);
  border-top: 1px solid var(--accent);
  background: var(--surface);
  content: "";
}
.ledger-popover p {
  color: var(--theme-info-text, var(--brand-blue));
}
.ledger-popover .ledger-upgrade-cancel {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink-60);
}
.ledger-sync-growth > span {
  display: block;
  font-size: 10px;
  line-height: 1.1;
  white-space: nowrap;
}
.ledger-breakthrough-toggle {
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--cream);
  color: var(--ink-60);
  cursor: pointer;
}
.ledger-breakthrough-toggle small {
  color: var(--ink-35);
}
.ledger-popover .ledger-breakthrough-toggle input {
  accent-color: var(--accent);
}
label.ledger-breakthrough-toggle.is-checked {
  border-color: var(--theme-line, rgba(215, 137, 53, 0.45));
  background: var(--theme-wash-strong, rgba(239, 210, 142, 0.3));
  color: var(--theme-strong-text, var(--tea));
}
label.ledger-breakthrough-toggle.is-disabled {
  cursor: wait;
  opacity: 0.68;
}
.ledger-popover input {
  border: 1px solid var(--line);
  border-radius: 4px;
  background: var(--cream);
  color: var(--ink);
  outline: none;
}
.ledger-popover input:focus {
  border-color: var(--theme-focus, var(--accent));
}
.ledger-popover button {
  border: 0;
  border-radius: 4px;
  background: var(--accent);
  color: #fff;
  cursor: pointer;
}
.ledger-popover.is-confirm::before {
  border-top: 0;
  border-left: 0;
  border-right: 1px solid var(--accent);
  border-bottom: 1px solid var(--accent);
}
.ledger-popover.is-confirm p {
  color: var(--ink-60);
}
.ledger-popover.is-confirm .cancel {
  background: var(--paper);
  color: var(--ink-60);
}
.ledger-stats > div {
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
}
.ledger-stats span {
  color: var(--ink-60);
}
.ledger-stats strong {
  color: var(--ink);
}
.ledger-stats small {
  color: var(--ink-35);
}
.ledger-destiny-row {
  cursor: pointer;
}
.ledger-destiny-row:focus-visible {
  outline: 2px solid var(--theme-focus, var(--brand-blue));
  outline-offset: 2px;
  border-radius: 4px;
}
.ledger-destiny-row > span {
  color: var(--theme-accent-text, var(--accent-strong));
}
.ledger-destiny-row em {
  border: 1px solid var(--theme-line, rgba(215, 137, 53, 0.28));
  border-radius: 4px;
  background: var(--theme-wash, rgba(215, 137, 53, 0.12));
  color: var(--ink);
}
.ledger-disc-option {
  border: 1px solid var(--line);
  border-radius: 4px;
  background: var(--cream);
  color: var(--ink-60);
  cursor: pointer;
}
label.ledger-disc-option.is-checked {
  border-color: var(--accent);
  background: var(--theme-wash, rgba(215, 137, 53, 0.12));
  color: var(--ink);
}
.ledger-disc-option.c-gold {
  border-color: var(--theme-line, rgba(215, 137, 53, 0.55));
  background: var(--theme-wash, rgba(215, 137, 53, 0.1));
  color: var(--theme-accent-text, #8a5a1f);
}
label.ledger-disc-option.c-gold.is-checked {
  border-color: var(--theme-line, #b06f24);
  background: var(--accent);
  color: var(--on-strong);
}
.ledger-disc-option.c-gold input {
  accent-color: #b06f24;
}
.ledger-disc-option.c-purple {
  border-color: var(--theme-purple-line, rgba(151, 130, 199, 0.62));
  background: var(--theme-purple-wash, rgba(151, 130, 199, 0.16));
  color: var(--theme-purple-text, #6d56a0);
}
label.ledger-disc-option.c-purple.is-checked {
  border-color: var(--theme-purple-line, #7a62ab);
  background: var(--theme-purple-bg, #8a72bd);
  color: var(--on-strong);
}
.ledger-disc-option.c-purple input {
  accent-color: #8a72bd;
}
.ledger-disc-option.c-blue {
  border-color: var(--theme-info-line, rgba(110, 135, 184, 0.6));
  background: var(--theme-info-wash, rgba(110, 135, 184, 0.16));
  color: var(--theme-info-text, #4f6387);
}
label.ledger-disc-option.c-blue.is-checked {
  border-color: var(--theme-info-line, #5f76a4);
  background: var(--theme-info-bg, #6e87b8);
  color: var(--on-strong);
}
.ledger-disc-option.c-blue input {
  accent-color: #6e87b8;
}
.ledger-disc-option input {
  accent-color: var(--accent);
}
.ledger-destiny-row em.empty {
  border-style: dashed;
  background: transparent;
  color: var(--ink-35);
}
.ledger-destiny-row:nth-child(1) > span {
  color: var(--theme-accent-text, #a66c2b);
}
.ledger-destiny-row:nth-child(1) em {
  border-color: var(--theme-line, #e7c89c);
  background: var(--theme-surface, #faf1e4);
}
.ledger-destiny-row:nth-child(1) em.empty {
  border-color: var(--theme-line, #e7c89c);
  background: transparent;
  color: var(--theme-accent-text, #a66c2b);
}
.ledger-destiny-row:nth-child(2) > span {
  color: var(--theme-muted, #7e7a72);
}
.ledger-destiny-row:nth-child(2) em {
  border-color: var(--theme-line, #d8d3cb);
  background: var(--theme-surface, #f5f2ed);
  color: var(--theme-muted, #7e7a72);
}
.ledger-destiny-row:nth-child(2) em.empty {
  border-color: var(--theme-line, #d8d3cb);
  background: transparent;
  color: var(--theme-muted, #7e7a72);
}
.ledger-stones > .stone-slot {
  border: 1px solid var(--line);
  border-radius: 4px;
  background: var(--surface);
  color: var(--ink);
  cursor: pointer;
}
.ledger-stones > .stone-slot:hover:not(:disabled) {
  border-color: var(--accent);
  background: var(--cream);
}
.ledger-stones > .stone-slot.is-empty {
  background: transparent;
  color: var(--line);
}
.ledger-stones strong {
  color: var(--ink);
}
.ledger-stones small {
  color: var(--ink-60);
}
.ledger-inline-input {
  cursor: text;
  -moz-appearance: textfield;
}
.ledger-inline-input::-webkit-outer-spin-button,
.ledger-inline-input::-webkit-inner-spin-button {
  -webkit-appearance: none;
}
.ledger-material-list span {
  border: 1px solid var(--theme-line, rgba(73, 59, 44, 0.12));
  border-radius: 4px;
  background: var(--cream);
  color: var(--ink);
}
.ledger-material-list span.is-lack {
  border-color: var(--theme-danger-line, rgba(166, 81, 74, 0.35));
  background: var(--theme-danger-wash, rgba(240, 207, 200, 0.35));
  color: var(--theme-danger-text, var(--rouge));
}
.ledger-material-list small {
  color: var(--ink-60);
}
.ledger-material-list .is-lack small {
  color: var(--theme-danger-text, var(--rouge));
}
.ledger-material-list em {
  color: var(--ink-35);
}
.ledger-popover-state {
  border: 1px dashed var(--line);
  border-radius: 7px;
  color: var(--ink-60);
}
.ledger-popover-state.is-error {
  border-color: var(--theme-danger-line, rgba(166, 81, 74, 0.35));
  background: var(--theme-danger-wash, rgba(240, 207, 200, 0.24));
  color: var(--theme-danger-text, var(--rouge));
}
.ledger-upgrade-summary {
  color: var(--ink-60);
}
.ledger-popover-blocked {
  color: var(--theme-danger-text, var(--rouge));
}
.ledger-popover-actions .cancel {
  background: var(--paper);
  color: var(--ink-60);
}
.ledger-step-actions button.is-ready,
.ledger-smart-action.is-ready,
.ledger-next-action.is-ready {
  border-color: var(--theme-success-line, #c9d8c5);
  background: var(--theme-success-bg, #eef5ec);
  color: var(--theme-muted, #6f846b);
}
.ledger-step-actions button.is-lack,
.ledger-smart-action.is-lack,
.ledger-next-action.is-lack {
  border-color: var(--theme-line, #e4c49c);
  background: var(--theme-surface, #fbf1e3);
  color: var(--theme-accent-text, #a66f2e);
}
.ledger-step-actions button.is-complete,
.ledger-smart-action:disabled {
  border-color: var(--line);
  background: var(--theme-wash, rgba(73, 59, 44, 0.08));
  color: var(--ink-60);
  opacity: 0.72;
  cursor: default;
}
.ledger-star-controls select {
  appearance: none;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--cream);
  color: var(--ink);
  outline: none;
  background-image:
    linear-gradient(45deg, transparent 50%, var(--ink-60) 50%),
    linear-gradient(135deg, var(--ink-60) 50%, transparent 50%);
  background-position:
    calc(100% - 13px) 18px,
    calc(100% - 8px) 18px;
  background-size:
    5px 5px,
    5px 5px;
  background-repeat: no-repeat;
}
.ledger-star-controls select:focus {
  border-color: var(--theme-focus, var(--accent));
  box-shadow: 0 0 0 2px rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.12);
}
.ledger-submit-overlay {
  border-radius: inherit;
  background: var(--theme-surface, rgba(255, 253, 246, 0.74));
  backdrop-filter: blur(3px);
  opacity: 1;
  pointer-events: auto;
  transition: opacity 0.18s ease;
}
.ledger-submit-message {
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--theme-surface, rgba(255, 255, 255, 0.9));
  box-shadow: 0 12px 30px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.16);
  animation: ledger-submit-enter 0.2s cubic-bezier(0.22, 1, 0.36, 1) both;
}
@keyframes ledger-submit-enter {
  to {
    transform: none;
  }
}
.ledger-submit-icon {
  border-radius: 50%;
  background: var(--blue-soft);
  color: var(--theme-info-text, var(--brand-blue));
}
.ledger-submit-overlay.success .ledger-submit-icon {
  background: var(--theme-success-bg, #e8f4e9);
  color: var(--theme-success-text, #4f8758);
  border: 1px solid var(--theme-success-line, rgba(111, 159, 118, 0.35));
}
.ledger-submit-overlay.error .ledger-submit-icon {
  background: var(--theme-danger-wash, rgba(240, 207, 200, 0.42));
  color: var(--theme-danger-text, var(--rouge));
  border: 1px solid var(--theme-danger-line, rgba(166, 81, 74, 0.35));
}
.ledger-submit-message strong {
  color: var(--ink);
}
.ledger-submit-message p {
  color: var(--ink-60);
}
.ledger-submit-spinner {
  border: 2px solid var(--theme-info-line, rgba(91, 106, 140, 0.22));
  border-top-color: var(--brand-blue);
  border-radius: 50%;
  animation: ledger-submit-spin 0.8s linear infinite;
}
@keyframes ledger-submit-spin {
  to {
    transform: rotate(360deg);
  }
}
.ledger-submit-actions button {
  border: 1px solid var(--line);
  border-radius: 5px;
  background: var(--paper);
  color: var(--ink-60);
  cursor: pointer;
}
.ledger-submit-actions .ledger-card-save {
  border-color: var(--tea);
  background: var(--tea);
  color: var(--on-strong);
}
.agent-ledger-card.is-draft {
  box-shadow:
    0 10px 28px rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.2),
    inset 0 0 0 1px rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.18);
}
.agent-ledger-card.is-submit-success {
  box-shadow:
    0 12px 30px rgba(111, 159, 118, 0.2),
    inset 0 0 0 1px rgba(111, 159, 118, 0.2);
}
.ledger-full-edit {
  border: 0;
  border-radius: 6px;
  background: var(--theme-control-bg, var(--ink));
  color: var(--on-strong);
  cursor: pointer;
}
.ledger-full-edit:hover {
  background: var(--accent);
}
.ledger-notice {
  color: var(--theme-accent-text, var(--accent-strong));
}

@media (max-width: 640px) {
  .ledger-mobile-prof {
    color: var(--ink-60);
  }
}

.ledger-disc-target-summary { display: flex; align-items: center; gap: 3px; grid-column: 1 / -1; justify-self: start; width: fit-content; max-width: 100%; min-width: 0; box-sizing: border-box; margin: 0; padding: 2px 3px; border: 1px solid color-mix(in srgb, var(--line) 60%, transparent); border-radius: 5px; background: var(--cream); color: var(--theme-strong-text, var(--tea)); font: 600 11px/1.4 var(--font-b); text-align: left; white-space: nowrap; cursor: pointer; }
.ledger-disc-target-summary:hover { border-color: var(--line); background: var(--surface); }
.ledger-disc-target-summary:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.ledger-disc-target-state { display: inline-flex; align-items: center; gap: 2px; min-width: 0; }
.ledger-disc-target-state + .ledger-disc-target-state { padding-left: 3px; border-left: 1px solid var(--line); }
.ledger-disc-target-state.is-perfect { color: var(--theme-text, #52694e); }
.ledger-disc-target-state.is-reroll { color: var(--theme-accent-text, var(--accent-strong)); }
.ledger-disc-target-state > svg, .ledger-disc-target-arrow { flex: none; }
.ledger-disc-target-state > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
.ledger-disc-target-arrow { color: var(--ink-35); }
.ledger-disc-target-state + .ledger-disc-target-state + .ledger-disc-target-arrow { display: none; }
.ledger-disc-target-summary ~ .ledger-stones > .stone-slot.is-empty:not(:hover):not(:focus-visible) { border-color: color-mix(in srgb, var(--line) 65%, transparent); }
@media (hover: none), (pointer: coarse) {
  .agent-ledger-card--editable.agent-ledger-card--v2 .ledger-disc-popover .ledger-disc-options { grid-template-columns: repeat(auto-fit, minmax(min(100%, 130px), 1fr)); }
  .ledger-disc-popover .disc-option-item .ledger-disc-option { min-height: var(--control-h); }
}
@media (max-width: 1199px) {
  .agent-ledger-card--v2 :is(.ledger-disc-popover, .ledger-stone-popover) { overflow-y: auto; }
}
@media (max-width: 640px) {
  :is(.agent-ledger-card--v2, .agent-ledger-card--v3) .ledger-loadouts > .ledger-disc-target-summary { grid-row: 3; }
}
.ledger-lack-label { font-size: 10px; font-weight: 700; line-height: 1; white-space: nowrap; writing-mode: horizontal-tb; }
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
}
</style>
<style scoped src="./operatorLedgerCardDesktop.css"></style>
<style scoped src="./operatorLedgerCardMobile.css"></style>
<style scoped src="../../styles/operator-ledger-card.reading.css"></style>
<style scoped src="../../styles/operator-ledger-card.v1.css"></style>
<style scoped src="../../styles/operator-ledger-card.v1Desktop.css"></style>
<style scoped src="../../styles/operator-ledger-card.v1Mobile.css"></style>
<style scoped src="../../styles/operator-ledger-card.v2.css"></style>
<style scoped src="../../styles/operator-ledger-card.v2Desktop.css"></style>
<style scoped src="../../styles/operator-ledger-card.v2Mobile.css"></style>
<style scoped src="../../styles/operator-ledger-card.v3.css"></style>
<style scoped src="../../styles/operator-ledger-card.v3Desktop.css"></style>
<style scoped src="../../styles/operator-ledger-card.v3Mobile.css"></style>
<style scoped>
.ledger-full-edit-label {
  inline-size: 4em;
  white-space: nowrap;
}
.ledger-card-actions.is-editing {
  position: relative;
  column-gap: 4px;
}
.ledger-card-actions.is-editing button {
  white-space: nowrap;
}
.ledger-card-actions button[aria-disabled="true"] {
  opacity: 0.5;
  cursor: not-allowed;
}
.ledger-upgrade-reason {
  position: absolute;
  inset-inline-end: 0;
  bottom: calc(100% + 4px);
  z-index: var(--z-popover);
  width: max-content;
  max-width: 100%;
  padding: 5px 8px;
  border-radius: 6px;
  background: var(--tea);
  color: var(--on-strong);
  font: 12px/1.5 var(--font-b);
  pointer-events: none;
}
@media (min-width: 641px) {
  .ledger-card-actions.is-editing button { padding: 0 4px; }
}
@media (max-width: 640px) {
  .ledger-card-actions.is-editing button { position: relative; min-inline-size: 44px; }
  /* Keep the hit width of the original seven-character stock action. */
  .ledger-card-actions.is-editing .ledger-popover-trigger { min-inline-size: calc(7em + 14px); }
  .ledger-card-actions.is-editing button::after {
    content: "";
    position: absolute;
    inset: -2px 0 auto;
    min-height: 44px;
    height: 100%;
  }
}
@media (max-width: 360px) {
  .ledger-card-actions.is-editing button.ledger-popover-trigger {
    min-inline-size: 44px;
    padding-inline: 4px;
  }
  .ledger-stock-save-suffix { display: none; }
}
.agent-ledger-card--editable.agent-ledger-card--v2.is-stat-focused {
  box-shadow: none;
  transition-property: transform;
}
.agent-ledger-card--v2.is-stat-focused:is(.is-scan-new, .is-scan-updated)::after {
  box-shadow: none;
}
@media (min-width: 641px) {
  .agent-ledger-card--v2.is-stat-focused.is-batch-selected {
    outline: 2px solid rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.22);
  }
  .agent-ledger-card--v2.is-stat-focused.is-draft {
    outline: 1px solid rgba(var(--theme-shadow-rgb, 215, 137, 53), 0.18);
    outline-offset: -2px;
  }
  .agent-ledger-card--v2.is-stat-focused.is-submit-success {
    outline: 1px solid rgba(111, 159, 118, 0.2);
    outline-offset: -2px;
  }
  .agent-ledger-card--v3.is-stat-focused.is-favorite {
    outline: 1px solid var(--ledger-favorite-gold);
    outline-color: color-mix(in srgb, var(--ledger-favorite-gold) 60%, transparent);
  }
  .agent-ledger-card--v3.is-stat-focused:is(.is-draft, .is-batch-selected) {
    outline: 1px solid var(--accent);
    outline-offset: 0;
  }
  .agent-ledger-card--v3.is-stat-focused.is-submit-success {
    outline: 2px solid #6f9f76;
    outline-offset: 0;
  }
}
</style>
