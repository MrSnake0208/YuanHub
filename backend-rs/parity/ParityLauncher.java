import java.time.Duration;
import java.time.Instant;
import java.util.concurrent.ScheduledFuture;
import org.springframework.scheduling.concurrent.ThreadPoolTaskScheduler;
import org.springframework.scheduling.annotation.ScheduledAnnotationBeanPostProcessor;

import com.lhs.share.ShareApplication;
import org.springframework.boot.SpringApplication;
import org.springframework.beans.factory.support.BeanDefinitionRegistry;
import org.springframework.context.ApplicationContextInitializer;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.scheduling.config.TaskManagementConfigUtils;

// Only the isolated bootJar process uses this initializer. @EnableScheduling is unconditional.
class ParityLauncher {
    public static void main(String[] args) throws Exception {
        var redis = "redis".equals(System.getenv("PARITY_SUITE"));
        var rehearsal = "rehearsal".equals(System.getenv("PARITY_SUITE"));
        if (redis || rehearsal || "boundaries".equals(System.getenv("PARITY_SUITE")) || "media".equals(System.getenv("PARITY_SUITE"))) {
            var image = new java.awt.image.BufferedImage(16, 16, java.awt.image.BufferedImage.TYPE_INT_RGB);
            javax.imageio.ImageIO.write(image, "jpeg", new java.io.File("fixture.jpg"));
            var gzip = java.nio.file.Files.readAllBytes(java.nio.file.Path.of("fixture.gz"));
            var decoded = com.lhs.share.openapi.diagnostics.DiagnosticLogKt.decodeDiagnosticLog(gzip);
            if (!"hello".equals(decoded)) throw new IllegalStateException("gzip");
            try {
                com.lhs.share.openapi.diagnostics.DiagnosticLogKt.decodeDiagnosticLog(
                    java.util.Arrays.copyOf(gzip, gzip.length - 4));
                throw new IllegalStateException("truncated gzip");
            } catch (org.springframework.web.server.ResponseStatusException e) {
                if (e.getStatusCode().value() != 422) throw e;
            }
        }
        var app = new SpringApplication(ShareApplication.class);
        if ("runtime".equals(System.getenv("PARITY_SUITE"))) {
            app.addInitializers((ApplicationContextInitializer<ConfigurableApplicationContext>) ctx -> {
                ((org.springframework.context.support.GenericApplicationContext) ctx)
                    .registerBean("taskScheduler", ParityClock.class);
                ctx.addBeanFactoryPostProcessor(factory -> {
                    var bean = factory.getBeanDefinition(TaskManagementConfigUtils.SCHEDULED_ANNOTATION_PROCESSOR_BEAN_NAME);
                    ((org.springframework.beans.factory.support.AbstractBeanDefinition) bean)
                        .setInstanceSupplier(ObservedTasks::new);
                });
            });
        } else if (!redis && !rehearsal && !"sse".equals(System.getenv("PARITY_SUITE"))) {
            app.addInitializers((ApplicationContextInitializer<ConfigurableApplicationContext>) context ->
                context.addBeanFactoryPostProcessor(factory -> {
                    var registry = (BeanDefinitionRegistry) factory;
                    registry.removeBeanDefinition(TaskManagementConfigUtils.SCHEDULED_ANNOTATION_PROCESSOR_BEAN_NAME);
                }));
        }
        if ("signatures".equals(System.getenv("PARITY_SUITE"))) {
            app.addInitializers((ApplicationContextInitializer<ConfigurableApplicationContext>) ctx ->
                ctx.getBeanFactory().registerSingleton("parityChoices", (org.springframework.boot.ApplicationRunner) ignored -> {
                    var service = ctx.getBean(com.lhs.share.hub.service.consent.ConsentService.class);
                    var mapper = new com.fasterxml.jackson.databind.ObjectMapper();
                    var cases = mapper.readTree(System.getenv("PARITY_CHOICE_CHECKS"));
                    for (var sample : cases) {
                        var fields = mapper.treeToValue(sample.get(0), Object[].class);
                        if (!service.sign$BackEndV3Share(fields).equals(sample.get(1).asText())) {
                            throw new IllegalStateException("choice HMAC mismatch");
                        }
                    }
                    java.nio.file.Files.writeString(java.nio.file.Path.of("choices.count"), Integer.toString(cases.size()));
                }));
        }
        if (redis) {
            app.addInitializers((ApplicationContextInitializer<ConfigurableApplicationContext>) ctx ->
                ctx.getBeanFactory().registerSingleton("parityRedis", (org.springframework.boot.ApplicationRunner) ignored -> {
                    var quota = ctx.getBean(com.lhs.share.openapi.diagnostics.MaayuanDiagnosticQuota.class);
                    var actor = new com.lhs.share.openapi.OpenApiPrincipal("x1", "sample");
                    quota.request(actor, java.time.Instant.parse("2026-01-01T23:59:59.999Z"));
                    quota.request(actor, java.time.Instant.parse("2026-01-02T00:00:00Z"));
                    var cache = ctx.getBean(com.lhs.share.repository.RedisCache.class);
                    cache.setCache("x1:remove", "match", 60L);
                    if (cache.removeKVIfEquals("x1:remove", "other")
                            || !cache.removeKVIfEquals("x1:remove", "match")
                            || cache.removeKVIfEquals("x1:remove", "match")) {
                        throw new IllegalStateException("remove-if-equals");
                    }
                }));
        }
        boolean matrix = "matrix".equals(System.getenv("PARITY_SUITE"));
        if (matrix) {
            app.addInitializers((ApplicationContextInitializer<ConfigurableApplicationContext>) ctx ->
                ((org.springframework.context.support.GenericApplicationContext) ctx).registerBean(
                    "matrixClock", java.time.Clock.class, MatrixClock::new, bean -> bean.setPrimary(true)));
        }
        var context = app.run(args);
        if (matrix || "realdata".equals(System.getenv("PARITY_SUITE"))) {
            var mapping = context.getBean("requestMappingHandlerMapping",
                org.springframework.web.servlet.mvc.method.annotation.RequestMappingHandlerMapping.class);
            var routes = new java.util.TreeSet<String>();
            mapping.getHandlerMethods().forEach((info, handler) -> {
                if (!handler.getBeanType().getName().startsWith("com.lhs.share.")) return;
                if (info.getMethodsCondition().getMethods().isEmpty()) throw new IllegalStateException("unbounded route");
                for (var path : info.getPatternValues()) {
                    for (var method : info.getMethodsCondition().getMethods()) routes.add(method + " " + path);
                }
            });
            java.nio.file.Files.write(java.nio.file.Path.of("routes.spring"), routes);
        }
        var operators = "operator".equals(System.getenv("PARITY_SUITE"));
        if (operators || "inventory".equals(System.getenv("PARITY_SUITE"))) {
            var mapper = context.getBean(com.fasterxml.jackson.databind.ObjectMapper.class);
            var input = mapper.readTree(new java.io.File("identities.json"));
            var bytes = new java.util.ArrayList<String>();
            for (var sample : input) {
                Class<?> type = operators ? com.lhs.share.hub.controller.operator.request.OperatorImportRequest.class :
                    com.lhs.share.hub.controller.inventory.request.InventoryImportRequest.class;
                var dto = mapper.treeToValue(sample.get("body"), type);
                bytes.add(mapper.writeValueAsString(sample.get("key")));
                bytes.add(mapper.writeValueAsString(dto));
            }
            java.nio.file.Files.write(java.nio.file.Path.of("jackson.jsonl"), bytes);
        }
    }
}

