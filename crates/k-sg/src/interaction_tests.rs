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

/// The view reaches its goal over several frames and keeps the pointed spot.
fn glide_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let at = view.read(cx).view.center() + Vec2::new(120., 60.);
    let spot = view.read(cx).world(at);
    let start = view.read(cx).camera;
    view.update(cx, |s, cx| {
        s.wheel(
            &ScrollWheelEvent {
                position: point(px(at.x as f32), px(at.y as f32)),
                delta: gpui::ScrollDelta::Lines(point(0., 3.)),
                modifiers: Default::default(),
                touch_phase: Default::default(),
            },
            w,
            cx,
        );
        assert_eq!(s.camera, start, "no jump");
        let mut last = start.zoom;
        let mut steps = 0;
        while s.glide.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(8));
            s.step_glide();
            assert!(s.camera.zoom > last && s.world(at).distance(spot) < 1e-3);
            last = s.camera.zoom;
            steps += 1
        }
        assert!(steps > 5, "{steps}");
        s.camera = start;
    });

    // F shows the selection from any tool, and only Shift+F draws frames.
    let press = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let tool = view.read(cx).tool;
    view.update(cx, |s, _| s.tool = Tool::Select);
    press("f", w, cx);
    view.update(cx, |s, _| {
        assert!(s.tool == Tool::Select && s.glide.is_some());
        s.glide = None;
        s.camera = start
    });
    press("shift-f", w, cx);
    view.update(cx, |s, _| {
        assert!(s.tool == Tool::Frame);
        s.tool = tool
    });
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
    for (key, mode) in [
        ("1", SelectionMode::Vertex),
        ("2", SelectionMode::Edge),
        ("3", SelectionMode::Face),
        ("a", SelectionMode::Auto),
    ] {
        w.dispatch_keystroke(gpui::Keystroke::parse(key).unwrap(), cx);
        assert_eq!(view.read(cx).editor.selection_mode, mode);
    }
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

    // The same rings work in V, without choosing a point first.
    view.update(cx, |s, _| s.tool = Tool::Select);
    let s = view.read(cx);
    let (z, id) = (s.camera.zoom, s.editor.primary());
    let grips = s.editor.round_grips(z, false);
    let grip = grips.iter().find(|g| g.origin == grip.origin).unwrap();
    let ring = screen(grip.position(z), cx);
    let end = ring + grip.axis * 30.;
    for key in ["escape", "ctrl-z"] {
        press(ring, w, cx);
        drag(end, w, cx);
        assert!(view.read(cx).editor.rounding());
        assert_ne!(view.read(cx).editor.doc(), &before);
        if key == "ctrl-z" {
            release(end, w, cx)
        }
        w.dispatch_keystroke(gpui::Keystroke::parse(key).unwrap(), cx);
        assert_eq!(view.read(cx).editor.doc(), &before);
        assert!(view.read(cx).tool == Tool::Select);
        assert_eq!(view.read(cx).editor.primary(), id);
    }
    w.dispatch_keystroke(gpui::Keystroke::parse("ctrl-b").unwrap(), cx);
    let reach = |cx: &App| view.read(cx).editor.selected_metaball().unwrap().1.reach;
    let start = reach(cx);
    let handles = view.read(cx).editor.handles(z);
    let at = handles.iter().find(|h| h.0 == Handle::Reach).unwrap().1;
    let at = screen(at, cx);
    for key in ["escape", "ctrl-z"] {
        press(at, w, cx);
        drag(at + Vec2::new(20., 0.), w, cx);
        assert!((reach(cx) - start - 20. / z).abs() < 0.01);
        if key == "ctrl-z" {
            release(at + Vec2::new(20., 0.), w, cx)
        }
        w.dispatch_keystroke(gpui::Keystroke::parse(key).unwrap(), cx);
        assert_eq!(reach(cx), start);
    }
    let smooth = |cx: &App| view.read(cx).editor.selected_metaball().unwrap().1.smooth;
    for on in [true, false] {
        view.update(cx, |s, cx| s.act(Action::Squircle(on), w, cx));
        assert_eq!(smooth(cx), if on { 1. } else { 0. });
    }
    for left in [1., 0.] {
        w.dispatch_keystroke(gpui::Keystroke::parse("ctrl-z").unwrap(), cx);
        assert_eq!(smooth(cx), left);
    }
    w.dispatch_keystroke(gpui::Keystroke::parse("ctrl-shift-b").unwrap(), cx);
    assert!(view.read(cx).editor.doc().items().eq(before.items()));
    for _ in 0..2 {
        w.dispatch_keystroke(gpui::Keystroke::parse("ctrl-z").unwrap(), cx);
    }
    assert_eq!(view.read(cx).editor.doc(), &before);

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

