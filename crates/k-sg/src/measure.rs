//! Optional GPUI update cadence probe. No frame requests during normal editing.
use super::*;
use std::time::Instant;

pub struct Probe {
    frame: u32,
    started: Instant,
    camera: Camera,
    pan_rate: f64,
}
impl Probe {
    pub fn from_args() -> Option<Self> {
        std::env::args()
            .any(|v| matches!(v.as_str(), "--measure-ui" | "--measure-report"))
            .then(|| Self {
                frame: 0,
                started: Instant::now(),
                camera: Camera::default(),
                pan_rate: 0.,
            })
    }
    pub fn step(&mut self, cam: &mut Camera, ed: &mut Editor) -> Option<String> {
        const WARMUP: u32 = 20;
        const N: u32 = 120;
        if self.frame == 0 {
            self.camera = *cam
        }
        if self.frame == WARMUP {
            self.started = Instant::now()
        }
        if self.frame == WARMUP + N {
            self.pan_rate = N as f64 / self.started.elapsed().as_secs_f64();
            *cam = self.camera;
            ed.begin_scrub(Field::Twist, 0.);
            self.started = Instant::now()
        }
        if self.frame == WARMUP + 2 * N {
            let rate = N as f64 / self.started.elapsed().as_secs_f64();
            ed.cancel();
            return Some(format!(
                "GPUI updates/s   ·   Pan + zoom  {:.1}    Radial edit  {:.1}",
                self.pan_rate, rate
            ));
        }
        let phase = (self.frame as f64 * 0.06).sin();
        if self.frame < WARMUP + N {
            cam.center.x = self.camera.center.x + phase * 38.;
            cam.zoom = self.camera.zoom * (1. + phase * 0.08);
        } else {
            ed.drag_to(Point::new(phase * 0.7, 0.), false, 0.)
        }
        self.frame += 1;
        None
    }
}