// Scale only the original fixed delays. Keep Spring's single worker and shutdown lifecycle.
class ObservedTasks extends ScheduledAnnotationBeanPostProcessor {
    private final long start = System.nanoTime();

    @Override protected Runnable createRunnable(Object target, java.lang.reflect.Method method, String qualifier) {
        Runnable task = super.createRunnable(target, method, qualifier);
        var name = switch (method.getName()) {
            case "keepAlive" -> method.getDeclaringClass().getSimpleName().startsWith("Account") ? "Account" : "Notification";
            case "maintain" -> "Beta";
            case "flushToRedis" -> "Versions";
            case "cleanup" -> "Diagnostics";
            case "cleanupContributionUploads" -> "Contributions";
            default -> throw new IllegalArgumentException("unknown scheduled task");
        };
        return () -> {
            log("start", name);
            try { task.run(); }
            finally { log("end", name); }
        };
    }

    private void log(String phase, String name) {
        System.err.println("X4 " + phase + " " + name + " " + ((System.nanoTime()-start)/1_000_000));
    }

}

class ParityClock extends ThreadPoolTaskScheduler {
    @Override public ScheduledFuture<?> scheduleWithFixedDelay(Runnable task, Instant first, Duration delay) {
        var now = Instant.now();
        return super.scheduleWithFixedDelay(task, now.plus(Duration.between(now, first).dividedBy(3)),
                                            delay.dividedBy(3));
    }

    @Override public ScheduledFuture<?> scheduleWithFixedDelay(Runnable task, Duration delay) {
        return super.scheduleWithFixedDelay(task, delay.dividedBy(3));
    }
}

class MatrixClock extends java.time.Clock {
    public java.time.ZoneId getZone() { return java.time.ZoneOffset.UTC; }
    public java.time.Clock withZone(java.time.ZoneId zone) { return java.time.Clock.fixed(instant(), zone); }
    public Instant instant() {
        try { return Instant.parse(java.nio.file.Files.readString(java.nio.file.Path.of("instant"))); }
        catch (java.io.IOException e) { throw new java.io.UncheckedIOException(e); }
    }
}
