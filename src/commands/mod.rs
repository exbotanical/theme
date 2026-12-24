pub mod import;
pub mod lab;
pub mod list;
pub mod put;
pub mod render;
pub mod set;
pub mod show;

use std::path::Path;

use crate::engine::config::Config;
use crate::engine::error::Error;
use crate::engine::paths::Dirs;

/// The environment's base directories and the configuration that every command reads.
#[derive(Debug, Clone)]
pub struct Context {
    pub dirs: Dirs,
    pub config: Config,
}

impl Context {
    pub fn load(config: Option<&Path>) -> Result<Self, Error> {
        let dirs = Dirs::from_env()?;
        let config = Config::load(config, &dirs)?;
        Ok(Self { dirs, config })
    }
}
