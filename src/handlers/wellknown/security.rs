use std::sync::LazyLock;
use chrono::{Duration, Utc};

pub static SECURITY_TXT: LazyLock<String> = LazyLock::new(|| {
    let expires = (Utc::now() + Duration::days(90)).format("%Y-%m-%dT%H:%M:%S.000Z");
    format!(
        "Contact: contato@pablech-dev.com\n\
         Expires: {}\n\
         Preferred-Languages: pt, en, es\n",
        expires
    )
});