fn crossing_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    // One contour with two lobes, and a blade without an anchor on its tip.
    let shape = |data: &str| {
        let raw = BezPath::from_svg(data).unwrap();
        Item::new(Kind::Path(raw), Rect::new(0., 0., 1000., 1000.), INK)
    };
    let mut e = Editor::default();
    e.insert(
        vec![shape("M0 0 C.3 0 .3 .4 .6 .4 L.6 0 C.3 0 .3 .4 0 .4 Z")],
        Vec2::ZERO,
    );
    let lobes = e.primary().unwrap();
    view.update(cx, |s, _| {
        s.editor = e;
        s.tool = Tool::Select;
        s.fit(false);
    });
    let screen = |p: Point, cx: &App| {
        let s = view.read(cx);
        let p = s.view.center() + s.camera.screen(p).to_vec2();
        point(px(p.x as f32), px(p.y as f32))
    };
    let down = |p, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            s.down(
                &MouseDownEvent {
                    button: MouseButton::Left,
                    position: p,
                    click_count: 1,
                    ..Default::default()
                },
                w,
                cx,
            )
        })
    };
    let drag = |p, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            s.motion(
                &MouseMoveEvent {
                    pressed_button: Some(MouseButton::Left),
                    position: p,
                    modifiers: Default::default(),
                },
                w,
                cx,
            )
        })
    };
    let up = |p, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            s.up(
                &MouseUpEvent {
                    button: MouseButton::Left,
                    position: p,
                    click_count: 1,
                    modifiers: Default::default(),
                },
                w,
                cx,
            )
        })
    };
    let key = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let before = view.read(cx).editor.doc().clone();
    let (left, right) = (Point::new(40., 200.), Point::new(560., 200.));

    // Click one area to split it off.
    key("shift-m", w, cx);
    assert!(view.read(cx).tool == Tool::Build);
    for cancel in [true, false] {
        let p = screen(left, cx);
        down(p, w, cx);
        assert!(view.read(cx).editor.building().is_some());
        if cancel {
            key("escape", w, cx);
            assert!(view.read(cx).editor.building().is_none());
            assert_eq!(view.read(cx).editor.doc(), &before);
        } else {
            up(p, w, cx);
            assert_eq!(view.read(cx).editor.doc().items().count(), 2);
            assert!(view.read(cx).tool == Tool::Build);
            key("ctrl-z", w, cx);
            assert_eq!(view.read(cx).editor.doc(), &before);
        }
    }
    key("enter", w, cx);
    assert_eq!(view.read(cx).editor.doc().items().count(), 2);
    key("ctrl-z", w, cx);
    assert_eq!(view.read(cx).editor.doc(), &before);

    // Turn one side and keep a single object.
    key("shift-r", w, cx);
    assert!(view.read(cx).tool == Tool::Pivot);
    for cancel in [true, false] {
        let (a, b) = (screen(right, cx), screen(Point::new(520., 330.), cx));
        down(a, w, cx);
        drag(b, w, cx);
        let (at, angle) = view.read(cx).editor.pivoting().unwrap();
        assert!(at.distance(Point::new(300., 200.)) < 1e-3, "{at:?}");
        assert!(angle > 20. && angle < 45.);
        assert_ne!(view.read(cx).editor.doc(), &before);
        if cancel {
            key("escape", w, cx)
        } else {
            up(b, w, cx);
            assert_eq!(view.read(cx).editor.doc().items().count(), 1);
            assert!(view.read(cx).tool == Tool::Pivot);
            key("ctrl-z", w, cx)
        }
        assert_eq!(view.read(cx).editor.doc(), &before);
    }
    let crossing = screen(Point::new(300., 200.), cx);
    down(crossing, w, cx);
    up(crossing, w, cx);
    assert!(view.read(cx).center.is_some());
    assert_eq!(view.read(cx).editor.doc(), &before);

    // The tip shortcut uses the segment under the pointer.
    view.update(cx, |s, _| {
        s.editor
            .insert(vec![shape("M.15 .6 C.15 .2 .45 .2 .45 .6 Z")], Vec2::ZERO);
        s.fit(false);
    });
    let blade = view.read(cx).editor.primary().unwrap();
    assert_ne!(blade, lobes);
    let count = |cx: &App| {
        let e = &view.read(cx).editor;
        curve_handles(&e.eval(blade).path)
            .iter()
            .filter(|h| h.origin.is_none())
            .count()
    };
    key("a", w, cx);
    let anchors = count(cx);
    // On the curve, 35% along.
    drag(screen(Point::new(234.525, 327.), cx), w, cx);
    assert!(matches!(
        view.read(cx).curve_hover,
        Some(CurveTarget::Segment(1, _))
    ));
    let before = view.read(cx).editor.doc().clone();
    key("e", w, cx);
    assert_eq!(count(cx), anchors + 1);
    assert_eq!(view.read(cx).editor.anchors().len(), 1);
    key("ctrl-z", w, cx);
    assert_eq!(view.read(cx).editor.doc(), &before);

    // A again selects all points.
    key("a", w, cx);
    assert_eq!(view.read(cx).editor.anchors().len(), anchors);

    // Alt switches to the center and back while the pointer rests.
    key("v", w, cx);
    key("r", w, cx);
    let (from, to) = (Point::new(700., 700.), Point::new(760., 740.));
    down(screen(from, cx), w, cx);
    drag(screen(to, cx), w, cx);
    let width = |cx: &App| view.read(cx).editor.bounds(true).unwrap().width();
    let small = width(cx);
    for (alt, factor) in [(true, 2.), (false, 1.), (true, 2.)] {
        let event = ModifiersChangedEvent {
            modifiers: gpui::Modifiers {
                alt,
                ..Default::default()
            },
            ..Default::default()
        };
        view.update(cx, |s, cx| s.modifiers(&event, w, cx));
        assert!((width(cx) - small * factor).abs() < 1e-3);
    }
    key("escape", w, cx);
    assert_eq!(view.read(cx).editor.doc(), &before);

    // O mirrors in both selection tools, and D takes neighbors along.
    view.update(cx, |s, _| s.editor.select(Some(blade), false));
    for tool in ["v", "a"] {
        key(tool, w, cx);
        for flip in ["o", "shift-o"] {
            key(flip, w, cx);
            assert_ne!(view.read(cx).editor.doc(), &before);
            key("ctrl-z", w, cx);
            assert_eq!(view.read(cx).editor.doc(), &before);
        }
    }
    // The pointer beside or above the shape chooses the direction.
    let r = view.read(cx).editor.bounds(true).unwrap();
    let results = [
        (Vec2::new(r.width() * 0.4, 0.), "o"),
        (Vec2::new(0., r.height() * -0.4), "o"),
        (Vec2::new(0., r.height() * -0.4), "shift-o"),
    ]
    .map(|(away, name)| {
        drag(screen(r.center() + away, cx), w, cx);
        key(name, w, cx);
        let doc = view.read(cx).editor.doc().clone();
        key("ctrl-z", w, cx);
        doc
    });
    assert_eq!(results[0], results[2]);
    assert_ne!(results[0], results[1]);
    key("d", w, cx);
    let s = view.read(cx);
    let at = s.editor.eval(blade).path.elements()[0].end_point().unwrap();
    down(screen(at, cx), w, cx);
    drag(screen(at + Vec2::new(-40., 30.), cx), w, cx);
    assert!(view.read(cx).editor.proportional_drag());
    assert_eq!(view.read(cx).editor.range, None);
    let wide = view.read(cx).editor.doc().clone();
    key("[", w, cx);
    key("[", w, cx);
    assert!(view.read(cx).editor.range.is_some());
    assert_ne!(view.read(cx).editor.doc(), &wide);
    key("escape", w, cx);
    assert_eq!(view.read(cx).editor.doc(), &before);
    key("d", w, cx);
    assert!(!view.read(cx).editor.proportional);

    // Outside a corner a drag turns, but a click selects as usual.
    key("v", w, cx);
    view.update(cx, |s, _| s.editor.select(Some(blade), false));
    let s = view.read(cx);
    let r = s.editor.bounds(true).unwrap();
    let corner = Point::new(r.x1, r.y1) + Vec2::new(10., 10.) / s.camera.zoom;
    let corner = screen(corner, cx);
    down(corner, w, cx);
    assert!(view.read(cx).editor.pivoting().is_some());
    drag(screen(r.center(), cx), w, cx);
    drag(screen(Point::new(r.x0, r.y1 + 50.), cx), w, cx);
    assert_ne!(view.read(cx).editor.doc(), &before);
    key("escape", w, cx);
    assert_eq!(view.read(cx).editor.doc(), &before);
    down(corner, w, cx);
    up(corner, w, cx);
    assert!(view.read(cx).editor.selected().is_empty());
    assert_eq!(view.read(cx).editor.doc(), &before);
}

/// Groups open with a double click and close with Escape. Masks cut their content.
fn group_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let mut e = Editor::default();
    for x in [0., 80., 400.] {
        let r = Rect::new(x, 0., x + 100., 100.);
        e.insert(
            vec![Item::new(Kind::Rectangle { radius: 0. }, r, INK)],
            Vec2::ZERO,
        );
    }
    let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
    e.select(Some(ids[0]), false);
    e.select(Some(ids[1]), true);
    let before: Vec<_> = e.doc().items().cloned().collect();
    view.update(cx, |s, _| {
        s.editor = e;
        s.tool = Tool::Select;
        s.fit(false);
    });
    let click = |x: f64, count: usize, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            let p = s.view.center() + s.camera.screen(Point::new(x, 50.)).to_vec2();
            let position = point(px(p.x as f32), px(p.y as f32));
            for click_count in 1..=count {
                let down = MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    click_count,
                    ..Default::default()
                };
                s.down(&down, w, cx);
                let up = MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    click_count,
                    modifiers: Default::default(),
                };
                s.up(&up, w, cx);
            }
        })
    };
    let key = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let selected = |cx: &App| view.read(cx).editor.selected().to_vec();
    key("ctrl-g", w, cx);
    key("escape", w, cx);
    assert!(selected(cx).is_empty());
    click(20., 1, w, cx);
    assert_eq!(selected(cx), ids[..2]);
    click(20., 2, w, cx);
    assert_eq!(selected(cx), ids[..1]);
    assert!(view.read(cx).tool == Tool::Select);
    key("escape", w, cx);
    assert_eq!(selected(cx), ids[..2]);
    // The next double click edits points, as for any plain shape.
    click(20., 2, w, cx);
    click(20., 2, w, cx);
    assert!(view.read(cx).tool == Tool::Direct);
    key("v", w, cx);
    key("escape", w, cx);
    key("ctrl-shift-g", w, cx);
    assert!(view.read(cx).editor.doc().items().eq(&before));

    key("ctrl-m", w, cx);
    assert!(view.read(cx).editor.is_mask(ids[1]));
    click(20., 1, w, cx);
    assert!(selected(cx).is_empty());
    click(90., 1, w, cx);
    assert_eq!(selected(cx), ids[..2]);
    key("ctrl-shift-m", w, cx);
    assert!(view.read(cx).editor.doc().items().eq(&before));
}

fn part_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let mut e = Editor::default();
    let item = Item::new(
        Kind::Rectangle { radius: 0. },
        Rect::new(0., 0., 100., 100.),
        INK,
    );
    e.insert(vec![item], Vec2::ZERO);
    let id = e.doc().items().next().unwrap().id;
    e.select(Some(id), false);
    view.update(cx, |s, _| {
        s.editor = e;
        s.tool = Tool::Select;
        s.fit(false);
    });
    let key = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let count = |cx: &App| view.read(cx).editor.doc().items().count();
    key("ctrl-k", w, cx);
    let part = view.read(cx).editor.selected_copy().unwrap().part;
    // Drag a copy from the list: nothing is placed before the canvas.
    let at = |p: Point| point(px(p.x as f32), px(p.y as f32));
    let goal = view.read(cx).view.center() + Vec2::new(90., 40.);
    let motion = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseMoveEvent {
            position: at(p),
            pressed_button: Some(MouseButton::Left),
            modifiers: Default::default(),
        };
        view.update(cx, |s, cx| s.motion(&e, w, cx))
    };
    let release = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseUpEvent {
            button: MouseButton::Left,
            position: at(p),
            modifiers: Default::default(),
            click_count: 1,
        };
        view.update(cx, |s, cx| s.up(&e, w, cx))
    };
    let from = Point::new(40., 600.);
    let take =
        |cx: &mut App| view.update(cx, |s, _| s.carried = Some(parts::Carried::new(part, from)));
    take(cx);
    motion(from + Vec2::new(20., 0.), w, cx);
    assert_eq!(count(cx), 1);
    motion(goal, w, cx);
    assert_eq!(count(cx), 2);
    key("escape", w, cx);
    assert_eq!(count(cx), 1);
    release(goal, w, cx);
    assert_eq!(count(cx), 1);
    take(cx);
    motion(goal, w, cx);
    motion(goal + Vec2::new(30., 0.), w, cx);
    release(goal + Vec2::new(30., 0.), w, cx);
    assert_eq!(count(cx), 2);
    let shift = view.read(cx).camera.zoom;
    let placed = view.read(cx).editor.bounds(true).unwrap().center();
    let expected = view.read(cx).world(goal + Vec2::new(30., 0.));
    assert!(placed.distance(expected) < 12. / shift, "{placed:?}");
    key("ctrl-z", w, cx);
    assert_eq!(count(cx), 1);
    // Escape before the canvas, and a plain click.
    take(cx);
    key("escape", w, cx);
    motion(goal, w, cx);
    assert_eq!(count(cx), 1);
    take(cx);
    release(from, w, cx);
    assert_eq!(count(cx), 2);
    assert_eq!(view.read(cx).editor.selected_copy().unwrap().uses, 2);
    key("ctrl-shift-k", w, cx);
    assert!(view.read(cx).editor.selected_copy().is_none());
    // The other copy still belongs to the part.
    assert_eq!(view.read(cx).editor.doc().copies(part).count(), 1);
}

