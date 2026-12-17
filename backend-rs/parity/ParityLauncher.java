import com.lhs.share.ShareApplication;
import org.springframework.boot.SpringApplication;
import org.springframework.beans.factory.support.BeanDefinitionRegistry;
import org.springframework.context.ApplicationContextInitializer;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.scheduling.config.TaskManagementConfigUtils;

// Only the isolated bootJar process uses this initializer. @EnableScheduling is unconditional.
class ParityLauncher {
    public static void main(String[] args) throws Exception {
        if ("media".equals(System.getenv("PARITY_SUITE"))) {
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
        app.addInitializers((ApplicationContextInitializer<ConfigurableApplicationContext>) context ->
            context.addBeanFactoryPostProcessor(factory -> {
                var registry = (BeanDefinitionRegistry) factory;
                registry.removeBeanDefinition(TaskManagementConfigUtils.SCHEDULED_ANNOTATION_PROCESSOR_BEAN_NAME);
            }));
        app.run(args);
    }
}
