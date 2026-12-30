//! Deterministic silhouettes, with small depth variations across surfaces.
use super::{
    Placement,
    raster::{Brush, H, W},
};

pub(super) fn classify(name: &str) -> &'static str {
    match name {
        "tower" | "lighthouse" | "clock tower" | "bell tower" => "tower",
        "boat" => "boat",
        "bell" => "bell",
        "rope" => "rope",
        "reeds" => "reeds",
        "fence" | "gate" => "fence",
        "oak tree" | "oak" | "oaks" | "trees" | "tree" | "pine tree" | "woods" | "forest" => "tree",
        "mountains" | "mountain" | "mountain range" | "ridge" | "hills" | "hill" | "cliffs"
        | "cliff" => "ridge",
        "house" | "boathouse" | "cottage" | "shed" | "barn" | "hut" | "building" | "cabin"
        | "inn" => "house",
        "river" | "lake" | "pond" | "water" | "field" | "lawn" | "garden" | "valley" => "ground",
        "sky" => "sky",
        "bridge" | "arch" => "bridge",
        "rock" | "rocks" | "boulder" | "bush" | "bushes" | "shrubbery" | "stone" => "mound",
        _ => "box",
    }
}

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.
    }
}

pub(super) fn draw(b: &mut Brush, p: &Placement) {
    let (x, y) = (p.x * W as f32, p.base_y * H as f32);
    let z = b.depth;
    let s = 1.55 - 1.02 * z;
    let mut rng = Noise(943);
    match p.shape {
        "bell" => {
            b.ellipse(x, y - 51. * s, 23. * s, 24. * s, z);
            b.quad(
                y - 51. * s,
                y - 12. * s,
                (x - 23. * s, x + 23. * s),
                (x - 34. * s, x + 34. * s),
                z,
                -0.01,
            );
            b.ellipse(x, y - 12. * s, 37. * s, 5. * s, z - 0.01);
            b.ellipse(x, y - 6. * s, 6. * s, 6. * s, z);
            b.ellipse(x, y - 76. * s, 5. * s, 6. * s, z);
        }
        "rope" => {
            for k in 0..720 {
                let t = k as f32 / 720.;
                let angle = t * std::f32::consts::TAU * 4.;
                let r = (14. + 62. * t) * s;
                b.ellipse(
                    x + r * angle.cos(),
                    y + r * 0.32 * angle.sin(),
                    5.,
                    4.,
                    z - 0.025 * angle.sin(),
                );
            }
            b.stroke((x + 76. * s, y), (x + 105. * s, y + 42. * s), 4., z - 0.02);
        }
        "ridge" => {
            // Interpolated noise at several scales gives the crest a broken outline.
            let mut heights = [0.; W];
            for (step, amplitude) in [(160, 95.), (64, 38.), (23, 17.), (7, 7.), (2, 3.)] {
                let mut a = rng.next();
                for segment in heights.chunks_mut(step) {
                    let c = rng.next();
                    for (k, h) in segment.iter_mut().enumerate() {
                        *h += (a + (c - a) * k as f32 / step as f32) * amplitude;
                    }
                    a = c;
                }
            }
            for (i, h) in heights.iter().enumerate() {
                let u = i as f32;
                let top = y - (42. + h) * s * 1.4;
                b.quad(top, y, (u, u + 1.), (u, u + 1.), z + 0.012, -0.042);
            }
        }
        "reeds" => {
            for _ in 0..380 {
                let u = rng.next() * W as f32;
                let border = ((u - x) / 480.).abs().min(1.);
                let height = (20. + rng.next() * 105.) * (0.42 + border);
                let lean = (rng.next() - 0.5) * height * 0.62;
                let v = y + 35. + rng.next() * 45.;
                let d = z + 0.055 * rng.next() - 0.03;
                b.quad(
                    v - height,
                    v,
                    (u + lean, u + lean + 0.55),
                    (u - 2.5, u + 2.5),
                    d,
                    -0.01,
                );
                if rng.next() < 0.13 {
                    b.ellipse(u + lean, v - height, 2.2, 9., d);
                }
            }
        }
        "tower" => {
            let top = y - 244. * s;
            b.quad(
                top,
                y,
                (x - 19. * s, x + 19. * s),
                (x - 34. * s, x + 34. * s),
                z,
                -0.012,
            );
            b.rect(x - 29. * s, top - 7. * s, 58. * s, 10. * s, z - 0.014);
            for i in -4..=4 {
                b.rect(
                    x + i as f32 * 7. * s,
                    top - 24. * s,
                    1.5,
                    18. * s,
                    z - 0.011,
                );
            }
            b.rect(x - 29. * s, top - 25. * s, 58. * s, 2., z - 0.012);
            b.rect(x - 15. * s, top - 48. * s, 30. * s, 42. * s, z);
            b.quad(
                top - 68. * s,
                top - 47. * s,
                (x - 2., x + 2.),
                (x - 23. * s, x + 23. * s),
                z,
                -0.01,
            );
            b.rect(x - 1., top - 85. * s, 2., 19. * s, z);
        }
        "boat" => {
            let deck = y - 23. * s;
            b.quad(
                deck,
                y,
                (x - 91. * s, x + 91. * s),
                (x - 54. * s, x + 54. * s),
                z,
                -0.022,
            );
            b.rect(x - 1.5, deck - 141. * s, 3., 142. * s, z);
            b.quad(
                deck - 135. * s,
                deck - 10. * s,
                (x - 6., x - 4.),
                (x - 71. * s, x - 4.),
                z,
                0.012,
            );
            b.quad(
                deck - 116. * s,
                deck - 14. * s,
                (x + 4., x + 5.),
                (x + 4., x + 57. * s),
                z + 0.014,
                -0.018,
            );
            b.stroke((x - 85. * s, deck), (x, deck - 136. * s), 0.95, z);
        }
        "house" => {
            let t = y - 102. * s;
            b.rect(x - 126. * s, t, 252. * s, 102. * s, z);
            b.rect(x + 69. * s, t - 79. * s, 17. * s, 75. * s, z + 0.012);
            b.quad(
                t - 66. * s,
                t + 2.,
                (x - 82. * s, x + 92. * s),
                (x - 138. * s, x + 138. * s),
                z + 0.028,
                -0.04,
            );
            b.quad(
                t - 66. * s,
                t + 3.,
                (x - 82. * s, x - 81. * s),
                (x - 138. * s, x - 24. * s),
                z - 0.015,
                0.,
            );
        }
        "tree" => {
            b.quad(
                y - 172. * s,
                y,
                (x - 6. * s, x + 6. * s),
                (x - 15. * s, x + 15. * s),
                z,
                -0.01,
            );
            for _ in 0..55 {
                let a = rng.next() * std::f32::consts::TAU;
                let r = rng.next().sqrt();
                let u = x + a.cos() * r * s * 107.;
                let v = y - (196. + a.sin() * r * 77.) * s;
                let d = z + 0.045 * r - 0.022;
                b.stroke((x, y - 109. * s), (u, v), 3. * s, d);
                b.ellipse(u, v, 34. * s, 30. * s, d);
                for _ in 0..20 {
                    b.ellipse(
                        u + (rng.next() - 0.5) * 65. * s,
                        v + (rng.next() - 0.5) * 54. * s,
                        7. * s,
                        6. * s,
                        d,
                    );
                }
            }
        }
        "fence" => {
            let step = 47. * s;
            let w = step * 6.;
            for level in [21., 57.] {
                b.rect(x - w, y - level * s, w * 2., 9. * s, z + 0.018);
            }
            for i in -6..=6 {
                let u = x + i as f32 * step;
                let top = y - (73. + rng.next() * 4.) * s;
                b.rect(u - 9. * s, top, 18. * s, y - top, z);
                b.quad(
                    top - 11. * s,
                    top,
                    (u - 1., u + 1.),
                    (u - 9. * s, u + 9. * s),
                    z,
                    0.,
                );
            }
        }
        "bridge" => {
            for i in -200..=200 {
                let u = i as f32;
                let top = y - s * (48. + 46. * (1. - (u / 200.).powi(2)));
                let base = y - s * 68. * (1. - (u / 140.).powi(2)).max(0.).sqrt();
                b.rect(x + u * s, top, s, base - top, z);
            }
        }
        "mound" => b.ellipse(x, y - 28. * s, 70. * s, 38. * s, z),
        "ground" => b.quad(
            y - 28.,
            H as f32,
            (0., W as f32),
            (0., W as f32),
            z,
            0.02 - z,
        ),
        "sky" => b.rect(0., 0., W as f32, y, z),
        _ => b.rect(x - 36. * s, y - 72. * s, 72. * s, 72. * s, z),
    }
}