fn serif_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let mut e = Editor::default();
    let r = Rect::new(0., 0., 40., 300.);
    e.insert(
        vec![Item::new(Kind::Rectangle { radius: 0. }, r, INK)],
        Vec2::ZERO,
    );
    e.snap = false;
    e.smart = false;
    let id = e.primary().unwrap();
    let before = e.doc().clone();
    view.update(cx, |s, _| {
        s.editor = e;
        s.tool = Tool::Direct;
        s.fit(false);
    });
    let key = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let send = |p: Point, what: &str, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            let p = s.view.center() + s.camera.screen(p).to_vec2();
            let position = point(px(p.x as f32), px(p.y as f32));
            let (button, modifiers) = (MouseButton::Left, Default::default());
            match what {
                "down" => s.down(
                    &MouseDownEvent {
                        button,
                        position,
                        click_count: 1,
                        ..Default::default()
                    },
                    w,
                    cx,
                ),
                "move" => s.motion(
                    &MouseMoveEvent {
                        position,
                        pressed_button: Some(button),
                        modifiers,
                    },
                    w,
                    cx,
                ),
                _ => s.up(
                    &MouseUpEvent {
                        button,
                        position,
                        modifiers,
                        click_count: 1,
                    },
                    w,
                    cx,
                ),
            }
        })
    };
    let tip = |cx: &App| {
        let all = view.read(cx).editor.serif_handles();
        let mut tips = all.iter().filter(|h| h.part == SerifPart::Tip);
        tips.next().unwrap().at
    };
    let doc = |cx: &App| view.read(cx).editor.doc().clone();
    let count = |cx: &App| view.read(cx).editor.item(id).serifs().len();
    // S alone stretches handles in the Direct tool.
    key("shift-s", w, cx);
    assert!(view.read(cx).tool == Tool::Serif);
    let side = Point::new(20., 0.);
    send(side, "down", w, cx);
    send(side, "up", w, cx);
    assert_eq!(count(cx), 1);
    assert!(view.read(cx).tool == Tool::Serif);
    // A tip follows the pointer out of the window, and Escape brings it back.
    let shaped = doc(cx);
    let at = tip(cx);
    send(at, "down", w, cx);
    send(at + Vec2::new(-5000., -20.), "move", w, cx);
    assert!(tip(cx).x < at.x - 1000.);
    key("escape", w, cx);
    assert_eq!(doc(cx), shaped);
    send(at, "up", w, cx);
    send(at, "down", w, cx);
    send(at + Vec2::new(-20., -20.), "move", w, cx);
    send(at + Vec2::new(-20., -20.), "up", w, cx);
    assert!(view.read(cx).tool == Tool::Serif);
    assert_ne!(doc(cx), shaped);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), shaped);
    // S stretches the point that the last drag has chosen, until a click.
    let at = tip(cx);
    send(at, "move", w, cx);
    key("s", w, cx);
    assert!(view.read(cx).editor.transforming().is_some());
    send(at + Vec2::new(-40., 0.), "move", w, cx);
    assert!(tip(cx).x < at.x - 5.);
    send(at + Vec2::new(-40., 0.), "down", w, cx);
    send(at + Vec2::new(-40., 0.), "up", w, cx);
    assert!(view.read(cx).editor.transforming().is_none());
    assert!(view.read(cx).tool == Tool::Serif);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), shaped);
    // T slants the side although a point is chosen, and Escape takes it back.
    assert_eq!(view.read(cx).editor.chosen_serif_handles().len(), 1);
    send(Point::new(120., -60.), "move", w, cx);
    key("r", w, cx);
    let slides = |cx: &App| view.read(cx).editor.transforming().unwrap().sliding;
    assert_eq!(slides(cx), None);
    key("t", w, cx);
    assert_eq!(slides(cx), Some(true));
    send(Point::new(180., 0.), "move", w, cx);
    assert_ne!(doc(cx), shaped);
    key("escape", w, cx);
    assert_eq!(doc(cx), shaped);
    assert!(view.read(cx).tool == Tool::Serif);
    // The first Escape only forgets the point. Then R slants the side.
    key("escape", w, cx);
    assert!(view.read(cx).editor.chosen_serif_handles().is_empty());
    let above = Point::new(120., -60.);
    send(above, "move", w, cx);
    key("r", w, cx);
    send(above + Vec2::new(60., 60.), "move", w, cx);
    let sliding = |cx: &App| view.read(cx).editor.transforming().unwrap().sliding;
    assert_eq!(sliding(cx), Some(true));
    let xs = |cx: &App| {
        let b = view.read(cx).editor.eval(id).rect;
        (b.x0, b.x1)
    };
    assert!((xs(cx).0).abs() < 1e-6 && (xs(cx).1 - 40.).abs() < 1e-6);
    key("r", w, cx);
    assert_eq!(sliding(cx), Some(false));
    key("escape", w, cx);
    assert_eq!(doc(cx), shaped);
    // A drag from the blank area chooses endings, and keeps the tool.
    send(Point::new(-60., -60.), "down", w, cx);
    send(Point::new(100., 30.), "move", w, cx);
    send(Point::new(100., 30.), "up", w, cx);
    assert!(view.read(cx).tool == Tool::Serif);
    assert_eq!(view.read(cx).editor.serif_edges().len(), 1);
    // O turns the chosen ending over, or without one the shape.
    let brush = |s: &mut Studio, _: &mut Context<Studio>| {
        s.editor.set_serif_style(SerifStyle::Brush).unwrap()
    };
    view.update(cx, brush);
    let brushed = doc(cx);
    key("o", w, cx);
    assert!(view.read(cx).tool == Tool::Serif);
    assert_ne!(doc(cx), brushed);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), brushed);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), shaped);
    // Delete takes the ending away, never the shape.
    key("delete", w, cx);
    assert_eq!(count(cx), 0);
    key("delete", w, cx);
    assert_eq!(doc(cx).items().count(), 1);
    key("ctrl-z", w, cx);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), before);
    key("escape", w, cx);
    key("escape", w, cx);
    assert!(view.read(cx).tool == Tool::Select);
}

