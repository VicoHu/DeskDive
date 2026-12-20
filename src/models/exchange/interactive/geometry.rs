//! Optional numeric landmarks for sparse screens. Never move the cursor or
//! substitute a target: the model still has to identify the requested control.
use image::RgbaImage;

pub(super) fn landmarks(image: &RgbaImage) -> String {
    let (width, height) = image.dimensions();
    if width < 64 || height < 64 {
        return String::new();
    }
    // Bound work even for a multi-monitor frame. Sample the dominant flat
    // background first and abstain on textured screens.
    let stride = width.max(height).div_ceil(1024);
    let (w, h) = (
        width.div_ceil(stride) as usize,
        height.div_ceil(stride) as usize,
    );
    let mut bins = [0u32; 4096];
    let mut samples = 0;
    for p in image
        .pixels()
        .step_by((width as usize * height as usize / 4096).max(1))
    {
        let [r, g, b, _] = p.0;
        bins[usize::from(r >> 4) * 256 + usize::from(g >> 4) * 16 + usize::from(b >> 4)] += 1;
        samples += 1;
    }
    let (bin, count) = bins.iter().enumerate().max_by_key(|(_, n)| **n).unwrap();
    if count * 2 <= samples {
        return String::new();
    }
    let bg = [8, 4, 0].map(|shift| (((bin >> shift) & 15) * 16 + 8) as u8);
    let mut mask = vec![false; w * h];
    for (i, active) in mask.iter_mut().enumerate() {
        let p = image.get_pixel((i % w) as u32 * stride, (i / w) as u32 * stride);
        *active = (0..3).any(|c| p[c].abs_diff(bg[c]) >= 64);
    }
    let mut stack = Vec::new();
    let mut centers = Vec::new();
    for seed in 0..mask.len() {
        if !std::mem::take(&mut mask[seed]) {
            continue;
        }
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        let mut pixels = 0;
        stack.push(seed);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
            pixels += 1;
            for j in [i.saturating_sub(w), i + w, i.saturating_sub(1), i + 1] {
                if j < mask.len() && (j % w).abs_diff(x) <= 1 && std::mem::take(&mut mask[j]) {
                    stack.push(j);
                }
            }
        }
        let (dx, dy) = (right - left + 1, bottom - top + 1);
        if left == 0
            || top == 0
            || right + 1 >= w
            || bottom + 1 >= h
            || dx.min(dy) < 6
            || dx * 3 > w
            || dy * 3 > h
            || pixels * 2 < dx * dy
        {
            continue;
        }
        let nx = (left + right) as f64 * stride as f64 / (2.0 * f64::from(width - 1));
        let ny = (top + bottom) as f64 * stride as f64 / (2.0 * f64::from(height - 1));
        centers.push(format!("({nx:.4},{ny:.4})"));
        if centers.len() > 8 {
            return String::new();
        }
    }
    centers.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn centers_are_normalized_and_ignore_thin_text_and_background() {
        let mut img = RgbaImage::from_pixel(401, 201, Rgba([16, 16, 16, 255]));
        assert!(landmarks(&img).is_empty());
        for y in 62..=80 {
            for x in 128..=164 {
                img.put_pixel(x, y, Rgba([64, 190, 203, 255]));
            }
            img.put_pixel(12, y, Rgba([255; 4]));
        }
        assert_eq!(landmarks(&img), "(0.3650,0.3550)");
    }

    #[test]
    fn clutter_is_not_a_reliable_reference() {
        let mut img = RgbaImage::from_pixel(400, 200, Rgba([240; 4]));
        for x in 0..9 {
            for i in 0..16 {
                for j in 0..16 {
                    img.put_pixel(5 + x * 40 + i, 75 + j, Rgba([5; 4]));
                }
            }
        }
        assert!(landmarks(&img).is_empty());
    }
}
