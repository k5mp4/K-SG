//! Opt-in GPUI integration test. Only the test window receives these events.
use super::*;
use gpui::point;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

fn scrub_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let x = f32::from(w.viewport_size().width);
    let value = |cx: &App| {
        let e = &view.read(cx).editor;
        let Kind::Radial(shape) = e.item(e.primary().unwrap()).kind else {
            panic!()
        };
        shape.twist
    };
    let base = value(cx);
    view.update(cx, |s, _| {
        s.editor.begin_scrub(Field::Twist, base);
        s.scrub = Some(Scrub::new(f64::from(x) - 20., 0.01));
    });
    let movement = |dx| MouseMoveEvent {
        position: point(px(x + dx), px(-10.)),
        pressed_button: Some(MouseButton::Left),
        modifiers: Default::default(),
    };
    view.update(cx, |s, cx| s.motion(&movement(80.), w, cx));
    assert!(
        (value(cx) - base - 1.).abs() < 1e-6,
        "outside motion did not reach the editor"
    );
    view.update(cx, |s, cx| s.motion(&movement(160.), w, cx));
    assert!((value(cx) - base - 1.8).abs() < 1e-6);
    view.update(cx, |s, cx| {
        s.up(
            &MouseUpEvent {
                button: MouseButton::Left,
                position: point(px(x + 180.), px(-30.)),
                modifiers: Default::default(),
                click_count: 1,
            },
            w,
            cx,
        )
    });
    assert!((value(cx) - base - 2.).abs() < 1e-6);
    assert!(!view.read(cx).editor.dragging());
    w.dispatch_keystroke(gpui::Keystroke::parse("ctrl-z").unwrap(), cx);
    assert_eq!(value(cx), base);
}

fn canvas_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let example = include_str!("../../../examples/continuity.ksg");
    let mut e = Editor::new(Document::decode(example).unwrap());
    let named = |name: &str| e.doc().items().find(|i| i.name == name).unwrap().id;
    let (wave, corner) = (named("G1 tangent"), named("Round corners"));
    e.select(Some(wave), false);
    view.update(cx, |s, _| {
        s.editor = e;
        s.tool = Tool::Direct;
        s.fit(true);
    });
    let screen = |p: Point, cx: &App| {
        let s = view.read(cx);
        s.view.center() + s.camera.screen(p).to_vec2()
    };
    let down = |p: Point, alt: bool, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            s.down(
                &MouseDownEvent {
                    button: MouseButton::Left,
                    position: point(px(p.x as f32), px(p.y as f32)),
                    click_count: 1,
                    modifiers: gpui::Modifiers {
                        alt,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                w,
                cx,
            )
        })
    };
    let press = |p, w: &mut Window, cx: &mut App| down(p, false, w, cx);
    let release = |p: Point, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            s.up(
                &MouseUpEvent {
                    button: MouseButton::Left,
                    position: point(px(p.x as f32), px(p.y as f32)),
                    click_count: 1,
                    modifiers: Default::default(),
                },
                w,
                cx,
            )
        })
    };
    let drag = |p: Point, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            s.motion(
                &MouseMoveEvent {
                    pressed_button: Some(MouseButton::Left),
                    position: point(px(p.x as f32), px(p.y as f32)),
                    modifiers: Default::default(),
                },
                w,
                cx,
            )
        })
    };
    let anchor = screen(Point::new(150., 150.), cx);
    press(anchor, w, cx);
    release(anchor, w, cx);
    let (badge, j, locked) = view.read(cx).joint_badge().unwrap();
    assert!(!locked);
    assert_eq!(j.continuity, Continuity::Tangent);
    press(badge.center(), w, cx);
    release(badge.center(), w, cx);
    let before = view.read(cx).editor.doc().clone();
    assert!(view.read(cx).editor.selection_locked());
    press(anchor, w, cx);
    drag(anchor + Vec2::new(15., 28.), w, cx);
    assert_ne!(view.read(cx).editor.doc(), &before);
    assert_eq!(
        view.read(cx).editor.selected_junctions()[0].continuity,
        Continuity::Smooth
    );
    w.dispatch_keystroke(gpui::Keystroke::parse("escape").unwrap(), cx);
    assert_eq!(view.read(cx).editor.doc(), &before);
    view.update(cx, |s, _| {
        s.editor.select(Some(corner), false);
        s.fit(true);
    });
    let point_on_corner = screen(Point::new(706., 86.), cx);
    press(point_on_corner, w, cx);
    release(point_on_corner, w, cx);
    let s = view.read(cx);
    let grip = s.editor.round_grip().unwrap();
    let ring = screen(grip.position(s.camera.zoom), cx);
    let end = ring + grip.axis * 30.;
    for key in ["escape", "ctrl-z"] {
        press(ring, w, cx);
        drag(end, w, cx);
        assert!(view.read(cx).editor.round_grip().unwrap().radius > 0.);
        if key == "ctrl-z" {
            release(end, w, cx)
        }
        w.dispatch_keystroke(gpui::Keystroke::parse(key).unwrap(), cx);
        assert_eq!(view.read(cx).editor.doc(), &before);
    }

    // V + Alt should go straight to tangent editing, even at a box corner.
    view.update(cx, |s, _| {
        s.tool = Tool::Select;
    });
    let tip = point_on_corner + Vec2::new(39., -20.);
    down(point_on_corner, true, w, cx);
    assert!(view.read(cx).tool == Tool::Direct);
    drag(tip, w, cx);
    assert_eq!(
        view.read(cx).editor.tangent_drag().unwrap().0,
        TangentMode::Pull
    );
    release(tip, w, cx);
    let pulled = view.read(cx).editor.doc().clone();
    assert_ne!(pulled, before);
    let handles = |cx: &App| {
        let e = &view.read(cx).editor;
        curve_handles(&e.eval(corner).path)
            .into_iter()
            .filter(|h| h.origin.is_some())
            .map(|h| screen(h.at, cx))
            .collect::<Vec<_>>()
    };
    let pair = handles(cx);
    assert_eq!(pair.len(), 2);
    assert!(pair[1].distance(tip) < 0.01);
    let one = tip + Vec2::new(10., 36.);
    down(tip, true, w, cx);
    drag(one, w, cx);
    assert_eq!(
        view.read(cx).editor.tangent_drag().unwrap().0,
        TangentMode::Independent
    );
    assert!(handles(cx)[0].distance(pair[0]) < 0.01);
    assert!(handles(cx)[1].distance(one) < 0.01);
    w.dispatch_keystroke(gpui::Keystroke::parse("escape").unwrap(), cx);
    assert_eq!(view.read(cx).editor.doc(), &pulled);
    w.dispatch_keystroke(gpui::Keystroke::parse("ctrl-z").unwrap(), cx);
    assert_eq!(view.read(cx).editor.doc(), &before);
}

#[test]
#[ignore = "opens a GPUI test window on a graphical desktop"]
fn captured_motion_outside_window() {
    let done = Arc::new(AtomicBool::new(false));
    let passed = done.clone();
    Application::new().with_assets(icons::Icons).run(move |cx| {
        cx.open_window(WindowOptions::default(), move |w, cx| {
            let view = cx.new(|cx| Studio::new(w, cx));
            let test = view.clone();
            w.on_next_frame(move |w, _| {
                w.on_next_frame(move |w, cx| {
                    scrub_events(&test, w, cx);
                    canvas_events(&test, w, cx);
                    passed.store(true, Ordering::Relaxed);
                    cx.quit()
                })
            });
            view
        })
        .unwrap();
        cx.activate(true)
    });
    assert!(done.load(Ordering::Relaxed));
}