/// The line between the handles, and the buttons for curves that have keys.
fn tension_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let mut e = Editor::default();
    let r = Rect::new(0., 0., 300., 300.);
    e.insert(vec![Item::new(Kind::Ellipse, r, INK)], Vec2::ZERO);
    (e.snap, e.smart, e.mirror) = (false, false, false);
    let id = e.primary().unwrap();
    let before = e.doc().clone();
    view.update(cx, |s, _| {
        s.editor = e;
        s.tool = Tool::Direct;
        s.fit(false);
    });
    let key = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let button = MouseButton::Left;
    let place = |p: Point, cx: &App| {
        let s = view.read(cx);
        let p = s.view.center() + s.camera.screen(p).to_vec2();
        point(px(p.x as f32), px(p.y as f32))
    };
    let motion = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseMoveEvent {
            position: place(p, cx),
            pressed_button: None,
            modifiers: Default::default(),
        };
        view.update(cx, |s, cx| s.motion(&e, w, cx))
    };
    let down = |p: Point, click_count, w: &mut Window, cx: &mut App| {
        let e = MouseDownEvent {
            button,
            position: place(p, cx),
            click_count,
            ..Default::default()
        };
        view.update(cx, |s, cx| s.down(&e, w, cx))
    };
    let up = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseUpEvent {
            button,
            position: place(p, cx),
            modifiers: Default::default(),
            click_count: 1,
        };
        view.update(cx, |s, cx| s.up(&e, w, cx))
    };
    let doc = |cx: &App| view.read(cx).editor.doc().clone();
    // G twice slides a point along the curve, and a click or Escape ends it.
    let rim = Point::new(300., 150.);
    motion(rim, w, cx);
    down(rim, 1, w, cx);
    up(rim, w, cx);
    let sliding = |cx: &App| view.read(cx).editor.transforming().and_then(|t| t.sliding);
    let round = |cx: &App| {
        let p = view.read(cx).editor.selected_junctions()[0].at;
        (p.distance(r.center()) - 150.).abs() < 0.1
    };
    for confirm in [false, true] {
        key("g", w, cx);
        assert_eq!(sliding(cx), Some(false));
        motion(Point::new(280., 230.), w, cx);
        assert!(!round(cx));
        key("g", w, cx);
        assert_eq!(sliding(cx), Some(true));
        assert!(round(cx) && doc(cx) != before);
        if confirm {
            down(Point::new(280., 230.), 1, w, cx);
            up(Point::new(280., 230.), w, cx);
            assert!(sliding(cx).is_none() && doc(cx) != before);
            key("ctrl-z", w, cx)
        } else {
            key("escape", w, cx)
        }
        assert_eq!(doc(cx), before);
        motion(rim, w, cx)
    }
    // The line of one quarter appears over the curve and stays on the way to it.
    let t = view.read(cx).editor.tunni(1).unwrap();
    let line = t.tips[0].lerp(t.tips[1], 0.5);
    let center = r.center();
    let curve = center + (line - center).normalize() * 150.;
    motion(line, w, cx);
    assert!(view.read(cx).tunni_at(line).is_none());
    motion(curve, w, cx);
    assert!(view.read(cx).shown_tunni().is_some());
    motion(line, w, cx);
    assert_eq!(view.read(cx).tunni_at(line), Some(1));
    let out = line + (line - center) * 0.2;
    down(line, 1, w, cx);
    motion(out, w, cx);
    assert_eq!(view.read(cx).editor.pulling_tunni(), Some(1));
    assert_ne!(doc(cx), before);
    key("escape", w, cx);
    assert_eq!(doc(cx), before);
    assert!(view.read(cx).tool == Tool::Direct);
    up(out, w, cx);
    motion(curve, w, cx);
    motion(line, w, cx);
    down(line, 1, w, cx);
    motion(out, w, cx);
    up(out, w, cx);
    assert_eq!(view.read(cx).editor.anchors().len(), 2);
    assert_eq!(view.read(cx).editor.item(id).point_edits().unwrap().1, 0);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), before);
    // Uneven sides, then a double click on the line.
    view.update(cx, |s, _| {
        s.editor.press_tunni(line, 1);
        s.editor.finish();
        s.editor.command(Command::Set(Field::Tension(0), 0.8));
    });
    let uneven = doc(cx);
    let t = view.read(cx).editor.tunni(1).unwrap();
    let line = t.tips[0].lerp(t.tips[1], 0.5);
    view.update(cx, |s, _| s.tension = Some(1));
    down(line, 1, w, cx);
    up(line, w, cx);
    down(line, 2, w, cx);
    up(line, w, cx);
    let [a, b] = view.read(cx).editor.tunni(1).unwrap().tensions().unwrap();
    assert!((a - b).abs() < 1e-6);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), uneven);

    // An inspection only runs on N. Escape closes it before it leaves the tool.
    assert!(view.read(cx).editor.report().is_none());
    key("n", w, cx);
    assert!(view.read(cx).editor.report().flatten().is_some());
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), before);
    assert_eq!(
        view.read(cx).editor.report().map(|r| r.is_some()),
        Some(false)
    );
    key("escape", w, cx);
    assert!(view.read(cx).editor.report().is_none());
    assert!(view.read(cx).tool == Tool::Direct);
    // C opens the contour at the chosen anchor, and Ctrl J closes it.
    let at = junctions(&view.read(cx).editor.eval(id).path)[1].at;
    motion(at, w, cx);
    down(at, 1, w, cx);
    up(at, w, cx);
    key("c", w, cx);
    let open = |cx: &App| {
        let path = &view.read(cx).editor.eval(id).path;
        !path.elements().contains(&PathEl::ClosePath)
    };
    assert!(open(cx));
    key("ctrl-j", w, cx);
    assert!(!open(cx));
    key("ctrl-z", w, cx);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), before);
    key("escape", w, cx);
    assert!(view.read(cx).tool == Tool::Select);
}

/// Signs of a relation, the choice of a side and the axis of a kept symmetry.
fn relation_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let mut e = Editor::default();
    let bars = [0., 100., 200.].map(|x| {
        let r = Rect::new(x, 0., x + 40., 300.);
        e.insert(
            vec![Item::new(Kind::Rectangle { radius: 0. }, r, INK)],
            Vec2::ZERO,
        );
        e.primary().unwrap()
    });
    for (k, id) in bars.into_iter().enumerate() {
        e.select(Some(id), k > 0)
    }
    e.relate(RelationKind::EqualWidth).unwrap();
    let id = e.relation_marks()[0].relation;
    (e.snap, e.smart) = (false, false);
    let before = e.doc().clone();
    view.update(cx, |s, _| {
        s.editor = e;
        s.tool = Tool::Select;
        s.fit(false);
    });
    let key = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let button = MouseButton::Left;
    let place = |p: Point, cx: &App| {
        let s = view.read(cx);
        let p = s.view.center() + s.camera.screen(p).to_vec2();
        point(px(p.x as f32), px(p.y as f32))
    };
    let motion = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseMoveEvent {
            position: place(p, cx),
            pressed_button: None,
            modifiers: Default::default(),
        };
        view.update(cx, |s, cx| s.motion(&e, w, cx))
    };
    let down = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseDownEvent {
            button,
            position: place(p, cx),
            click_count: 1,
            ..Default::default()
        };
        view.update(cx, |s, cx| s.down(&e, w, cx))
    };
    let up = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseUpEvent {
            button,
            position: place(p, cx),
            modifiers: Default::default(),
            click_count: 1,
        };
        view.update(cx, |s, cx| s.up(&e, w, cx))
    };
    let doc = |cx: &App| view.read(cx).editor.doc().clone();
    let rect = |id: Id, cx: &App| view.read(cx).editor.eval(id).rect;

    // Clicking a numeric relation badge opens direct text input; Escape cancels, Enter commits.
    let sign = {
        let s = view.read(cx);
        let b = s.badges().into_iter().find(|b| b.sign == 1).unwrap();
        s.world(b.area.center())
    };
    motion(sign, w, cx);
    down(sign, w, cx);
    up(sign, w, cx);
    assert!(
        view.read(cx)
            .number
            .as_ref()
            .is_some_and(|n| n.field == Field::Relation(id))
    );
    key("escape", w, cx);
    assert!(view.read(cx).number.is_none());
    assert_eq!(doc(cx), before);

    // Dragging a numeric relation badge horizontally scrubs its value; 1 Undo restores it.
    down(sign, w, cx);
    let dragged = sign + Vec2::new(20., 0.);
    let drag_ev = MouseMoveEvent {
        position: place(dragged, cx),
        pressed_button: Some(button),
        modifiers: Default::default(),
    };
    view.update(cx, |s, cx| s.motion(&drag_ev, w, cx));
    up(dragged, w, cx);
    assert!(view.read(cx).number.is_none());
    assert_ne!(doc(cx), before);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), before);

    // Escape leaves the choice of a side, and a click decides it.
    let bar = bars[0];
    view.update(cx, |s, _| {
        s.editor.select(Some(bar), false);
        s.shaping = Some(SymmetryKind::Mirror);
    });
    let side = Point::new(8., 150.);
    motion(side, w, cx);
    key("escape", w, cx);
    assert!(view.read(cx).shaping.is_none());
    assert_eq!(doc(cx), before);
    view.update(cx, |s, _| s.shaping = Some(SymmetryKind::Mirror));
    down(side, w, cx);
    up(side, w, cx);
    assert!(view.read(cx).shaping.is_none());
    assert!(view.read(cx).editor.symmetry_axis().is_some());
    let kept = doc(cx);

    // The axis changes the width of every bar, and Escape brings it back.
    let grip = view.read(cx).editor.axis_grips(view.read(cx).camera.zoom)[0];
    let out = grip + Vec2::new(10., 0.);
    motion(grip, w, cx);
    down(grip, w, cx);
    motion(out, w, cx);
    assert!(view.read(cx).editor.dragging_axis());
    assert!((rect(bar, cx).width() - 60.).abs() < 1e-3);
    key("escape", w, cx);
    assert_eq!(doc(cx), kept);
    up(out, w, cx);
    motion(grip, w, cx);
    down(grip, w, cx);
    motion(out, w, cx);
    up(out, w, cx);
    for id in bars {
        assert!((rect(id, cx).width() - 60.).abs() < 1e-3)
    }
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), kept);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), before);
}

