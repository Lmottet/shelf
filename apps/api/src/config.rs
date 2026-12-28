//! Typed, env-only configuration built once at startup.
//!
//! Every missing or invalid variable is collected and reported together, so a
//! bad deploy names all the problems in one go.

use std::{fmt, time::Duration};

use secrecy::SecretString;
use sentry::types::Dsn;
use url::Url;

use crate::email::Email;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Json,
    Pretty,
}

/// Where Blog images live: an R2 bucket, and the public address it is read at.
#[derive(Clone)]
pub struct ImageStorageConfig {
    /// The S3 endpoint, without the bucket.
    pub endpoint: Url,
    pub bucket: String,
    pub access_key_id: SecretString,
    pub secret_access_key: SecretString,
    pub public_base_url: Url,
}

impl fmt::Debug for ImageStorageConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageStorageConfig")
            .field("endpoint", &self.endpoint.host_str())
            .field("bucket", &self.bucket)
            .field("public_base_url", &self.public_base_url.as_str())
            .finish_non_exhaustive()
    }
}

/// Set together or not at all.
const IMAGE_STORAGE_VARS: [&str; 5] = [
    "R2_ENDPOINT",
    "R2_BUCKET",
    "R2_ACCESS_KEY_ID",
    "R2_SECRET_ACCESS_KEY",
    "IMAGE_PUBLIC_BASE_URL",
];

#[derive(Clone)]
pub struct Config {
    pub database_url: SecretString,
    /// Most connections the pool opens.
    pub database_max_connections: u32,
    pub public_api_url: Url,
    pub web_origin: Url,
    pub google_client_id: String,
    pub google_client_secret: SecretString,
    pub google_mobile_aud: String,
    pub google_books_api_key: SecretString,
    pub open_library_contact_email: String,
    pub admin_emails: Vec<Email>,
    pub open_library_base_url: Url,
    pub google_books_base_url: Url,
    /// The BnF's SRU search, asked about French ISBNs.
    pub bnf_base_url: Url,
    pub google_jwks_url: Url,
    pub google_token_url: Url,
    /// Without it there is no Discord bot.
    pub discord_bot_token: Option<SecretString>,
    pub discord_api_base_url: Url,
    /// Overall budget for one ISBN lookup.
    pub isbn_lookup_deadline: Duration,
    /// Timeout for each outbound provider call, except the BnF's, which is
    /// bounded by the lookup deadline alone.
    pub provider_timeout: Duration,
    /// Minimum spacing between outbound calls to one provider. The default
    /// stays under the 3 per second Open Library allows identified clients.
    pub provider_min_interval: Duration,
    pub port: u16,
    pub log_format: LogFormat,
    pub git_sha: String,
    /// None when unconfigured: image endpoints then answer 503.
    pub image_storage: Option<ImageStorageConfig>,
    /// Errors are reported to Sentry exactly when this is set.
    pub sentry_dsn: Option<Dsn>,
    /// Push is on exactly when this is set.
    pub expo_access_token: Option<SecretString>,
    pub expo_push_base_url: Url,
}

/// Written by hand so a `{:?}` of the config (or of `AppState`) never prints
/// an email address: secrets are `SecretString` already, but the contact and
/// Admin emails are PII.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &self.database_url)
            .field("database_max_connections", &self.database_max_connections)
            .field("public_api_url", &self.public_api_url.as_str())
            .field("web_origin", &self.web_origin.as_str())
            .field("google_client_id", &self.google_client_id)
            .field("google_client_secret", &self.google_client_secret)
            .field("google_mobile_aud", &self.google_mobile_aud)
            .field("google_books_api_key", &self.google_books_api_key)
            .field("open_library_contact_email", &"[redacted]")
            .field(
                "admin_emails",
                &format_args!("[{} redacted]", self.admin_emails.len()),
            )
            .field(
                "open_library_base_url",
                &self.open_library_base_url.as_str(),
            )
            .field(
                "google_books_base_url",
                &self.google_books_base_url.as_str(),
            )
            .field("bnf_base_url", &self.bnf_base_url.as_str())
            .field("google_jwks_url", &self.google_jwks_url.as_str())
            .field("google_token_url", &self.google_token_url.as_str())
            .field("discord_bot_token", &self.discord_bot_token)
            .field("discord_api_base_url", &self.discord_api_base_url.as_str())
            .field("isbn_lookup_deadline", &self.isbn_lookup_deadline)
            .field("provider_timeout", &self.provider_timeout)
            .field("provider_min_interval", &self.provider_min_interval)
            .field("port", &self.port)
            .field("log_format", &self.log_format)
            .field("git_sha", &self.git_sha)
            .field("image_storage", &self.image_storage)
            .field("sentry_dsn", &self.sentry_dsn.as_ref().map(|_| "[set]"))
            .field("expo_access_token", &self.expo_access_token)
            .field("expo_push_base_url", &self.expo_push_base_url.as_str())
            .finish()
    }
}

