pub enum Event {
    Api {
        method: &'static str,
        attempt: u32,
        http: u16,
        vk: i64,
        result: &'static str,
        ms: u128,
    },
}
pub fn method(_: &str) -> &'static str {
    "vk"
}
pub fn record(_: Event) {}
