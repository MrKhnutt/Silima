//! YAML configuration schema, persistence, and startup recovery.
//!
//! The application reads `config.yaml` from its working directory, resolves YAML merge keys, and
//! deserializes the result into typed configuration structures. Missing required credentials
//! invoke first-time setup; unreadable or malformed configurations may be regenerated from the
//! embedded default template. Some schema fields describe planned governance behavior rather than
//! currently enforced settings.

#![allow(clippy::needless_return)]

use serde::{Deserialize, Serialize};
use yaml_serde::{Value as yamlValue};

use super::error::{SilError, ErrorCode};
use crate::networking::setup;

// derive generates trait implementations. Serde's rename_all maps snake_case Rust fields to
// kebab-case YAML keys; an explicit serde rename overrides that mapping.
/// Server identity and shared administrator credentials.
#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct AdminOptions {
    /// Configured instance name used for local service discovery.
    pub name    :   String,
    /// Stored Argon2 password verifier; not the administrator's plaintext password.
    pub password:   String,
    /// Whether authenticated administrators' browsers may check GitHub for new releases.
    #[serde(default = "default_check_for_updates")]
    pub check_for_updates: bool,
}

/// Keeps existing configuration files valid when the new setting is absent.
fn default_check_for_updates() -> bool {
    true
}

/// Optional SVG asset standardization and optimization settings.
#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct Svg {
    /// Element properties such as size, color, opacity, and precision.
    elements        : yamlValue,
    /// Metadata removal and comment stripping options for asset processing.
    optimization    : yamlValue,
}

/// Filesystem locations used by logging and the asset utilities.
#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct Paths {
    /// Base directory for generated session logs and saved files.
    pub saves   : String,
    /// Directory settings consumed by the asset utility.
    pub dir     : yamlValue,
    /// File naming settings, including the asset manifest.
    pub files   : yamlValue,
}

/// Gameplay settings shared across gamemodes, independent of the active mode.
#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct Gamestate {
    /// Maximum number of entries included in a poll report.
    pub poll_actions    : usize,
    /// RetroArch button hold duration in milliseconds.
    pub ms_input        : u64,
    /// Base governance session duration for planned gamemode elections.
    pub govern_session_length : usize,
    /// Exponential Scaler for endpoint governments
    pub power_input_scale: f64,
    /// Multiplictive scaler for client based governments
    pub user_scale_up   : u32,
    /// Multiplictive scaler for client based governments
    pub user_scale_down : u32,
}

/// Per-gamemode defaults declared in the YAML schema.
#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct ServerOptions {
    /// Interval between input-selection cycles, in milliseconds.
    pub voting_period   : u64,

    /// Whether the mode is eligible for planned student gamemode elections.
    pub votable                 : bool,
    /// Whether the eligible mode is enabled for the planned election.
    pub vote_active             : bool,
    
    /// Whether the mode is intended to use a shortened governance session.
    pub fractional_session      : bool,
    /// Divisor for the planned shortened session; fractional values are supported.
    pub fractional_length       : f64,

    /// Configured polling preference, currently included in administrator snapshots.
    pub polling         : bool,
}

/// Default settings for each gamemode and the initial mode identifier.
#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct GamemodeDefaults {
    /// Democracy mode configuration.
    pub democracy_defaults  : ServerOptions,    // 0
    /// Anarchy mode configuration.
    pub anarchy_defaults    : ServerOptions,    // 1
    /// Paused mode configuration.
    pub pause_defaults      : ServerOptions,    // 2
    /// Sortition mode configuration.
    pub sortition_defaults  : ServerOptions,    // 3
    /// Hegemony mode configuration.
    pub hegemony_defaults   : ServerOptions,    // 4
    /// Heterodoxy mode configuration.
    pub heterodoxy_defaults : ServerOptions,    // 5
    /// Polyarchy mode configuration.
    pub polyarchy_defaults  : ServerOptions,    // 6
    /// Isocracy mode configuration.
    pub isocracy_defaults   : ServerOptions,    // 7
    /// Meritocracy mode configuration.
    pub meritocracy_defaults  : ServerOptions,  // 8

    /// Numeric gamemode identifier used to initialize the watch channel.
    pub initial_state       : usize,
}

