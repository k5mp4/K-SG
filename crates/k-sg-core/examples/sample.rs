//! Generate an editable example and an SVG from the same frame.
use k_sg_core::{Document, Editor, import_svg, save_atomic};
use std::path::Path;

fn main() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("symbol-studies.ksg");
    let export = dir.join("symbol-studies.svg");
    if file.exists() || export.exists() {
        return Err("Move the existing example files before regenerating them".into());
    }
    let sample = Document::sample();
    save_atomic(&file, &sample.encode()?)?;
    let restored = Document::decode(&std::fs::read_to_string(&file).map_err(|e| e.to_string())?)?;
    assert_eq!(sample, restored);
    let editor = Editor::new(restored);
    let svg = editor.svg(editor.frame_for_export())?;
    save_atomic(&export, &svg)?;
    let reopened = import_svg(&std::fs::read_to_string(&export).map_err(|e| e.to_string())?)?;
    assert_eq!(reopened.items().count(), sample.items().count() + 1);
    println!("K-SG and SVG round trip passed");
    Ok(())
}
