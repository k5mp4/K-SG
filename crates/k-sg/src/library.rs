//! Brushes to choose from: those of the document, built-in ones, and those that
//! stay with the user in a file.
use super::*;
use crate::ornaments::OrnamentAction;
use gpui::PathPromptOptions;
use std::{
    cell::RefCell,
    collections::HashMap,
    path::Path,
    rc::Rc,
    sync::{Arc, LazyLock},
    time::SystemTime,
};

/// Files with exported brushes.
pub const EXTENSION: &str = "ksgbrush";
/// A drawing larger than this is hardly a brush.
const LARGEST: u64 = 8 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shelf {
    Favorites,
    Document,
    Mine,
    #[default]
    Botanical,
    Ornamental,
    Geometric,
    Stroke,
}
impl Shelf {
    pub const ALL: [Self; 7] = [
        Self::Botanical,
        Self::Ornamental,
        Self::Geometric,
        Self::Stroke,
        Self::Favorites,
        Self::Document,
        Self::Mine,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::Document => "Document",
            Self::Mine => "My brushes",
            Self::Botanical => "Botanical",
            Self::Ornamental => "Ornamental",
            Self::Geometric => "Geometric",
            Self::Stroke => "Stroke",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrushKey {
    Preset(usize),
    Mine(usize),
    Document(Id),
}
/// What the line of text in the inspector gives a name to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Naming {
    Brush(BrushKey),
    Category(usize),
    Profile(usize),
}
#[derive(Clone, Debug, PartialEq)]
pub enum LibraryAction {
    Star(BrushKey),
    Name(Naming),
    Duplicate(BrushKey),
    Delete(BrushKey),
    /// Copy a brush of the document into the file of the user.
    Keep(BrushKey),
    /// Make a brush from the selected shapes.
    Create,
    Import,
    Export(BrushKey),
    ExportAll,
    /// Keep the curve that the inspector shows.
    SaveProfile,
    Profile(usize),
    DropProfile(usize),
}

/// Built-in brushes, made once.
static PRESETS: LazyLock<Vec<Arc<Brush>>> =
    LazyLock::new(|| presets().iter().map(Preset::brush).collect());

pub type Picture = Rc<Vec<Swatch>>;
#[derive(Default)]
pub struct Shelves {
    pub known: Library,
    /// None keeps everything in memory, for tests and review scenes.
    file: Option<PathBuf>,
    /// When the file was read or written last.
    stamp: Option<SystemTime>,
    pictures: RefCell<HashMap<usize, (Arc<Brush>, Picture)>>,
}
fn stamp(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}
impl Shelves {
    pub fn picture(&self, brush: &Arc<Brush>) -> Picture {
        let mut all = self.pictures.borrow_mut();
        // Brushes that are edited leave their old pictures behind.
        if all.len() > 400 {
            all.retain(|_, (b, _)| Arc::strong_count(b) > 1)
        }
        let key = Arc::as_ptr(brush) as usize;
        let known = all
            .entry(key)
            .or_insert_with(|| (brush.clone(), Rc::new(brush.picture())));
        known.1.clone()
    }
    /// Read the file of the user. A file that cannot be read stays as it is, and
    /// nothing is written to it.
    pub fn open(&mut self, file: PathBuf) -> Result<(), String> {
        match std::fs::read_to_string(&file) {
            Ok(data) => {
                self.known = Library::decode(&data)?;
                self.stamp = stamp(&file)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
        self.file = Some(file);
        Ok(())
    }
    /// Change the brushes and write them. Another window may have changed the
    /// file, whose brushes would get lost otherwise.
    fn change<T>(
        &mut self,
        by_place: bool,
        f: impl FnOnce(&mut Library) -> T,
    ) -> Result<T, String> {
        if let Some(file) = &self.file
            && stamp(file) != self.stamp
            && let Ok(data) = std::fs::read_to_string(file)
        {
            let new = Library::decode(&data)?;
            self.stamp = stamp(file);
            let same = new == self.known;
            self.known = new;
            if by_place && !same {
                return Err(
                    "別のウィンドウでブラシが変わったので読み直しました。もう一度操作してください"
                        .into(),
                );
            }
        }
        let before = self.known.clone();
        let out = f(&mut self.known);
        if let Some(file) = &self.file {
            let written = self.known.encode().and_then(|data| {
                if let Some(folder) = file.parent() {
                    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?
                }
                save_atomic(file, &data)
            });
            if let Err(e) = written {
                self.known = before;
                return Err(format!("ブラシを保存できませんでした   ·   {e}"));
            }
            self.stamp = stamp(file)
        }
        Ok(out)
    }
}
/// A file of the user, away from the documents.
pub fn home(name: &str) -> Option<PathBuf> {
    let root = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
    }?;
    Some(root.join("K-SG").join(name))
}
fn ends_with(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

impl Studio {
    pub(crate) fn open_library(&mut self) {
        if let Some(file) = home("brushes.json")
            && let Err(e) = self.ornaments.library.open(file)
        {
            self.note = format!("保存したブラシを読めませんでした   ·   {e}")
        }
    }
    pub(crate) fn brush(&self, key: BrushKey) -> Option<Arc<Brush>> {
        match key {
            BrushKey::Preset(k) => PRESETS.get(k).cloned(),
            BrushKey::Mine(k) => {
                let all = &self.ornaments.library.known.brushes;
                all.get(k).map(|b| b.brush.clone())
            }
            BrushKey::Document(id) => self.editor.doc().brushes().get(&id).cloned(),
        }
    }
    pub(crate) fn starred(&self, key: BrushKey) -> bool {
        let known = &self.ornaments.library.known;
        match key {
            BrushKey::Preset(k) => known.starred.iter().any(|s| s == presets()[k].key),
            BrushKey::Mine(k) => known.brushes.get(k).is_some_and(|b| b.favorite),
            BrushKey::Document(_) => false,
        }
    }
    /// The brushes of a shelf below their titles.
    pub(crate) fn shelf(&self, shelf: Shelf) -> Vec<(String, Vec<BrushKey>)> {
        let mine = &self.ornaments.library.known.brushes;
        match shelf {
            Shelf::Document => {
                let all = self.editor.doc().brushes().keys();
                vec![(
                    String::new(),
                    all.map(|&id| BrushKey::Document(id)).collect(),
                )]
            }
            Shelf::Mine => {
                let mut out: Vec<(String, Vec<BrushKey>)> = vec![(String::new(), vec![])];
                for (k, b) in mine.iter().enumerate() {
                    let key = BrushKey::Mine(k);
                    match out.iter_mut().find(|v| v.0 == b.category) {
                        Some(v) => v.1.push(key),
                        None => out.push((b.category.clone(), vec![key])),
                    }
                }
                out.sort_by(|a, b| a.0.cmp(&b.0));
                out.retain(|v| !v.1.is_empty());
                out
            }
            Shelf::Favorites => {
                let own = (0..mine.len()).map(BrushKey::Mine);
                let all = own.chain((0..presets().len()).map(BrushKey::Preset));
                vec![(String::new(), all.filter(|&k| self.starred(k)).collect())]
            }
            _ => {
                let here = |k: &usize| presets()[*k].category == shelf.name();
                let all = (0..presets().len()).filter(here).map(BrushKey::Preset);
                vec![(String::new(), all.collect())]
            }
        }
    }
    fn show_brush(&mut self, key: BrushKey) {
        self.ornaments.shelf = match key {
            BrushKey::Preset(_) => return,
            BrushKey::Mine(_) => Shelf::Mine,
            BrushKey::Document(_) => Shelf::Document,
        };
        self.ornaments.picked = Some(key)
    }
    /// Actions that ask for a file. False for all others.
    pub(crate) fn brush_dialog(&mut self, a: &LibraryAction, cx: &mut Context<Self>) -> bool {
        match *a {
            LibraryAction::Import => self.import_brushes(cx),
            LibraryAction::Export(key) => self.export_brushes(Some(key), cx),
            LibraryAction::ExportAll => self.export_brushes(None, cx),
            _ => return false,
        }
        true
    }
    pub(crate) fn change_library(&mut self, a: LibraryAction) -> Result<String, String> {
        use LibraryAction as A;
        const GONE: &str = "このブラシはもうありません";
        let shelves = &mut self.ornaments.library;
        match a {
            A::Star(BrushKey::Preset(k)) => shelves.change(false, |l| {
                let key = presets()[k].key;
                match l.starred.iter().position(|s| s == key) {
                    Some(at) => drop(l.starred.remove(at)),
                    None => l.starred.push(key.into()),
                }
            })?,
            A::Star(BrushKey::Mine(k)) => shelves.change(true, |l| {
                if let Some(b) = l.brushes.get_mut(k) {
                    b.favorite = !b.favorite
                }
            })?,
            A::Star(BrushKey::Document(_)) => (),
            A::Name(what) => {
                let text = match what {
                    Naming::Brush(key) => self.brush(key).ok_or(GONE)?.name.clone(),
                    Naming::Category(k) => {
                        shelves.known.brushes.get(k).ok_or(GONE)?.category.clone()
                    }
                    Naming::Profile(k) => {
                        let p = shelves.known.profiles.get(k);
                        p.ok_or("このカーブはもうありません")?.name.clone()
                    }
                };
                self.ornaments.naming = Some(what);
                self.rename = Some(letters::Entry::from(text))
            }
            A::Duplicate(BrushKey::Document(id)) => {
                let id = self.editor.duplicate_brush(id)?;
                self.show_brush(BrushKey::Document(id))
            }
            A::Duplicate(BrushKey::Mine(k)) => {
                shelves.change(true, |l| l.duplicate(k))?;
                self.show_brush(BrushKey::Mine(k + 1))
            }
            A::Keep(key) | A::Duplicate(key) => {
                let brush = self.brush(key).ok_or(GONE)?;
                let shelves = &mut self.ornaments.library;
                let k = shelves.change(false, |l| l.add(&brush, ""))??;
                self.show_brush(BrushKey::Mine(k));
                return Ok(format!("{} を My brushes に保存しました", brush.name));
            }
            A::Delete(BrushKey::Document(id)) => {
                self.editor.remove_brush(id)?;
                self.ornaments.picked = None
            }
            A::Delete(BrushKey::Mine(k)) => {
                let gone = shelves.change(true, |l| {
                    (k < l.brushes.len()).then(|| l.brushes.remove(k).brush.name.clone())
                })?;
                self.ornaments.picked = None;
                if let Some(name) = gone {
                    return Ok(format!(
                        "{name} を My brushes から消しました   ·   図形に使った分は残ります"
                    ));
                }
            }
            A::Delete(BrushKey::Preset(_)) => (),
            A::Create => {
                let id = self.editor.brush_from_selection()?;
                let brush = self.editor.doc().brushes()[&id].clone();
                self.show_brush(BrushKey::Document(id));
                self.tool = Tool::Ornament;
                let shelves = &mut self.ornaments.library;
                shelves.change(false, |l| l.add(&brush, ""))??;
                return Ok(format!(
                    "{} をブラシにしました   ·   パスを選択してから、Brushes でクリックします",
                    brush.name
                ));
            }
            A::SaveProfile => {
                let (_, ramp) = self
                    .shown_curve()
                    .ok_or("先に、カーブのある装飾を選択してください")?;
                let ramp = ramp.clone();
                let k = self.ornaments.library.change(false, |l| {
                    let name = format!("Profile {}", l.profiles.len() + 1);
                    l.profiles.push(Profile { name, ramp });
                    l.profiles.len() - 1
                })?;
                return self.change_library(A::Name(Naming::Profile(k)));
            }
            A::Profile(k) => {
                let layer = self.editor.decor_layer();
                let kind = self.shown_curve().map(|c| c.0);
                let ramp = self.ornaments.library.known.profiles.get(k);
                if let (Some(layer), Some(kind), Some(p)) = (layer, kind, ramp) {
                    let ramp = p.ramp.clone();
                    self.editor.edit_decor(DecorEdit::Ramp(layer, kind, ramp))?
                }
            }
            A::DropProfile(k) => shelves.change(true, |l| {
                if k < l.profiles.len() {
                    l.profiles.remove(k);
                }
            })?,
            A::Import | A::Export(_) | A::ExportAll => (),
        }
        Ok(String::new())
    }
    /// The line of text was confirmed.
    pub(crate) fn give_name(&mut self, what: Naming, text: &str) {
        let text = text.trim();
        let shelves = &mut self.ornaments.library;
        let done = match what {
            Naming::Brush(BrushKey::Document(id)) => {
                self.editor.rename_brush(id, text).map_err(String::from)
            }
            Naming::Brush(BrushKey::Mine(k)) => shelves.change(true, |l| l.rename(k, text)),
            Naming::Brush(BrushKey::Preset(_)) => Ok(()),
            Naming::Category(k) => shelves.change(true, |l| {
                if let Some(b) = l.brushes.get_mut(k) {
                    b.category = text.chars().take(60).collect()
                }
            }),
            Naming::Profile(k) => shelves.change(true, |l| {
                if let Some(p) = l.profiles.get_mut(k).filter(|_| !text.is_empty()) {
                    p.name = text.chars().take(60).collect()
                }
            }),
        };
        if let Err(e) = done {
            self.note = e
        }
    }
    /// The curve in the inspector, of the chosen ornament.
    pub(crate) fn shown_curve(&self) -> Option<(RampKind, &Ramp)> {
        let l = self.chosen_layer()?;
        let all = l.ramps();
        let kind = self.ornaments.curve.filter(|k| all.contains(k));
        let kind = kind.or(all.first().copied())?;
        Some((kind, l.ramp(kind)?))
    }

    // Files.

    /// Add dropped or chosen files to the brushes of the user.
    pub(crate) fn take_brush_files(&mut self, paths: &[PathBuf]) {
        let (mut added, mut skipped, mut failed) = (vec![], vec![], vec![]);
        for path in paths {
            match self.take_brush_file(path) {
                Ok((names, left_out)) => {
                    added.extend(names);
                    skipped.extend(left_out)
                }
                Err(e) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    failed.push(format!("{name}: {e}"))
                }
            }
        }
        skipped.sort();
        skipped.dedup();
        let mut text = match &added[..] {
            [] => String::new(),
            [name] => format!("{name} を My brushes に登録しました"),
            all => format!("{}個のブラシを My brushes に登録しました", all.len()),
        };
        if !skipped.is_empty() {
            text += &format!("   ·   読み飛ばした要素: {}", skipped.join("、"))
        }
        for e in failed {
            if !text.is_empty() {
                text += "   ·   "
            }
            text += &e
        }
        if !added.is_empty() {
            self.tool = Tool::Ornament;
            self.leave_tools()
        }
        self.note = text
    }
    fn take_brush_file(&mut self, path: &Path) -> Result<(Vec<String>, Vec<String>), String> {
        let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
        if size > LARGEST {
            return Err("ファイルが大きすぎます。8 MB までの SVG を選んでください".into());
        }
        let read = || std::fs::read_to_string(path).map_err(|e| e.to_string());
        if ends_with(path, "svg") {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let new = import_brush(&name, &read()?)?;
            let shelves = &mut self.ornaments.library;
            let k = shelves.change(false, |l| l.add(&new.brush, "Imported"))??;
            self.show_brush(BrushKey::Mine(k));
            return Ok((vec![new.brush.name.clone()], new.skipped));
        }
        if ends_with(path, EXTENSION) {
            let from = Library::decode(&read()?)?;
            let names: Vec<_> = from.brushes.iter().map(|b| b.brush.name.clone()).collect();
            self.ornaments.library.change(false, |l| l.merge(from))?;
            self.ornaments.shelf = Shelf::Mine;
            return Ok((names, vec![]));
        }
        Err(format!("SVG か .{EXTENSION} を選んでください"))
    }
    fn import_brushes(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(format!("ブラシにする SVG か .{EXTENSION} を選択").into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(Ok(Some(paths))) => s.take_brush_files(&paths),
                    Ok(Ok(None)) => (),
                    _ => s.note = "ファイルの選択画面を開けませんでした".into(),
                }
                cx.notify()
            });
        })
        .detach()
    }
    /// What an exported file contains.
    pub(crate) fn brush_file(&self, key: Option<BrushKey>) -> Result<String, String> {
        let known = &self.ornaments.library.known;
        match key {
            None if known.brushes.is_empty() => {
                Err("My brushes に、書き出すブラシがありません".into())
            }
            None => {
                let mut all = known.clone();
                all.starred.clear();
                all.encode()
            }
            Some(key) => {
                let mut one = Library::default();
                let brush = self.brush(key).ok_or("このブラシはもうありません")?;
                let category = match key {
                    BrushKey::Mine(k) => known.brushes[k].category.as_str(),
                    _ => "",
                };
                one.add(&brush, category)?;
                one.encode()
            }
        }
    }
    fn export_brushes(&mut self, key: Option<BrushKey>, cx: &mut Context<Self>) {
        let data = match self.brush_file(key) {
            Ok(data) => data,
            Err(e) => {
                self.note = e;
                return;
            }
        };
        let name = key
            .and_then(|k| self.brush(k))
            .map_or("Brushes".into(), |b| b.name.clone());
        let safe: String = name
            .chars()
            .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
            .collect();
        let folder = self.file.as_deref().and_then(Path::parent);
        let folder = folder.map_or_else(
            || std::env::current_dir().unwrap_or_default(),
            Path::to_owned,
        );
        let picker = cx.prompt_for_new_path(&folder, Some(&format!("{safe}.{EXTENSION}")));
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |s, cx| {
                s.note = match result {
                    Ok(Ok(Some(path))) if !ends_with(&path, EXTENSION) => {
                        format!("ファイル名の末尾を .{EXTENSION} にしてください")
                    }
                    Ok(Ok(Some(path))) => match save_atomic(&path, &data) {
                        Ok(()) => format!("書き出しました   ·   {}", path.display()),
                        Err(e) => format!("書き出せませんでした   ·   {e}"),
                    },
                    Ok(Ok(None)) => String::new(),
                    _ => "保存画面を開けませんでした".into(),
                };
                cx.notify()
            });
        })
        .detach()
    }
}
/// Short for the buttons of the inspector.
pub fn act(a: LibraryAction) -> Action {
    Action::Ornament(OrnamentAction::Library(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brushes_survive_in_a_file_and_a_broken_file_stays() {
        let folder = std::env::temp_dir().join(format!("k-sg-brushes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("deep").join("brushes.json");
        let mut one = Shelves::default();
        one.open(file.clone()).unwrap();
        let brush = PRESETS[0].clone();
        one.change(false, |l| l.add(&brush, "Mine").unwrap())
            .unwrap();
        let mut two = Shelves::default();
        two.open(file.clone()).unwrap();
        assert_eq!(two.known.brushes[0].brush.name, brush.name);
        // Another window adds a brush. Neither of them gets lost.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let other = PRESETS[1].clone();
        two.change(false, |l| l.add(&other, "").unwrap()).unwrap();
        assert!(one.change(true, |l| l.brushes.remove(0)).is_err());
        assert_eq!(one.known.brushes.len(), 2);
        one.change(true, |l| l.brushes.remove(0)).unwrap();
        assert_eq!(one.known.brushes.len(), 1);

        std::fs::write(&file, "not a library").unwrap();
        let mut bad = Shelves::default();
        assert!(bad.open(file.clone()).is_err());
        bad.change(false, |l| l.add(&brush, "").unwrap()).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not a library");
        std::fs::remove_dir_all(&folder).unwrap();
    }
    #[test]
    fn every_preset_has_a_shelf_and_a_picture() {
        let shelves = Shelves::default();
        for (p, brush) in presets().iter().zip(PRESETS.iter()) {
            assert!(
                Shelf::ALL.iter().any(|s| s.name() == p.category),
                "{}",
                p.name
            );
            assert!(!shelves.picture(brush).is_empty(), "{}", p.name)
        }
    }
}
