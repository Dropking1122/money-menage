use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub bind: String,
    pub data_dir: String,
    pub secure_cookies: bool,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://menage@127.0.0.1/menage_money".into()),
            bind: env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8081".into()),
            data_dir: env::var("DATA_DIR").unwrap_or_else(|_| "./data".into()),
            secure_cookies: env::var("SECURE_COOKIES").map(|v| v != "0").unwrap_or(true),
        }
    }

    pub fn uploads(&self) -> String {
        format!("{}/uploads", self.data_dir)
    }
    pub fn exports(&self) -> String {
        format!("{}/exports", self.data_dir)
    }
    pub fn backups(&self) -> String {
        format!("{}/backups", self.data_dir)
    }
}
