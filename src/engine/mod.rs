pub mod trie;

pub use trie::{PinyinTrie, SmartSegmenter};

use std::path::Path;
use std::sync::Mutex;

pub struct Dict {
    trie: PinyinTrie,
    segmenter: Mutex<SmartSegmenter>,
    enabled: bool,
}

impl Dict {
    pub fn new() -> Self {
        let trie = PinyinTrie::new();
        let segmenter = SmartSegmenter::new(trie.clone());
        Self {
            trie,
            segmenter: Mutex::new(segmenter),
            enabled: true,
        }
    }

    pub fn load(&mut self, path: &Path) -> anyhow::Result<()> {
        self.trie.load_file(path)?;
        *self.segmenter.lock().unwrap() = SmartSegmenter::new(self.trie.clone());
        tracing::info!("Dictionary loaded");
        Ok(())
    }

    pub fn lookup(&self, pinyin: &str) -> Vec<String> {
        if !self.enabled {
            return Vec::new();
        }

        let pinyin = pinyin.to_lowercase();

        if let Some(matches) = self.trie.get_prefix_matches(&pinyin) {
            if !matches.is_empty() {
                return matches;
            }
        }

        let segmenter = self.segmenter.lock().unwrap();
        segmenter.lookup(&pinyin)
    }

    pub fn prefix_search(&self, prefix: &str) -> Vec<String> {
        if !self.enabled {
            return Vec::new();
        }
        self.trie.prefix_search(&prefix.to_lowercase())
    }

    pub fn segment(&self, pinyin: &str) -> Vec<String> {
        let segmenter = self.segmenter.lock().unwrap();
        segmenter.segment(&pinyin.to_lowercase())
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
    }
}

impl Default for Dict {
    fn default() -> Self {
        Self::new()
    }
}