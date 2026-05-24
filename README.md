# mp-config-tracing

`mp-config-tracing` configures `tracing-subscriber` from `mp-config`.

```toml
[logging]
enabled = true
filter = "info,mp_playground=debug"
format = "compact"
target = true
level = true
thread-ids = false
thread-names = false
file = false
line-number = false
ansi = true
ansi-sanitization = true
time = true
```

```rust
use mp_config::Config;
use mp_config_tracing::TracingConfig;

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let config = Config::default_toml_sources()?;
TracingConfig::from_config(&config)?.init()?;
# Ok(())
# }
```

The default prefix is `logging`. Use `from_config_prefix` when an application
wants a different section.
