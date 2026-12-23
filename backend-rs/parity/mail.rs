// Construct signed requests only. No network I/O.
use super::*;

#[test]
#[ignore = "requires one-use input from parity/run.py mail"]
fn parity_mail_vectors() {
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).unwrap();
    let data: Value = serde_json::from_str(&line).unwrap();
    let sender = Ses {
        client: reqwest::Client::new(),
        from: format!("{} <{}>", data["name"].as_str().unwrap(), data["sender"].as_str().unwrap()),
        region: "ap-guangzhou".into(),
        id: data["id"].as_str().unwrap().into(),
        key: data["key"].as_str().unwrap().into(),
        register: 101,
        reset: 202,
        closure_code: 0,
        closure_requested: 0,
        closure_completed: 0,
    };
    let mut rows = vec![];
    for sample in data["cases"].as_array().unwrap() {
        let purpose = match sample["purpose"].as_str().unwrap() {
            "REGISTER" => Purpose::Register,
            "RESET_PASSWORD" => Purpose::Reset,
            _ => panic!("invalid vector"),
        };
        let now = DateTime::from_timestamp(sample["time"].as_i64().unwrap(), 0).unwrap();
        let request = sender.request(sample["to"].as_str().unwrap(), purpose,
            sample["code"].as_str().unwrap(), now).unwrap().build().unwrap();
        let body = std::str::from_utf8(request.body().unwrap().as_bytes().unwrap()).unwrap();
        let mut row = json!({"body":body, "url":request.url().as_str(), "method":request.method().as_str()});
        for key in ["Authorization", "X-TC-Action", "X-TC-Timestamp", "X-TC-Version", "X-TC-Region", "Content-Type"] {
            row[key] = json!(request.headers()[key].to_str().unwrap());
        }
        row["same_input"] = json!(authorization(&sender.id, &sender.key, now,
            sample["body"].as_str().unwrap(), sample["type"].as_str().unwrap()).unwrap());
        rows.push(row);
    }
    println!("\nPARITY {}", json!(rows));
}
