//! Frozen isometric camera contract. Shared by every scene composite.
//!
//! Both scene composites consume this; neither reimplements it. Position is
//! set by structure and never by state, so a camera move can never be
//! confused with a data change.

/// Isometric camera. Azimuth rotates about the vertical axis; tilt flattens
/// the plate toward the viewer; zoom scales uniformly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub az: f32,
    pub tilt: f32,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            az: 0.0,
            tilt: 0.30,
            zoom: 1.0,
        }
    }
}

impl Camera {
    pub const TILT_MIN: f32 = 0.14;
    pub const TILT_MAX: f32 = 0.44;
    pub const ZOOM_MIN: f32 = 0.55;
    pub const ZOOM_MAX: f32 = 2.4;

    #[must_use]
    pub fn reset() -> Self {
        Self::default()
    }

    /// Project a world point to screen space for a viewport of `(w, h)`.
    #[must_use]
    pub fn project(&self, x: f32, y: f32, z: f32, w: f32, h: f32) -> (f32, f32) {
        let (sa, ca) = self.az.sin_cos();
        let xr = x * ca - y * sa;
        let yr = x * sa + y * ca;
        let k = self.zoom * (w.min(h) / 780.0);
        (
            w / 2.0 + (xr - yr) * 0.46 * k,
            h * 0.58 + (xr + yr) * self.tilt * k - z * 0.85 * self.zoom,
        )
    }

    pub fn rotate(&mut self, dx: f32, dy: f32) {
        self.az += dx * 0.005;
        self.tilt = (self.tilt + dy * 0.0014).clamp(Self::TILT_MIN, Self::TILT_MAX);
    }

    pub fn scale(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(Self::ZOOM_MIN, Self::ZOOM_MAX);
    }

    /// Camera-rotated depth key for back-to-front ordering. Larger is nearer
    /// the viewer. Derived from position only — never from state — and it is
    /// exactly the `(xr + yr)` term of [`Camera::project`], so depth order can
    /// never disagree with where a point lands on screen.
    ///
    /// Both scene composites sort by this; it lives here so neither carries
    /// its own copy of the rotation.
    #[must_use]
    pub fn depth(&self, x: f32, y: f32) -> f32 {
        let (sa, ca) = self.az.sin_cos();
        (x * ca - y * sa) + (x * sa + y * ca)
    }
}

/// Redraw gate. A renderer draws only when `take` returns true, so an idle
/// scene costs nothing.
#[derive(Debug, Default)]
pub struct Dirty {
    flag: bool,
}

impl Dirty {
    #[must_use]
    pub fn new() -> Self {
        Self { flag: true }
    }

    pub fn mark(&mut self) {
        self.flag = true;
    }

    /// Consume the flag. Returns whether a redraw is owed.
    pub fn take(&mut self) -> bool {
        let owed = self.flag;
        self.flag = false;
        owed
    }

    /// Non-destructive peek: is a redraw currently owed?
    ///
    /// Lets a frame driver skip even its visibility probe (a forced layout
    /// read) when the scene is not animating and nothing has changed, without
    /// consuming the flag the next real frame is owed.
    #[must_use]
    pub fn is_marked(&self) -> bool {
        self.flag
    }
}

/// Whether the surface is worth drawing at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    /// On screen and the document is visible.
    Visible,
    /// Scrolled out of view, or the tab is hidden. Do no work.
    Dormant,
}

impl Visibility {
    #[must_use]
    pub fn should_draw(self) -> bool {
        matches!(self, Visibility::Visible)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_clamps_tilt_and_zoom() {
        let mut c = Camera::default();
        c.rotate(0.0, 10_000.0);
        assert!(c.tilt <= Camera::TILT_MAX);
        c.scale(100.0);
        assert!(c.zoom <= Camera::ZOOM_MAX);
        c.scale(0.0001);
        assert!(c.zoom >= Camera::ZOOM_MIN);
    }

    #[test]
    fn dirty_is_owed_once_per_mark() {
        let mut d = Dirty::new();
        assert!(d.is_marked());
        assert!(d.take());
        assert!(!d.is_marked(), "peeking must not re-arm the flag");
        assert!(!d.take());
        d.mark();
        assert!(d.take());
    }

    #[test]
    fn depth_agrees_with_projection() {
        // A point with a larger depth key must project lower on screen (nearer
        // the viewer) at equal height, for any azimuth.
        for az in [-2.1_f32, -0.4, 0.0, 0.9, 3.0] {
            let cam = Camera {
                az,
                ..Camera::default()
            };
            let (a, b) = ((30.0, -12.0), (-25.0, 40.0));
            let da = cam.depth(a.0, a.1);
            let db = cam.depth(b.0, b.1);
            let (_, ya) = cam.project(a.0, a.1, 0.0, 800.0, 600.0);
            let (_, yb) = cam.project(b.0, b.1, 0.0, 800.0, 600.0);
            assert_eq!(da > db, ya > yb, "az {az}");
        }
    }

    #[test]
    fn dormant_never_draws() {
        assert!(!Visibility::Dormant.should_draw());
        assert!(Visibility::Visible.should_draw());
    }
}
