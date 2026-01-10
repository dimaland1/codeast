// Helper utilities

use super::config::Config;
use crate::utils::get_base_path;

pub fn do_something() {
    let path = get_base_path();
    println!("Working in: {:?}", path);
}

pub fn with_config(config: &Config) {
    println!("Config loaded");
}
