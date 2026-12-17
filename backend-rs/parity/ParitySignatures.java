import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.lhs.share.openapi.OpenApiTokenCipher;
import com.qcloud.cos.auth.BasicCOSCredentials;
import com.qcloud.cos.auth.COSSigner;
import com.qcloud.cos.http.HttpMethodName;
import com.tencentcloudapi.common.AbstractClient;
import com.tencentcloudapi.common.Credential;
import com.tencentcloudapi.ses.v20201002.SesClient;
import java.nio.charset.StandardCharsets;
import java.util.Date;
import java.util.HashMap;
import java.util.List;
import javax.crypto.AEADBadTagException;

// Only pure signing operations. Neither SendEmail nor a COS transport is invoked.
class ParitySignatures {
    static HashMap<String,String> fields(JsonNode node) {
        var result = new HashMap<String,String>();
        node.fields().forEachRemaining(e -> result.put(e.getKey(), e.getValue().asText()));
        return result;
    }

    public static void main(String[] args) throws Exception {
        var mapper = new ObjectMapper();
        var data = mapper.readTree(System.in);
        var cipher = new OpenApiTokenCipher(data.get("aes").asText());
        var result = mapper.createObjectNode();
        var tokens = result.putArray("tokens");
        for (var item : data.get("tokens")) {
            var token = item.get("token").asText();
            var owner = item.get("owner").asText();
            var row = tokens.addObject();
            if (item.has("sealed")) {
                var sealed = item.get("sealed").asText();
                row.put("plain", cipher.decrypt(sealed, token, owner));
                for (var wrong : List.of(List.of(token, "other"), List.of("other", owner))) {
                    try {
                        cipher.decrypt(sealed, wrong.get(0), wrong.get(1));
                        throw new IllegalStateException("AAD accepted");
                    } catch (Exception expected) {
                        if (!(expected instanceof AEADBadTagException)) throw expected;
                        row.put("reject", true);
                    }
                }
            } else {
                var value = item.get("plain").asText();
                row.put("hash", OpenApiTokenCipher.Companion.digest(value));
                row.put("sealed", cipher.encrypt(value, token, owner));
            }
        }
        if (data.has("key")) {
            var id = data.get("id").asText();
            var key = data.get("key").asText();
            var credential = new Credential(id, key);
            var ses = new SesClient(credential, "ap-guangzhou");
            var sign = AbstractClient.class.getDeclaredMethod("getAuthorization",
                HashMap.class, byte[].class, Credential.class);
            sign.setAccessible(true);
            var tc3 = result.putArray("tc3");
            for (var sample : data.get("tc3")) {
                var headers = new HashMap<String,String>();
                headers.put("X-TC-Timestamp", sample.get("time").asText());
                var body = sample.get("body").asText().getBytes(StandardCharsets.UTF_8);
                var signatures = tc3.addArray();
                for (var type : List.of("application/json", "application/json; charset=utf-8")) {
                    headers.put("Content-Type", type);
                    signatures.add((String) sign.invoke(ses, headers, body, credential));
                }
            }
            var cos = result.putArray("cos");
            for (var sample : data.get("cos")) {
                var headers = fields(sample.get("headers"));
                headers.put("Host", "example.com");
                cos.add(new COSSigner().buildAuthorizationStr(HttpMethodName.valueOf(sample.get("method").asText()),
                    "/" + sample.get("key").asText(), headers, fields(sample.get("query")),
                    new BasicCOSCredentials(id, key), new Date(sample.get("start").asLong()*1000),
                    new Date(sample.get("end").asLong()*1000), true));
            }
            var choice = result.putArray("choice");
            for (var sample : data.get("choice")) {
                choice.add(mapper.writeValueAsBytes(List.of("yuanhub-choice-v1", "parity", sample)));
            }
        }
        System.out.println("PARITY " + mapper.writeValueAsString(result));
    }
}
