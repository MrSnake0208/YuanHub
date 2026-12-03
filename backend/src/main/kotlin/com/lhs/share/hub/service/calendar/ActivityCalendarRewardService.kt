package com.lhs.share.hub.service.calendar

import com.lhs.share.hub.controller.calendar.response.ActivityCalendarItem
import com.lhs.share.hub.controller.calendar.response.CalendarRewardCopySource
import com.lhs.share.hub.controller.calendar.response.CalendarRewardDisplay
import com.lhs.share.hub.controller.calendar.response.CalendarRewardEditorResponse
import com.lhs.share.hub.controller.calendar.response.CalendarRewardPreview
import com.lhs.share.hub.controller.calendar.response.CalendarRewardSaved
import com.lhs.share.hub.controller.calendar.response.CalendarRewardTextResponse
import com.lhs.share.hub.repository.ActivityCalendarRewardRepository
import com.lhs.share.hub.repository.ActivityCalendarSubscriptionRepository
import com.lhs.share.hub.repository.entity.ActivityCalendarRewardList
import com.lhs.share.hub.service.recruitment.RecruitmentService
import com.lhs.share.service.UserService
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.dao.OptimisticLockingFailureException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant

@Service
class ActivityCalendarRewardService(
    private val repository: ActivityCalendarRewardRepository,
    private val subscriptions: ActivityCalendarSubscriptionRepository,
    private val calendar: ActivityCalendarService,
    private val users: UserService,
    @param:Qualifier("hubTransactionTemplate") private val transaction: TransactionTemplate,
) {
    fun display(eventId: String): CalendarRewardDisplay {
        event(eventId)
        val current = repository.find(eventId)
        return CalendarRewardDisplay(current?.groups.orEmpty(), current?.updatedAt)
    }

    fun editor(eventId: String): CalendarRewardEditorResponse {
        val event = event(eventId)
        val current = repository.find(eventId)
        val ids = repository.publishedEventIds() - eventId
        val candidates = if (ids.isEmpty()) emptyList() else calendar.subscribedItems(event.game, ids).items
        val lists = repository.findAll(candidates.map { it.id }).associateBy { it.eventId }
        val sources = candidates.sortedWith(
            compareByDescending<ActivityCalendarItem> {
                it.category == event.category && it.subtype == event.subtype &&
                    it.subtypeDetail == event.subtypeDetail && it.poolType == event.poolType
            }.thenByDescending { it.startDate }.thenBy { it.id },
        ).mapNotNull { candidate ->
            lists[candidate.id]?.groups?.sumOf { it.items.size }?.takeIf { it > 0 }?.let {
                CalendarRewardCopySource(candidate, it)
            }
        }
        return CalendarRewardEditorResponse(
            event,
            current?.text.orEmpty(),
            current?.version,
            current?.updatedBy?.let {
                users.get(it)?.userName
            },
            current?.updatedAt,
            sources,
        )
    }

    fun copyText(eventId: String, sourceId: String): CalendarRewardTextResponse {
        if (eventId == sourceId || event(eventId).game != event(sourceId).game) throw calendarInvalid("请选择同游戏的其他活动")
        val source = repository.find(sourceId)?.takeIf { it.groups.isNotEmpty() } ?: throw notFound("该活动没有奖励清单")
        return CalendarRewardTextResponse(source.text)
    }

    fun preview(eventId: String, text: String, version: Long?): CalendarRewardPreview {
        event(eventId)
        val previous = current(eventId, version)?.groups.orEmpty()
        val draft = CalendarRewardText.parse(text)
        if (draft.errors.isNotEmpty()) return CalendarRewardPreview(draft.errors)

        val items = previous.flatMap { it.items }
        val ids = CalendarRewardText.reuseIds(previous, draft.groups).flatMap { group -> group.items.map { it.id } }.toSet()
        val removed = items.filter { it.id !in ids }
        return CalendarRewardPreview(
            errors = emptyList(),
            addedCount = ids.size - items.size + removed.size,
            removed = removed,
            affectedPlayers = subscriptions.countRewardPlayers(eventId, removed.map { it.id }),
        )
    }

    fun save(actor: String, eventId: String, text: String, version: Long?): CalendarRewardSaved = try {
        checkNotNull(
            transaction.execute {
                event(eventId)
                val previous = current(eventId, version)
                val draft = CalendarRewardText.parse(text)
                draft.errors.firstOrNull()?.let { throw calendarInvalid("第 ${it.line} 行：${it.message}") }
                if (previous?.groups.isNullOrEmpty() && draft.groups.isEmpty()) throw calendarInvalid("请输入至少一项奖励")
                val groups = CalendarRewardText.reuseIds(previous?.groups.orEmpty(), draft.groups)
                val saved = repository.save(
                    ActivityCalendarRewardList(eventId, if (groups.isEmpty()) "" else text, groups, actor, Instant.now(), version),
                )
                CalendarRewardSaved(checkNotNull(saved.version), saved.text, saved.updatedAt)
            },
        )
    } catch (_: DuplicateKeyException) {
        throw calendarConflict()
    } catch (_: OptimisticLockingFailureException) {
        throw calendarConflict()
    } catch (error: RuntimeException) {
        if (RecruitmentService.isWriteConflict(error)) throw calendarConflict()
        throw error
    }

    private fun current(eventId: String, version: Long?): ActivityCalendarRewardList? = repository.find(eventId).also {
        if (it?.version != version) throw calendarConflict()
    }

    private fun event(eventId: String): ActivityCalendarItem = calendar.findPublicItem(eventId) ?: throw notFound("活动不存在或已停用")

    private fun notFound(message: String) = ActivityCalendarApiException(HttpStatus.NOT_FOUND, "activity_calendar_not_found", message)
}
