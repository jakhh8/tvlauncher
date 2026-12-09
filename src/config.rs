use std::collections::HashMap;

use serde::Deserialize;

use crate::elements::{FileUri, Menu};

#[derive(Debug, Deserialize, Clone)]
pub struct ConfigFile {
    #[serde(flatten)]
    pub config: Config,
    pub default_menu: String,
    pub menus: HashMap<String, Menu>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub background: FileUri,
    pub titles_enabled: bool,
}
