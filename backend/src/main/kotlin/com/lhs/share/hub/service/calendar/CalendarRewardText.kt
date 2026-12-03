package com.lhs.share.hub.service.calendar

import com.lhs.share.hub.controller.calendar.response.CalendarRewardTextError
import com.lhs.share.hub.repository.entity.CalendarRewardGroup
import com.lhs.share.hub.repository.entity.CalendarRewardItem
import java.util.UUID

internal object CalendarRewardText {
    // Match the editor's ECMAScript whitespace and ASCII quantity digits.
    private const val SPACE = """\x09-\x0D\x20\xA0\u1680\u2000-\u200A\u2028\u2029\u202F\u205F\u3000\uFEFF"""
    private val spaces = Regex("[$SPACE]+")
    private val itemPattern = Regex(
        """\A(?:[〔【\[［(（][$SPACE]*([^〕】\]］)）]+?)[$SPACE]*[〕】\]］)）])?[$SPACE]*""" +
            """([^\r\n\u2028\u2029]*?)(?:(?:(?<![$SPACE])[$SPACE]++)?[×xX*＊][$SPACE]*+([0-9]++(?:[$SPACE]*+[^$SPACE]++)?))?\z""",
    )

    data class Result(val groups: List<CalendarRewardGroup>, val errors: List<CalendarRewardTextError>)

    fun parse(text: String): Result {
        val groups = mutableListOf<CalendarRewardGroup>()
        val errors = mutableListOf<CalendarRewardTextError>()
        var current: MutableList<CalendarRewardItem>? = null
        var total = 0
        text.split('\n').forEachIndexed { index, raw ->
            val line = raw.trimRewardSpace()
            if (line.isEmpty()) return@forEachIndexed
            val lineNumber = index + 1
            if (line.startsWith('#')) {
                val title = line.trimStart('#').trimRewardSpace()
                when {
                    title.isEmpty() -> errors += CalendarRewardTextError(lineNumber, "分组标题为空")
                    title.length > 30 -> errors += CalendarRewardTextError(lineNumber, "分组标题超过 30 字")
                    else -> {
                        val items = mutableListOf<CalendarRewardItem>()
                        current = items
                        groups += CalendarRewardGroup(title, items)
                    }
                }
                return@forEachIndexed
            }

            val match = itemPattern.matchEntire(line)
            val type = match?.groupValues?.get(1).orEmpty().trimRewardSpace()
            val name = match?.groupValues?.get(2).orEmpty().trimRewardSpace()
            val amount = spaces.replace(match?.groupValues?.get(3).orEmpty(), " ")
            val error = when {
                name.isEmpty() -> "奖励名称为空"
                type.length > 12 -> "奖励类型超过 12 字"
                name.length > 40 -> "奖励名称超过 40 字"
                else -> null
            }
            if (error != null) {
                errors += CalendarRewardTextError(lineNumber, error)
                return@forEachIndexed
            }
            val items = current ?: mutableListOf<CalendarRewardItem>().also {
                current = it
                groups += CalendarRewardGroup("奖励", it)
            }
            items += CalendarRewardItem("", type, name, amount)
            total++
        }
        val nonEmpty = groups.filter { it.items.isNotEmpty() }
        if (nonEmpty.size > 30) errors += CalendarRewardTextError(1, "分组数超过上限（最多 30 组）")
        if (total > 200) errors += CalendarRewardTextError(1, "奖励总数超过上限（最多 200 项）")
        return Result(nonEmpty, errors)
    }

    fun reuseIds(previous: List<CalendarRewardGroup>, draft: List<CalendarRewardGroup>): List<CalendarRewardGroup> {
        val old = previous.flatMap { group -> group.items.map { item -> group.title to item } }
        val exact = old.groupBy { (title, item) ->
            title to item.identity()
        }.mapValues { ArrayDeque(it.value.map { pair -> pair.second.id }) }
        val used = mutableSetOf<String>()
        val matched = draft.map { group ->
            group.copy(
                items = group.items.map { item ->
                    val id = exact[group.title to item.identity()]?.removeFirstOrNull()
                    if (id != null) {
                        used += id
                        item.copy(id = id)
                    } else {
                        item
                    }
                },
            )
        }
        val unmatchedOld = old.map { it.second }.filter { it.id !in used }.groupBy { it.identity() }
        val unmatchedNew = matched.flatMap { it.items }.filter { it.id.isEmpty() }.groupingBy { it.identity() }.eachCount()
        return matched.map { group ->
            group.copy(
                items = group.items.map { item ->
                    if (item.id.isNotEmpty()) {
                        item
                    } else {
                        val key = item.identity()
                        val movedId = if (unmatchedNew[key] == 1) unmatchedOld[key]?.singleOrNull()?.id else null
                        item.copy(id = movedId ?: "rwd_${UUID.randomUUID()}")
                    }
                },
            )
        }
    }

    private fun CalendarRewardItem.identity() = Triple(type, name, amount)

    private fun String.trimRewardSpace() = trim {
        it in '\u0009'..'\u000D' || it in '\u2000'..'\u200A' ||
            it in " \u00A0\u1680\u2028\u2029\u202F\u205F\u3000\uFEFF"
    }
}
