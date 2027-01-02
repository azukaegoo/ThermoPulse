use sea_orm::Database;
use sea_orm_migration::MigratorTrait;

use axum::Extension;
use thermopulse_backend::{
    config::Config, create_app, hardware, migrations::Migrator, realtime::LiveUpdates,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load configuration
    let config = Config::from_env();

    // Connect to SQLite
    let db = Database::connect(config.database_url.as_str()).await?;

    println!("Database connected successfully");

    // Apply pending migrations
    Migrator::up(&db, None).await?;

    println!("Database migrations completed");

    // Initialize shared real-time event channel
    let live_updates = LiveUpdates::new();

    // Initialize web application
    let app = create_app(db.clone(), config.session_cookie_secure, config.pairing)
        .await?
        .layer(Extension(live_updates.clone()));

    let listener = tokio::net::TcpListener::bind(&config.server_address).await?;

    println!("ThermoPulse running on {}", config.server_address);

    // Initialize hardware server when configured
    if let Some(token) = config.hardware_gateway_token {
        let hardware_app = hardware::router(db, token).layer(Extension(live_updates));

        let hardware_listener = tokio::net::TcpListener::bind("0.0.0.0:8081").await?;

        println!("Hardware server running on port 8081");

        tokio::try_join!(
            async move { axum::serve(listener, app).await },
            async move { axum::serve(hardware_listener, hardware_app).await }
        )?;
    } else {
        println!("Hardware server disabled");

        axum::serve(listener, app).await?;
    }

    Ok(())
}
