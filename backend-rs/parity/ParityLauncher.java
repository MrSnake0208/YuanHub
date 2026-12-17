import com.lhs.share.ShareApplication;
import org.springframework.boot.SpringApplication;
import org.springframework.beans.factory.support.BeanDefinitionRegistry;
import org.springframework.context.ApplicationContextInitializer;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.scheduling.config.TaskManagementConfigUtils;

// Only the isolated bootJar process uses this initializer. @EnableScheduling is unconditional.
class ParityLauncher {
    public static void main(String[] args) {
        var app = new SpringApplication(ShareApplication.class);
        app.addInitializers((ApplicationContextInitializer<ConfigurableApplicationContext>) context ->
            context.addBeanFactoryPostProcessor(factory -> {
                var registry = (BeanDefinitionRegistry) factory;
                registry.removeBeanDefinition(TaskManagementConfigUtils.SCHEDULED_ANNOTATION_PROCESSOR_BEAN_NAME);
            }));
        app.run(args);
    }
}
