#[derive(Default, Debug, Clone, Copy)]
pub struct Transform {
    pub turns: u8,
    pub mirror: bool,
    pub flip: bool,
}

impl Transform {
    pub fn size(&self, width: f32, height: f32) -> [f32; 2] {
        if self.turns % 2 == 1 {
            [height, width]
        } else {
            [width, height]
        }
    }

    /// Map a display corner back to the source texture. No CPU pixel copies.
    pub fn uv(&self, mut u: f32, mut v: f32) -> [f32; 2] {
        if self.mirror {
            u = 1.0 - u;
        }
        if self.flip {
            v = 1.0 - v;
        }
        for _ in 0..self.turns % 4 {
            (u, v) = (v, 1.0 - u);
        }
        [u, v]
    }
}

pub fn fit_scale(image: [f32; 2], viewport: [f32; 2]) -> f32 {
    (viewport[0] / image[0])
        .min(viewport[1] / image[1])
        .clamp(0.001, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotation_and_mirroring_map_source_corners() {
        let mut t = Transform {
            turns: 1,
            ..Default::default()
        };
        assert_eq!(t.size(3.0, 2.0), [2.0, 3.0]);
        assert_eq!(t.uv(0.0, 0.0), [0.0, 1.0]);
        assert_eq!(t.uv(1.0, 0.0), [0.0, 0.0]);
        t.turns = 4;
        assert_eq!(t.uv(0.0, 0.0), [0.0, 0.0]);
        t.mirror = true;
        t.flip = true;
        assert_eq!(t.uv(0.0, 0.0), [1.0, 1.0]);
    }
    #[test]
    fn fit_preserves_aspect_and_does_not_upscale() {
        assert_eq!(fit_scale([2000.0, 1000.0], [1000.0, 800.0]), 0.5);
        assert_eq!(fit_scale([100.0, 100.0], [1000.0, 800.0]), 1.0);
    }
}
