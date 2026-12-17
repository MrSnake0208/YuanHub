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
        if (redis || "media".equals(System.getenv("PARITY_SUITE"))) {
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
        if (!redis && !"sse".equals(System.getenv("PARITY_SUITE"))) {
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
        var context = app.run(args);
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
