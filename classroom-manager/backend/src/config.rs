use std::{
    env,
    io::{self, ErrorKind},
    net::SocketAddr,
};

pub fn app_env() -> io::Result<String> {
    match env::var("APP_ENV") {
        Ok(value)
            if value.eq_ignore_ascii_case("development")
                || value.eq_ignore_ascii_case("production") =>
        {
            Ok(value.to_ascii_lowercase())
        }
        Err(env::VarError::NotPresent) => {
            tracing::warn!("APP_ENV is not set; defaulting to development");
            Ok("development".to_string())
        }
        Ok(value) => Err(io::Error::new(
            ErrorKind::InvalidInput,
            format!("APP_ENV must be 'development' or 'production', got {value:?}"),
        )),
        Err(error) => Err(io::Error::new(
            ErrorKind::InvalidInput,
            format!("APP_ENV is invalid: {error}"),
        )),
    }
}

pub fn turso_database_url() -> io::Result<String> {
    match env::var("TURSO_DATABASE_URL") {
        Ok(value) if !value.trim().is_empty() => Ok(value),
        Ok(_) => Err(io::Error::new(
            ErrorKind::InvalidInput,
            "TURSO_DATABASE_URL is set but empty",
        )),
        Err(env::VarError::NotPresent) => Err(io::Error::new(
            ErrorKind::NotFound,
            "TURSO_DATABASE_URL must be configured; local SQLite fallback is disabled",
        )),
        Err(error) => Err(io::Error::new(
            ErrorKind::InvalidInput,
            format!("TURSO_DATABASE_URL is invalid: {error}"),
        )),
    }
}

pub fn turso_auth_token() -> io::Result<String> {
    match env::var("TURSO_AUTH_TOKEN") {
        Ok(value) if !value.trim().is_empty() => Ok(value),
        Ok(_) => Err(io::Error::new(
            ErrorKind::InvalidInput,
            "TURSO_AUTH_TOKEN is set but empty",
        )),
        Err(env::VarError::NotPresent) => Err(io::Error::new(
            ErrorKind::NotFound,
            "TURSO_AUTH_TOKEN must be configured",
        )),
        Err(error) => Err(io::Error::new(
            ErrorKind::InvalidInput,
            format!("TURSO_AUTH_TOKEN is invalid: {error}"),
        )),
    }
}

pub fn frontend_origins(app_env: &str) -> io::Result<Vec<String>> {
    match env::var("FRONTEND_ORIGINS") {
        Ok(value) => Ok(value
            .split(',')
            .map(|origin| origin.trim().to_string())
            .filter(|origin| !origin.is_empty())
            .collect()),
        Err(env::VarError::NotPresent) if app_env.eq_ignore_ascii_case("production") => {
            Err(io::Error::new(
                ErrorKind::NotFound,
                "FRONTEND_ORIGINS must be configured in production",
            ))
        }
        Err(env::VarError::NotPresent) => {
            tracing::warn!(
                "FRONTEND_ORIGINS is not set; allowing the local development frontend only"
            );
            Ok(vec!["http://localhost:5173".to_string()])
        }
        Err(error) => Err(io::Error::new(
            ErrorKind::InvalidInput,
            format!("FRONTEND_ORIGINS is invalid: {error}"),
        )),
    }
}

pub fn cookie_secure() -> bool {
    match env::var("COOKIE_SECURE") {
        Ok(value) => match value.parse() {
            Ok(secure) => secure,
            Err(_) => {
                tracing::warn!("COOKIE_SECURE has an invalid boolean value; defaulting to false");
                false
            }
        },
        Err(_) => {
            tracing::warn!("COOKIE_SECURE is not set; defaulting to false");
            false
        }
    }
}

pub fn server_address(
    app_env: &str,
    port: Option<&str>,
    server_addr: Option<&str>,
) -> io::Result<SocketAddr> {
    let production = app_env.eq_ignore_ascii_case("production");
    match port {
        Some(value) => {
            let port = value.parse::<u16>().map_err(|error| {
                io::Error::new(
                    ErrorKind::InvalidInput,
                    format!("PORT must be a valid TCP port, got {value:?}: {error}"),
                )
            })?;
            if production {
                Ok(SocketAddr::from(([0, 0, 0, 0], port)))
            } else {
                let fallback = server_addr.unwrap_or("0.0.0.0:3000");
                let address = fallback.parse::<SocketAddr>().map_err(|error| {
                    io::Error::new(
                        ErrorKind::InvalidInput,
                        format!("SERVER_ADDR is invalid: {error}"),
                    )
                })?;
                Ok(SocketAddr::new(address.ip(), port))
            }
        }
        None if production => Err(io::Error::new(
            ErrorKind::NotFound,
            "PORT is required in production (Render provides it automatically)",
        )),
        None => {
            if server_addr.is_none() {
                tracing::warn!("PORT and SERVER_ADDR are not set; using 0.0.0.0:3000");
            }
            server_addr
                .unwrap_or("0.0.0.0:3000")
                .parse::<SocketAddr>()
                .map_err(|error| {
                    io::Error::new(
                        ErrorKind::InvalidInput,
                        format!("SERVER_ADDR is invalid: {error}"),
                    )
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::server_address;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    #[test]
    fn production_uses_render_port_and_all_interfaces() {
        assert_eq!(
            server_address("production", Some("10000"), Some("127.0.0.1:3000")).unwrap(),
            SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 10000)
        );
    }

    #[test]
    fn development_uses_server_addr_when_render_port_is_missing() {
        assert_eq!(
            server_address("development", None, Some("127.0.0.1:4321")).unwrap(),
            "127.0.0.1:4321".parse::<SocketAddr>().unwrap()
        );
    }

    #[test]
    fn production_rejects_a_missing_or_invalid_port() {
        assert!(server_address("production", None, None).is_err());
        assert!(server_address("production", Some("not-a-port"), None).is_err());
    }
}
