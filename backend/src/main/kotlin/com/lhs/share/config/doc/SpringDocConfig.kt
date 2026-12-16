package com.lhs.share.config.doc

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.config.external.ShareProperties
import io.swagger.v3.core.jackson.ModelResolver
import io.swagger.v3.oas.models.Components
import io.swagger.v3.oas.models.OpenAPI
import io.swagger.v3.oas.models.Operation
import io.swagger.v3.oas.models.info.Info
import io.swagger.v3.oas.models.media.ObjectSchema
import io.swagger.v3.oas.models.media.Schema
import io.swagger.v3.oas.models.media.BooleanSchema
import io.swagger.v3.oas.models.media.ComposedSchema
import io.swagger.v3.oas.models.media.Content
import io.swagger.v3.oas.models.media.IntegerSchema
import io.swagger.v3.oas.models.media.MediaType
import io.swagger.v3.oas.models.media.StringSchema
import io.swagger.v3.oas.models.parameters.HeaderParameter
import io.swagger.v3.oas.models.parameters.RequestBody
import io.swagger.v3.oas.models.responses.ApiResponse
import io.swagger.v3.oas.models.security.SecurityScheme
import io.swagger.v3.oas.models.servers.Server
import org.springdoc.core.customizers.OpenApiCustomizer
import org.springframework.context.annotation.Bean
import org.springframework.context.annotation.Configuration

/**
 * OpenAPI(Swagger)文档配置
 */
