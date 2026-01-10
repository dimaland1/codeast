// Library root

pub mod utils;

use std::fmt::Display;

pub use crate::utils::helper;
pub use crate::utils::config::Config;

pub fn greet(name: &str) -> String {
    format!("Hello, {}!", name)
}
