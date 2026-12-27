import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jlleitschuh.gradle.ktlint.reporter.ReporterType

plugins {
    java
    id("org.springframework.boot") version "3.5.3"
    id("io.spring.dependency-management") version "1.1.7"
    id("com.gorylenko.gradle-git-properties") version "3.0.3"

    val ktVersion = "2.2.0"
    kotlin("jvm") version ktVersion
    kotlin("plugin.spring") version ktVersion
    kotlin("kapt") version ktVersion

    id("org.jlleitschuh.gradle.ktlint") version "13.0.0"
    id("info.solidsoft.pitest") version "1.19.0"
}

group = "com.lhs"
version = providers.environmentVariable("YUANHUB_BACKEND_VERSION").orNull?.takeIf { it.isNotBlank() } ?: "0.1.0-SNAPSHOT"

springBoot {
    buildInfo()
    mainClass.set("com.lhs.share.ShareApplicationKt")
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(21)
    }
}

kotlin {
    compilerOptions {
        freeCompilerArgs.add("-Xjsr305=strict")
        jvmTarget = JvmTarget.JVM_21
    }
}

kapt {
    keepJavacAnnotationProcessors = true
}

// Only main sources need generated mappers, configuration metadata and API docs.
tasks.configureEach {
    if (name == "kaptGenerateStubsTestKotlin" || name == "kaptTestKotlin") enabled = false
}

repositories {
    if (providers.environmentVariable("GITHUB_ACTIONS").orNull != "true") {
        maven(url = "https://maven.aliyun.com/repository/public")
        maven(url = "https://maven.aliyun.com/repository/spring")
        maven(url = "https://maven.aliyun.com/repository/spring-plugin")
        maven(url = "https://maven.aliyun.com/repository/gradle-plugin")
    }
    mavenCentral()
}

dependencies {
    val hutoolVersion = "5.8.39"
    val mapstructVersion = "1.6.3"

    kapt("org.springframework.boot:spring-boot-configuration-processor")

    testImplementation("io.mockk:mockk:1.14.4")
    testImplementation("com.tngtech.archunit:archunit:1.4.1")
    testImplementation("org.springframework.boot:spring-boot-starter-test")
    implementation("com.networknt:json-schema-validator:1.5.8")
    implementation("org.commonmark:commonmark:0.24.0")
    implementation("org.commonmark:commonmark-ext-gfm-tables:0.24.0")
    implementation("com.qcloud:cos_api:5.6.227")
    implementation("com.tencentcloudapi:tencentcloud-sdk-java-ses:3.2.6") {
        exclude(group = "commons-logging", module = "commons-logging")
    }
    implementation("com.squareup.okhttp3:okhttp")

    implementation("org.springframework.boot:spring-boot-starter-web")
    implementation("org.springframework.boot:spring-boot-starter-actuator")
    implementation("org.springframework.boot:spring-boot-starter-security")
    implementation("org.springframework.boot:spring-boot-starter-data-redis")
    implementation("org.springframework.boot:spring-boot-starter-data-mongodb")
    implementation("org.springframework.boot:spring-boot-starter-validation")
    implementation("org.springframework.boot:spring-boot-starter-cache")

    implementation("org.springdoc:springdoc-openapi-starter-webmvc-ui:2.8.9")
    implementation("com.github.therapi:therapi-runtime-javadoc:0.15.0")
    kapt("com.github.therapi:therapi-runtime-javadoc-scribe:0.15.0")

    // kotlin
    implementation("com.fasterxml.jackson.module:jackson-module-kotlin")
    implementation("org.jetbrains.kotlin:kotlin-reflect")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test")

    // kotlin-logging
    implementation("io.github.oshai:kotlin-logging-jvm:7.0.7")

    // hutool
    implementation("cn.hutool:hutool-jwt:$hutoolVersion")
    implementation("cn.hutool:hutool-extra:$hutoolVersion")
    // Hutool 5.x mail uses the legacy javax.mail namespace at runtime.
    // Spring Boot 3 no longer brings JavaMail onto the classpath implicitly.
    implementation("com.sun.mail:javax.mail:1.6.2")

    // mapstruct
    implementation("org.mapstruct:mapstruct:$mapstructVersion")
    kapt("org.mapstruct:mapstruct-processor:$mapstructVersion")

    // caffeine 进程内缓存
    implementation("com.github.ben-manes.caffeine:caffeine:3.2.2")

    // freemarker 邮件模板
    implementation("org.freemarker:freemarker:2.3.34")

    // commons-lang3
    implementation("org.apache.commons:commons-lang3:3.17.0")

    implementation("com.fasterxml.jackson.datatype:jackson-datatype-jsr310")
}

// Keep the real build timestamp in the JAR without invalidating unchanged tests.
normalization {
    runtimeClasspath {
        properties("META-INF/build-info.properties") { ignoreProperty("build.time") }
    }
}

