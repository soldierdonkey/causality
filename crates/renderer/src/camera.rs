//! The camera: which part of the world is on screen. M0 has only the
//! world→screen mapping; pan, zoom, `fit()`, `frame()` and fly-to arrive in M2.

/// `center` is the world point at the middle of the canvas. `scale` is CSS
/// pixels per world unit. World y points down, like screen y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub center: [f32; 2],
    pub scale: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { center: [0.0, 0.0], scale: 1.0 }
    }
}

impl Camera {
    /// Maps a world point to CSS pixels from the canvas's top-left corner.
    /// `viewport` is the canvas size in CSS pixels. `nodes.wgsl` does the same math.
    pub fn world_to_screen(&self, p: [f32; 2], viewport: [f32; 2]) -> [f32; 2] {
        [
            (p[0] - self.center[0]) * self.scale + viewport[0] * 0.5,
            (p[1] - self.center[1]) * self.scale + viewport[1] * 0.5,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_maps_to_middle_of_viewport() {
        let cam = Camera { center: [100.0, -20.0], scale: 2.0 };
        assert_eq!(cam.world_to_screen([100.0, -20.0], [800.0, 600.0]), [400.0, 300.0]);
        assert_eq!(cam.world_to_screen([110.0, -20.0], [800.0, 600.0]), [420.0, 300.0]);
    }
}
