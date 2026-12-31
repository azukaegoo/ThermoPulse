use std::env;

pub struct Config {
    pub session_cookie_secure: bool,
    pub database_url: String,
    pub server_address: String,
    pub pairing: Option<PairingConfig>,
    pub hardware_gateway_token: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "sqlite://thermopulse.db?mode=rwc".to_string()),

            server_address: env::var("SERVER_ADDRESS")
                .unwrap_or_else(|_| "0.0.0.0:8080".to_string()),

            session_cookie_secure: !matches!(
                env::var("SESSION_COOKIE_SECURE").as_deref(),
                Ok("false")
            ),

            pairing: PairingConfig::from_env(),

            hardware_gateway_token: std::env::var("HARDWARE_GATEWAY_TOKEN")
                .ok()
                .filter(|value| {
                    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
                }),
        }
    }
}

#[derive(Clone)]
pub struct PairingConfig {
    pub device_id: String,
    pub code: String,
}

impl PairingConfig {
    pub fn from_env() -> Option<Self> {
        let device_id = env::var("PAIRING_DEVICE_ID").ok()?;
        let code = env::var("PAIRING_CODE").ok()?;

        if device_id.is_empty()
            || code.len() != 32
            || !code.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return None;
        }

        Some(Self { device_id, code })
    }
}