/// Typing the way an input method on Windows calls the window.
fn letter_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    use gpui::EntityInputHandler;
    let mut e = Editor::default();
    e.create(Point::ZERO, Kind::Ellipse, INK);
    e.drag_to(Point::new(400., 200.), false, 0.);
    e.finish();
    e.select(None, false);
    let before = e.doc().clone();
    view.update(cx, |s, _| {
        s.editor = e;
        s.tool = Tool::Select;
        s.fit(false);
    });
    let key = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let click = |p: Point, count: usize, w: &mut Window, cx: &mut App| {
        let position = view.update(cx, |s, _| {
            let p = s.view.center() + s.camera.screen(p).to_vec2();
            point(px(p.x as f32), px(p.y as f32))
        });
        let down = MouseDownEvent {
            button: MouseButton::Left,
            position,
            click_count: count,
            ..Default::default()
        };
        let up = MouseUpEvent {
            button: MouseButton::Left,
            position,
            click_count: count,
            modifiers: Default::default(),
        };
        view.update(cx, |s, cx| {
            s.down(&down, w, cx);
            s.up(&up, w, cx)
        })
    };
    let content = |cx: &App| {
        let typing = view.read(cx).editor.typing();
        typing.map(|t| t.content().to_owned())
    };
    key("t", w, cx);
    assert!(view.read(cx).tool == Tool::Text);
    // A click without letters changes nothing.
    click(Point::new(20., 230.), 1, w, cx);
    assert_eq!(content(cx).as_deref(), Some(""));
    key("escape", w, cx);
    assert!(view.read(cx).tool == Tool::Select);
    assert_eq!(*view.read(cx).editor.doc(), before);
    assert!(!view.read(cx).editor.can_redo());

    key("t", w, cx);
    click(Point::new(20., 230.), 1, w, cx);
    view.update(cx, |s, cx| {
        s.replace_and_mark_text_in_range(None, "か𠮷", Some(3..3), w, cx);
        assert_eq!(s.marked_text_range(w, cx), Some(0..3));
        let selected = s.selected_text_range(false, w, cx).unwrap();
        assert_eq!(selected.range, 3..3);
        // The candidates appear at the caret, on the canvas.
        let area = Bounds::default();
        let a = s.bounds_for_range(0..0, area, w, cx).unwrap();
        let b = s.bounds_for_range(3..3, area, w, cx).unwrap();
        assert!(s.view.contains(pt(a.origin)) && a.origin.x < b.origin.x);
        s.replace_text_in_range(None, "家", w, cx);
        assert_eq!(s.marked_text_range(w, cx), None);
        // A canceled composition leaves nothing.
        s.replace_and_mark_text_in_range(None, "ぞく", None, w, cx);
        s.replace_text_in_range(None, "", w, cx);
        assert_eq!(s.text_for_range(0..9, &mut None, w, cx).unwrap(), "家");
    });
    // Keys of other tools do not act on typed letters.
    key("enter", w, cx);
    view.update(cx, |s, cx| s.replace_text_in_range(None, "AB", w, cx));
    key("left", w, cx);
    key("backspace", w, cx);
    assert_eq!(content(cx).as_deref(), Some("家\nB"));
    key("ctrl-z", w, cx);
    assert_eq!(content(cx).as_deref(), Some("家\nAB"));
    key("ctrl-shift-z", w, cx);
    key("ctrl-a", w, cx);
    key("delete", w, cx);
    assert_eq!(content(cx).as_deref(), Some(""));
    key("ctrl-z", w, cx);
    key("escape", w, cx);
    assert_eq!(content(cx), None);
    assert_ne!(*view.read(cx).editor.doc(), before);
    key("ctrl-z", w, cx);
    assert_eq!(*view.read(cx).editor.doc(), before);
    key("ctrl-shift-z", w, cx);
    // Two clicks go back into the letters, and outside ends typing.
    let at = |cx: &App| {
        let ed = &view.read(cx).editor;
        let item = ed.doc().items().find(|i| i.text().is_some()).unwrap();
        ed.eval(item.id).rect.center()
    };
    let p = at(cx);
    click(p, 1, w, cx);
    click(p, 2, w, cx);
    assert_eq!(content(cx).as_deref(), Some("家\nB"));
    click(Point::new(390., 10.), 1, w, cx);
    assert_eq!(content(cx), None);
    key("f2", w, cx);
    view.update(cx, |s, cx| {
        s.replace_and_mark_text_in_range(None, "なまえ", None, w, cx);
        assert_eq!(s.marked_text_range(w, cx), Some(0..3));
        s.replace_text_in_range(None, "名前", w, cx);
        assert_eq!(s.rename.as_ref().unwrap().text, "名前");
    });
    key("escape", w, cx);
    // The search of the list takes the letters while it is open.
    view.update(cx, |s, cx| {
        s.act(Action::Letters(letters::LetterStep::Pick), w, cx);
        s.replace_and_mark_text_in_range(None, "ご", None, w, cx);
        s.replace_text_in_range(None, "ゴシ", w, cx);
        assert_eq!(s.marked_text_range(w, cx), None);
        assert_eq!(s.selected_text_range(false, w, cx).unwrap().range, 2..2)
    });
    key("escape", w, cx);
    key("escape", w, cx);
    assert!(view.read(cx).tool == Tool::Select)
}

/// Ornaments on the canvas: grips, single copies, both benches and the pencil.
fn ornament_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    use ornaments::{OrnamentAction, Reach};
    let mut e = Editor::default();
    let path = BezPath::from_svg("M0 0.5C0.3 -0.2 0.7 1.2 1 0.5").unwrap();
    let mut item = Item::new(Kind::Path(path), Rect::new(0., 0., 600., 200.), INK);
    (item.fill, item.stroke) = (None, Some(INK));
    e.insert(vec![item], Vec2::ZERO);
    e.snap = false;
    e.smart = false;
    let leaf = presets().iter().find(|p| p.key == "leaf").unwrap().brush();
    e.add_brush(&leaf).unwrap();
    view.update(cx, |s, _| {
        s.editor = e;
        s.tool = Tool::Ornament;
        s.fit(false);
    });
    let key = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let send = |p: Point, what: &str, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            let p = s.view.center() + s.camera.screen(p).to_vec2();
            let position = point(px(p.x as f32), px(p.y as f32));
            let button = MouseButton::Left;
            let alt = gpui::Modifiers {
                alt: true,
                ..Default::default()
            };
            match what {
                "move" => s.motion(
                    &MouseMoveEvent {
                        position,
                        pressed_button: Some(button),
                        modifiers: Default::default(),
                    },
                    w,
                    cx,
                ),
                "up" => s.up(
                    &MouseUpEvent {
                        button,
                        position,
                        modifiers: Default::default(),
                        click_count: 1,
                    },
                    w,
                    cx,
                ),
                _ => s.down(
                    &MouseDownEvent {
                        button,
                        position,
                        click_count: if what == "down" { 1 } else { 2 },
                        modifiers: if what == "alt" {
                            alt
                        } else {
                            Default::default()
                        },
                        ..Default::default()
                    },
                    w,
                    cx,
                ),
            }
        })
    };
    let doc = |cx: &App| view.read(cx).editor.doc().clone();
    let changes = |cx: &App| {
        let e = &view.read(cx).editor;
        let shown = e.eval(e.primary().unwrap()).decorated().unwrap();
        shown.spots.iter().filter(|s| s.edited).count()
    };
    // One press, a pull that Escape takes back, and one that Undo takes back.
    let drag = |from: Point, w: &mut Window, cx: &mut App| {
        let before = doc(cx);
        send(from, "down", w, cx);
        send(from + Vec2::new(20., 30.), "move", w, cx);
        assert_ne!(doc(cx), before);
        key("escape", w, cx);
        assert_eq!(doc(cx), before);
        send(from, "up", w, cx);
        send(from, "down", w, cx);
        send(from + Vec2::new(10., 10.), "move", w, cx);
        send(from + Vec2::new(20., 30.), "up", w, cx);
        assert_ne!(doc(cx), before);
        key("ctrl-z", w, cx);
        assert_eq!(doc(cx), before);
    };
    let size = {
        let s = view.read(cx);
        let mut grips = s.editor.decor_grips(s.camera.zoom).into_iter();
        grips.find(|g| g.handle == DecorHandle::Size).unwrap().at
    };
    drag(size, w, cx);
    // The middle of a copy that has no grips of its own.
    let body = {
        let s = view.read(cx);
        let id = s.editor.primary().unwrap();
        let spots = &s.editor.eval(id).decorated().unwrap().spots;
        let spot = &spots[spots.len() / 2];
        let mut line = (0..=40).map(|k| spot.anchor.lerp(spot.tip, f64::from(k) / 40.));
        let slot = spot.slot;
        line.rfind(|p| {
            let hit = s.editor.spot_at(*p, s.camera.zoom);
            hit.is_some_and(|(_, found, _)| found == slot)
                && !s
                    .editor
                    .decor_grips(1.)
                    .iter()
                    .any(|g| g.at.distance(*p) < 14.)
        })
        .expect("a copy without a body")
    };
    drag(body, w, cx);
    // The brush itself: a double click, a point, and Ctrl Enter.
    let before = doc(cx);
    let anchor = |cx: &App| {
        let e = &view.read(cx).editor;
        let k = e.curve_id().unwrap();
        e.eval(k).path.elements()[1].end_point().unwrap()
    };
    let alter = |w: &mut Window, cx: &mut App| {
        assert!(view.read(cx).tool == Tool::Direct);
        let p = anchor(cx);
        send(p, "down", w, cx);
        send(p + Vec2::new(9., -14.), "move", w, cx);
        send(p + Vec2::new(9., -14.), "up", w, cx);
        assert!(anchor(cx).distance(p) > 5.)
    };
    send(body, "double", w, cx);
    send(body, "up", w, cx);
    assert!(view.read(cx).benched_brush());
    alter(w, cx);
    key("ctrl-enter", w, cx);
    assert!(!view.read(cx).benched());
    assert_ne!(doc(cx).brushes(), before.brushes());
    assert_eq!(changes(cx), 0);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), before);
    // Only this copy.
    send(body, "alt", w, cx);
    send(body, "up", w, cx);
    assert!(view.read(cx).benched() && !view.read(cx).benched_brush());
    alter(w, cx);
    key("ctrl-enter", w, cx);
    assert_eq!(doc(cx).brushes(), before.brushes());
    assert_eq!(changes(cx), 1);
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), before);
    // Cancel leaves nothing behind.
    view.update(cx, |s, _| {
        s.run_ornament(OrnamentAction::Open(Reach::Brush))
    })
    .unwrap();
    alter(w, cx);
    view.update(cx, |s, _| s.run_ornament(OrnamentAction::Close(false)))
        .unwrap();
    assert_eq!(doc(cx), before);
    // The pencil.
    view.update(cx, |s, _| s.tool = Tool::Pencil);
    let stroke = (0..=30).map(|k| {
        let x = f64::from(k) * 10.;
        Point::new(100. + x, 260. + 30. * (x / 60.).sin())
    });
    let stroke: Vec<_> = stroke.collect();
    let draw = |w: &mut Window, cx: &mut App| {
        send(stroke[0], "down", w, cx);
        for p in &stroke[1..] {
            send(*p, "move", w, cx)
        }
    };
    draw(w, cx);
    key("escape", w, cx);
    send(stroke[30], "up", w, cx);
    assert_eq!(doc(cx), before);
    draw(w, cx);
    send(stroke[30], "up", w, cx);
    assert_eq!(doc(cx).items().count(), before.items().count() + 1);
    let e = &view.read(cx).editor;
    let count = e.eval(e.primary().unwrap()).path.elements().len();
    assert!(count < 12, "{count} points");
    key("ctrl-z", w, cx);
    assert_eq!(doc(cx), before);
    view.update(cx, |s, _| s.tool = Tool::Select)
}

