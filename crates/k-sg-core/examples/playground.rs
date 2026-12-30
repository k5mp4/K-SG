//! The host reads the UTF-8 snapshot before the next call.
use k_sg_core::*;
#[path = "playground/letters.rs"]
mod letters;
#[path = "playground/studio.rs"]
mod studio;
use serde_json::{Value, json};
use std::cell::RefCell;

fn sample() -> Editor {
    // Leave the SVG frame behind so new paths can cross the sample's bounds.
    let doc = import_svg(include_str!("../../../reviews/wave.svg")).unwrap();
    let mut wave = doc.items().find(|item| !item.kind.frame()).unwrap().clone();
    wave.parent = None;
    let mut seed = Editor::default();
    seed.insert(vec![wave], Vec2::ZERO);
    let mut editor = Editor::new(seed.doc().clone());
    editor.select(seed.primary(), false);
    editor
}

thread_local! {
    static EDITOR: RefCell<Editor> = RefCell::new(sample());
    static PEN: RefCell<Pen> = RefCell::default();
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn selection_mode(mode: u32) {
    EDITOR.with_borrow_mut(|e| {
        let next = match mode {
            1 => SelectionMode::Vertex,
            2 => SelectionMode::Edge,
            3 => SelectionMode::Face,
            _ => SelectionMode::Auto,
        };
        if next != e.selection_mode {
            e.clear_anchors();
            e.selection_mode = next;
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn begin(
    x: f64,
    y: f64,
    scale: f64,
    objects: bool,
    alt: bool,
    shift: bool,
    split: bool,
) -> bool {
    EDITOR.with_borrow_mut(|e| {
        let p = Point::new(x, y);
        if e.selection_mode == SelectionMode::Face {
            e.press(p, scale, shift)
        } else if objects {
            if alt {
                e.press_copy(p, scale)
            } else if (shift || !e.press_axis(p, scale))
                && !e.press_grip(p, scale, false)
                && (shift || !e.press_turn(p, scale))
            {
                e.press(p, scale, shift)
            }
        } else if e.selection_mode != SelectionMode::Auto
            || alt
            || shift
            || !e.press_axis(p, scale) && !e.press_round(p, scale)
        {
            e.press_points(p, scale, split && !alt, alt, shift);
        }
        e.dragging()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn drag(x: f64, y: f64, shift: bool) {
    EDITOR.with_borrow_mut(|e| e.drag_to(Point::new(x, y), shift, 0.));
}

macro_rules! command {
    ($name:ident) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn $name() {
            EDITOR.with_borrow_mut(|e| {
                e.$name();
            });
        }
    };
}
command!(finish);
command!(cancel);
command!(undo);
command!(redo);
command!(clear_anchors);

#[unsafe(no_mangle)]
pub extern "C" fn remove_selected(objects: bool) {
    EDITOR.with_borrow_mut(|e| {
        if objects {
            e.command(Command::Delete)
        } else {
            e.delete_points();
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn select_all(objects: bool) {
    EDITOR.with_borrow_mut(|e| {
        if objects {
            e.select_all_shapes();
        } else {
            e.select_all_anchors();
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn pen_push(x: f64, y: f64) {
    PEN.with_borrow_mut(|p| p.push(Point::new(x, y)));
}
#[unsafe(no_mangle)]
pub extern "C" fn pen_drag(x: f64, y: f64, z: f64, shift: bool) {
    PEN.with_borrow_mut(|p| p.drag(Point::new(x, y), z, shift));
}
#[unsafe(no_mangle)]
pub extern "C" fn pen_release() {
    PEN.with_borrow_mut(Pen::release);
}
#[unsafe(no_mangle)]
pub extern "C" fn pen_history(redo: bool) {
    PEN.with_borrow_mut(|p| if redo { p.redo() } else { p.undo() });
}
#[unsafe(no_mangle)]
pub extern "C" fn pen_cancel() {
    PEN.with_borrow_mut(|p| *p = Pen::default());
}
#[unsafe(no_mangle)]
pub extern "C" fn pen_finish(closed: bool) -> bool {
    PEN.with_borrow_mut(|p| {
        if EDITOR.with_borrow_mut(|e| e.add_path(p, closed)).is_none() {
            return false;
        }
        *p = Pen::default();
        true
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn reset() {
    pen_cancel();
    EDITOR.with_borrow_mut(|e| *e = sample());
}

fn rect(r: Rect) -> [f64; 4] {
    [r.x0, r.y0, r.width(), r.height()]
}
fn scene(e: &Editor, p: &Pen, z: f64, cursor: Point) -> Value {
    let paths = studio::paths(e);
    let handles: Vec<_> = e
        .curve_id()
        .into_iter()
        .flat_map(|id| curve_handles(&e.eval(id).path))
        .filter(|h| e.selection_mode == SelectionMode::Auto || h.origin.is_none())
        .map(|h| {
            let selected = match h.target {
                CurveTarget::Anchor(k) => e.anchors().contains(&k),
                _ => e.selected_handles().contains(&h.target),
            };
            let kind = match h.target {
                CurveTarget::Anchor(k) => e.anchor_kind(k).map(|k| k.name()),
                _ => None,
            };
            json!([h.at.x, h.at.y, h.origin.map(|p| [p.x, p.y]), selected, kind])
        })
        .collect();
    let close = p.closes(cursor, z);
    let preview = (cursor.is_finite() && !p.pressing() && !close).then_some(cursor);
    let nodes: Vec<_> = p
        .nodes()
        .iter()
        .map(|n| {
            let a = n.point;
            let b = a + n.tangent;
            let c = a - n.tangent;
            json!([a.x, a.y, b.x, b.y, c.x, c.y])
        })
        .collect();
    let grips: Vec<_> = e
        .handles(z)
        .into_iter()
        .filter(|_| e.selection_mode != SelectionMode::Face)
        .map(|(handle, pt)| json!([pt.x, pt.y, format!("{handle:?}")]))
        .collect();
    json!({"edges":e.selected_edges().map(|p|p.to_svg()),"studio":studio::panel(e,z,cursor),"paths":paths,"handles":handles,"undo":e.can_undo(),"redo":e.can_redo(),
        "artwork":e.bounds(false).map(rect),"bounds":e.bounds(true).map(rect),"grips":grips,"box":e.marquee().map(rect),
        "draft":p.path(close,preview).to_svg(),"nodes":nodes,"close":close,
        "canClose":p.can_close(),"restore":p.can_redo()})
}

#[unsafe(no_mangle)]
pub extern "C" fn snapshot(z: f64, x: f64, y: f64) -> *const u8 {
    let state = EDITOR.with_borrow(|e| PEN.with_borrow(|p| scene(e, p, z, Point::new(x, y))));
    OUTPUT.with_borrow_mut(|out| {
        out.clear();
        serde_json::to_writer(&mut *out, &state).unwrap();
        out.as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn snapshot_len() -> usize {
    OUTPUT.with_borrow(Vec::len)
}
#[test]
fn drag_history() {
    let state = || {
        snapshot(1., f64::NAN, f64::NAN);
        OUTPUT.with_borrow(|v| serde_json::from_slice::<serde_json::Value>(v).unwrap())
    };
    for x in [350., 500.] {
        reset();
        let initial = state();
        for abort in [true, false] {
            assert!(begin(x, 110., 1., false, false, false, false));
            drag(x + 30., 160., false);
            drag(x + 40., 200., false);
            let changed = state();
            assert_ne!(initial["paths"], changed["paths"]);
            if abort {
                cancel();
            } else {
                finish();
                undo();
            }
            assert_eq!(initial["paths"], state()["paths"]);
            assert_eq!(state()["undo"], false);
            if !abort {
                redo();
                assert_eq!(changed["paths"], state()["paths"]);
            }
        }
    }
}

#[test]
fn draft_and_marquee_history() {
    reset();
    let doc = || EDITOR.with_borrow(|e| e.doc().clone());
    let original = doc();
    pen_push(140., 460.);
    pen_drag(250., 470., 1., true);
    pen_cancel();
    assert_eq!(doc(), original);
    pen_push(140., 460.);
    pen_release();
    pen_push(270., 330.);
    pen_drag(350., 330., 1., false);
    pen_release();
    pen_push(410., 460.);
    pen_release();
    pen_history(false);
    pen_history(true);
    assert!(pen_finish(false));
    let drawn = doc();
    undo();
    assert_eq!(doc(), original);
    redo();
    assert_eq!(doc(), drawn);
    for objects in [false, true] {
        let count = || {
            EDITOR.with_borrow(|e| {
                if objects {
                    e.selected().len()
                } else {
                    e.anchors().len()
                }
            })
        };
        let before = count();
        for abort in [true, false] {
            assert!(begin(60., 40., 1., objects, false, false, false));
            drag(if objects { 950. } else { 320. }, 500., false);
            assert_eq!(count(), 2);
            if abort {
                cancel();
                assert_eq!(count(), before);
            } else {
                finish();
            }
        }
        for abort in [true, false] {
            assert!(begin(270., 330., 1., objects, false, false, false));
            drag(290., 300., false);
            assert_ne!(doc(), drawn);
            if abort {
                cancel()
            } else {
                finish();
                undo()
            }
            assert_eq!(doc(), drawn);
        }
    }
}

#[test]
fn closed_curve_is_one_edit() {
    reset();
    let before = EDITOR.with_borrow(|e| e.doc().clone());
    pen_push(60., 100.);
    pen_release();
    pen_push(180., 100.);
    pen_release();
    assert!(!pen_finish(true));
    pen_history(false);
    pen_push(180., 100.);
    pen_drag(190., 155., 1., true);
    pen_release();
    PEN.with_borrow(|p| assert!(p.nodes()[1].tangent.x.abs() < 1e-8));
    assert!(pen_finish(true));
    EDITOR.with_borrow(|e| assert!(e.item(e.primary().unwrap()).fill.is_some()));
    undo();
    EDITOR.with_borrow(|e| assert_eq!(e.doc(), &before));
}
