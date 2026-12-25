//! Auto 16-bit engine (2026-12-23): any picture -> a player icon in the SNES-style look of the photo faces.
//!
//! 1. Background: kept transparent where the picture already has alpha; otherwise, when the border is close to one
//!    colour (a wall, a sky, a plain backdrop), that colour is flood-filled away from the edges.
//! 2. Crop to what is left, centred in a square (a little margin), so a face or object fills the icon.
//! 3. Area-average down to 32x32 (and 16x16), weighted by alpha; a pixel is solid when half of it was.
//! 4. A touch more saturation and contrast (small sprites read flat otherwise).
//! 5. Median cut to 15 colours + transparent, then 15-bit colour (5 bits per channel).
//! Output: 0 = transparent, else 0x01RRGGBB (the format of faces.rs).

pub const BIG: usize = 32;
pub const SMALL: usize = 16;

/// RGBA (w x h, row major) -> (32x32, 16x16) icon pixels.
pub fn pixelize(rgba: &[u8], w: usize, h: usize) -> (Vec<u32>, Vec<u32>) {
    let mut px: Vec<[f32; 4]> = rgba.chunks(4).take(w * h).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32 / 255.0]).collect();
    if w == 0 || h == 0 || px.len() < w * h {
        return (vec![0; BIG * BIG], vec![0; SMALL * SMALL]);
    }
    if px.iter().all(|p| p[3] > 0.99) {
        remove_background(&mut px, w, h);
    }
    let (x0, y0, side) = square_crop(&px, w, h);
    let big = finish(&downscale(&px, w, x0, y0, side, BIG));
    let small = finish(&downscale(&px, w, x0, y0, side, SMALL));
    (big, small)
}

