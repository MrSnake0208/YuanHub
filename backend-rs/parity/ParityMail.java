import com.fasterxml.jackson.databind.ObjectMapper;
import com.lhs.share.config.external.ShareProperties;
import com.lhs.share.service.EmailCodePurpose;
import com.lhs.share.service.TencentSesCodeEmailSender;
import okhttp3.*;
import okio.Buffer;

// The application interceptor terminates every request before DNS or transport.
class ParityMail {
    public static void main(String[] args) throws Exception {
        var mapper = new ObjectMapper();
        var input = mapper.readTree(System.in);
        var rows = mapper.createArrayNode();
        var http = new OkHttpClient.Builder()
            .dns(host -> { throw new java.net.UnknownHostException("offline"); })
            .addInterceptor(chain -> {
                var req = chain.request();
                var bytes = new Buffer();
                req.body().writeTo(bytes);
                var row = rows.addObject();
                row.put("body", bytes.readUtf8());
                row.put("url", req.url().toString());
                row.put("method", req.method());
                row.put("type", req.body().contentType().toString());
                for (String key : new String[]{"Authorization", "X-TC-Action", "X-TC-Timestamp",
                                               "X-TC-Version", "X-TC-Region", "Content-Type"})
                    row.put(key, req.header(key));
                return new Response.Builder().request(req).protocol(Protocol.HTTP_1_1).code(200).message("OK")
                    .body(ResponseBody.create(MediaType.get("application/json"),
                        "{\"Response\":{\"MessageId\":\"sample\",\"RequestId\":\"sample\"}}")).build();
            }).build();
        var cfg = new ShareProperties.Ses();
        cfg.setSecretId(input.get("id").asText());
        cfg.setSecretKey(input.get("key").asText());
        cfg.setFromName(input.get("name").asText());
        cfg.setFromAddress(input.get("sender").asText());
        cfg.setRegisterTemplateId(101L);
        cfg.setResetPasswordTemplateId(202L);
        var sender = new TencentSesCodeEmailSender(cfg, http);
        for (var sample : input.get("cases"))
            sender.send(sample.get("to").asText(), EmailCodePurpose.valueOf(sample.get("purpose").asText()),
                        sample.get("code").asText());
        System.out.println("PARITY " + mapper.writeValueAsString(rows));
    }
}
