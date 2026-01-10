// Utils module

pub mod helper;
pub mod config;

use std::path::PathBuf;

pub fn get_base_path() -> PathBuf {
    PathBuf::from(".")
}
