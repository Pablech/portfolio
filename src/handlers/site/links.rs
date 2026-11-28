use std::sync::LazyLock;

use crate::handlers::structs::LinkItem;

const LINKS: &[LinkItem] = &[
    LinkItem { label: "Github", mask: "@Pablech", url: "https://www.github.com/Pablech" },
    LinkItem { label: "Linkedin", mask: "in/Pablo-Echagüe", url: "https://www.linkedin.com/in/pablo-echag%C3%BCe-140318395/" },
];

pub static LINKS_JSON: LazyLock<String> = LazyLock::new(|| {
    serde_json::to_string(LINKS).unwrap()
});
