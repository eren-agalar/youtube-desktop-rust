//! Build-time, antialiased multiresolution Windows icon. Each row is a
//! cubic Bezier segment in a 100 by 100 design grid, starting at the last end.
use super::mix;

// A rounded scarlet player tile with a cherry red lower edge.
const OUTER: &[[f64; 6]] = &[
    [6., 13., 14., 11., 50., 11.],
    [86., 11., 94., 13., 97., 27.],
    [100., 42., 100., 58., 97., 73.],
    [94., 87., 86., 89., 50., 89.],
    [14., 89., 6., 87., 3., 73.],
    [0., 58., 0., 42., 3., 27.],
];
const INNER: &[[f64; 6]] = &[
    [37., 28., 39., 27., 43., 29.],
    [51., 33., 61., 39., 72., 45.],
    [75., 47., 75., 49., 72., 51.],
    [61., 57., 51., 63., 43., 67.],
    [39., 69., 37., 68., 37., 64.],
    [37., 55., 37., 41., 37., 32.],
];
fn mask(n: usize, path: &[[f64; 6]]) -> Vec<bool> {
    let mut rows = vec![Vec::<f64>::new(); n];
    let scale = n as f64 / 100.;
    let [.., mut x0, mut y0] = *path.last().unwrap();
    for &[x1, y1, x2, y2, x3, y3] in path {
        let mut a = x0 * scale;
        let mut b = y0 * scale;
        for i in 1..=96 {
            let t = i as f64 / 96.;
            let u = 1. - t;
            let c = |a, b, c, d| {
                (u * u * u * a + 3. * t * u * u * b + 3. * t * t * u * c + t * t * t * d) * scale
            };
            let (x, y) = (c(x0, x1, x2, x3), c(y0, y1, y2, y3));
            let start = (b.min(y) - 0.5).ceil() as usize;
            let end = (b.max(y) - 0.5).ceil() as usize;
            for (j, row) in rows.iter_mut().enumerate().take(end).skip(start) {
                row.push(a + (x - a) * (j as f64 + 0.5 - b) / (y - b));
            }
            (a, b) = (x, y);
        }
        (x0, y0) = (x3, y3);
    }
    let mut result = vec![false; n * n];
    for (y, mut row) in rows.into_iter().enumerate() {
        row.sort_by(f64::total_cmp);
        for pair in row.as_chunks::<2>().0 {
            let left = (pair[0] - 0.5).ceil() as usize;
            let right = (pair[1] - 0.5).ceil() as usize;
            result[y * n + left..y * n + right].fill(true);
        }
    }
    result
}

fn bitmap(size: usize) -> Vec<u8> {
    let mut data = Vec::new();
    let stride = size.div_ceil(32) * 4;
    let mut and = vec![0u8; size * stride];
    for x in [
        40u32,
        size as u32,
        2 * size as u32,
        0x200001,
        0,
        0,
        0,
        0,
        0,
        0,
    ] {
        data.extend(x.to_le_bytes());
    }
    let n = size * 4;
    let outer = mask(n, OUTER);
    let inner = mask(n, INNER);
    for y in (0..size).rev() {
        for x in 0..size {
            let mut channels = [0u32; 3];
            let mut hits = 0;
            for dy in 0..4 {
                for dx in 0..4 {
                    let i = (y * 4 + dy) * n + x * 4 + dx;
                    if !outer[i] {
                        continue;
                    }
                    let xf = (x * 4 + dx) as f64 / n as f64;
                    let yf = (y * 4 + dy) as f64 / n as f64;
                    let color = if inner[i] {
                        mix(0xffffff, 0xffedeb, yf * yf)
                    } else if yf > 0.80 - 0.40 * (xf - 0.45).powi(2) {
                        mix(0xd6092e, 0x960024, xf)
                    } else if yf < 0.35 - 0.18 * xf + 0.055 * (xf * 4.).sin() {
                        mix(0xff6541, 0xff1233, xf + yf * 0.8)
                    } else {
                        mix(0xff2814, 0xf20038, 0.78 * xf + 0.6 * yf - 0.16)
                    };
                    hits += 1;
                    for (k, v) in channels.iter_mut().enumerate() {
                        *v += (color >> (8 * k)) & 255;
                    }
                }
            }
            if hits == 0 {
                and[(size - 1 - y) * stride + x / 8] |= 0x80 >> (x % 8);
            }
            for c in channels {
                data.push((c / hits.max(1)) as u8);
            }
            data.push(((hits * 255 + 8) / 16) as u8);
        }
    }
    data.extend(and);
    data
}
pub fn icon() -> Vec<u8> {
    let sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut pixels = Vec::new();
    for size in sizes {
        let bmp = bitmap(size);
        let offset = 6 + 16 * sizes.len() + pixels.len();
        out.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((bmp.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        pixels.extend(bmp);
    }
    out.extend(pixels);
    out
}
