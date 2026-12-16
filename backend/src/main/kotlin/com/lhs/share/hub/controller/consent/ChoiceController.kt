package com.lhs.share.hub.controller.consent

import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.service.consent.ChoiceCommand
import com.lhs.share.hub.service.consent.ConsentException
import com.lhs.share.hub.service.consent.ConsentService
import com.lhs.share.hub.service.consent.NoticeProof
import com.lhs.share.hub.service.consent.RegistrationCancel
import com.lhs.share.hub.service.consent.RegistrationDisplay
import com.lhs.share.hub.service.consent.RegistrationLookup
import com.lhs.share.hub.service.consent.RegistrationService
import com.lhs.share.service.jwt.JwtAuthToken
import jakarta.servlet.http.HttpServletRequest
import org.springframework.http.HttpStatus
import org.springframework.security.core.Authentication
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

@RestController
@RequestMapping("/user/registration", produces = ["application/json"])
class RegistrationController(private val service: RegistrationService) {
    @PostMapping("/start")
    @AccessLimit(times = 20, second = 120, byIp = true)
    fun start() = success(service.start())

    @PostMapping("/display", consumes = ["application/json"])
    @AccessLimit(byIp = true)
    fun display(@RequestBody input: RegistrationDisplay) = success(service.display(input))

    @PostMapping("/cancel", consumes = ["application/json"])
    @AccessLimit(byIp = true)
    fun cancel(@RequestBody input: RegistrationCancel) = success(service.cancel(input.flow))

    @PostMapping("/result", consumes = ["application/json"])
    @AccessLimit(byIp = true)
    fun result(@RequestBody input: RegistrationLookup) = success(service.result(input.lookup))
}

@RequireJwt
@RestController
@RequestMapping("/user", produces = ["application/json"])
class ChoiceController(private val service: ConsentService) {
    private fun login(auth: Authentication?) = auth as? JwtAuthToken
        ?: throw ConsentException(HttpStatus.UNAUTHORIZED, "login_required", "请重新登录。")

    data class Preview(val upcoming: Boolean = false)

    @GetMapping("/choices")
    @AccessLimit(times = 60, second = 60)
    fun choices(auth: Authentication?) = success(service.choices(login(auth)))

    @PostMapping("/notice/start", consumes = ["application/json"])
    @AccessLimit
    fun start(auth: Authentication?, @RequestBody input: Preview) = success(service.start(login(auth), input.upcoming))

    @PostMapping("/notice/display", consumes = ["application/json"])
    @AccessLimit
    fun display(auth: Authentication?, @RequestBody input: NoticeProof) = success(service.display(login(auth), input))

    @PostMapping("/choices/decisions", consumes = ["application/json"])
    @AccessLimit
    fun decide(auth: Authentication?, @RequestBody input: ChoiceCommand, request: HttpServletRequest) =
        success(service.decide(login(auth), request.getHeaders("If-Match").toList().singleOrNull(), input))
}