/// Clicks on the canvas bring the line of the shape into view.
fn layer_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let (e, ids, _) = workspace::tests::many();
    let before = e.doc().clone();
    view.update(cx, |s, _| {
        s.replace(before.clone(), None);
        s.editor.snap = false;
    });
    let shown = |w: &mut Window, cx: &mut App| {
        view.update(cx, |_, cx| cx.notify());
        w.draw(cx).clear();
        view.read(cx).layers.window()
    };
    let click = |id: Id, w: &mut Window, cx: &mut App| {
        view.update(cx, |s, cx| {
            let p = s.view.center() + s.camera.screen(s.editor.eval(id).rect.center()).to_vec2();
            let position = point(px(p.x as f32), px(p.y as f32));
            let button = MouseButton::Left;
            let down = MouseDownEvent {
                button,
                position,
                click_count: 1,
                ..Default::default()
            };
            s.down(&down, w, cx);
            let up = MouseUpEvent {
                button,
                position,
                modifiers: Default::default(),
                click_count: 1,
            };
            s.up(&up, w, cx)
        })
    };
    let (top, bottom) = shown(w, cx);
    assert!(top == 0. && bottom < 27., "the list has to be too long");
    // The third square from the back is on line 27, below the frontmost ones.
    click(ids[2], w, cx);
    let (top, bottom) = shown(w, cx);
    assert!(top > 0. && top <= 27. && bottom >= 28., "{top} {bottom}");
    // Scrolling by hand lasts until the next click on the canvas.
    view.read(cx).layers.scroll_by_hand(0.);
    assert_eq!(shown(w, cx).0, 0.);
    click(ids[2], w, cx);
    assert!(shown(w, cx).1 >= 28.);
    // A line that is in view does not move the list.
    let still = shown(w, cx);
    click(ids[3], w, cx);
    assert_eq!(shown(w, cx), still);
    click(ids[29], w, cx);
    assert_eq!(shown(w, cx).0, 0.);
    assert_eq!(view.read(cx).editor.doc(), &before);
}

/// A sign in Layers selects what it connects, and the others can join later.
fn tie_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let ids = view.update(cx, |s, _| {
        let mut e = Editor::default();
        let bars = [0., 100., 200.].map(|x| {
            let r = Rect::new(x, 0., x + 40. + x / 10., 300.);
            let bar = Item::new(Kind::Rectangle { radius: 0. }, r, 0x112233);
            e.insert(vec![bar], Vec2::ZERO);
            e.primary().unwrap()
        });
        e.select(Some(bars[0]), false);
        e.select(Some(bars[1]), true);
        e.relate(RelationKind::EqualWidth).unwrap();
        e.select(Some(bars[2]), false);
        s.replace(e.doc().clone(), None);
        s.editor.select(Some(bars[2]), false);
        bars
    });
    let tie = view.read(cx).editor.doc().relations()[0].id;
    view.update(cx, |s, cx| {
        s.act(Action::RelationShapes(tie), w, cx);
        assert_eq!(s.editor.selected(), &ids[..2]);
        s.editor.select(Some(ids[2]), true);
        s.act(Action::Join(tie), w, cx);
        assert_eq!(s.editor.eval(ids[2]).rect.width(), 40.);
        s.act(Action::RelationShapes(tie), w, cx);
        assert_eq!(s.editor.selected(), ids);
        cx.notify()
    });
    // With the signs of all three in Layers and the entry in the inspector.
    w.draw(cx).clear();
    w.dispatch_keystroke(gpui::Keystroke::parse("ctrl-z").unwrap(), cx);
    assert_eq!(view.read(cx).editor.relation(tie).unwrap().members(), 2);
    view.update(cx, |s, cx| {
        s.editor.select(Some(ids[0]), false);
        s.act(Action::Join(tie), w, cx);
        assert!(!s.note.is_empty(), "two cannot lose one of them");
        assert_eq!(s.editor.relation(tie).unwrap().members(), 2)
    })
}

