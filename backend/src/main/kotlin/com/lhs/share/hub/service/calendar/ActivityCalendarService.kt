package com.lhs.share.hub.service.calendar

import com.lhs.share.hub.controller.calendar.request.ActivityCalendarWriteRequest
import com.lhs.share.hub.controller.calendar.response.ActivityCalendarAdminItem
import com.lhs.share.hub.controller.calendar.response.ActivityCalendarAdminResponse
import com.lhs.share.hub.controller.calendar.response.ActivityCalendarItem
import com.lhs.share.hub.controller.calendar.response.ActivityCalendarResponse
import com.lhs.share.hub.controller.calendar.response.ActivityCalendarSourceType
import com.lhs.share.hub.repository.ActivityCalendarRepository
import com.lhs.share.hub.repository.RecruitmentCatalogRepository
import com.lhs.share.hub.repository.entity.ActivityCalendarCategory
import com.lhs.share.hub.repository.entity.ActivityCalendarEvent
import com.lhs.share.hub.repository.entity.ActivityCalendarSubtype
import com.lhs.share.hub.repository.entity.level.LevelCalendarSchedule
import com.lhs.share.hub.repository.entity.level.LevelCatalogEntity
import com.lhs.share.hub.repository.entity.level.LevelStatus
import com.lhs.share.hub.repository.level.LevelCatalogRepository
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.level.LevelCatalogService.Companion.CALENDAR_GAMES
import com.lhs.share.hub.service.level.LevelCatalogService.Companion.CALENDAR_SUBTYPES
import org.springframework.dao.OptimisticLockingFailureException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.net.URI
import java.time.DateTimeException
import java.time.Instant
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneId
import java.util.UUID

internal const val LEVEL_EVENT_PREFIX = "level:"
internal const val LEVEL_EVENT_READ_ONLY = "关卡派生项只读，请在关卡管理修改"
private val WHITE_PIGEON_MONTH_PATTERN = Regex("([0-9]{4})年(0?[1-9]|1[0-2])月")

