// Render the Fynroll mark at each shell size with 4x4 coverage per pixel.
fn pixel(x: f32, y: f32) -> [u8; 4] {
    let dx = ((x - 50.).abs() - 25.).max(0.);
    let dy = ((y - 50.).abs() - 25.).max(0.);
    let r = (dx * dx + dy * dy).sqrt();
    if r > 23. {
        return [0; 4];
    }
    let u = x + (y - 50.) * 0.24;
    let ink = (u >= 25. && u < 41. && y >= 22. && y < 80.)
        || (y >= 22. && y < 36. && u >= 25. && u < 74. - (y - 22.) * 0.38)
        || (y >= 45. && y < 58. && u >= 25. && u < 59. - (y - 45.) * 0.39);
    let play = x >= 58. && x <= 80. - (y - 69.).abs() * 1.62;
    if ink || play {
        return [15, 21, 24, 255];
    }
    let t = (0.4 * x + 0.6 * y) / 100.;
    let glow = (1. - (x + y) / 88.).max(0.).powi(2) * 44.;
    let edge = if r > 21.7 {
        if y < 50. {
            13.
        } else {
            -12.
        }
    } else {
        0.
    };
    [
        (212. - t * 66. + glow + edge) as u8,
        (255. - t * 17. + edge) as u8,
        (109. + t * 7. + glow + edge) as u8,
        255,
    ]
}
fn rgba(n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for y in 0..n {
        for x in 0..n {
            let mut sum = [0u32; 3];
            let mut k = 0;
            for b in 0..4 {
                for a in 0..4 {
                    let p = pixel(
                        (x as f32 + (a as f32 + 0.5) / 4.) * 100. / n as f32,
                        (y as f32 + (b as f32 + 0.5) / 4.) * 100. / n as f32,
                    );
                    if p[3] > 0 {
                        k += 1;
                        for i in 0..3 {
                            sum[i] += p[i] as u32;
                        }
                    }
                }
            }
            for c in sum {
                out.push((c / k.max(1)) as u8);
            }
            out.push(((k * 255 + 8) / 16) as u8);
        }
    }
    out
}
pub fn generate(dir: &std::path::Path) {
    let sizes = [16usize, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut header = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for n in sizes {
        let bytes = rgba(n);
        if n == 128 {
            std::fs::write(dir.join("brand.rgba"), &bytes).unwrap();
        }
        let start = data.len();
        let mask = n.div_ceil(32) * 4;
        for v in [40, n, n * 2, 0x200001, 0, n * n * 4, 0, 0, 0, 0] {
            data.extend((v as u32).to_le_bytes());
        }
        for row in bytes.chunks_exact(4 * n).rev() {
            for p in row.chunks_exact(4) {
                data.extend([p[2], p[1], p[0], p[3]]);
            }
        }
        for row in bytes.chunks_exact(4 * n).rev() {
            let mut bits = vec![0u8; mask];
            for (i, p) in row.chunks_exact(4).enumerate() {
                if p[3] == 0 {
                    bits[i / 8] |= 128 >> (i % 8);
                }
            }
            data.extend(bits);
        }
        header.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        header.extend(((data.len() - start) as u32).to_le_bytes());
        header.extend(((6 + 16 * sizes.len() + start) as u32).to_le_bytes());
    }
    header.extend(data);
    std::fs::write(dir.join("Fynroll.ico"), header).unwrap();
}