/// Lines of the left panel are dragged to other places and into relations.
fn lift_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    let [a, b, c, d] = view.update(cx, |s, _| {
        let mut e = Editor::default();
        let ids = [0., 100., 200., 300.].map(|x| {
            let r = Rect::new(x, 0., x + 40., 100. + x);
            let bar = Item::new(Kind::Rectangle { radius: 0. }, r, 0x112233);
            e.insert(vec![bar], Vec2::ZERO);
            e.primary().unwrap()
        });
        e.select(Some(ids[2]), false);
        e.select(Some(ids[3]), true);
        e.relate(RelationKind::EqualWidth).unwrap();
        e.group().unwrap();
        s.replace(e.doc().clone(), None);
        ids
    });
    let draw = |w: &mut Window, cx: &mut App| {
        view.update(cx, |_, cx| cx.notify());
        w.draw(cx).clear()
    };
    let doc = |cx: &App| view.read(cx).editor.doc().clone();
    let shapes = |cx: &App| -> Vec<Id> {
        let lines = &view.read(cx).layers.order;
        let item = |l: &(Layer, usize)| match l.0 {
            Layer::Item(id) => Some(id),
            Layer::Group(_) => None,
        };
        lines.iter().filter_map(item).collect()
    };
    let carry = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseMoveEvent {
            position: point(px(p.x as f32), px(p.y as f32)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Default::default(),
        };
        view.update(cx, |s, cx| s.motion(&e, w, cx));
        draw(w, cx)
    };
    let drop = |w: &mut Window, cx: &mut App| {
        let e = MouseUpEvent {
            button: MouseButton::Left,
            position: point(px(0.), px(0.)),
            modifiers: Default::default(),
            click_count: 1,
        };
        view.update(cx, |s, cx| s.up(&e, w, cx));
        draw(w, cx)
    };
    let take = |relations, line, cx: &mut App| {
        assert!(view.update(cx, |s, _| s.take_line(relations, line)));
    };
    let line = |relations, k, cx: &App| view.read(cx).line_point(relations, k);
    let undo = |w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse("ctrl-z").unwrap(), cx);
        draw(w, cx)
    };
    draw(w, cx);
    // The group with d and c, then b and a.
    let before = doc(cx);
    assert_eq!(shapes(cx), [d, c, b, a]);
    let still = |w: &mut Window, cx: &mut App| {
        for _ in 0..100 {
            if !view.read(cx).layers.gliding() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
            draw(w, cx)
        }
        panic!("the lines never come to rest")
    };
    still(w, cx);

    // Without a movement it is a click.
    take(false, 5, cx);
    drop(w, cx);
    assert_eq!(view.read(cx).editor.selected(), [a]);
    assert_eq!(doc(cx), before);

    // To the front. The others make room, and glide there.
    take(false, 5, cx);
    let top = line(false, 1, cx) - Vec2::new(0., 14.);
    carry(top, w, cx);
    assert!(view.read(cx).layers.gliding());
    assert_eq!(view.read(cx).layers.lines[0].0, None);
    assert_eq!(doc(cx), before, "nothing changes before the release");
    drop(w, cx);
    assert_eq!(shapes(cx), [a, d, c, b]);
    still(w, cx);
    undo(w, cx);
    assert_eq!(doc(cx), before);

    // Between the lines of the group, and out again further to the left.
    take(false, 5, cx);
    carry(line(false, 3, cx), w, cx);
    drop(w, cx);
    assert_eq!(shapes(cx), [d, a, c, b]);
    assert_eq!(view.read(cx).editor.layer_items(Layer::Item(a)), [a]);
    let inside = doc(cx).groups().keys().copied().next().unwrap();
    let held = view.read(cx).editor.layer_items(Layer::Group(inside));
    assert_eq!(held.len(), 3);
    undo(w, cx);
    assert_eq!(doc(cx), before);

    // Escape puts everything back, and the release does nothing more.
    take(false, 5, cx);
    carry(top, w, cx);
    w.dispatch_keystroke(gpui::Keystroke::parse("escape").unwrap(), cx);
    drop(w, cx);
    assert_eq!(doc(cx), before);

    // Into the relation, and one of its shapes out of it.
    let tie = before.relations()[0].id;
    let members = |cx: &App| view.read(cx).editor.relation(tie).unwrap().members();
    take(false, 5, cx);
    carry(line(true, 1, cx), w, cx);
    drop(w, cx);
    assert_eq!(members(cx), 3);
    let joined = doc(cx);
    take(true, 2, cx);
    let canvas = view.read(cx).view.center();
    carry(canvas, w, cx);
    drop(w, cx);
    assert_eq!(members(cx), 2);
    undo(w, cx);
    assert_eq!(doc(cx), joined);
    undo(w, cx);
    assert_eq!(doc(cx), before);
    // Two of them cannot lose one.
    take(true, 2, cx);
    carry(canvas, w, cx);
    drop(w, cx);
    assert_eq!(doc(cx), before);
    assert!(!view.read(cx).note.is_empty())
}

/// Panels are dragged by their names, and cover the canvas below them.
fn panel_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    const KIND: PanelKind = PanelKind::Shape;
    view.update(cx, |s, _| {
        s.replace(Document::sample(), None);
        s.editor.select(Some(3), false);
        s.panels = Default::default();
    });
    let draw = |w: &mut Window, cx: &mut App| {
        // The place of a panel is known after it was drawn once.
        for _ in 0..2 {
            view.update(cx, |_, cx| cx.notify());
            w.draw(cx).clear()
        }
    };
    let position = |p: Point| point(px(p.x as f32), px(p.y as f32));
    let take = |grip: Vec2, cx: &mut App| {
        view.update(cx, |s, _| {
            let at = s.panel_area(KIND).unwrap().origin() + grip;
            s.take_panel(KIND, at)
        })
    };
    let go = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseMoveEvent {
            position: position(p),
            pressed_button: Some(MouseButton::Left),
            modifiers: Default::default(),
        };
        view.update(cx, |s, cx| s.motion(&e, w, cx));
        draw(w, cx)
    };
    let release = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseUpEvent {
            button: MouseButton::Left,
            position: position(p),
            modifiers: Default::default(),
            click_count: 1,
        };
        view.update(cx, |s, cx| s.up(&e, w, cx));
        draw(w, cx)
    };
    let click = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseDownEvent {
            button: MouseButton::Left,
            position: position(p),
            click_count: 1,
            ..Default::default()
        };
        view.update(cx, |s, cx| s.down(&e, w, cx));
        release(p, w, cx)
    };
    let area = |cx: &App| view.read(cx).panel_area(KIND).unwrap();
    let selected = |cx: &App| view.read(cx).editor.primary();
    draw(w, cx);
    let stage = view.read(cx).view;
    let (before, doc) = (area(cx), view.read(cx).editor.doc().clone());
    assert!((before.x1 - stage.x1).abs() < 1.5, "{before:?} {stage:?}");
    let grip = Vec2::new(90., 17.);

    // The canvas does not get what happens on a panel.
    click(Point::new(before.x0 + 6., stage.y1 - 6.), w, cx);
    assert_eq!(selected(cx), Some(3));

    // Escape during the drag, then the same again up to the release.
    let left = Point::new(stage.x0 + 20., stage.center().y);
    take(grip, cx);
    go(left, w, cx);
    assert_eq!(view.read(cx).free(), stage, "it left its column");
    assert!(view.read(cx).panel_hint().is_some());
    w.dispatch_keystroke(gpui::Keystroke::parse("escape").unwrap(), cx);
    release(left, w, cx);
    assert_eq!(area(cx), before);
    assert_eq!(selected(cx), Some(3), "Escape only ends the drag");
    take(grip, cx);
    go(left, w, cx);
    release(left, w, cx);
    assert!((area(cx).x0 - stage.x0).abs() < 1.5, "{:?}", area(cx));

    // Over the canvas it only covers what is right below.
    take(grip, cx);
    let middle = Point::new(stage.center().x, stage.y0 + 60.);
    go(middle, w, cx);
    release(middle, w, cx);
    let floating = area(cx);
    assert!((floating.origin() - (middle - grip)).hypot() < 2.);
    assert_eq!(view.read(cx).free(), stage);
    click(floating.center(), w, cx);
    assert_eq!(selected(cx), Some(3));
    take(grip, cx);
    release(floating.origin() + grip, w, cx);
    assert_eq!(area(cx), floating, "a click moves nothing");
    view.update(cx, |s, _| s.fold_panel(KIND));
    draw(w, cx);
    assert!(area(cx).height() < 40.);
    view.update(cx, |s, _| s.fold_panel(KIND));
    draw(w, cx);
    assert_eq!(area(cx), floating);

    // Closed, it leaves the canvas free again.
    view.update(cx, |s, _| s.toggle_panel(KIND));
    draw(w, cx);
    assert!(!view.read(cx).panel_shown(KIND));
    assert!(view.read(cx).on_canvas(floating.center()));
    assert_eq!(view.read(cx).editor.doc(), &doc);
    assert!(!view.read(cx).editor.can_undo(), "panels are no edits");
    view.update(cx, |s, _| {
        s.panels = Default::default();
        panels::test_panels(s);
        s.panels = Default::default()
    })
}

