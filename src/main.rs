use anyhow::Result;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};
use std::path::Path;
use std::env;

mod engine;
mod wayland;

fn main() -> Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(filter)
        .init();
    
    tracing::info!("pinyin-wl starting...");
    
    let mut conn = wayland::WaylandConnection::new()?;
    tracing::info!("Connected to Wayland");
    
    let dict_path = env::var("PINYIN_DICT")
        .unwrap_or_else(|_| "dict/dict.txt".to_string());
    
    if Path::new(&dict_path).exists() {
        conn.load_dict(Path::new(&dict_path))?;
        tracing::info!("Loaded dictionary from {}", dict_path);
    } else {
        tracing::warn!("Dictionary not found: {}", dict_path);
    }
    
    conn.toggle_mode();
    
    tracing::info!("Waiting for input events...");
    
    while conn.state.running {
        conn.roundtrip()?;
        conn.flush()?;
    }
    
    Ok(())
}