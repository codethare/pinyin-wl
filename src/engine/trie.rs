use std::collections::{HashMap, VecDeque};
use std::path::Path;

pub struct TrieNode {
    children: HashMap<char, TrieNode>,
    is_end: bool,
    hanzi: Vec<String>,
}

impl TrieNode {
    fn new() -> Self {
        Self {
            children: HashMap::new(),
            is_end: false,
            hanzi: Vec::new(),
        }
    }
}

impl Clone for TrieNode {
    fn clone(&self) -> Self {
        Self {
            children: self.children.clone(),
            is_end: self.is_end,
            hanzi: self.hanzi.clone(),
        }
    }
}

#[derive(Clone)]
pub struct PinyinTrie {
    root: TrieNode,
}

impl PinyinTrie {
    pub fn new() -> Self {
        Self {
            root: TrieNode::new(),
        }
    }

    pub fn from_file(path: &Path) -> anyhow::Result<Self> {
        let mut trie = Self::new();
        trie.load_file(path)?;
        Ok(trie)
    }

    pub fn insert(&mut self, pinyin: &str, hanzi: String) {
        let mut node = &mut self.root;
        for c in pinyin.chars() {
            node = node.children.entry(c).or_insert_with(TrieNode::new);
        }
        node.is_end = true;
        if !node.hanzi.contains(&hanzi) {
            node.hanzi.push(hanzi);
        }
    }

    pub fn load_file(&mut self, path: &Path) -> anyhow::Result<()> {
        let content = std::fs::read_to_string(path)?;
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((pinyin, hanzi)) = line.split_once(' ') {
                self.insert(&pinyin.to_lowercase(), hanzi.trim().to_string());
            }
        }
        tracing::info!("Loaded trie entries");
        Ok(())
    }

    pub fn prefix_search(&self, prefix: &str) -> Vec<String> {
        let mut node = &self.root;
        for c in prefix.chars() {
            match node.children.get(&c) {
                Some(n) => node = n,
                None => return Vec::new(),
            }
        }
        self.collect_hanzi(node)
    }

    fn collect_hanzi(&self, node: &TrieNode) -> Vec<String> {
        let mut results = node.hanzi.clone();
        for child in node.children.values() {
            results.extend(self.collect_hanzi(child));
        }
        results
    }

    pub fn segment(&self, pinyin: &str) -> Vec<(usize, String)> {
        let chars: Vec<char> = pinyin.chars().collect();
        let len = chars.len();
        let mut results = Vec::new();
        let mut used = vec![false; len];

        self.maximum_matching(&chars, &mut used, 0, &mut results);
        self.maximum_matching(&chars, &mut used, 0, &mut results);

        results.sort_by_key(|&(pos, _)| pos);
        results
    }

    fn maximum_matching(
        &self,
        chars: &[char],
        used: &mut Vec<bool>,
        start: usize,
        results: &mut Vec<(usize, String)>,
    ) {
        if start >= chars.len() {
            return;
        }

        let mut end = start;
        let mut longest_match = String::new();

        while end < chars.len() {
            let prefix: String = chars[start..=end].iter().collect();
            if let Some(matches) = self.get_prefix_matches(&prefix) {
                if !matches.is_empty() {
                    longest_match = matches[0].clone();
                }
            }
            end += 1;
        }

        if !longest_match.is_empty() {
            results.push((start, longest_match));
            for i in start..end {
                if i < used.len() {
                    used[i] = true;
                }
            }
        }

        if end < chars.len() {
            self.maximum_matching(chars, used, end, results);
        }
    }

    pub fn get_prefix_matches(&self, prefix: &str) -> Option<Vec<String>> {
        let mut node = &self.root;
        for c in prefix.chars() {
            match node.children.get(&c) {
                Some(n) => node = n,
                None => return None,
            }
        }
        Some(node.hanzi.clone())
    }
}

impl Default for PinyinTrie {
    fn default() -> Self {
        Self::new()
    }
}

pub struct SmartSegmenter {
    trie: PinyinTrie,
}

impl SmartSegmenter {
    pub fn new(trie: PinyinTrie) -> Self {
        Self { trie }
    }

    pub fn segment(&self, pinyin: &str) -> Vec<String> {
        let chars: Vec<char> = pinyin.chars().collect();
        let len = chars.len();
        let mut results = Vec::new();
        let mut i = 0;

        while i < len {
            let mut best_match = String::new();
            let mut best_len = 1;

            for len in 1..=7.min(len - i) {
                let prefix: String = chars[i..i + len].iter().collect();
                if let Some(matches) = self.trie.get_prefix_matches(&prefix) {
                    if !matches.is_empty() {
                        best_match = matches[0].clone();
                        best_len = len;
                    }
                }
            }

            if best_match.is_empty() {
                best_match = chars[i].to_string();
                best_len = 1;
            }

            results.push(best_match);
            i += best_len;
        }

        results
    }

    pub fn lookup(&self, pinyin: &str) -> Vec<String> {
        let segmented = self.segment(pinyin);

        let mut all_hanzi = Vec::new();
        for py in &segmented {
            let matches = self.trie.prefix_search(py);
            all_hanzi.extend(matches);
        }

        if all_hanzi.is_empty() && !segmented.is_empty() {
            all_hanzi.push(segmented.join(""));
        }

        all_hanzi
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trie_insert() {
        let mut trie = PinyinTrie::new();
        trie.insert("zhong", "中国".to_string());
        trie.insert("zhong", "中".to_string());
        trie.insert("guo", "国".to_string());

        assert_eq!(trie.prefix_search("zhong").len(), 2);
        assert_eq!(trie.prefix_search("zh").len(), 2);
        assert_eq!(trie.prefix_search("guo").len(), 1);
    }

    #[test]
    fn test_prefix_search() {
        let mut trie = PinyinTrie::new();
        trie.insert("nihao", "你好".to_string());
        trie.insert("nimen", "你们".to_string());

        assert!(trie.prefix_search("nih").contains(&"你好".to_string()));
    }
}