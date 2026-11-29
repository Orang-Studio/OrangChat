use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NameFontDefinition {
    pub slug: String,
    pub label: String,
    #[serde(default)]
    pub group: Option<String>,
    pub css_family: String,
    #[serde(default)]
    pub android_family: Option<String>,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub css_url: Option<String>,
}

#[derive(Deserialize)]
struct CatalogFile {
    fonts: Vec<NameFontDefinition>,
}

pub struct NameFontCatalog {
    fonts: Vec<NameFontDefinition>,
    rev: String,
}

impl NameFontCatalog {
    pub fn load(path: &str) -> Self {
        let raw = match std::fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(err) => {
                tracing::warn!(%path, %err, "name font catalog missing; names stay unstyled");
                return NameFontCatalog { fonts: Vec::new(), rev: "0".into() };
            }
        };
        let parsed: CatalogFile = match serde_json::from_str(&raw) {
            Ok(parsed) => parsed,
            Err(err) => {
                tracing::error!(%path, %err, "name font catalog is invalid; serving none");
                return NameFontCatalog { fonts: Vec::new(), rev: "0".into() };
            }
        };
        let rev = hex::encode(Sha256::digest(raw.as_bytes()))[..12].to_string();
        tracing::info!(%path, %rev, count = parsed.fonts.len(), "loaded name font catalog");
        NameFontCatalog { fonts: parsed.fonts, rev }
    }

    pub fn rev(&self) -> &str {
        &self.rev
    }

    pub fn fonts(&self) -> &[NameFontDefinition] {
        &self.fonts
    }

    pub fn has(&self, slug: &str) -> bool {
        self.fonts.iter().any(|f| f.slug == slug)
    }
}