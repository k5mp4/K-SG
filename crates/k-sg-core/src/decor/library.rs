//! Brushes and profiles that stay with the user instead of a document. A file
//! with exported brushes has the same form.
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LibraryBrush {
    pub brush: Arc<Brush>,
    #[serde(default)]
    pub category: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
}
/// A curve over the length of a path, under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub ramp: Ramp,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Library {
    #[serde(rename = "ksg_brushes")]
    version: u32,
    #[serde(default)]
    pub brushes: Vec<LibraryBrush>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    /// Keys of presets marked as favorites.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starred: Vec<String>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            version: 1,
            brushes: vec![],
            profiles: vec![],
            starred: vec![],
        }
    }
}
impl Library {
    pub const MANY: usize = 1000;

    pub fn encode(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn decode(data: &str) -> Result<Self, String> {
        let all: Self =
            serde_json::from_str(data).map_err(|_| "K-SG のブラシのファイルではありません")?;
        let text = |s: &str| s.len() <= 256;
        let valid = all.version == 1
            && all.brushes.len() <= Self::MANY
            && all.profiles.len() <= Self::MANY
            && all.starred.len() <= Self::MANY
            && all
                .brushes
                .iter()
                .all(|b| b.brush.valid() && text(&b.category))
            && all.profiles.iter().all(|p| p.ramp.valid() && text(&p.name));
        if valid {
            Ok(all)
        } else {
            Err("ブラシのファイルのデータが正しくありません".into())
        }
    }
    /// Keep a brush. The same artwork is not kept twice under one name.
    pub fn add(&mut self, brush: &Arc<Brush>, category: &str) -> Result<usize, &'static str> {
        let known = self
            .brushes
            .iter()
            .position(|b| b.brush.same(brush) && b.brush.name == brush.name);
        if let Some(k) = known {
            return Ok(k);
        }
        if self.brushes.len() >= Self::MANY {
            return Err("ブラシは1000個まで保存できます");
        }
        let mut brush = brush.clone();
        if brush.kept || brush.origin.is_some() {
            let b = Arc::make_mut(&mut brush);
            b.kept = false;
            b.origin = None
        }
        self.brushes.push(LibraryBrush {
            brush,
            category: category.trim().chars().take(60).collect(),
            favorite: false,
        });
        Ok(self.brushes.len() - 1)
    }
    pub fn rename(&mut self, k: usize, name: &str) {
        let name: String = name.trim().chars().take(60).collect();
        if let Some(b) = self.brushes.get_mut(k).filter(|_| !name.is_empty()) {
            Arc::make_mut(&mut b.brush).name = name
        }
    }
    pub fn duplicate(&mut self, k: usize) {
        if let Some(b) = self.brushes.get(k).cloned()
            && self.brushes.len() < Self::MANY
        {
            let mut b = b;
            let name: String = b.brush.name.chars().take(55).collect();
            Arc::make_mut(&mut b.brush).name = format!("{name} copy");
            self.brushes.insert(k + 1, b)
        }
    }
    /// The brushes of a file, added to those that are known. Returns how many
    /// were new.
    pub fn merge(&mut self, from: Self) -> usize {
        let before = self.brushes.len();
        for b in from.brushes {
            if let Ok(k) = self.add(&b.brush, &b.category) {
                self.brushes[k].favorite |= b.favorite
            }
        }
        for p in from.profiles {
            if !self.profiles.contains(&p) && self.profiles.len() < Self::MANY {
                self.profiles.push(p)
            }
        }
        self.brushes.len() - before
    }
    /// Only one brush, for a file of its own.
    pub fn single(brush: LibraryBrush) -> Self {
        Self {
            brushes: vec![brush],
            ..Self::default()
        }
    }
}
