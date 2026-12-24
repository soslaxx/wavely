//! Independent VK Music provider layer.
//!
//! Authentication reproduces the official VK Android application flow that the
//! Music M reference client uses (anonymous token, `auth.validateAccount`,
//! `/oauth/token`, ecosystem OTP and the VK ID QR web flow). Music data is
//! requested through the public VK API with the resulting user token.

pub mod auth;
pub mod client;
pub mod models;
pub mod service;

pub use auth::{
    AuthApi, QrAuthCode, QrPoll, TokenBundle, TokenOutcome, ValidateAccount, VerificationMethod,
};
pub use client::{VkClient, VkError};
pub use models::*;
pub use service::VkMusic;

/// Official VK Android application id (VK Me / super-app) used as `client_id` and `api_id`.
pub const CLIENT_ID: &str = "2274003";
/// `api_secret` of the official VK Android application.
pub const CLIENT_SECRET: &str = "hHbZxrka2uZ6jB1inYsH";
/// API version used by the Android runtime.
pub const API_VERSION: &str = "5.291";
/// API version used by the VK ID QR web flow.
pub const QR_API_VERSION: &str = "5.280";
/// Headers sent with Android-app auth requests (mirrors the official client).
pub const ANDROID_AUTH_HEADERS: [(&str, &str); 10] = [
    ("X-VK-Android-Client", "new"),
    ("Referer", "https://id.vk.ru/"),
    ("Origin", "https://id.vk.ru"),
    ("Sec-Fetch-Mode", "cors"),
    ("Sec-Fetch-Dest", "empty"),
    ("Sec-Fetch-Site", "same-site"),
    ("Sec-Ch-Ua-Platform", "\"Android\""),
    ("Sec-Ch-Ua-Mobile", "?1"),
    (
        "Sec-Ch-Ua",
        "\"Chromium\";v=\"122\", \"Not(A:Brand\";v=\"24\", \"Android WebView\";v=\"122\"",
    ),
    ("X-Quic", "1"),
];
/// Build identification of the official VK Android application.
pub const APP_VERSION: &str = "8.154-99999";
/// User-Agent of the official VK Android application.
pub const USER_AGENT: &str =
    "VKAndroidApp/8.154-99999 (Android 14; SDK 34; arm64-v8a; SM-A546B; ru; 1080x2340)";
/// Base address of the VK API method endpoint.
pub const API_BASE: &str = "https://api.vk.ru/method/";
/// Mobile OAuth token endpoint.
pub const TOKEN_ENDPOINT: &str = "https://api.vk.ru/oauth/token";
/// Anonymous token endpoint.
pub const ANON_TOKEN_ENDPOINT: &str = "https://api.vk.ru/oauth/get_anonym_token";
/// Exchange of the QR super-app token for a user access token.
pub const CONNECT_CODE_AUTH_ENDPOINT: &str = "https://login.vk.ru/?act=connect_code_auth";
/// Browser User-Agent used for the final QR token exchange.
pub const WEB_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";
