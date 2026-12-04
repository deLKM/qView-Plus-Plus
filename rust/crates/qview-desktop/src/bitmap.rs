//! CPU bitmap preparation for the native Windows presenter.
use qview_core::{decode::DecodedImage, view::Transform};

pub struct Bitmap {
    pub width: i32,
    pub height: i32,
    pub bgra: Vec<u8>,
}

impl Bitmap {
    pub fn from_image(image: &DecodedImage, transform: Transform) -> Self {
        let [width, height] = transform.size(image.width as f32, image.height as f32);
        let (width, height) = (width as u32, height as u32);
        let mut bgra = vec![0; image.rgba.len()];
        if transform.turns.is_multiple_of(4) && !transform.mirror && !transform.flip {
            for (target, source) in bgra
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(image.rgba.as_chunks::<4>().0.iter())
            {
                composite(target, source);
            }
            return Self {
                width: width as i32,
                height: height as i32,
                bgra,
            };
        }
        for y in 0..height {
            for x in 0..width {
                let mut dx = if transform.mirror { width - 1 - x } else { x };
                let mut dy = if transform.flip { height - 1 - y } else { y };
                let (mut current_width, mut current_height) = (width, height);
                for _ in 0..transform.turns % 4 {
                    (dx, dy) = (dy, current_width - 1 - dx);
                    (current_width, current_height) = (current_height, current_width);
                }
                let source = ((dy * image.width + dx) * 4) as usize;
                let target = ((y * width + x) * 4) as usize;
                composite(
                    &mut bgra[target..target + 4],
                    &image.rgba[source..source + 4],
                );
            }
        }
        Self {
            width: width as i32,
            height: height as i32,
            bgra,
        }
    }
}

fn composite(target: &mut [u8], source: &[u8]) {
    if source[3] == 255 {
        target.copy_from_slice(&[source[2], source[1], source[0], 255]);
    } else {
        let alpha = u32::from(source[3]);
        for (out, input, background) in [(0, 2, 27), (1, 1, 25), (2, 0, 25)] {
            target[out] =
                ((u32::from(source[input]) * alpha + background * (255 - alpha) + 127) / 255) as u8;
        }
        target[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotation_preserves_non_square_pixel_positions() {
        let image = DecodedImage {
            width: 3,
            height: 2,
            rgba: vec![
                1, 0, 0, 255, 2, 0, 0, 255, 3, 0, 0, 255, 4, 0, 0, 255, 5, 0, 0, 255, 6, 0, 0, 255,
            ],
            file_bytes: 0,
        };
        for (turns, expected) in [
            (0, vec![1, 2, 3, 4, 5, 6]),
            (1, vec![4, 1, 5, 2, 6, 3]),
            (2, vec![6, 5, 4, 3, 2, 1]),
            (3, vec![3, 6, 2, 5, 1, 4]),
        ] {
            let bitmap = Bitmap::from_image(
                &image,
                Transform {
                    turns,
                    ..Default::default()
                },
            );
            assert_eq!(
                bitmap
                    .bgra
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| p[2])
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }
    #[test]
    fn transparency_is_composited_and_mirroring_is_display_relative() {
        let image = DecodedImage {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 0, 0, 0],
            file_bytes: 0,
        };
        let bitmap = Bitmap::from_image(
            &image,
            Transform {
                mirror: true,
                ..Default::default()
            },
        );
        assert_eq!(&bitmap.bgra[..4], &[27, 25, 25, 255]);
        assert_eq!(&bitmap.bgra[4..], &[0, 0, 255, 255]);
    }

    #[test]
    fn partial_alpha_and_vertical_flip_preserve_color_channels() {
        let image = DecodedImage {
            width: 1,
            height: 2,
            rgba: vec![255, 0, 0, 128, 0, 255, 0, 255],
            file_bytes: 0,
        };
        let bitmap = Bitmap::from_image(
            &image,
            Transform {
                flip: true,
                ..Default::default()
            },
        );
        assert_eq!(&bitmap.bgra[..4], &[0, 255, 0, 255]);
        assert_eq!(&bitmap.bgra[4..], &[13, 12, 140, 255]);
    }
}
