// Configuration module

use std::collections::HashMap;
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub name: String,
    pub values: HashMap<String, String>,
}

impl Config {
    pub fn new() -> Self {
        Self {
            name: String::from("default"),
            values: HashMap::new(),
        }
    }
}
