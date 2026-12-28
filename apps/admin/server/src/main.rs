use admin_server::{Database, Settings, router};
use std::{env, net::Ipv4Addr, time::SystemTime};
use tokio::net::TcpListener;

#[tokio::main(worker_threads = 2)]
async fn main() -> Result<(), &'static str> {
    let database = env::var("DATABASE_URL")
        .ok()
        .and_then(|s| Database::open(&s))
        .ok_or("Database configuration unavailable")?;
    let port = env::var("PORT")
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or("Invalid port")?;
    let environment = match env::var("NODE_ENV") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => "development".into(),
        Err(_) => return Err("Invalid environment"),
    };
    let configured = |name| env::var_os(name).is_some_and(|s| !s.is_empty());
    let settings = Settings::new(
        environment,
        env::var("PANEL_BASIC_AUTH_CREDENTIALS").ok().as_deref(),
        configured("CONTACT_INTAKE_KEY"),
        configured("CONSENT_INTAKE_KEY"),
        option_env!("NEXT_PUBLIC_BUILD_SHA")
            .map(str::to_owned)
            .or_else(|| env::var("NEXT_PUBLIC_BUILD_SHA").ok())
            .as_deref(),
    );
    let settings = settings.with_signing_key(
        &env::var("AP_SIGNING_KEY").unwrap_or_default(),
        env::var("AP_SIGNING_KEY_ID").ok().as_deref(),
    );
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .map_err(|_| "Listener unavailable")?;
    axum::serve(listener, router(settings, database, SystemTime::now))
        .await
        .map_err(|_| "Service unavailable")
}