/// Names of frames are taken like the frames themselves, and typed in place.
fn name_events(view: &gpui::Entity<Studio>, w: &mut Window, cx: &mut App) {
    use crate::cursors::{Badge, Pointer};
    use gpui::EntityInputHandler;
    let frame = view.update(cx, |s, _| {
        s.abort();
        s.editor = Editor::new(Document::sample());
        s.tool = Tool::Select;
        s.sync_panels(None);
        s.fit(false);
        let mut all = s.editor.doc().items();
        all.find(|i| i.kind.frame()).unwrap().id
    });
    let before = view.read(cx).editor.doc().clone();
    let home = view.read(cx).editor.eval(frame).rect;
    let spot = |cx: &App| {
        let s = view.read(cx);
        s.on_window(s.editor.eval(frame).rect.origin()) + Vec2::new(30., -15.)
    };
    let to = |p: Point| point(px(p.x as f32), px(p.y as f32));
    let down = |p: Point, count: usize, m: Modifiers, w: &mut Window, cx: &mut App| {
        let e = MouseDownEvent {
            button: MouseButton::Left,
            position: to(p),
            click_count: count,
            modifiers: m,
            ..Default::default()
        };
        view.update(cx, |s, cx| s.down(&e, w, cx))
    };
    let motion = |p: Point, m: Modifiers, w: &mut Window, cx: &mut App| {
        let e = MouseMoveEvent {
            position: to(p),
            pressed_button: None,
            modifiers: m,
        };
        view.update(cx, |s, cx| s.motion(&e, w, cx))
    };
    let up = |p: Point, w: &mut Window, cx: &mut App| {
        let e = MouseUpEvent {
            button: MouseButton::Left,
            position: to(p),
            click_count: 1,
            modifiers: Default::default(),
        };
        view.update(cx, |s, cx| s.up(&e, w, cx))
    };
    let key = |k: &str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(gpui::Keystroke::parse(k).unwrap(), cx);
    };
    let (none, alt) = (Modifiers::default(), Modifiers::alt());
    let p = spot(cx);
    let far = p + Vec2::new(60., 40.);

    motion(p, none, w, cx);
    assert_eq!(view.read(cx).names.hot, Some(frame));
    assert_eq!(view.read(cx).pointer(w), Pointer::Arrow(Badge::Move));
    // A click selects, and Escape takes a drag back.
    down(p, 1, none, w, cx);
    up(p, w, cx);
    assert_eq!(view.read(cx).editor.selected(), [frame]);
    // It still tells what lies there, before the mouse moves again.
    assert_eq!(view.read(cx).pointer(w), Pointer::Arrow(Badge::Move));
    down(p, 1, none, w, cx);
    motion(far, none, w, cx);
    assert_ne!(*view.read(cx).editor.doc(), before);
    key("escape", w, cx);
    up(far, w, cx);
    assert_eq!(*view.read(cx).editor.doc(), before);
    down(p, 1, none, w, cx);
    motion(far, none, w, cx);
    up(far, w, cx);
    assert_ne!(view.read(cx).editor.eval(frame).rect, home);
    key("ctrl-z", w, cx);
    assert_eq!(*view.read(cx).editor.doc(), before);
    down(p, 1, alt, w, cx);
    motion(far, alt, w, cx);
    assert_eq!(view.read(cx).pointer(w), Pointer::Copy);
    up(far, w, cx);
    let frames = |cx: &App| {
        let all = view.read(cx).editor.doc().items();
        all.filter(|i| i.kind.frame()).count()
    };
    assert_eq!(frames(cx), 2);
    key("ctrl-z", w, cx);
    assert_eq!(*view.read(cx).editor.doc(), before);

    // Two clicks offer the old name. Typing replaces it, arrows edit it.
    let name = |cx: &App| view.read(cx).editor.item(frame).name.clone();
    let old = name(cx);
    let open = |w: &mut Window, cx: &mut App| {
        for count in [1, 2] {
            down(p, count, none, w, cx);
            up(p, w, cx)
        }
        assert_eq!(view.read(cx).typed_frame(), Some(frame));
    };
    open(w, cx);
    assert_eq!(view.read(cx).rename.as_ref().unwrap().text, old);
    view.update(cx, |s, cx| {
        s.replace_and_mark_text_in_range(None, "あん", None, w, cx);
        assert_eq!(s.marked_text_range(w, cx), Some(0..2));
        s.replace_text_in_range(None, "案A", w, cx);
        // The candidates appear beside the name.
        let area = Bounds::default();
        let at = s.bounds_for_range(0..0, area, w, cx).unwrap();
        assert!(s.view.contains(pt(at.origin)))
    });
    key("left", w, cx);
    view.update(cx, |s, cx| s.replace_text_in_range(None, "の", w, cx));
    key("enter", w, cx);
    assert_eq!(name(cx), "案のA");
    key("ctrl-z", w, cx);
    assert_eq!(name(cx), old);
    // Escape keeps the old name, a click elsewhere the new one.
    open(w, cx);
    view.update(cx, |s, cx| s.replace_text_in_range(None, "x", w, cx));
    key("escape", w, cx);
    assert_eq!(*view.read(cx).editor.doc(), before);
    open(w, cx);
    view.update(cx, |s, cx| s.replace_text_in_range(None, "y", w, cx));
    let blank = {
        let s = view.read(cx);
        s.on_window(home.origin()) + Vec2::new(6., 40.)
    };
    down(blank, 1, none, w, cx);
    up(blank, w, cx);
    assert_eq!(name(cx), "y");
    assert!(view.read(cx).rename.is_none());
    key("ctrl-z", w, cx);

    // Each tool has its own pointer, and the corners tell their direction.
    view.update(cx, |s, _| s.editor.select(Some(frame), false));
    let corners = {
        let s = view.read(cx);
        k_sg_core::corners(home).map(|c| s.on_window(c))
    };
    for (k, at) in corners.into_iter().enumerate() {
        let angle = if k % 2 == 0 { 45 } else { 135 };
        motion(at, none, w, cx);
        assert_eq!(view.read(cx).pointer(w), Pointer::Slide(angle));
        down(at, 1, none, w, cx);
        motion(at + Vec2::new(9., 5.), none, w, cx);
        assert_eq!(view.read(cx).pointer(w), Pointer::Slide(angle));
        key("escape", w, cx);
        up(at, w, cx)
    }
    // With Alt, a side and a corner scale around the center, also where a point
    // of the shape lies. The same press without Alt keeps the other side.
    let round = view.update(cx, |s, _| {
        let mut all = s.editor.doc().items();
        let id = all.rfind(|i| matches!(i.kind, Kind::Ellipse)).unwrap().id;
        drop(all);
        s.editor.select(Some(id), false);
        id
    });
    let area = |cx: &App| view.read(cx).editor.eval(round).rect;
    let old = area(cx);
    let top = Point::new(old.center().x, old.y0);
    for (at, angle) in [(top, 90), (old.origin(), 45)] {
        let at = view.read(cx).on_window(at);
        for m in [none, alt] {
            motion(at, m, w, cx);
            assert_eq!(view.read(cx).pointer(w), Pointer::Slide(angle));
            down(at, 1, m, w, cx);
            motion(at + Vec2::new(-8., -8.), m, w, cx);
            assert!(view.read(cx).editor.scaling() && view.read(cx).tool == Tool::Select);
            let new = area(cx);
            assert!(new.y0 < old.y0 && (new.y1 > old.y1 + 1e-6) == m.alt);
            // Alt also counts while the pointer rests.
            for alt in [!m.alt, m.alt] {
                let event = ModifiersChangedEvent {
                    modifiers: Modifiers { alt, ..none },
                    ..Default::default()
                };
                view.update(cx, |s, cx| s.modifiers(&event, w, cx));
                assert_eq!(area(cx).y1 > old.y1 + 1e-6, alt);
            }
            key("escape", w, cx);
            up(at, w, cx);
            assert_eq!(*view.read(cx).editor.doc(), before);
        }
    }
    let mut seen = vec![];
    motion(blank, none, w, cx);
    view.update(cx, |s, _| s.editor.select(None, false));
    for tool in [
        Tool::Select,
        Tool::Direct,
        Tool::Build,
        Tool::Pivot,
        Tool::Serif,
        Tool::Width,
        Tool::Ornament,
        Tool::Pan,
        Tool::Pen,
        Tool::Pencil,
        Tool::Text,
        Tool::Frame,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Radial,
        Tool::Super,
    ] {
        view.update(cx, |s, cx| {
            s.act(Action::Tool(tool), w, cx);
            seen.push(s.pointer(w))
        })
    }
    assert_eq!(seen[1], Pointer::Hollow(Badge::None));
    for (k, p) in seen.iter().enumerate() {
        assert!(!seen[..k].contains(p), "{p:?} belongs to two tools")
    }
    view.update(cx, |s, cx| s.act(Action::Tool(Tool::Select), w, cx));

    // The window shows it instead of the arrow of GPUI, until it is dropped.
    #[cfg(windows)]
    {
        use crate::cursors::native;
        let scale = w.scale_factor();
        let p = Pointer::Hollow(Badge::None);
        crate::cursors::install();
        native::show(Some((p, scale)));
        assert!(native::answers(p, scale));
        native::show(None);
        assert!(!native::answers(p, scale))
    }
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
                    test.update(cx, |s, cx| review::test_demo_input(s, w, cx));
                    scrub_events(&test, w, cx);
                    test.update(cx, |s, cx| {
                        let original = s.camera;
                        let before = s.editor.doc().clone();
                        s.open_variations();
                        assert!(s.variations.is_some());
                        assert_eq!(s.camera, original);
                        let now = Instant::now();
                        assert!(s.animate_variations(now + std::time::Duration::from_millis(150)));
                        let middle = s.camera;
                        assert_ne!(middle, original);
                        assert!(!s.animate_variations(now + std::time::Duration::from_millis(400)));
                        assert_ne!(s.camera, middle);
                        let bounds = s.editor.artwork_bounds(true).unwrap();
                        let center = s.camera.screen(bounds.center());
                        assert!(center.x < 0. && center.y < 0.);
                        assert!(s.camera.screen(Point::new(bounds.x1, bounds.y1)).y < 0.);
                        s.variation_key("escape", cx);
                        assert_eq!(s.camera, original);
                        assert_eq!(s.editor.doc(), &before);
                    });
                    glide_events(&test, w, cx);
                    canvas_events(&test, w, cx);
                    crossing_events(&test, w, cx);
                    group_events(&test, w, cx);
                    part_events(&test, w, cx);
                    serif_events(&test, w, cx);
                    tension_events(&test, w, cx);
                    relation_events(&test, w, cx);
                    letter_events(&test, w, cx);
                    ornament_events(&test, w, cx);
                    layer_events(&test, w, cx);
                    tie_events(&test, w, cx);
                    lift_events(&test, w, cx);
                    panel_events(&test, w, cx);
                    name_events(&test, w, cx);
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
