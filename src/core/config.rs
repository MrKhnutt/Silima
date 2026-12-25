use serde::{Deserialize, Serialize};
use yaml_serde::{Value as yamlValue};

use super::error::{SilError, ErrorCode};
use crate::networking::setup;

#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct AdminOptions {
    pub name    :   String,
    pub password:   String,
}
#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct SVG {
    elements        : yamlValue,
    optimization    : yamlValue,
}

#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct Paths {
    pub saves   : String,
    pub dir     : yamlValue,
    pub files   : yamlValue,
}

#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct ServerOptions {
    pub ms_input        : u64,
    pub voting_period   : u64,
    pub poll_actions    : usize,
    pub polling         : bool,
    pub paused          : bool,
}

#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct GamemodeDefaults {
    pub democracy_defaults  : ServerOptions,    // 0
    pub anarchy_defaults    : ServerOptions,    // 1
    pub pause_defaults      : ServerOptions,    // 2
    pub sortition_defaults  : ServerOptions,    // 3
    pub hegemony_defaults   : ServerOptions,    // 4
    pub heterodoxy_defaults : ServerOptions,    // 5
    pub polyarchy_defaults  : ServerOptions,    // 6
    pub isocracy_defaults   : ServerOptions,    // 7
    pub meritocracy_defaults  : ServerOptions,  // 8

    pub initial_state       : usize,
}

#[derive(serde::Deserialize, Serialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub struct Config {
    pub administration  : AdminOptions,
    pub svg             : SVG,
    pub paths           : Paths,
    #[serde(rename = "gamemode-defaults")]
    pub gamemodeDefaults: GamemodeDefaults,
}

const CONFIG_PATH: &str = "./config.yaml";
const DEFAULT_CONFIG: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/default-files/config.default.yaml"
));

fn remakeYaml() -> Result<(), std::io::Error> {
    match std::fs::write(CONFIG_PATH, DEFAULT_CONFIG) {
        Ok(_) => { return Ok(()); }
        Err(e) => { return Err(e); }
    };
}
fn corruptedYaml() -> Result<(), std::io::Error> {
    let _ = std::fs::rename(
        CONFIG_PATH,
        "./config.yaml.broken"
    );

    match std::fs::write(CONFIG_PATH, DEFAULT_CONFIG) {
        Ok(_) => { return Ok(()); }
        Err(e) => { return Err(e); }
    };
}
pub fn yamlCodeReader(e: SilError) -> Result<(), SilError> {
    match e.code as u16 {
        500 => {
            // log new generation
            match remakeYaml() {
                Ok(_) => {return Ok(())}
                Err(e) => { return Err(SilError{
                    code: ErrorCode::YAMLNoGenerate,
                    description: "Unable to generate config",
                    source: Some(Box::new(e)),
                })}
            }
        }
        501..=503 => {
            match corruptedYaml() {
                //todo log rename/generation
                Ok(_) => {return Ok(())}
                Err(e) => { return Err(SilError{
                    code: ErrorCode::YAMLNoRename,
                    description: "Unable to generate config",
                    source: Some(Box::new(e)),
                })}
            }
        }
        520..=521 => {
            match corruptedYaml() {
                //todo log rename/generation
                Ok(_) => {return Ok(())}
                Err(e) => { return Err(SilError{
                    code: ErrorCode::YAMLNoRename,
                    description: "Unable to generate config",
                    source: Some(Box::new(e)),
                })}
            }
        }
        _ => {
            return Err(SilError { 
                code: ErrorCode::InvalidOperation, 
                description: "Unknown error code sent to YamlCodeReader", 
                source: None 
            })}
    }
}
pub(crate) fn YamlReader () -> Result<Config, SilError> {
        let configText =  match std::fs::read_to_string(CONFIG_PATH) {
            Ok(result) => { result }
            Err(e) => { 
                return Err(SilError { 
                    code: ErrorCode::YAMLFind, 
                    description: "YAML find error", 
                    source: Some(Box::new(e)),
                })
            }
        };

    let mut yamlValue: yaml_serde::Value =
        match yaml_serde::from_str(&configText) {
            Ok(result) => { result }
            Err(e) => { 
                return Err(SilError {  
                    code: ErrorCode::YAMLParse, 
                    description: "YAML parse error", 
                    source: Some(Box::new(e)),
                })
            }
        };

    let _ = match yamlValue.apply_merge() {
        Ok(result) => { result }
            Err(e) => { 
                return Err(SilError {  
                    code: ErrorCode::YAMLMerge, 
                    description: "YAML merge error", 
                    source: Some(Box::new(e)),
                })
            }
    };
    let yamlConfig: Config =
        match yaml_serde::from_value(yamlValue) {
        Ok(result) => { result }
            Err(e) => { 
                return Err(SilError {  
                    code: ErrorCode::YAMLConfig, 
                    description: "YAML config error", 
                    source: Some(Box::new(e)),
                })
            }
    };
    Ok(yamlConfig)
}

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
            code: ErrorCode::CredentialsIncomplete,
            description: "Initial Credentials not set",
            source: None,
        })
    }
    Ok(cfg)
}
pub fn writeYaml(config: &Config) -> Result<(), SilError> {
    let yamlText = match yaml_serde::to_string(config) {
        Ok(result) => { result }
        Err(e) => { 
            return Err(SilError {  
                code: ErrorCode::YAMLSerialize, 
                description: "YAML serialization error", 
                source: Some(Box::new(e)),
            })
        }
    };
    let _ = match std::fs::write(CONFIG_PATH, yamlText) {
        Ok(result) => { result }
        Err(e) => { 
            return Err(SilError {  
                code: ErrorCode::YAMLWrite, 
                description: "YAML Write error", 
                source: Some(Box::new(e)),
            })
        }
    };

    Ok(())
}
