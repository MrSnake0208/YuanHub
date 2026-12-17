//! Compile the same scripts that Spring loads as classpath resources.
macro_rules! script {
    ($name:literal) => {
        include_str!(concat!("../../../backend/src/main/resources/redis-lua/", $name, ".lua"))
    };
}

pub const ACCESS_LIMIT: &str = script!("accessLimitIncrementFixedWindow");
pub const CONSUME_EMAIL_CODE: &str = script!("consumeEmailCode");
pub const DIAGNOSTIC_QUOTA: &str = script!("diagnosticQuota");
pub const REMOVE_IF_EQUALS: &str = script!("removeKVIfEquals");

#[cfg(test)]
#[path = "../../parity/redis.rs"]
mod parity;
