package com.lhs.share.hub.controller.operator.response

import com.fasterxml.jackson.annotation.JsonInclude
import com.lhs.share.hub.repository.entity.OperatorStage624Task
import com.lhs.share.hub.repository.entity.OperatorTrainingTask

data class OperatorDailyTasksResponse(
    val accountId: String,
    val planId: String,
    val date: String,
    val version: Long,
    val source: OperatorDailyTaskSource,
    val tasks: List<OperatorTrainingTask>,
    val needsUpdate: Boolean,
    val reserveTasks: List<OperatorTrainingTask> = emptyList(),
    val scheduleAdopted: Boolean = version > 0,
    @get:JsonInclude(JsonInclude.Include.NON_NULL) val stage624: OperatorStage624Task? = null,
)

data class OperatorDailyTaskSource(
    val status: String,
    val revision: Long,
    val items: List<OperatorTrainingTask> = emptyList(),
    @get:JsonInclude(JsonInclude.Include.NON_NULL) val stage624: OperatorStage624Task? = null,
    @get:JsonInclude(JsonInclude.Include.NON_NULL) val startDate: String? = null,
)