@Service
class ActivityCalendarService(
    private val repository: ActivityCalendarRepository,
    private val recruitment: RecruitmentCatalogRepository,
    private val levels: LevelCatalogRepository,
) {
    fun publicItems(game: String?, from: LocalDate?, to: LocalDate?, category: List<String>?): ActivityCalendarResponse =
        ActivityCalendarResponse(entries(game, from, to, category, true).map { it.item })

    fun subscribedItems(game: String, ids: Set<String>): ActivityCalendarResponse =
        ActivityCalendarResponse(entries(game, null, null, null, true, ids).map { it.item })

    fun findPublicItem(id: String): ActivityCalendarItem? = entries(null, null, null, null, true, setOf(id)).singleOrNull()?.item

    fun containsEvent(game: String, id: String): Boolean = entries(game, null, null, null, null, setOf(id)).isNotEmpty()

    fun adminItems(
        game: String?,
        from: LocalDate?,
        to: LocalDate?,
        category: List<String>?,
        enabled: Boolean?,
        search: String?,
    ): ActivityCalendarAdminResponse = ActivityCalendarAdminResponse(
        entries(game, from, to, category, enabled).filter {
            search.isNullOrBlank() ||
                it.item.title.contains(search.trim(), ignoreCase = true)
        },
    )

    private fun entries(
        game: String?,
        from: LocalDate?,
        to: LocalDate?,
        category: List<String>?,
        enabled: Boolean?,
        ids: Set<String>? = null,
    ): List<ActivityCalendarAdminItem> {
        game?.let(::requireGame)
        if (from != null && to != null && from > to) throw calendarInvalid("from不能晚于to")
        val categories = category.orEmpty().flatMap { it.split(',') }.map { value ->
            ActivityCalendarCategory.entries.find { it.name == value.trim() } ?: throw calendarInvalid("不支持的活动类别")
        }.toSet()
        val manual = if (ids == null) {
            repository.list(game, from, to, categories, enabled)
        } else {
            repository.findAll(ids.filterNot { it.startsWith("recruitment:") || it.startsWith(LEVEL_EVENT_PREFIX) })
                .filter { (game == null || it.game == game) && (enabled == null || it.enabled == enabled) }
        }.map(::adminItem)
        val pools = if (enabled != false && (categories.isEmpty() || ActivityCalendarCategory.RECRUITMENT in categories)) {
            val poolIds = ids?.filter { it.startsWith("recruitment:") }?.map { it.removePrefix("recruitment:") }
            recruitment.calendarPools(game, from, to, poolIds).mapNotNull { pool ->
                val start = pool.startDate ?: return@mapNotNull null
                val end = pool.endDate ?: return@mapNotNull null
                if (pool.hidden || !pool.enabled || start > end || (game != null && pool.game != game) ||
                    (from != null && end < from) || (to != null && start > to)
                ) {
                    return@mapNotNull null
                }
                ActivityCalendarAdminItem(
                    item = ActivityCalendarItem(
                        "recruitment:${pool.poolId}", ActivityCalendarSourceType.RECRUITMENT_POOL, pool.poolId,
                        pool.game, pool.name, ActivityCalendarCategory.RECRUITMENT, start, end, sourceUrl = pool.sourceUrl,
                        poolType = pool.poolType,
                        upAgentNames = if (pool.upStatus in setOf("verified", "partial")) {
                            pool.upAgents.filter { it.active && !it.operatorId.isNullOrBlank() }
                                .map { it.name.trim() }.filter { it.isNotEmpty() }.distinct()
                        } else {
                            emptyList()
                        },
                    ),
                    readOnly = true, enabled = true, version = null, sourceNote = pool.sourceNote,
                    createdBy = null, createdAt = null, updatedBy = pool.updatedBy, updatedAt = pool.updatedAt,
                )
            }
        } else {
            emptyList()
        }
        val levelEvents = if (enabled != false && (categories.isEmpty() || ActivityCalendarCategory.ACTIVITY in categories)) {
            levelItems(game, from, to, ids)
        } else {
            emptyList()
        }
        return (manual + pools + levelEvents).sortedWith(
            compareBy<ActivityCalendarAdminItem> { it.item.startDate }.thenBy { it.item.startTime }.thenBy { it.item.id },
        )
    }

    private fun levelItems(game: String?, from: LocalDate?, to: LocalDate?, ids: Set<String>?): List<ActivityCalendarAdminItem> {
        val rows = if (ids == null) {
            levels.findAllByStatusAndCatOneIn(LevelStatus.ACTIVE, CALENDAR_SUBTYPES.keys)
        } else {
            val prefix = if (game == null) LEVEL_EVENT_PREFIX else "$LEVEL_EVENT_PREFIX$game:"
            val keys = ids.filter { it.startsWith(prefix) }.map {
                val suffix = it.removePrefix(prefix)
                if (game == null) suffix.substringAfter(':', "") else suffix
            }.filter { it.isNotEmpty() }.toSet()
            if (keys.isEmpty()) return emptyList()
            levels.findAllByStatusAndCatOneInAndLevelKeyIn(LevelStatus.ACTIVE, CALENDAR_SUBTYPES.keys, keys)
        }
        val candidates = rows.flatMap { level ->
            val defaultSubtype = CALENDAR_SUBTYPES.getValue(level.catOne)
            level.calendarSchedules.ifEmpty { whitePigeonSchedules(level) }.mapNotNull { schedule ->
                val id = "$LEVEL_EVENT_PREFIX${schedule.game}:${level.levelKey}"
                if ((ids != null && id !in ids) || (game != null && schedule.game != game)) return@mapNotNull null
                val start = LocalDate.parse(schedule.startDate)
                val end = LocalDate.parse(schedule.endDate)
                if ((from != null && end < from) || (to != null && start > to)) return@mapNotNull null
                ActivityCalendarAdminItem(
                    item = ActivityCalendarItem(
                        id, ActivityCalendarSourceType.LEVEL, level.levelKey, schedule.game, level.name,
                        ActivityCalendarCategory.ACTIVITY, start, end, schedule.startTime, schedule.endTime,
                        subtype = schedule.subtype?.let { ActivityCalendarSubtype.valueOf(it) } ?: defaultSubtype,
                    ),
                    readOnly = true, enabled = true, version = null, sourceNote = null,
                    createdBy = null, createdAt = null, updatedBy = level.updatedBy, updatedAt = level.updatedAt,
                )
            }
        }
        if (candidates.isEmpty()) return emptyList()

        // Compare against the full candidate dates so range and subscription reads suppress the same duplicates.
        val manual = repository.list(
            game,
            candidates.minOf { it.item.startDate },
            candidates.maxOf { it.item.endDate ?: it.item.startDate },
            emptySet(),
            null,
        ).groupBy { it.game to normalizedTitle(it.title) }
        return candidates.filterNot { candidate ->
            val item = candidate.item
            manual[item.game to normalizedTitle(item.title)].orEmpty().any { event ->
                event.startDate <= (item.endDate ?: item.startDate) && (event.endDate == null || event.endDate >= item.startDate)
            }
        }
    }

    private fun whitePigeonSchedules(level: LevelCatalogEntity): List<LevelCalendarSchedule> {
        if (level.catOne != "白鹄") return emptyList()
        val match = WHITE_PIGEON_MONTH_PATTERN.matchEntire(level.name.trim()) ?: return emptyList()
        val year = match.groupValues[1].toInt()
        if (year == 0) return emptyList()
        val month = YearMonth.of(year, match.groupValues[2].toInt())
        val start = month.atDay(1).toString()
        val end = month.plusMonths(1).atDay(1).toString()
        if (!CALENDAR_DATE_PATTERN.matches(end)) return emptyList()
        return CALENDAR_GAMES.filter { level.game == "通用" || level.game == it }.map { game ->
            LevelCalendarSchedule(game, start, "05:00", end, "04:59")
        }
    }

    private fun normalizedTitle(title: String): String = title.filterNot { it.isWhitespace() || it == '·' }

    fun create(actor: String, request: ActivityCalendarWriteRequest): ActivityCalendarAdminItem {
        if (request.expectedVersion != null) throw calendarInvalid("新建活动不接受expected_version")
        return adminItem(save(event(actor, "evt_${UUID.randomUUID()}", request, null)))
    }

    fun update(actor: String, id: String, request: ActivityCalendarWriteRequest): ActivityCalendarAdminItem {
        if (id.startsWith(LEVEL_EVENT_PREFIX)) throw calendarInvalid(LEVEL_EVENT_READ_ONLY)
        if (id.startsWith("recruitment:")) throw calendarInvalid("招募派生项只读，请在招募卡池管理修改")
        val expected = request.expectedVersion ?: throw calendarInvalid("更新必须提供expected_version")
        if (expected < 0 || expected == Long.MAX_VALUE) throw calendarInvalid("expected_version不正确")
        val current =
            repository.find(id) ?: throw ActivityCalendarApiException(HttpStatus.NOT_FOUND, "activity_calendar_not_found", "活动不存在")
        if (current.version != expected) throw calendarConflict()
        return adminItem(save(event(actor, id, request, current)))
    }

    /** Shares normalization and validation with suggestions without writing a formal event. */
    fun validate(request: ActivityCalendarWriteRequest): ActivityCalendarWriteRequest {
        val validated = event("", "", request, null)
        return request.copy(title = validated.title, sourceUrl = validated.sourceUrl)
    }

    fun insertImported(actor: String, id: String, request: ActivityCalendarWriteRequest): ActivityCalendarEvent =
        repository.insert(event(actor, id, request, null))

    fun findAdminItem(id: String): ActivityCalendarAdminItem? = repository.find(id)?.let(::adminItem)

    private fun event(
        actor: String,
        id: String,
        request: ActivityCalendarWriteRequest,
        current: ActivityCalendarEvent?,
    ): ActivityCalendarEvent {
        requireGame(request.game)
        val title = request.title.trim().takeIf { it.length in 1..120 } ?: throw calendarInvalid("标题须为1至120字", "title")
        if (request.category == ActivityCalendarCategory.RECRUITMENT) throw calendarInvalid("招募活动由卡池目录派生", "category")
        if (request.subtype != null && request.category !in request.subtype.categories) {
            throw calendarInvalid("细分类别与活动类型不匹配", "subtype")
        }
        if (request.subtypeDetail != null && request.subtype != ActivityCalendarSubtype.FURNITURE) {
            throw calendarInvalid("神秘洞窟必须属于活动下的家具", "subtype_detail")
        }
        validateCalendarRange(request.startDate, request.endDate, request.startTime, request.endTime)
        try {
            ZoneId.of(request.timeZone)
        } catch (_: DateTimeException) {
            throw calendarInvalid("时区不正确", "time_zone")
        }
        for ((field, value) in listOf("description" to request.description, "source_note" to request.sourceNote)) {
            if ((value?.length ?: 0) > 1000) throw calendarInvalid("说明或来源备注不能超过1000字", field)
        }
        val sourceUrl = request.sourceUrl?.trim()?.takeIf { it.isNotEmpty() }
        if (sourceUrl != null) {
            val uri = try {
                URI(sourceUrl)
            } catch (_: java.net.URISyntaxException) {
                throw calendarInvalid("来源链接不正确", "source_url")
            }
            if (sourceUrl.length > 2048 || uri.scheme?.lowercase() !in setOf("http", "https") || uri.host.isNullOrBlank()) {
                throw calendarInvalid("来源链接须为http/https地址", "source_url")
            }
        }
        val now = Instant.now()
        return ActivityCalendarEvent(
            id, request.game, title, request.category, request.startDate, request.endDate,
            request.startTime, request.endTime, request.timeZone, request.description, sourceUrl, request.sourceNote, request.enabled,
            current?.createdBy ?: actor, current?.createdAt ?: now, actor, now, current?.version,
            subtype = request.subtype, subtypeDetail = request.subtypeDetail,
        )
    }

    private fun save(event: ActivityCalendarEvent): ActivityCalendarEvent = try {
        repository.save(event)
    } catch (_: OptimisticLockingFailureException) {
        throw calendarConflict()
    }

    private fun requireGame(game: String) {
        if (game !in SubAccountService.SUPPORTED_GAMES) throw calendarInvalid("游戏只支持代号鸢或如鸢", "game")
    }

    fun adminItem(event: ActivityCalendarEvent) = ActivityCalendarAdminItem(
        ActivityCalendarItem(
            event.id, ActivityCalendarSourceType.MANUAL, null, event.game, event.title, event.category,
            event.startDate, event.endDate, event.startTime, event.endTime, event.timeZone, event.description, event.sourceUrl,
            subtype = event.subtype, subtypeDetail = event.subtypeDetail,
        ),
        false, event.enabled, event.version, event.sourceNote, event.createdBy, event.createdAt, event.updatedBy, event.updatedAt,
    )
}
