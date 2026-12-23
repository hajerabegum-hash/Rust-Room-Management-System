use classroom_backend::{config, create_app};
use std::{env, error::Error};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    if let Err(error) = dotenvy::dotenv()
        && !error.not_found()
    {
        eprintln!("Could not load .env file: {error}");
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("classroom_backend=info".parse()?),
        )
        .init();

    let app_env = match config::app_env() {
        Ok(app_env) => app_env,
        Err(error) => {
            tracing::error!("Application environment configuration failed: {error}");
            return Err(error.into());
        }
    };
    tracing::info!("Starting classroom manager in {app_env} environment");
    let _ = config::cookie_secure();
    let port = env::var("PORT").ok();
    let server_addr = env::var("SERVER_ADDR").ok();
    let address = match config::server_address(&app_env, port.as_deref(), server_addr.as_deref()) {
        Ok(address) => address,
        Err(error) => {
            tracing::error!("HTTP server address configuration failed: {error}");
            return Err(error.into());
        }
    };

    let app = match create_app().await {
        Ok(app) => app,
        Err(error) => {
            tracing::error!("Application startup failed: {error}");
            return Err(error);
        }
    };
    tracing::info!(
        host = %address.ip(),
        port = address.port(),
        "Starting HTTP server"
    );
    let listener = match tokio::net::TcpListener::bind(address).await {
        Ok(listener) => listener,
        Err(error) => {
            tracing::error!("Could not bind HTTP server to {address}: {error}");
            return Err(error.into());
        }
    };

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    tracing::info!("HTTP server shut down gracefully");
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let terminate = async {
            match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                Ok(mut signal) => {
                    signal.recv().await;
                }
                Err(error) => tracing::error!("Could not register SIGTERM handler: {error}"),
            }
        };
        tokio::select! {
            result = tokio::signal::ctrl_c() => {
                if let Err(error) = result {
                    tracing::error!("Could not listen for Ctrl-C: {error}");
                }
            }
            _ = terminate => {}
        }
    }

    #[cfg(not(unix))]
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!("Could not listen for Ctrl-C: {error}");
    }

    tracing::info!("Shutdown signal received");
}