tasks.test {
    // Each fork starts its own Spring contexts. Keep small runners serial.
    val defaultForks = if (Runtime.getRuntime().availableProcessors() >= 8) 3 else 1
    maxParallelForks = providers.gradleProperty("unitForks").map { it.toInt() }.getOrElse(defaultForks).also {
        require(it > 0) { "unitForks must be positive" }
    }
    inputs.file("docs/inventory-import-example.json").withPathSensitivity(PathSensitivity.RELATIVE)
    useJUnitPlatform { excludeTags("integration", "architecture", "api-schema", "realistic", "stress") }
}

// These properties belong to test JVMs, never the application or a developer's
// live services. Full-context tests additionally validate them before bean creation.
// Spring resolves this placeholder inside each test JVM after Gradle assigns its worker ID.
val testWorker = "\${org.gradle.test.worker:single}"
val safeTestProperties = mapOf(
    "spring.profiles.active" to "test",
    "spring.config.location" to "classpath:/application.yml,classpath:/application-test.yml",
    "spring.config.import" to "",
    "spring.data.mongodb.uri" to "mongodb://127.0.0.1:1/yuanhub_test_unit?serverSelectionTimeoutMS=50&connectTimeoutMS=50",
    "share.mongo.hub-uri" to "mongodb://127.0.0.1:1/yuanhub_test_unit_hub?serverSelectionTimeoutMS=50&connectTimeoutMS=50",
    "spring.data.mongodb.auto-index-creation" to "false",
    "spring.data.redis.host" to "127.0.0.1",
    "spring.data.redis.port" to "1",
    "spring.data.redis.url" to "redis://127.0.0.1:1",
    "debug.email.no-send" to "true",
    "server.address" to "127.0.0.1",
    "share.info.public-base-url" to "http://127.0.0.1",
    "share.avatar.dir" to layout.buildDirectory.dir("test-data/$testWorker/avatars").get().asFile.absolutePath,
    "share.media.dir" to layout.buildDirectory.dir("test-data/$testWorker/media").get().asFile.absolutePath,
    "share.media.private-dir" to layout.buildDirectory.dir("test-data/$testWorker/private").get().asFile.absolutePath,
    "logging.file.name" to layout.buildDirectory.file("test-logs/$testWorker/spring.log").get().asFile.absolutePath,
)

tasks.withType<Test>().configureEach {
    if (name == "test" || name == "criticalTest") {
        jvmArgs("-XX:CICompilerCount=2")
    }
    systemProperties(safeTestProperties)
    environment = environment.filterKeys { key ->
        !key.startsWith("SPRING_") && !key.startsWith("SHARE_") && !key.startsWith("YUANHUB_BETA_") &&
            key !in setOf(
                "PLANNER_TEST_MONGO_URI",
                "BETA_TEST_MONGO_URI",
                "JAVA_TOOL_OPTIONS",
                "JDK_JAVA_OPTIONS",
                "YUANHUB_OPENAPI_STORAGE_KEY",
                "YUANHUB_CALENDAR_BROADCAST_KEY",
                "YUANHUB_RELEASE_METADATA_TOKEN",
                "YUANHUB_CHANGELOG_DRAFT_TOKEN",
            )
    }
    maxHeapSize = "1g"
    testLogging {
        events("failed", "skipped")
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}

fun isolatedSuite(taskName: String, tag: String) = tasks.register<Test>(taskName) {
    group = "verification"
    description = "Local isolated $tag tests; missing infrastructure is a failure, not a skip."
    testClassesDirs = sourceSets["test"].output.classesDirs
    classpath = sourceSets["test"].runtimeClasspath
    useJUnitPlatform { includeTags(tag) }
    outputs.upToDateWhen { false }
    shouldRunAfter(tasks.test)
}
val integrationTest = isolatedSuite("integrationTest", "integration")
// 手工维护入口，仅在明确调用时执行，默认只读核对。
tasks.register<JavaExec>("feedbackRetention") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("com.lhs.share.hub.service.media.FeedbackRetentionCommand")
}

