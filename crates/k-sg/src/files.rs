use super::*;
use gpui::{ClipboardItem, PathPromptOptions, PromptLevel};
use std::path::Path;

impl Studio {
    /// Show another document with a fresh history and view.
    pub(crate) fn replace(&mut self, doc: Document, source: Option<PathBuf>) {
        let (smart, mirror) = (self.editor.smart, self.editor.mirror);
        self.drop_benches();
        self.editor = Editor::new(doc);
        self.editor.smart = smart;
        self.editor.mirror = mirror;
        self.layers = Default::default();
        self.pen = Pen::default();
        self.target = None;
        self.cache = Default::default();
        self.file = source;
        self.title = self
            .file
            .as_ref()
            .and_then(|p| p.file_stem())
            .map_or("Untitled".into(), |n| n.to_string_lossy().to_string());
        self.hover = None;
        self.hot = None;
        self.center = None;
        self.tool = Tool::Select;
        self.camera = Camera::default();
        self.fit(false);
        self.note.clear()
    }
    pub fn batch_export(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("書き出し先のフォルダーを選択".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |s, cx| {
                s.note = match result {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        match s.editor.export_frames(&paths[0]) {
                            Ok(folder) => format!("書き出しました   ·   {}", folder.display()),
                            Err(e) => format!("書き出せませんでした   ·   {e}"),
                        }
                    }
                    Ok(Ok(None)) => String::new(),
                    _ => "フォルダーの選択画面を開けませんでした".into(),
                };
                cx.notify();
            });
        })
        .detach()
    }
    pub fn open(&mut self, blank: bool, w: &mut Window, cx: &mut Context<Self>) {
        let prompt = self.unsaved().then(|| {
            w.prompt(
                PromptLevel::Warning,
                "保存していない変更を破棄しますか？",
                Some("先に保存する場合は Cancel を押してください。"),
                &["Cancel", "Discard"],
                cx,
            )
        });
        cx.spawn(async move |this, cx| {
            if let Some(answer) = prompt
                && !matches!(answer.await, Ok(1))
            {
                return;
            }
            let path = if blank {
                None
            } else {
                let picker = cx.update(|cx| {
                    cx.prompt_for_paths(PathPromptOptions {
                        files: true,
                        directories: false,
                        multiple: false,
                        prompt: Some("K-SG か SVG を開く".into()),
                    })
                });
                let Ok(picker) = picker else { return };
                match picker.await {
                    Ok(Ok(Some(mut paths))) => paths.pop(),
                    Ok(Ok(None)) => return,
                    _ => {
                        let _ = this.update(cx, |s, cx| {
                            s.note = "ファイルの選択画面を開けませんでした".into();
                            cx.notify()
                        });
                        return;
                    }
                }
            };
            let _ = this.update(cx, |s, cx| {
                let mut source = path.clone();
                let result = if let Some(path) = path {
                    std::fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|data| {
                            if path
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
                            {
                                source = None;
                                import_svg(&data)
                            } else {
                                Document::decode(&data)
                            }
                        })
                } else {
                    Ok(Document::default())
                };
                match result {
                    Ok(doc) => s.replace(doc, source),
                    Err(e) => s.note = format!("開けませんでした   ·   {e}"),
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn write_file(&mut self, path: PathBuf, data: &str, project: bool) {
        match save_atomic(&path, data) {
            Ok(()) => {
                self.note = format!("保存しました   ·   {}", path.display());
                if project {
                    self.title = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    self.file = Some(path);
                    self.editor.mark_saved();
                }
            }
            Err(e) => self.note = format!("保存できませんでした   ·   {e}"),
        }
    }
    pub fn save(&mut self, as_new: bool, svg: bool, selection: bool, cx: &mut Context<Self>) {
        let frame = if selection {
            None
        } else {
            self.editor.frame_for_export()
        };
        let result = if svg {
            self.editor.svg(frame)
        } else {
            self.editor.doc().encode()
        };
        let data = match result {
            Ok(v) => v,
            Err(e) => {
                self.note = e;
                return;
            }
        };
        if !svg
            && !as_new
            && let Some(path) = self.file.clone()
        {
            self.write_file(path, &data, true);
            return;
        }
        let extension = if svg { "svg" } else { "ksg" };
        let dir = self
            .file
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_owned)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let suggested = format!("{}.{extension}", self.title);
        let picker = cx.prompt_for_new_path(&dir, Some(&suggested));
        let snapshot = self.editor.doc().clone();
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(Ok(Some(mut path))) => {
                        if path.extension().is_none() {
                            path.set_extension(extension);
                            if path.exists(){
                                s.note=format!("同名のファイルがあります   ·   置き換えるには .{extension} まで含めて選択してください");
                                cx.notify();
                                return
                            }
                        }
                        if !path
                            .extension()
                            .is_some_and(|v| v.eq_ignore_ascii_case(extension))
                        {
                            s.note = format!("ファイル名の末尾を .{extension} にしてください");
                        } else if snapshot != *s.editor.doc() {
                            s.note = "途中で内容が変わりました   ·   もう一度保存してください".into()
                        } else {
                            s.write_file(path, &data, !svg)
                        }
                    }
                    Ok(Ok(None)) => (),
                    _ => s.note = "保存画面を開けませんでした".into(),
                }
                cx.notify()
            });
        })
        .detach();
    }
    pub fn copy_svg(&mut self, cx: &mut Context<Self>) {
        match self.editor.svg(None) {
            Ok(data) => {
                cx.write_to_clipboard(ClipboardItem::new_string(data));
                self.note = "SVG をコピーしました".into()
            }
            Err(e) => self.note = e,
        }
    }
}
