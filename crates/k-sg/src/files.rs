use super::*;
use gpui::{ClipboardItem, PathPromptOptions, PromptLevel};
use std::path::Path;

impl Studio {
    pub fn batch_export(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose export folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |s, cx| {
                s.note = match result {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        match s.editor.export_frames(&paths[0]) {
                            Ok(folder) => format!("Exported · {}", folder.display()),
                            Err(e) => format!("Export failed · {e}"),
                        }
                    }
                    Ok(Ok(None)) => String::new(),
                    _ => "Folder dialog failed".into(),
                };
                cx.notify();
            });
        })
        .detach()
    }
    pub fn open(&mut self, blank: bool, w: &mut Window, cx: &mut Context<Self>) {
        let prompt = self.editor.dirty().then(|| {
            w.prompt(
                PromptLevel::Warning,
                "Discard unsaved changes?",
                Some("Cancel to save your project first."),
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
                        prompt: Some("Open K-SG or SVG".into()),
                    })
                });
                let Ok(picker) = picker else { return };
                match picker.await {
                    Ok(Ok(Some(mut paths))) => paths.pop(),
                    Ok(Ok(None)) => return,
                    _ => {
                        let _ = this.update(cx, |s, cx| {
                            s.note = "Open dialog failed".into();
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
                    Ok(doc) => {
                        let smart = s.editor.smart;
                        s.editor = Editor::new(doc);
                        s.editor.smart = smart;
                        s.layers = Default::default();
                        s.pen = Pen::default();
                        s.target = None;
                        s.cache = Default::default();
                        s.file = source;
                        s.title = s
                            .file
                            .as_ref()
                            .and_then(|p| p.file_stem())
                            .map_or("Untitled".into(), |n| n.to_string_lossy().to_string());
                        s.hover = None;
                        s.hot = None;
                        s.tool = Tool::Select;
                        s.camera = Camera::default();
                        s.fit(false);
                        s.note.clear()
                    }
                    Err(e) => s.note = format!("Open failed · {e}"),
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn write_file(&mut self, path: PathBuf, data: &str, project: bool) {
        match save_atomic(&path, data) {
            Ok(()) => {
                self.note = format!("Saved · {}", path.display());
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
            Err(e) => self.note = format!("Save failed · {e}"),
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
                                s.note=format!("Already exists · select the full .{extension} filename to replace");
                                cx.notify();
                                return
                            }
                        }
                        if !path
                            .extension()
                            .is_some_and(|v| v.eq_ignore_ascii_case(extension))
                        {
                            s.note = format!("Choose a .{extension} filename");
                        } else if snapshot != *s.editor.doc() {
                            s.note = "Document changed · please save again".into()
                        } else {
                            s.write_file(path, &data, !svg)
                        }
                    }
                    Ok(Ok(None)) => (),
                    _ => s.note = "Save dialog failed".into(),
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
                self.note = "SVG copied".into()
            }
            Err(e) => self.note = e,
        }
    }
}
