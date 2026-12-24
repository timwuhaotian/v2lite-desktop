//! v2lite 图标的两个图层，坐标以 1024 px 为准，输出超采样的 sRGB RGBA。
use std::fs::File;
use std::io::{self, BufWriter, Write};

#[derive(Clone, Copy)]
struct Color([f32; 3]);

fn rgb(hex: u32) -> Color {
    Color([16, 8, 0].map(|s| ((hex >> s) & 255) as f32))
}

impl Color {
    fn mix(self, other: Self, opacity: f32) -> Self {
        let t = opacity.clamp(0., 1.);
        Self(std::array::from_fn(|i| {
            self.0[i] + t * (other.0[i] - self.0[i])
        }))
    }

    fn rgba(self, alpha: f32) -> [u8; 4] {
        let [r, g, b] = self.0.map(|x| x.round() as u8);
        [r, g, b, (alpha * 255.).round() as u8]
    }
}

fn light(d: f32, width: f32) -> f32 {
    (-(d / width).powi(2)).exp()
}

fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// 左右臂的局部坐标：u 沿丝带横向，t 从折点向上。
struct Arm {
    u: f32,
    t: f32,
    inset: f32,
    nx: f32,
    ny: f32,
}

fn arm(x: f32, y: f32, side: f32) -> Arm {
    let (dx, dy) = (side * 204., -382.);
    let len = f32::sqrt(dx * dx + dy * dy);
    let (x, y) = (x - 512., y - 716.);
    let t = (x * dx + y * dy) / len;
    let u = side * (y * dx - x * dy) / len;
    let k = t.clamp(0., len) / len;
    let (rx, ry) = (x - k * dx, y - k * dy);
    let r = (rx * rx + ry * ry).sqrt().max(0.001);
    Arm {
        u,
        t,
        inset: 104. - r,
        nx: rx / r,
        ny: ry / r,
    }
}

fn glass(c: Color, arm: &Arm) -> Color {
    let d = arm.inset;
    let sun = -0.56 * arm.nx - 0.828 * arm.ny;
    let key = sun.max(0.);
    let bounce = (-sun).max(0.);
    let white = rgb(0xffffff);
    let glint = light(arm.t - 440., 110.) + light(arm.t - 36., 76.);
    c.mix(rgb(0x0c127d), 0.30 * light(d, 6.))
        .mix(rgb(0xb5ffff), (0.12 + 0.26 * key) * light(d - 12., 10.))
        .mix(
            white,
            (0.08 + 0.70 * key + 0.25 * glint) * light(d - 3.8, 1.7),
        )
        .mix(rgb(0xb2faff), 0.84 * bounce.powi(3) * light(d - 8., 2.9))
        .mix(white, 0.77 * key.powi(9) * light(d - 12., 5.))
        .mix(white, 0.19 * glint * light(d - 22., 21.))
}

fn ribbon(left: &Arm, right: &Arm) -> Color {
    if right.inset < 0. {
        let Arm { u, t, .. } = *left;
        let crest = t - 195. - 0.39 * (u + 104.) - 0.0036 * (u + 104.).powi(2);
        let c = rgb(0x1638dc)
            .mix(rgb(0x00b7fa), ramp(72., 355., t + u * 0.54))
            .mix(rgb(0x00e6d3), ramp(220., 515., t - u * 0.50))
            .mix(
                rgb(0xb4ffff),
                0.70 * light(u + 31., 78.) * light(t - 490., 100.),
            )
            .mix(
                rgb(0x99ffff),
                0.40 * light(crest, 97.) * ramp(-1., 2., crest),
            )
            .mix(rgb(0xccffff), 0.34 * light(crest, 1.7))
            .mix(rgb(0x051f9c), 0.63 * light(right.inset, 52.));
        return glass(c, left);
    }

    let Arm { u, t, .. } = *right;
    let c = rgb(0x1024dd)
        .mix(rgb(0x3966ff), ramp(35., 310., t - u * 1.48))
        .mix(rgb(0x8035ff), ramp(215., 516., t + u * 0.66))
        .mix(
            rgb(0xd4cbff),
            0.69 * light(u + 51., 65.) * light(t - 487., 115.),
        );

    // 折叠处，青色底层在前臂内折射成弧。
    let arc = t - 195. + 0.16 * (u + 104.) + 0.00285 * (u + 104.).powi(2);
    let through = rgb(0x1715bf).mix(rgb(0x04afff), ramp(-90., 238., t - u * 1.06));
    let c = c
        .mix(through, 0.94 * ramp(2., -2., arc))
        .mix(
            rgb(0x60f8ff),
            0.34 * light(u + 73., 60.) * light(t - 156., 165.),
        )
        .mix(rgb(0xafffff), 0.41 * light(arc, 1.9) * light(u + 46., 98.))
        .mix(rgb(0x8996ff), 0.20 * light(arc, 70.) * ramp(1., 3., arc));
    glass(c, right)
}

// 四角采用超椭圆连续过渡，保留 macOS 图标的 100 px 外边距。
fn inset(x: f32, y: f32) -> f32 {
    let a = ((x - 512.).abs() - 152.).max(0.);
    let b = ((y - 512.).abs() - 152.).max(0.);
    260. - (a.powf(2.65) + b.powf(2.65)).powf(1. / 2.65)
}

fn porcelain(x: f32, y: f32, left: &Arm, right: &Arm) -> [u8; 4] {
    let d = inset(x, y);
    if d < 0. {
        let a = 0.15 * light(inset(x, y - 9.).min(0.), 12.)
            + 0.12 * light(inset(x, y - 20.).min(0.), 31.);
        return rgb(0x121e40).rgba(a);
    }
    let bottom = ramp(235., 923., y);
    let c = rgb(0xfdfefe)
        .mix(rgb(0xe4edfc), bottom)
        .mix(rgb(0xadbef0), 0.14 * light(d, 33.))
        .mix(rgb(0xffffff), 0.86 * light(d - 7., 6.))
        .mix(rgb(0x7a97c4), (0.09 + 0.36 * bottom) * light(d, 4.));

    // 底座接收玻璃的透射光与贴地阴影。
    let distance = left.inset.max(right.inset);
    let cast = arm(x - 3., y - 18., -1.)
        .inset
        .max(arm(x - 3., y - 18., 1.).inset);
    let tint = rgb(0x17c9ff).mix(rgb(0x5342fe), ramp(340., 740., x));
    c.mix(tint, 0.12 * light(cast.min(0.), 57.))
        .mix(tint, 0.24 * light(cast.min(0.), 15.))
        .mix(rgb(0x1d378b), 0.14 * light(distance, 6.))
        .rgba(1.)
}

fn main() -> io::Result<()> {
    let mut icon = BufWriter::new(File::create("icon.rgba")?);
    let mut mark = BufWriter::new(File::create("mark.rgba")?);
    for row in 0..3072 {
        for col in 0..3072 {
            let (x, y) = ((col as f32 + 0.5) / 3., (row as f32 + 0.5) / 3.);
            let (l, r) = (arm(x, y, -1.), arm(x, y, 1.));
            if l.inset.max(r.inset) >= 0. {
                let v = ribbon(&l, &r).rgba(1.);
                mark.write_all(&v)?;
                icon.write_all(&v)?;
            } else {
                mark.write_all(&[0; 4])?;
                icon.write_all(&porcelain(x, y, &l, &r))?;
            }
        }
    }
    mark.flush()?;
    icon.flush()
}
