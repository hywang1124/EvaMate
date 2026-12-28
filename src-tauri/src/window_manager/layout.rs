use tauri::{LogicalSize, Monitor, PhysicalPosition, PhysicalSize};

pub(super) type Point = PhysicalPosition<i32>;
pub(super) type Size = PhysicalSize<u32>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    pub pos: Point,
    pub size: Size,
}

impl Bounds {
    fn overlap(self, other: Bounds) -> u64 {
        let span = |a: i32, w: u32, b: i32, n: u32| {
            let end = a
                .saturating_add_unsigned(w)
                .min(b.saturating_add_unsigned(n));
            end.saturating_sub(a.max(b)).max(0) as u64
        };
        span(self.pos.x, self.size.width, other.pos.x, other.size.width)
            * span(self.pos.y, self.size.height, other.pos.y, other.size.height)
    }

    pub fn intersects(self, other: Bounds) -> bool {
        self.overlap(other) > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WorkArea {
    pub(super) pos: Point,
    pub(super) size: Size,
    scale: f64,
}

impl From<&Monitor> for WorkArea {
    fn from(screen: &Monitor) -> Self {
        let area = screen.work_area();
        Self {
            pos: area.position,
            size: area.size,
            scale: screen.scale_factor(),
        }
    }
}

fn fit(origin: i32, extent: u32, size: u32, desired: i32) -> i32 {
    desired.clamp(
        origin,
        origin.saturating_add_unsigned(extent.saturating_sub(size)),
    )
}

impl WorkArea {
    pub(super) fn px(self, logical: f64) -> u32 {
        (logical * self.scale).round() as u32
    }

    pub(super) fn dashboard_minimum(self, available: Size) -> LogicalSize<f64> {
        let limit = available.to_logical::<f64>(self.scale);
        LogicalSize::new(limit.width.min(780.), limit.height.min(560.))
    }

    pub(super) fn contains(self, point: Point) -> bool {
        (self.pos.x..self.pos.x.saturating_add_unsigned(self.size.width)).contains(&point.x)
            && (self.pos.y..self.pos.y.saturating_add_unsigned(self.size.height)).contains(&point.y)
    }

    pub fn fit(self, pos: Point, size: Size) -> Bounds {
        Bounds {
            pos: Point::new(
                fit(self.pos.x, self.size.width, size.width, pos.x),
                fit(self.pos.y, self.size.height, size.height, pos.y),
            ),
            size,
        }
    }

    pub fn pet_size(self, height: u16, aspect: f64) -> Size {
        let h = f64::from(height);
        let width = self.px((h * aspect).round());
        let height = self.px(h);
        let factor = (self.size.width as f64 / width as f64)
            .min(self.size.height as f64 / height as f64)
            .min(1.);
        let scale = |n| (n as f64 * factor).round().max(1.) as u32;
        Size::new(scale(width), scale(height))
    }

    pub fn panel_size(self, menu: bool) -> Size {
        let (w, h) = if menu { (248., 388.) } else { (480., 660.) };
        Size::new(
            self.px(w).min(self.size.width).max(1),
            self.px(h)
                .min(self.size.height.saturating_sub(self.px(12.)))
                .max(1),
        )
    }

    pub fn anchor(self, size: Size) -> Bounds {
        let pad = self.px(32.);
        let x = self.size.width.saturating_sub(size.width + pad);
        let y = self.size.height.saturating_sub(size.height + pad);
        self.fit(
            Point::new(
                self.pos.x.saturating_add_unsigned(x),
                self.pos.y.saturating_add_unsigned(y),
            ),
            size,
        )
    }

    pub fn restore(
        self,
        screens: &[Self],
        saved: Option<Point>,
        height: u16,
        aspect: f64,
    ) -> Bounds {
        if let Some(pos) = saved {
            if let Some(screen) = screens.iter().find(|screen| screen.contains(pos)) {
                return screen.fit(pos, screen.pet_size(height, aspect));
            }
            // 任务栏换边等情况可能只挡住左上角，优先在原窗口仍可见的屏幕上收拢。
            let best = screens
                .iter()
                .filter_map(|screen| {
                    let size = screen.pet_size(height, aspect);
                    let overlap = Bounds { pos, size }.overlap(Bounds {
                        pos: screen.pos,
                        size: screen.size,
                    });
                    (overlap > 0).then_some((overlap, screen.fit(pos, size)))
                })
                .max_by_key(|(overlap, _)| *overlap);
            if let Some((_, bounds)) = best {
                return bounds;
            }
        }
        self.anchor(self.pet_size(height, aspect))
    }

    // 改尺寸时脚底中心不动，在屏幕边缘再限位。
    pub fn resize(self, old: Bounds, size: Size) -> Bounds {
        let dx = (old.size.width as i32 - size.width as i32) / 2;
        let dy = old.size.height as i32 - size.height as i32;
        self.fit(Point::new(old.pos.x + dx, old.pos.y + dy), size)
    }

    // 先尝试左右相邻。窄屏可置于上方或下方，最后回退到重叠最少的一侧。
    pub fn adjacent(self, pet: Bounds, size: Size) -> Bounds {
        let gap = self.px(12.) as i32;
        let width = size.width as i32;
        let height = size.height as i32;
        let right = self.pos.x + self.size.width as i32;
        let bottom = self.pos.y + self.size.height as i32;
        let left_x = pet.pos.x - gap - width;
        let right_x = pet.pos.x + pet.size.width as i32 + gap;
        let above_y = pet.pos.y - gap - height;
        let below_y = pet.pos.y + pet.size.height as i32 + gap;
        let y = pet.pos.y + pet.size.height as i32 - height;
        let x = pet.pos.x + (pet.size.width as i32 - width) / 2;
        let target = if left_x >= self.pos.x {
            Point::new(left_x, y)
        } else if right_x + width <= right {
            Point::new(right_x, y)
        } else if above_y >= self.pos.y {
            Point::new(x, above_y)
        } else if below_y + height <= bottom {
            Point::new(x, below_y)
        } else if pet.pos.x - self.pos.x > right - right_x {
            Point::new(self.pos.x, y)
        } else {
            Point::new(right - width, y)
        };
        self.fit(target, size)
    }

    pub fn drag(self, cursor: PhysicalPosition<f64>, x: f64, y: f64, size: Size) -> Bounds {
        self.fit(
            Point::new(
                (cursor.x - x * self.scale).round() as i32,
                (cursor.y - y * self.scale).round() as i32,
            ),
            size,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: WorkArea = WorkArea {
        pos: PhysicalPosition { x: 0, y: 0 },
        size: PhysicalSize {
            width: 1920,
            height: 1040,
        },
        scale: 1.0,
    };
    const SIDE: WorkArea = WorkArea {
        pos: PhysicalPosition { x: -2560, y: -200 },
        size: PhysicalSize {
            width: 2560,
            height: 1380,
        },
        scale: 1.5,
    };

    #[test]
    fn dashboard_minimum_tracks_dpi_and_respects_small_work_areas() {
        let min = MAIN.dashboard_minimum(MAIN.size);
        assert_eq!(min.to_physical::<u32>(SIDE.scale), Size::new(1170, 840));
        let min = SIDE.dashboard_minimum(SIDE.size);
        assert_eq!(min.to_physical::<u32>(MAIN.scale), Size::new(780, 560));
        let small = Size::new(1024, 701);
        assert_eq!(
            SIDE.dashboard_minimum(small).to_physical::<u32>(SIDE.scale),
            small
        );
    }

    #[test]
    fn work_area_handles_negative_origins_and_small_screens() {
        assert_eq!(fit(-1920, 1920, 660, -250), -660);
        assert_eq!(fit(-1920, 1920, 440, -2000), -1920);
        assert_eq!(fit(50, 400, 440, 120), 50);
        assert_eq!(fit(0, 1080, 630, 320), 320);
    }

    #[test]
    fn restore_fits_new_dpi_and_falls_back_after_disconnect() {
        let pos = Some(Point::new(-140, 900));
        let restored = MAIN.restore(&[MAIN, SIDE], pos, 220, 632. / 1026.);
        assert_eq!(restored.size, Size::new(204, 330));
        assert_eq!(restored.pos, Point::new(-204, 850));
        assert_eq!(
            MAIN.restore(&[MAIN], pos, 220, 632. / 1026.),
            MAIN.anchor(Size::new(136, 220))
        );
        let saved = Point::new(800, 200);
        assert_eq!(
            MAIN.restore(&[SIDE, MAIN], Some(saved), 280, 0.6).pos,
            saved
        );
    }

    #[test]
    fn drag_uses_destination_scale_and_origin() {
        let grip = PhysicalPosition::new(-800., 100.);
        let size = SIDE.pet_size(220, 0.6);
        let dragged = SIDE.drag(grip, 40., 20., size);
        assert_eq!(dragged.pos, Point::new(-860, 70));
        assert_eq!(dragged.size, Size::new(198, 330));
        assert_eq!(
            SIDE.drag(PhysicalPosition::new(-2., -199.), 40., 20., size)
                .pos,
            Point::new(-198, -200)
        );
    }

    #[test]
    fn resizing_preserves_feet_and_respects_taskbar() {
        let old = MAIN.fit(Point::new(800, 820), Size::new(132, 220));
        assert_eq!(
            MAIN.resize(old, Size::new(168, 280)).pos,
            Point::new(782, 760)
        );
        let tiny = WorkArea {
            size: Size::new(100, 150),
            ..MAIN
        };
        assert_eq!(tiny.pet_size(280, 0.6), Size::new(90, 150));
    }

    #[test]
    fn moved_taskbar_keeps_partly_visible_pet_on_the_same_screen() {
        let changed = WorkArea {
            pos: Point::new(48, 0),
            size: Size::new(1872, 1080),
            ..MAIN
        };
        let old = Some(Point::new(10, 650));
        assert_eq!(
            changed.restore(&[SIDE, changed], old, 220, 0.6).pos,
            Point::new(48, 650)
        );
        let corrupt = Some(Point::new(i32::MAX, i32::MIN));
        assert_eq!(
            changed.restore(&[changed], corrupt, 220, 0.6),
            changed.anchor(Size::new(132, 220))
        );
    }

    #[test]
    fn growing_the_sprite_requires_new_clearance_for_the_settings_panel() {
        let old = MAIN.anchor(MAIN.pet_size(160, 0.6));
        let panel = MAIN.adjacent(old, MAIN.panel_size(false));
        let larger = MAIN.resize(old, MAIN.pet_size(280, 0.6));
        assert!(!panel.intersects(old));
        assert!(panel.intersects(larger));
        assert!(!MAIN.adjacent(larger, panel.size).intersects(larger));
    }

    #[test]
    fn panel_avoids_pet_on_each_edge_and_stays_inside_tiny_work_area() {
        let size = MAIN.panel_size(false);
        let pet_size = MAIN.pet_size(220, 0.6);
        let left = MAIN.fit(Point::new(0, 0), pet_size);
        let right = MAIN.anchor(pet_size);
        assert_eq!(MAIN.adjacent(left, size).pos, Point::new(144, 0));
        assert_eq!(MAIN.adjacent(right, size).pos, Point::new(1264, 348));
        let narrow = WorkArea {
            size: Size::new(520, 1040),
            ..MAIN
        };
        assert_eq!(narrow.adjacent(left, size).pos.y, 232);
        let tiny = WorkArea {
            size: Size::new(360, 480),
            ..MAIN
        };
        let panel = tiny.adjacent(left, tiny.panel_size(false));
        assert_eq!(panel.size, Size::new(360, 468));
        assert_eq!(panel.pos, Point::new(0, 0));
    }
}