/// Every problem found, one entry per variable.
#[derive(Debug)]
pub struct ConfigError(pub Vec<String>);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "invalid configuration:")?;
        for p in &self.0 {
            writeln!(f, "  - {p}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ConfigError {}

struct Reader<'a> {
    lookup: &'a dyn Fn(&str) -> Option<String>,
    problems: Vec<String>,
}

impl Reader<'_> {
    fn raw(&self, name: &str) -> Option<String> {
        (self.lookup)(name)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }

    fn required(&mut self, name: &str) -> String {
        self.raw(name).unwrap_or_else(|| {
            self.problems.push(format!("{name} is missing"));
            String::new()
        })
    }

    fn millis(&mut self, name: &str, default: u64) -> Duration {
        match self.raw(name) {
            None => Duration::from_millis(default),
            Some(v) => {
                if let Ok(ms) = v.parse::<u64>() {
                    Duration::from_millis(ms)
                } else {
                    self.problems
                        .push(format!("{name} must be a number of milliseconds"));
                    Duration::from_millis(default)
                }
            }
        }
    }

    /// A whole number above 0.
    fn count(&mut self, name: &str, default: u32) -> u32 {
        let Some(v) = self.raw(name) else {
            return default;
        };
        if let Some(n) = v.parse().ok().filter(|n| *n > 0) {
            n
        } else {
            self.problems
                .push(format!("{name} must be a number above 0"));
            default
        }
    }

    /// None when absent. A DSN the SDK cannot read is a problem.
    fn dsn(&mut self, name: &str) -> Option<Dsn> {
        let dsn = self.raw(name)?.parse().ok();
        if dsn.is_none() {
            self.problems.push(format!("{name} is not a Sentry DSN"));
        }
        dsn
    }

    /// At most two comma-separated addresses.
    fn admin_emails(&mut self, name: &str) -> Vec<Email> {
        let admin_raw = self.required(name);
        let parsed: Vec<Option<Email>> = admin_raw
            .split(',')
            .filter(|e| !e.trim().is_empty())
            .map(Email::parse)
            .collect();
        let admin_emails: Vec<Email> = parsed.iter().flatten().cloned().collect();
        if !admin_raw.is_empty() {
            if parsed.iter().any(Option::is_none) {
                self.problems.push(format!(
                    "{name} must be a comma-separated list of email addresses"
                ));
            } else if admin_emails.len() > 2 {
                self.problems
                    .push(format!("{name} may list at most two addresses"));
            }
        }
        admin_emails
    }

    /// None when all five variables are absent; a partial set is a problem.
    fn image_storage(&mut self) -> Option<ImageStorageConfig> {
        IMAGE_STORAGE_VARS
            .iter()
            .any(|name| self.raw(name).is_some())
            .then(|| ImageStorageConfig {
                endpoint: self.url("R2_ENDPOINT", None, &["http", "https"]),
                bucket: self.required("R2_BUCKET"),
                access_key_id: self.required("R2_ACCESS_KEY_ID").into(),
                secret_access_key: self.required("R2_SECRET_ACCESS_KEY").into(),
                public_base_url: self.base_url("IMAGE_PUBLIC_BASE_URL", None),
            })
    }

    /// A URL that paths are joined onto. `Url::join` drops a last segment with
    /// no slash after it, so `.../books/v1` is read as `.../books/v1/`.
    fn base_url(&mut self, name: &str, default: Option<&str>) -> Url {
        let mut url = self.url(name, default, &["http", "https"]);
        if !url.path().ends_with('/') {
            let path = format!("{}/", url.path());
            url.set_path(&path);
        }
        url
    }

    fn url(&mut self, name: &str, default: Option<&str>, schemes: &[&str]) -> Url {
        let value = match self.raw(name) {
            Some(v) => v,
            None => {
                if let Some(d) = default {
                    d.to_string()
                } else {
                    self.problems.push(format!("{name} is missing"));
                    return placeholder_url();
                }
            }
        };
        match Url::parse(&value) {
            Ok(u) if schemes.contains(&u.scheme()) && u.host_str().is_some() => u,
            Ok(_) => {
                self.problems.push(format!(
                    "{name} must be a URL with scheme {}",
                    schemes.join(" or ")
                ));
                placeholder_url()
            }
            Err(e) => {
                self.problems
                    .push(format!("{name} is not a valid URL ({e})"));
                placeholder_url()
            }
        }
    }
}

