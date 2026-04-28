use std::collections::HashMap;
use std::path::Path;

pub struct DictLoader {
    pinyin_to_hanzi: HashMap<String, Vec<String>>,
}

impl DictLoader {
    pub fn new() -> Self {
        Self {
            pinyin_to_hanzi: HashMap::new(),
        }
    }
    
    pub fn load_file(&mut self, path: &Path) -> anyhow::Result<()> {
        let content = std::fs::read_to_string(path)?;
        
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            
            let mut parts = line.splitn(2, ' ');
            if let (Some(pinyin), Some(hanzi)) = (parts.next(), parts.next()) {
                let pinyin = pinyin.trim().to_lowercase();
                let hanzi = hanzi.trim().to_string();
                
                self.pinyin_to_hanzi
                    .entry(pinyin)
                    .or_insert_with(Vec::new)
                    .push(hanzi);
            }
        }
        
        tracing::info!("Loaded {} pinyin entries", self.pinyin_to_hanzi.len());
        Ok(())
    }
    
    pub fn lookup(&self, pinyin: &str) -> Vec<&str> {
        self.pinyin_to_hanzi
            .get(pinyin)
            .map(|v| v.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default()
    }
}