/// Complete deserialized application configuration.
#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct Config {
    /// Server identity and password verifier.
    pub administration  : AdminOptions,
    /// Asset standardization configuration.
    pub svg             : Svg,
    /// Configured save and asset locations.
    pub paths           : Paths,
    /// Gameplay settings common to all modes.
    pub gamestate       : Gamestate,
    /// Mode-specific settings mapped from the YAML `gamemode-defaults` key.
    #[serde(rename = "gamemode-defaults")]
    pub gamemodeDefaults: GamemodeDefaults,
}

/// Location of the working configuration relative to the current directory.
const CONFIG_PATH: &str = "./config.yaml";
/// Default YAML template embedded into the executable at compile time.
// include_str! embeds the default file contents in the executable at compile time. It does not
// require that template file to exist at runtime.
const DEFAULT_CONFIG: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/default-files/config.default.yaml"
));

/// Writes a fresh copy of the embedded default configuration.
///
/// # Errors
///
/// Returns the filesystem error if the configuration cannot be written.
fn remakeYaml() -> Result<(), std::io::Error> {
    match std::fs::write(CONFIG_PATH, DEFAULT_CONFIG) {
        Ok(_) => { return Ok(()); }
        Err(e) => { return Err(e); }
    };
}
/// Attempts to rename the invalid configuration to `config.yaml.broken`, then writes the default
/// template.
///
/// The rename result is currently ignored; successful regeneration does not prove a backup was
/// created.
///
/// # Errors
///
/// Returns the error from writing the replacement configuration.
fn corruptedYaml() -> Result<(), std::io::Error> {
    // let _ explicitly discards the Result. A failed rename does not stop the subsequent
    // replacement write.
    let _ = std::fs::rename(
        CONFIG_PATH,
        "./config.yaml.broken"
    );

    match std::fs::write(CONFIG_PATH, DEFAULT_CONFIG) {
        Ok(_) => { return Ok(()); }
        Err(e) => { return Err(e); }
    };
}
/// Handles recognized configuration error codes by regenerating or replacing the YAML file.
///
/// # Errors
///
/// Returns a recovery error when writing defaults fails or the supplied error code is not
/// recognized.
pub fn yamlCodeReader(e: SilError) -> Result<(), SilError> {
    // In match patterns, a..=b includes both endpoints. Each arm must produce or return the
    // appropriate Result; _ catches anything not matched above.
    match e.code as u16 {
        500 => {
            // log new generation
            match remakeYaml() {
                Ok(_) => {return Ok(())}
                Err(e) => { return Err(SilError{
                    code: ErrorCode::YAMLNoGenerate.into(),
                    description: "Unable to generate config".into(),
                    source: Some(Box::new(e)),
                })}
            }
        }
        501..=503 => {
            match corruptedYaml() {
                //todo log rename/generation
                Ok(_) => {return Ok(())}
                Err(e) => { return Err(SilError{
                    code: ErrorCode::YAMLNoRename.into(),
                    description: "Unable to generate config".into(),
                    source: Some(Box::new(e)),
                })}
            }
        }
        520..=521 => {
            match corruptedYaml() {
                //todo log rename/generation
                Ok(_) => {return Ok(())}
                Err(e) => { return Err(SilError{
                    code: ErrorCode::YAMLNoRename.into(),
                    description: "Unable to generate config".into(),
                    source: Some(Box::new(e)),
                })}
            }
        }
        _ => {
            return Err(SilError { 
                code: ErrorCode::InvalidOperation.into(), 
                description: "Unknown error code sent to YamlCodeReader".into(), 
                source: None 
            })}
    }
}
/// Reads, parses, resolves YAML merge keys, and deserializes the configuration without checking
/// credentials.
///
/// # Errors
///
/// Returns a `SilError` identifying the read, parse, merge, or schema-deserialization stage that
/// failed.
pub(crate) fn YamlReader () -> Result<Config, SilError> {
        // read_to_string returns Result<String, io::Error>. Match extracts the file text on Ok, or
        // wraps the original error in SilError and returns from the function on Err.
        let configText =  match std::fs::read_to_string(CONFIG_PATH) {
            Ok(result) => { result }
            Err(e) => { 
                return Err(SilError { 
                    code: ErrorCode::YAMLFind.into(), 
                    description: "YAML find error".into(), 
                    source: Some(Box::new(e)),
                })
            }
        };

    // Parse into an intermediate YAML value first so YAML merge keys can be resolved before
    // deserializing into the typed Config struct.
    let mut yamlValue: yaml_serde::Value =
        match yaml_serde::from_str(&configText) {
            Ok(result) => { result }
            Err(e) => { 
                return Err(SilError {  
                    code: ErrorCode::YAMLParse.into(), 
                    description: "YAML parse error".into(), 
                    source: Some(Box::new(e)),
                })
            }
        };

    match yamlValue.apply_merge() {
        Ok(result) => { result }
            Err(e) => { 
                return Err(SilError {  
                    code: ErrorCode::YAMLMerge.into(), 
                    description: "YAML merge error".into(), 
                    source: Some(Box::new(e)),
                })
            }
    };
    // The type annotation tells Serde what to deserialize into. from_value takes ownership of
    // yamlValue rather than borrowing it.
    let yamlConfig: Config =
        match yaml_serde::from_value(yamlValue) {
        Ok(result) => { result }
            Err(e) => { 
                return Err(SilError {  
                    code: ErrorCode::YAMLConfig.into(), 
                    description: format!("YAML config error: {e}").into(), 
                    source: Some(Box::new(e)),
                })
            }
    };
    Ok(yamlConfig)
}