#[allow(clippy::expect_used, reason = "a literal URL always parses")]
fn placeholder_url() -> Url {
    Url::parse("http://invalid.invalid").expect("static URL")
}

impl Config {
    /// Build from the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(&|name| std::env::var(name).ok())
    }

    /// Build from any variable source (tests pass a map instead of the real env).
    #[allow(
        clippy::too_many_lines,
        reason = "one flat read of every variable, then the struct"
    )]
    pub fn from_lookup(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let mut r = Reader {
            lookup,
            problems: Vec::new(),
        };

        let database_url = r.url("DATABASE_URL", None, &["postgres", "postgresql"]);
        let database_max_connections = r.count("DATABASE_MAX_CONNECTIONS", 5);
        let public_api_url = r.url("PUBLIC_API_URL", None, &["http", "https"]);
        let web_origin = r.url("WEB_ORIGIN", None, &["http", "https"]);
        if web_origin.path() != "/" || web_origin.query().is_some() {
            r.problems
                .push("WEB_ORIGIN must be an origin without a path or query".into());
        }
        let google_client_id = r.required("GOOGLE_CLIENT_ID");
        let google_client_secret = r.required("GOOGLE_CLIENT_SECRET");
        let google_mobile_aud = r.required("GOOGLE_MOBILE_AUD");
        let google_books_api_key = r.required("GOOGLE_BOOKS_API_KEY");
        let open_library_contact_email = r.required("OPEN_LIBRARY_CONTACT_EMAIL");
        if !open_library_contact_email.is_empty()
            && Email::parse(&open_library_contact_email).is_none()
        {
            r.problems
                .push("OPEN_LIBRARY_CONTACT_EMAIL must be an email address".into());
        }

        let admin_emails = r.admin_emails("ADMIN_EMAILS");

        let open_library_base_url =
            r.base_url("OPEN_LIBRARY_BASE_URL", Some("https://openlibrary.org"));
        let google_books_base_url = r.base_url(
            "GOOGLE_BOOKS_BASE_URL",
            Some("https://www.googleapis.com/books/v1"),
        );
        let bnf_base_url = r.url(
            "BNF_BASE_URL",
            Some("https://catalogue.bnf.fr/api/SRU"),
            &["http", "https"],
        );
        let google_jwks_url = r.url(
            "GOOGLE_JWKS_URL",
            Some("https://www.googleapis.com/oauth2/v3/certs"),
            &["http", "https"],
        );
        let google_token_url = r.url(
            "GOOGLE_TOKEN_URL",
            Some("https://oauth2.googleapis.com/token"),
            &["http", "https"],
        );

        let discord_bot_token = r.raw("DISCORD_BOT_TOKEN").map(SecretString::from);
        let discord_api_base_url = r.base_url("DISCORD_API_BASE_URL", Some("https://discord.com"));

        let isbn_lookup_deadline = r.millis("ISBN_LOOKUP_DEADLINE_MS", 8000);
        let provider_timeout = r.millis("PROVIDER_TIMEOUT_MS", 4000);
        let provider_min_interval = r.millis("PROVIDER_MIN_INTERVAL_MS", 350);

        let port = match r.raw("PORT") {
            None => 8080,
            Some(v) => v.parse::<u16>().unwrap_or_else(|_| {
                r.problems
                    .push("PORT must be a number between 0 and 65535".into());
                0
            }),
        };
        let log_format = match r.raw("LOG_FORMAT").as_deref() {
            None | Some("json") => LogFormat::Json,
            Some("pretty") => LogFormat::Pretty,
            Some(_) => {
                r.problems
                    .push("LOG_FORMAT must be \"json\" or \"pretty\"".into());
                LogFormat::Json
            }
        };
        let git_sha = r.raw("GIT_SHA").unwrap_or_else(|| "dev".to_string());

        let image_storage = r.image_storage();
        let sentry_dsn = r.dsn("SENTRY_DSN");
        let expo_access_token = r.raw("EXPO_ACCESS_TOKEN").map(SecretString::from);
        let expo_push_base_url = r.base_url("EXPO_PUSH_BASE_URL", Some("https://exp.host"));

        if !r.problems.is_empty() {
            return Err(ConfigError(r.problems));
        }
        Ok(Config {
            database_url: SecretString::from(database_url.to_string()),
            database_max_connections,
            public_api_url,
            web_origin,
            google_client_id,
            google_client_secret: SecretString::from(google_client_secret),
            google_mobile_aud,
            google_books_api_key: SecretString::from(google_books_api_key),
            open_library_contact_email,
            admin_emails,
            open_library_base_url,
            google_books_base_url,
            bnf_base_url,
            google_jwks_url,
            google_token_url,
            discord_bot_token,
            discord_api_base_url,
            isbn_lookup_deadline,
            provider_timeout,
            provider_min_interval,
            port,
            log_format,
            git_sha,
            image_storage,
            sentry_dsn,
            expo_access_token,
            expo_push_base_url,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use secrecy::ExposeSecret;

    use super::*;

    fn valid() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            ("DATABASE_URL", "postgres://u:hunter2@localhost:5432/shelf"),
            ("PUBLIC_API_URL", "http://localhost:8080"),
            ("WEB_ORIGIN", "http://localhost:5173"),
            ("GOOGLE_CLIENT_ID", "client-id"),
            ("GOOGLE_CLIENT_SECRET", "s3cr3t-value"),
            ("GOOGLE_MOBILE_AUD", "web-client-id"),
            ("GOOGLE_BOOKS_API_KEY", "books-key"),
            ("OPEN_LIBRARY_CONTACT_EMAIL", "me@example.com"),
            ("ADMIN_EMAILS", "A@example.com, b@example.com"),
        ])
    }

    fn load(vars: &HashMap<&str, &str>) -> Result<Config, ConfigError> {
        Config::from_lookup(&|n| vars.get(n).map(ToString::to_string))
    }

    fn problems(vars: &HashMap<&str, &str>) -> String {
        load(vars).unwrap_err().to_string()
    }

    #[test]
    fn valid_config_loads_with_defaults() {
        let c = load(&valid()).unwrap();
        assert_eq!(c.port, 8080);
        assert_eq!(c.database_max_connections, 5);
        assert_eq!(c.log_format, LogFormat::Json);
        assert_eq!(c.git_sha, "dev");
        let admins: Vec<&str> = c.admin_emails.iter().map(Email::as_str).collect();
        assert_eq!(admins, ["a@example.com", "b@example.com"]);
        assert_eq!(c.open_library_base_url.as_str(), "https://openlibrary.org/");
        assert_eq!(c.google_client_secret.expose_secret(), "s3cr3t-value");
        assert!(c.discord_bot_token.is_none());
        assert_eq!(c.discord_api_base_url.as_str(), "https://discord.com/");
    }

    #[test]
    fn debug_output_holds_no_secret_and_no_email() {
        let printed = format!("{:?}", load(&valid()).unwrap());
        for leak in ["hunter2", "s3cr3t-value", "books-key", "example.com"] {
            assert!(!printed.contains(leak), "{leak} leaked: {printed}");
        }
    }

    #[test]
    fn provider_paths_are_appended_to_the_whole_base_url() {
        let volumes = |vars: &HashMap<&str, &str>| {
            let config: Config = load(vars).unwrap();
            config.google_books_base_url.join("volumes").unwrap()
        };
        let want = "https://www.googleapis.com/books/v1/volumes";
        let mut v = valid();
        assert_eq!(volumes(&v).as_str(), want, "default");
        for given in [
            want.trim_end_matches("/volumes"),
            "https://www.googleapis.com/books/v1/",
        ] {
            v.insert("GOOGLE_BOOKS_BASE_URL", given);
            assert_eq!(volumes(&v).as_str(), want, "{given}");
        }
    }

    #[test]
    fn empty_environment_names_every_required_variable() {
        let msg = problems(&HashMap::new());
        for name in [
            "DATABASE_URL",
            "PUBLIC_API_URL",
            "WEB_ORIGIN",
            "GOOGLE_CLIENT_ID",
            "GOOGLE_CLIENT_SECRET",
            "GOOGLE_MOBILE_AUD",
            "GOOGLE_BOOKS_API_KEY",
            "OPEN_LIBRARY_CONTACT_EMAIL",
            "ADMIN_EMAILS",
        ] {
            assert!(msg.contains(name), "{name} not named in:\n{msg}");
        }
    }

    #[test]
    fn all_invalid_values_are_reported_together() {
        let mut v = valid();
        v.insert("DATABASE_URL", "mysql://x/y");
        v.insert("WEB_ORIGIN", "http://localhost:5173/app");
        v.insert("ADMIN_EMAILS", "a@example.com,b@example.com,c@example.com");
        v.insert("PORT", "eighty");
        v.insert("LOG_FORMAT", "xml");
        v.insert("GOOGLE_JWKS_URL", "not a url");
        let msg = problems(&v);
        for name in [
            "DATABASE_URL",
            "WEB_ORIGIN",
            "ADMIN_EMAILS",
            "PORT",
            "LOG_FORMAT",
            "GOOGLE_JWKS_URL",
        ] {
            assert!(msg.contains(name), "{name} not named in:\n{msg}");
        }
    }

    #[test]
    fn the_pool_size_is_a_positive_number() {
        let mut v = valid();
        v.insert("DATABASE_MAX_CONNECTIONS", "12");
        assert_eq!(load(&v).unwrap().database_max_connections, 12);
        for bad in ["0", "-1", "many"] {
            v.insert("DATABASE_MAX_CONNECTIONS", bad);
            assert!(problems(&v).contains("DATABASE_MAX_CONNECTIONS"), "{bad}");
        }
    }

    #[test]
    fn blank_values_count_as_missing() {
        let mut v = valid();
        v.insert("GOOGLE_CLIENT_ID", "   ");
        assert!(problems(&v).contains("GOOGLE_CLIENT_ID is missing"));
    }

    fn with_image_storage() -> HashMap<&'static str, &'static str> {
        let mut v = valid();
        v.extend([
            ("R2_ENDPOINT", "https://account.r2.cloudflarestorage.com"),
            ("R2_BUCKET", "shelf-blog"),
            ("R2_ACCESS_KEY_ID", "r2-key-id"),
            ("R2_SECRET_ACCESS_KEY", "r2-secret"),
            (
                "IMAGE_PUBLIC_BASE_URL",
                "https://img.example.test/blog-host",
            ),
        ]);
        v
    }

    #[test]
    fn image_storage_is_all_or_nothing() {
        assert!(load(&valid()).unwrap().image_storage.is_none());
        let mut blank = valid();
        for name in IMAGE_STORAGE_VARS {
            blank.insert(name, "  ");
        }
        assert!(load(&blank).unwrap().image_storage.is_none());

        let storage = load(&with_image_storage()).unwrap().image_storage.unwrap();
        assert_eq!(
            storage.public_base_url.as_str(),
            "https://img.example.test/blog-host/"
        );

        for name in IMAGE_STORAGE_VARS {
            let mut partial = with_image_storage();
            partial.insert(name, "");
            let msg = problems(&partial);
            assert!(msg.contains(&format!("{name} is missing")), "{msg}");
        }
    }

    #[test]
    fn errors_are_reported_exactly_when_a_dsn_is_set() {
        let mut v = valid();
        assert!(load(&v).unwrap().sentry_dsn.is_none());
        v.insert("SENTRY_DSN", "https://public-key@o1.ingest.de.sentry.io/2");
        let on = load(&v).unwrap();
        assert!(on.sentry_dsn.is_some());
        assert!(!format!("{on:?}").contains("public-key"));
        v.insert("SENTRY_DSN", "not a dsn");
        assert!(problems(&v).contains("SENTRY_DSN"));
    }

    #[test]
    fn push_is_on_exactly_when_the_access_token_is_set() {
        let mut v = valid();
        let off = load(&v).unwrap();
        assert!(off.expo_access_token.is_none());
        assert_eq!(off.expo_push_base_url.as_str(), "https://exp.host/");
        v.insert("EXPO_ACCESS_TOKEN", "expo-token-value");
        let on = load(&v).unwrap();
        assert!(on.expo_access_token.is_some());
        assert!(!format!("{on:?}").contains("expo-token-value"));
    }

    #[test]
    fn debug_output_never_contains_secrets() {
        let printed = format!("{:?}", load(&with_image_storage()).unwrap());
        for secret in ["r2-key-id", "r2-secret"] {
            assert!(
                !printed.contains(secret),
                "an image storage secret leaked in Debug output"
            );
        }
        let mut v = valid();
        v.insert("DISCORD_BOT_TOKEN", "bot-token-value");
        let dbg = format!("{:?}", load(&v).unwrap());
        for secret in ["hunter2", "s3cr3t-value", "books-key", "bot-token-value"] {
            assert!(!dbg.contains(secret), "{secret} leaked in Debug output");
        }
    }
}
