//! Configure `tracing-subscriber` from [`mp_config`].
//!
//! The main entry point is [`TracingConfig`]. Load it from a normal
//! [`mp_config::Config`] and call [`TracingConfig::init`] once during
//! application startup.

use mp_config::{Config, ConfigProperties, FromConfigValue};
use std::error::Error as StdError;
use std::fmt;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::ParseError;
use tracing_subscriber::fmt::format::FmtSpan;

/// Result type returned by this crate.
pub type Result<T> = std::result::Result<T, TracingConfigError>;

/// Logging format used by [`TracingConfig`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LoggingFormat {
    /// Concise single-line human-readable output.
    #[default]
    Compact,
    /// Full human-readable output.
    Full,
    /// Pretty multiline human-readable output.
    Pretty,
    /// JSON output for log collectors.
    Json,
}

impl FromConfigValue for LoggingFormat {
    fn from_config_value(value: &str) -> std::result::Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "compact" => Ok(Self::Compact),
            "full" => Ok(Self::Full),
            "pretty" => Ok(Self::Pretty),
            "json" => Ok(Self::Json),
            other => Err(format!(
                "unsupported logging format `{other}`; expected compact, full, pretty, or json"
            )),
        }
    }
}

/// `tracing-subscriber` configuration loaded from `mp-config`.
#[derive(Debug, Clone, ConfigProperties, PartialEq, Eq)]
#[config(prefix = "logging", rename_all = "kebab-case")]
pub struct TracingConfig {
    /// Whether logging should be initialized.
    #[config(default = "true")]
    pub enabled: bool,
    /// EnvFilter directive string, for example `info,my_app=debug`.
    #[config(default = "info")]
    pub filter: String,
    /// Output format.
    #[config(default = "compact")]
    pub format: LoggingFormat,
    /// Include tracing targets in formatted output.
    #[config(default = "true")]
    pub target: bool,
    /// Include event levels in formatted output.
    #[config(default = "true")]
    pub level: bool,
    /// Include thread IDs in formatted output.
    #[config(default = "false")]
    pub thread_ids: bool,
    /// Include thread names in formatted output.
    #[config(default = "false")]
    pub thread_names: bool,
    /// Include source file names in formatted output.
    #[config(default = "false")]
    pub file: bool,
    /// Include source line numbers in formatted output.
    #[config(default = "false")]
    pub line_number: bool,
    /// Use ANSI colours in formatted output.
    #[config(default = "true")]
    pub ansi: bool,
    /// Sanitize ANSI control characters in formatted output.
    #[config(default = "true")]
    pub ansi_sanitization: bool,
    /// Include timestamps in formatted output.
    #[config(default = "true")]
    pub time: bool,
    /// Emit span lifecycle events.
    #[config(default = "none")]
    pub span_events: SpanEvents,
}

impl TracingConfig {
    /// Loads logging config from the default `logging` prefix.
    pub fn from_config(config: &Config) -> Result<Self> {
        <Self as ConfigProperties>::from_config(config).map_err(TracingConfigError::Config)
    }

    /// Loads logging config from a custom prefix.
    pub fn from_config_prefix(config: &Config, prefix: &str) -> Result<Self> {
        <Self as ConfigProperties>::from_config_prefix(config, prefix)
            .map_err(TracingConfigError::Config)
    }

    /// Builds the configured [`EnvFilter`].
    pub fn env_filter(&self) -> Result<EnvFilter> {
        self.filter
            .parse::<EnvFilter>()
            .map_err(TracingConfigError::Filter)
    }

    /// Initializes the global tracing subscriber.
    ///
    /// If `enabled` is `false`, this returns `Ok(())` without installing a
    /// subscriber.
    pub fn init(&self) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }

        let env_filter = self.env_filter()?;
        let base = tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_target(self.target)
            .with_level(self.level)
            .with_thread_ids(self.thread_ids)
            .with_thread_names(self.thread_names)
            .with_file(self.file)
            .with_line_number(self.line_number)
            .with_ansi(self.ansi)
            .with_ansi_sanitization(self.ansi_sanitization)
            .with_span_events(self.span_events.into_fmt_span());

        if self.time {
            match self.format {
                LoggingFormat::Compact => base.compact().try_init(),
                LoggingFormat::Full => base.try_init(),
                LoggingFormat::Pretty => base.pretty().try_init(),
                LoggingFormat::Json => base.json().try_init(),
            }
        } else {
            let base = base.without_time();
            match self.format {
                LoggingFormat::Compact => base.compact().try_init(),
                LoggingFormat::Full => base.try_init(),
                LoggingFormat::Pretty => base.pretty().try_init(),
                LoggingFormat::Json => base.json().try_init(),
            }
        }
        .map_err(TracingConfigError::Init)
    }
}

/// Span lifecycle events emitted by formatted subscribers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpanEvents {
    /// Do not emit synthetic span lifecycle events.
    #[default]
    None,
    /// Emit an event when a span is created.
    New,
    /// Emit an event when a span is entered.
    Enter,
    /// Emit an event when a span is exited.
    Exit,
    /// Emit an event when a span is closed.
    Close,
    /// Emit all span lifecycle events.
    Full,
}

