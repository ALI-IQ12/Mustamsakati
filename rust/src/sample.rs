// Synthetic Arabic contract pages with a reproducible light gradient and camera grain.
use image::RgbImage;
pub fn sheet(index: usize) -> RgbImage {
    let pages: [&[u8]; 3] = [
        include_bytes!("../assets/sheet0.png"),
        include_bytes!("../assets/sheet1.png"),
        include_bytes!("../assets/sheet2.png"),
    ];
    let mut image = image::load_from_memory(pages[index])
        .expect("bundled demo")
        .into_rgb8();
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let s = ((x as f64 + y as f64 * 0.24 - 278. - index as f64 * 67.) / 504.).clamp(0., 1.);
        let light = 0.62 + 0.38 * s * s * (3. - 2. * s);
        let grain = ((x * 37 + y * 93 + x * y * 17) % 7) as f64 - 3.;
        for c in &mut pixel.0 {
            *c = (light * *c as f64 + grain).clamp(0., 255.) as u8;
        }
    }
    image
}
