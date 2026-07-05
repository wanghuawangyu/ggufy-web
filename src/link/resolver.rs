use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct LinkResolver {
    link_dir: PathBuf,
}

impl LinkResolver {
    pub fn new(link_dir: PathBuf) -> Self {
        LinkResolver { link_dir }
    }

    pub fn clean_alias(&self, alias: &str) -> String {
        let mut cleaned: String = alias
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
            .collect();
        if !cleaned.ends_with(".gguf") {
            cleaned.push_str(".gguf");
        }
        cleaned
    }

    pub fn resolve_path(&self, alias: &str) -> PathBuf {
        let cleaned = self.clean_alias(alias);
        self.link_dir.join(cleaned)
    }
}