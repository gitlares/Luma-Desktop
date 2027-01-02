use hayro::{PixmapSettings, RenderCache, RenderSettings, hayro_syntax::Pdf, render};
use std::{env, io::Write, time::Instant};

fn main() {
    let args: Vec<_> = env::args().collect();
    let n: usize = args[2].parse().unwrap();
    let z: f32 = args[3].parse().unwrap();
    let start = Instant::now();
    let pdf = Pdf::new(std::fs::read(&args[1]).unwrap()).unwrap();
    let cache = RenderCache::new();
    let pix = PixmapSettings {
        x_scale: z,
        y_scale: z,
        bg_color: hayro::vello_cpu::color::palette::css::WHITE,
    };
    let opts = RenderSettings::default();
    let interpreter = Default::default();
    for (i, page) in pdf.pages().iter().take(n).enumerate() {
        let img = render(&page, &cache, &interpreter, &opts, &pix);
        let bytes = img.data_as_u8_slice();
        assert_eq!(bytes.len(), 612 * 792 * 4 * (z as usize).pow(2));
        if i == 0 {
            println!("{}", start.elapsed().as_secs_f64() * 1000.0);
        }
        if i + 1 == n {
            println!("{}", start.elapsed().as_secs_f64() * 1000.0);
            std::io::stdout().flush().unwrap();
            if env::var_os("DUMP").is_some() {
                std::io::stdout().write_all(bytes).unwrap();
            }
            if env::var_os("HOLD").is_some() {
                std::io::stdin().read_line(&mut String::new()).unwrap();
            }
            std::hint::black_box(bytes);
        }
    }
}
