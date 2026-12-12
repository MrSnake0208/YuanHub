package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper

// Configure once per test JVM. Only the mapper and parsed schemas are shared.
internal object OperatorExchangeFixtures {
    val mapper = jacksonObjectMapper().setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
    val validator = OperatorV3SchemaValidator(mapper)
}