val criticalTestClasses = listOf(
    "CatalogGameLinkMongoTest",
    "AccountIndexMongoTest",
    "LoginSessionMongoTest",
    "CalendarPrivateItemMongoTest",
    "OperatorShareMongoTest",
    "MaayuanDiagnosticServiceMongoTest",
    "FeedbackRetentionMongoTest",
    "ConsentMongoTest",
    "OperatorTrainingRunMongoTest",
    "StarInventorySyncMongoTest",
    "RecruitmentMongoTest",
    "OpenApiAchievementSyncIntegrationTest",
    "OpenApiCalendarBroadcastContractTest",
    "OpenApiOperatorPanelControllerContractTest",
    "OpenApiRecruitmentControllerContractTest",
    "OpenApiRecruitmentSyncControllerContractTest",
    "OpenApiRecruitmentSyncResultMongoTest",
    "RecruitmentSyncUploadMongoTest",
    "RecruitmentSyncMergeMongoTest",
    "OpenApiStarInventoryControllerContractTest",
    "ActivityCalendarSubscriptionMongoTest",
    "RedeemCodeServiceTest",
    "InventoryRestoreMongoTest",
    "DrawResourceMongoTest",
    "OperatorResetMongoTest",
    "OperatorUpgradeUndoMongoTest",
    "StrongholdRecordMongoTest",
    "HelpArticleHistoryMongoTest",
    "LedgerPurchaseMongoTest",
)
val criticalTest = isolatedSuite("criticalTest", "integration")
integrationTest.configure {
    maxParallelForks = providers.gradleProperty("integrationForks").orElse("1").get().toInt().also {
        require(it > 0) { "integrationForks must be positive" }
    }
}
criticalTest.configure {
    description = "Critical integration tests selected by criticalTestClasses; missing infrastructure is a failure, not a skip."
    include(criticalTestClasses.map { "**/$it.class" })
    maxParallelForks = providers.gradleProperty("criticalForks").orElse("4").get().toInt().also {
        require(it > 0) { "criticalForks must be positive" }
    }
}
val realisticTest = isolatedSuite("realisticTest", "realistic")
val stressTest = isolatedSuite("stressTest", "stress").also { provider ->
    provider.configure {
        description = "Large disposable dataset: 2000 users x 2 accounts with inventory/operator/star history."
        maxHeapSize = "2g"
    }
}
val architectureTest = isolatedSuite("architectureTest", "architecture")
val apiSchemaTest = isolatedSuite("apiSchemaTest", "api-schema")
tasks.check { dependsOn(integrationTest, realisticTest, architectureTest, apiSchemaTest) }

pitest {
    pitestVersion.set("1.19.6")
    junit5PluginVersion.set("1.2.3")
    threads.set(2)
    targetClasses.set(
        providers.gradleProperty("pitTargetClasses").map { it.split(",").toSet() }.orElse(
            setOf(
                "com.lhs.share.hub.service.account.SubAccountService",
                "com.lhs.share.hub.service.operator.OperatorRequirementRules",
                "com.lhs.share.hub.service.operator.OperatorPlannerValidator",
            ),
        ),
    )
    targetTests.set(
        providers.gradleProperty("pitTargetTests").map { it.split(",").toSet() }.orElse(
            setOf(
                "com.lhs.share.hub.service.account.SubAccountServiceTest",
                "com.lhs.share.hub.service.operator.OperatorRequirementRulesTest",
                "com.lhs.share.hub.service.operator.OperatorPlannerServiceTest",
                "com.lhs.share.hub.service.operator.OperatorCoreInvariantTest",
            ),
        ),
    )
    // Exact top-level targets deliberately omit nested Kotlin data classes,
    // Spring wiring, coroutine state machines and generated accessor contracts.
    excludedMethods.set(setOf("component*", "copy*", "equals", "hashCode", "toString"))
    outputFormats.set(setOf("XML", "HTML"))
    timestampedReports.set(false)
    failWhenNoMutations.set(true)
    timeoutConstInMillis.set(5000)
    // PIT serializes JVM arguments as a comma-separated CLI value. Use the
    // single safe profile resource, not a comma-containing config-location list.
    jvmArgs.set(
        (safeTestProperties + ("spring.config.location" to "classpath:/application-test.yml")).map { (key, value) ->
            "-D$key=$value"
        },
    )
}

tasks.processResources {
    from(rootProject.file("../frontend/scripts/portraits")) {
        include("normalize.py", "config.json", "requirements.txt", "references/*.webp")
        into("portrait-normalizer")
    }
}

gitProperties {
    if (file("../.git").exists()) {
        val actualGitDir = providers.exec {
            commandLine("git", "rev-parse", "--absolute-git-dir")
        }.standardOutput.asText.get().trim()
        dotGitDirectory.set(file(actualGitDir))
    }
    failOnNoGitDirectory = false
    keys = listOf("git.branch", "git.commit.id", "git.commit.id.abbrev", "git.commit.time")
}

ktlint {
    ignoreFailures = false
    baseline.set(
        file(
            if (providers.gradleProperty("strictKtlint").orNull ==
                "true"
            ) {
                "config/ktlint/empty-baseline.xml"
            } else {
                "config/ktlint/baseline.xml"
            },
        ),
    )
    filter {
        val selected = providers.gradleProperty("ktlintFiles").orNull?.split(",")?.toSet()
        // Exclusions override ktlint's default **/*.kt includes; another include
        // would be OR-ed with those defaults and accidentally format all sources.
        if (selected !=
            null
        ) {
            exclude { element -> !element.isDirectory && element.file.relativeTo(projectDir).invariantSeparatorsPath !in selected }
        }
    }

    reporters {
        reporter(ReporterType.PLAIN)
    }
}