/// Make the border colour transparent (flood fill from the edges) when most of the border agrees on one colour.
fn remove_background(px: &mut [[f32; 4]], w: usize, h: usize) {
    let mut border = vec![];
    for x in 0..w {
        border.push(px[x]);
        border.push(px[(h - 1) * w + x]);
    }
    for y in 0..h {
        border.push(px[y * w]);
        border.push(px[y * w + w - 1]);
    }
    // the border's typical colour: per-channel median
    let med = |c: usize| {
        let mut v: Vec<f32> = border.iter().map(|p| p[c]).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    let bg = [med(0), med(1), med(2)];
    let dist = |p: &[f32; 4]| ((p[0] - bg[0]).powi(2) + (p[1] - bg[1]).powi(2) + (p[2] - bg[2]).powi(2)).sqrt();
    let near = border.iter().filter(|p| dist(p) < 40.0).count();
    if near * 10 < border.len() * 7 {
        return; // busy background (a photo of a room): keep everything, the crop still centres it
    }
    let mut seen = vec![false; w * h];
    let mut stack: Vec<usize> = vec![];
    for x in 0..w {
        stack.push(x);
        stack.push((h - 1) * w + x);
    }
    for y in 0..h {
        stack.push(y * w);
        stack.push(y * w + w - 1);
    }
    while let Some(i) = stack.pop() {
        if seen[i] || dist(&px[i]) >= 48.0 {
            continue;
        }
        seen[i] = true;
        px[i][3] = 0.0;
        let (x, y) = (i % w, i / w);
        if x > 0 { stack.push(i - 1) }
        if x + 1 < w { stack.push(i + 1) }
        if y > 0 { stack.push(i - w) }
        if y + 1 < h { stack.push(i + w) }
    }
}

/// The square around everything visible, with a 4 % margin; the middle square when nothing is transparent.
fn square_crop(px: &[[f32; 4]], w: usize, h: usize) -> (f32, f32, f32) {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if px[y * w + x][3] > 0.5 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    let full = x1 <= x0 || y1 <= y0 || (x0, y0, x1, y1) == (0, 0, w, h);
    if full {
        // nothing cut away: the middle square of the picture, no margin
        let side = w.min(h) as f32;
        return ((w as f32 - side) / 2.0, (h as f32 - side) / 2.0, side.max(1.0));
    }
    let side = ((x1 - x0).max(y1 - y0) as f32 * 1.04).max(1.0);
    let cx = (x0 + x1) as f32 / 2.0;
    let cy = (y0 + y1) as f32 / 2.0;
    (cx - side / 2.0, cy - side / 2.0, side)
}

/// Area average of the square (x0, y0, side) into n x n cells; outside the picture counts as transparent.
fn downscale(px: &[[f32; 4]], w: usize, x0: f32, y0: f32, side: f32, n: usize) -> Vec<[f32; 4]> {
    let h = px.len() / w;
    let cell = side / n as f32;
    let mut out = vec![[0.0f32; 4]; n * n];
    for cy in 0..n {
        for cx in 0..n {
            let (sx0, sy0) = (x0 + cx as f32 * cell, y0 + cy as f32 * cell);
            let (mut r, mut g, mut b, mut a, mut cnt) = (0.0, 0.0, 0.0, 0.0, 0.0);
            // sample a grid inside the cell (cheap and good enough for any size)
            let k = (cell.ceil() as usize).clamp(1, 8);
            for j in 0..k {
                for i in 0..k {
                    let x = (sx0 + (i as f32 + 0.5) * cell / k as f32).floor();
                    let y = (sy0 + (j as f32 + 0.5) * cell / k as f32).floor();
                    cnt += 1.0;
                    if x < 0.0 || y < 0.0 || x as usize >= w || y as usize >= h {
                        continue;
                    }
                    let p = px[y as usize * w + x as usize];
                    r += p[0] * p[3];
                    g += p[1] * p[3];
                    b += p[2] * p[3];
                    a += p[3];
                }
            }
            out[cy * n + cx] = if a > 0.0 { [r / a, g / a, b / a, a / cnt] } else { [0.0; 4] };
        }
    }
    out
}

/// Saturation/contrast lift, 15-colour median cut, 15-bit colour.
fn finish(cells: &[[f32; 4]]) -> Vec<u32> {
    let solid: Vec<usize> = (0..cells.len()).filter(|&i| cells[i][3] >= 0.5).collect();
    let mut cols: Vec<[f32; 3]> = solid
        .iter()
        .map(|&i| {
            let [r, g, b, _] = cells[i];
            let l = 0.299 * r + 0.587 * g + 0.114 * b;
            let s = |c: f32| ((l + (c - l) * 1.25 - 128.0) * 1.08 + 128.0).clamp(0.0, 255.0);
            [s(r), s(g), s(b)]
        })
        .collect();
    let pal = median_cut(&cols, 15);
    for c in cols.iter_mut() {
        *c = *pal
            .iter()
            .min_by(|a, b| d2(a, c).partial_cmp(&d2(b, c)).unwrap())
            .unwrap_or(c);
    }
    let mut out = vec![0u32; cells.len()];
    for (k, &i) in solid.iter().enumerate() {
        let q = |v: f32| ((v.round() as u32).min(255) >> 3) << 3;
        let [r, g, b] = cols[k];
        out[i] = 0x0100_0000 | q(r) << 16 | q(g) << 8 | q(b);
    }
    out
}

fn d2(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// Median cut: split the box with the widest channel range at its median until there are `n` boxes; mean of each.
pub fn median_cut(cols: &[[f32; 3]], n: usize) -> Vec<[f32; 3]> {
    if cols.is_empty() {
        return vec![];
    }
    let mut boxes: Vec<Vec<[f32; 3]>> = vec![cols.to_vec()];
    while boxes.len() < n {
        let range = |b: &Vec<[f32; 3]>, c: usize| {
            let (lo, hi) = b.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[c]), hi.max(p[c])));
            hi - lo
        };
        let widest = |b: &Vec<[f32; 3]>| (0..3).map(|c| (range(b, c), c)).fold((0.0, 0), |m, x| if x.0 > m.0 { x } else { m });
        let Some((bi, (r, ch))) = boxes.iter().enumerate().filter(|(_, b)| b.len() > 1).map(|(i, b)| (i, widest(b))).max_by(|a, b| a.1 .0.partial_cmp(&b.1 .0).unwrap())
        else {
            break;
        };
        if r <= 0.0 {
            break;
        }
        let mut b = boxes.swap_remove(bi);
        b.sort_by(|x, y| x[ch].partial_cmp(&y[ch]).unwrap());
        let hi = b.split_off(b.len() / 2);
        boxes.push(b);
        boxes.push(hi);
    }
    boxes
        .iter()
        .map(|b| {
            let n = b.len() as f32;
            let s = b.iter().fold([0.0; 3], |s, p| [s[0] + p[0], s[1] + p[1], s[2] + p[2]]);
            [s[0] / n, s[1] / n, s[2] / n]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_background_goes_and_colours_are_limited() {
        // 64x64 white picture with a red-to-blue gradient disc in the middle
        let (w, h) = (64, 64);
        let mut img = vec![255u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = (x as i32 - 32, y as i32 - 32);
                if dx * dx + dy * dy < 20 * 20 {
                    let i = (y * w + x) * 4;
                    img[i] = (x * 4) as u8;
                    img[i + 1] = 30;
                    img[i + 2] = 255 - (x * 4) as u8;
                }
            }
        }
        let (big, small) = pixelize(&img, w, h);
        assert_eq!((big.len(), small.len()), (1024, 256));
        assert_eq!(big[0], 0, "corner is background -> transparent");
        assert_ne!(big[16 * 32 + 16], 0, "middle is solid");
        let mut distinct: Vec<u32> = big.iter().copied().filter(|&p| p != 0).collect();
        distinct.sort();
        distinct.dedup();
        assert!(distinct.len() <= 15, "{} colours", distinct.len());
        assert!(distinct.iter().all(|p| p & 0x07 == 0 && (p >> 8) & 0x07 == 0), "15-bit colour");
    }

    #[test]
    fn busy_picture_keeps_everything() {
        let (w, h) = (20, 20);
        let img: Vec<u8> = (0..w * h).flat_map(|i| [(i * 37 % 256) as u8, (i * 91 % 256) as u8, (i * 13 % 256) as u8, 255]).collect();
        let (big, _) = pixelize(&img, w, h);
        assert!(big.iter().all(|&p| p != 0));
    }
}