/// Loads the typed configuration and checks that the server name, password verifier, and save
/// path are present.
///
/// This is a presence check rather than comprehensive semantic validation.
///
/// # Errors
///
/// Returns configuration read errors or `CredentialsIncomplete` when a required field is empty.
pub async fn readYaml() -> Result<Config, SilError> {
    let mut cfg: Config;
    loop {
        match YamlReader() {
            Ok(config) => { cfg = config; break; }
            Err(e) => {
                return Err(e)
            }
        }
    }
    if (
        cfg.administration.name.is_empty()       ||
        cfg.administration.password.is_empty()   ||
        cfg.paths.saves.is_empty()
    ) {
        return Err( SilError {
            code: ErrorCode::CredentialsIncomplete.into(),
            description: "Initial Credentials not set".into(),
            source: None,
        })
    }
    Ok(cfg)
}
/// Serializes the supplied configuration and writes it to the working YAML file.
///
/// # Errors
///
/// Returns a `SilError` if serialization or writing fails.
pub fn writeYaml(config: &Config) -> Result<(), SilError> {
    let yamlText = match yaml_serde::to_string(config) {
        Ok(result) => { result }
        Err(e) => { 
            return Err(SilError {  
                code: ErrorCode::YAMLSerialize.into(), 
                description: "YAML serialization error".into(), 
                source: Some(Box::new(e)),
            })
        }
    };
    match std::fs::write(CONFIG_PATH, yamlText) {
        Ok(result) => { result }
        Err(e) => { 
            return Err(SilError {  
                code: ErrorCode::YAMLWrite.into(), 
                description: "YAML Write error".into(), 
                source: Some(Box::new(e)),
            })
        }
    };

    Ok(())
}

/// Loads or recovers the configuration before session startup.
///
/// Attempts recovery up to ten times, invoking local first-time setup for incomplete credentials
/// and otherwise applying `yamlCodeReader`. A final read determines whether configuration is
/// ready.
///
/// # Errors
///
/// Returns an unrecoverable regeneration error or the final configuration validation error.
pub async fn initializeConfig() -> Result<Config, SilError> {
    const MAX_RECOVERY_ATTEMPTS: usize = 10;

    // The range uses an exclusive upper bound; _ discards the iteration counter because only the
    // number of attempts matters.
    for _ in 0..MAX_RECOVERY_ATTEMPTS {
        match readYaml().await {
            Ok(config) => return Ok(config),

            Err(e) => {
                eprintln!("{e}");

                if e.code == ErrorCode::CredentialsIncomplete as u16 {
                    setup::initial_Startup().await;
                } else {
                    // Unlike unwrap(), ? propagates an Err back to the caller without panicking.
                    // Here it aborts recovery if the replacement configuration cannot be created.
                    yamlCodeReader(e)?;
                }
            }
        }
    }

    // Final validation following the last recovery attempt
    readYaml().await
}