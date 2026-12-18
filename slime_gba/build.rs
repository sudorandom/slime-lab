use std::{env, f64::consts::PI, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Seven intermediate poses plus the original sprite cover half a turn.
    // Flipping both axes supplies the other half without using more OBJ VRAM.
    for size in [16, 32] {
        let path = format!("assets/spr_fruits_{size}.png");
        println!("cargo:rerun-if-changed={path}");
        let src = image::open(path).unwrap().to_rgba8();
        let mut sheet = image::RgbaImage::new(7 * size, src.width());
        let center = f64::from(size / 2);
        for step in 1..8 {
            let (sin, cos) = (f64::from(step) * PI / 8.0).sin_cos();
            for tier in 0..src.width() / size {
                for y in 0..size {
                    for x in 0..size {
                        let dx = f64::from(x) - center;
                        let dy = f64::from(y) - center;
                        let u = (center + dx * cos + dy * sin).round() as i32;
                        let v = (center - dx * sin + dy * cos).round() as i32;
                        if (0..size as i32).contains(&u) && (0..size as i32).contains(&v) {
                            let pixel = src.get_pixel(tier * size + u as u32, v as u32);
                            sheet.put_pixel((step - 1) * size + x, tier * size + y, *pixel);
                        }
                    }
                }
            }
        }
        sheet.save(out.join(format!("roll_{size}.png"))).unwrap();
    }
}