@Configuration
class SpringDocConfig(
    properties: ShareProperties,
) {
    private val info = properties.info
    private val jwt = properties.jwt

    @Bean
    fun shareOpenApi(): OpenAPI = OpenAPI().apply {
        info(
            Info().apply {
                title(this@SpringDocConfig.info.title)
                description(this@SpringDocConfig.info.description)
                version(this@SpringDocConfig.info.version)
            },
        )
        components(
            Components().apply {
                addSecuritySchemes(
                    SECURITY_SCHEME_JWT,
                    SecurityScheme().apply {
                        type(SecurityScheme.Type.HTTP)
                        scheme("bearer")
                        `in`(SecurityScheme.In.HEADER)
                        name(jwt.header)
                    },
                )
                addSecuritySchemes(
                    SECURITY_SCHEME_OPEN_API_TOKEN,
                    SecurityScheme().apply {
                        type(SecurityScheme.Type.HTTP)
                        scheme("bearer")
                        bearerFormat("API token")
                        `in`(SecurityScheme.In.HEADER)
                        name("Authorization")
                    },
                )
            },
        )
        servers(listOf(Server().url(this@SpringDocConfig.info.publicBaseUrl).description("Public HTTPS endpoint")))
    }

    @Bean
    fun modelResolver(objectMapper: ObjectMapper) = ModelResolver(objectMapper)

    @Bean
    fun shareNullableSchemaCustomizer(): OpenApiCustomizer = OpenApiCustomizer { openApi ->
        mapOf(
            "AccountShareResponse" to "share_code",
            "ManagedShare" to "share_code",
            "StarShareResponse" to "updated_at",
            "OperatorShareResponse" to "share_code",
            "OperatorShareViewResponse" to "updated_at",
        ).forEach { (name, property) ->
            openApi.components.schemas[name]?.properties?.get(property)?.apply {
                type = null
                types = setOf("string", "null")
            }
        }
        listOf("StarStateEntryResponse", "StarShareEntry").forEach { name ->
            openApi.components.schemas[name]?.properties?.get("breakthrough_stage")?.apply {
                type = null
                types = setOf("integer", "null")
            }
        }
        fun nullable(model: String, kind: String, vararg keys: String) {
            keys.forEach { key ->
                openApi.components.schemas[model]?.properties?.get(key)?.apply {
                    type = null
                    types = setOf(kind, "null")
                }
            }
        }
        nullable("OperatorDisplayPanelResponse", "integer", "attack", "hp")
        nullable("OperatorShareEntryDto", "integer", "level_breakthrough_stage")
        nullable("OperatorShareDisc", "string", "abbreviation", "color", "desp")
        nullable("OperatorShareStarStone", "string", "name")
        nullable("OperatorHuaji", "integer", "stage")
        nullable("OperatorHuaji", "boolean", "awakened")
        nullable("StarWorkspaceExperienceResponse", "integer", "orange", "purple", "white")
        nullable("StarWorkspaceBagResponse", "integer", "current_count", "capacity")
        nullable("ManagedShare", "integer", "content_epoch")
        nullable("GameCheck", "string", "revocation_version")
    }

    // Raw command bodies are parsed strictly. Publish their shape and conditions explicitly.
    @Bean
    fun shareCommands(): OpenApiCustomizer = OpenApiCustomizer { api ->
        fun Operation.body(vararg fields: Pair<String, Schema<*>>) {
            val shape = ObjectSchema().additionalProperties(false)
            fields.forEach { (name, schema) -> shape.addProperty(name, schema).addRequiredItem(name) }
            requestBody = RequestBody().required(true).content(Content().addMediaType("application/json", MediaType().schema(shape)))
        }
        fun Operation.condition() {
            addParametersItem(HeaderParameter().name("If-Match").required(true).schema(StringSchema())
                .description("原样回传所见版本（包含双引号），不能使用通配符或批量条件"))
        }
        listOf("operator", "star").forEach { view ->
            api.paths["/v1/$view/share/view"]?.post?.body("code" to StringSchema().format("uuid"))
        }
        val manage = "/v1/accounts/share/v2"
        api.paths[manage]?.patch?.body("scope" to StringSchema(), "enabled" to BooleanSchema(), "acknowledged" to BooleanSchema())
        api.paths[manage]?.patch?.condition()
        api.paths[manage]?.delete?.condition()
        for (action in listOf("confirm-view", "preview-content", "confirm-content", "regenerate")) {
            api.paths["$manage/$action"]?.post?.condition()
        }
        api.paths["$manage/confirm-view"]?.post?.body("view" to StringSchema(), "closed_at" to IntegerSchema().format("int64"))
        api.paths["$manage/confirm-content"]?.post?.body("preview" to StringSchema())
        api.paths["/v1/accounts/{accountId}/game"]?.patch?.condition()
        for ((action, field) in mapOf("verify" to "password", "prepare" to "selection", "confirm" to "intent", "receipt" to "request")) {
            api.paths["/user/share-revocation/$action"]?.post?.body(field to StringSchema())
        }
        api.paths["/user/share-revocation/confirm"]?.post?.condition()
        shareErrors(api)
    }

    private fun shareErrors(api: OpenAPI) {
        val error = ObjectSchema().addProperty("code", StringSchema()).addRequiredItem("code")
            .addProperty("message", StringSchema()).addProperty("feature", StringSchema())
        val domain = ObjectSchema().addProperty("error", error).addRequiredItem("error")
        val transport = ObjectSchema().addProperty("status_code", IntegerSchema()).addRequiredItem("status_code")
            .addProperty("message", StringSchema())
        api.components.addSchemas("ShareDomainError", domain)
        api.components.addSchemas("ShareAccessError", ComposedSchema().addOneOfItem(domain).addOneOfItem(transport))
        val descriptions = mapOf(
            400 to "请求格式不正确", 401 to "请重新登录", 403 to "身份验证失败或没有访问资格",
            404 to "功能未开放或所请求的内容不可见", 409 to "状态已变化，请刷新或重新验证后确认",
            422 to "请检查请求字段", 429 to "请求过于频繁", 503 to "服务暂不可用",
        )
        for ((path, item) in api.paths) {
            val statuses = when {
                path.startsWith("/v1/operator/share/view") || path.startsWith("/v1/star/share/view") -> listOf(404, 429, 503)
                path.startsWith("/user/share-revocation/") -> listOf(400, 401, 403, 404, 409, 429, 503)
                path.startsWith("/v1/accounts/share") || path.startsWith("/v1/operator/share") ||
                    path in setOf("/v1/accounts/{accountId}/game", "/v1/accounts/{accountId}/game-check") ->
                    listOf(401, 403, 404, 409, 422, 503)
                else -> continue
            }
            for (operation in item.readOperations()) {
                for (status in statuses) {
                    val schema = if (status in setOf(401, 403, 429, 503)) "ShareAccessError" else "ShareDomainError"
                    val media = MediaType().schema(Schema<Any>().`$ref`("#/components/schemas/$schema"))
                    operation.responses.putIfAbsent(
                        status.toString(),
                        ApiResponse().description(descriptions.getValue(status)).content(Content().addMediaType("application/json", media)),
                    )
                }
            }
        }
    }

    @Bean
    fun inventoryConditionalSchemaCustomizer(): OpenApiCustomizer = OpenApiCustomizer { openApi ->
        openApi.components.addSchemas(
            INVENTORY_SNAPSHOT_SCOPE_PRESENT_SCHEMA,
            ObjectSchema()
                .addRequiredItem("snapshot_scope")
                .addProperty("snapshot_scope", Schema<Any>()),
        )
    }

    companion object {
        const val SECURITY_SCHEME_JWT: String = "Jwt"
        const val SECURITY_SCHEME_OPEN_API_TOKEN: String = "OpenApiToken"
        private const val INVENTORY_SNAPSHOT_SCOPE_PRESENT_SCHEMA: String = "InventorySnapshotScopePresent"
    }
}