impl SpanEvents {
    fn into_fmt_span(self) -> FmtSpan {
        match self {
            Self::None => FmtSpan::NONE,
            Self::New => FmtSpan::NEW,
            Self::Enter => FmtSpan::ENTER,
            Self::Exit => FmtSpan::EXIT,
            Self::Close => FmtSpan::CLOSE,
            Self::Full => FmtSpan::FULL,
        }
    }
}

impl FromConfigValue for SpanEvents {
    fn from_config_value(value: &str) -> std::result::Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "none" => Ok(Self::None),
            "new" => Ok(Self::New),
            "enter" => Ok(Self::Enter),
            "exit" => Ok(Self::Exit),
            "close" => Ok(Self::Close),
            "full" => Ok(Self::Full),
            other => Err(format!(
                "unsupported span events value `{other}`; expected none, new, enter, exit, close, or full"
            )),
        }
    }
}

/// Error returned while loading or installing tracing configuration.
#[derive(Debug)]
pub enum TracingConfigError {
    /// The `mp-config` values could not be loaded.
    Config(mp_config::ConfigError),
    /// The configured filter directive was invalid.
    Filter(ParseError),
    /// A global tracing subscriber was already installed.
    Init(Box<dyn StdError + Send + Sync>),
}

impl fmt::Display for TracingConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(error) => write!(formatter, "failed to load tracing config: {error}"),
            Self::Filter(error) => write!(formatter, "failed to parse tracing filter: {error}"),
            Self::Init(error) => write!(formatter, "failed to initialize tracing: {error}"),
        }
    }
}

impl StdError for TracingConfigError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Config(error) => Some(error),
            Self::Filter(error) => Some(error),
            Self::Init(error) => Some(error.as_ref()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mp_config::{Config, MapSource};

    #[test]
    fn loads_defaults_when_logging_section_is_absent() {
        let config = Config::builder().build();

        let logging = TracingConfig::from_config(&config).unwrap();

        assert_eq!(
            logging,
            TracingConfig {
                enabled: true,
                filter: "info".to_owned(),
                format: LoggingFormat::Compact,
                target: true,
                level: true,
                thread_ids: false,
                thread_names: false,
                file: false,
                line_number: false,
                ansi: true,
                ansi_sanitization: true,
                time: true,
                span_events: SpanEvents::None,
            }
        );
    }

    #[test]
    fn loads_custom_logging_config() {
        let config = Config::builder()
            .add_source(
                MapSource::new("defaults", 100)
                    .with("logging.enabled", "true")
                    .with("logging.filter", "debug,hyper=info")
                    .with("logging.format", "json")
                    .with("logging.target", "false")
                    .with("logging.level", "false")
                    .with("logging.thread-ids", "true")
                    .with("logging.thread-names", "true")
                    .with("logging.file", "true")
                    .with("logging.line-number", "true")
                    .with("logging.ansi", "false")
                    .with("logging.ansi-sanitization", "false")
                    .with("logging.time", "false")
                    .with("logging.span-events", "close"),
            )
            .build();

        let logging = TracingConfig::from_config(&config).unwrap();

        assert_eq!(logging.filter, "debug,hyper=info");
        assert_eq!(logging.format, LoggingFormat::Json);
        assert!(!logging.target);
        assert!(!logging.level);
        assert!(logging.thread_ids);
        assert!(logging.thread_names);
        assert!(logging.file);
        assert!(logging.line_number);
        assert!(!logging.ansi);
        assert!(!logging.ansi_sanitization);
        assert!(!logging.time);
        assert_eq!(logging.span_events, SpanEvents::Close);
        logging.env_filter().unwrap();
    }

    #[test]
    fn supports_custom_prefixes() {
        let config = Config::builder()
            .add_source(MapSource::new("defaults", 100).with("observability.format", "pretty"))
            .build();

        let logging = TracingConfig::from_config_prefix(&config, "observability").unwrap();

        assert_eq!(logging.format, LoggingFormat::Pretty);
    }

    #[test]
    fn rejects_unknown_formats() {
        let error = LoggingFormat::from_config_value("xml").unwrap_err();

        assert!(error.contains("unsupported logging format"));
    }

    #[test]
    fn reports_invalid_filters() {
        let config = Config::builder()
            .add_source(MapSource::new("defaults", 100).with("logging.filter", "app=verbose"))
            .build();
        let logging = TracingConfig::from_config(&config).unwrap();

        let error = logging.env_filter().unwrap_err();

        assert!(matches!(error, TracingConfigError::Filter(_)));
    }

    #[test]
    fn disabled_init_is_a_noop() {
        let config = Config::builder()
            .add_source(MapSource::new("defaults", 100).with("logging.enabled", "false"))
            .build();
        let logging = TracingConfig::from_config(&config).unwrap();

        logging.init().unwrap();
    }
}
