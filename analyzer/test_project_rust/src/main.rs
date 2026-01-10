// Test Rust file with various import styles

mod utils;

use std::collections::HashMap;
use std::io::{Read, Write};

use crate::utils::helper;
use crate::utils::config::Config;

use serde::{Serialize, Deserialize};
use wasm_bindgen::prelude::*;

fn main() {
    let config = Config::new();
    helper::do_something();
    println!("Hello, world!");
}
