use std::fs::File;
use std::io::BufWriter;

use claude_launcher::scene::{Frame, ImageSet, Scene};
use claude_launcher::skin::builtin_skin;

const ZOOM: usize = 4;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, width, rows, seconds, path] = args.as_slice() else {
        eprintln!("usage: render_frame <columns> <rows> <seconds> <out.png>");
        std::process::exit(2);
    };
    let width: usize = width.parse().expect("columns must be a number");
    let rows: usize = rows.parse().expect("rows must be a number");
    let seconds: f32 = seconds.parse().expect("seconds must be a number");
    let skin = builtin_skin();
    let canvas =
        Scene::new(&skin, width, rows).render(&skin, &ImageSet::default(), &Frame::at(seconds));

    let mut data = Vec::with_capacity(canvas.w * canvas.h * ZOOM * ZOOM * 3);
    for y in 0..canvas.h * ZOOM {
        for x in 0..canvas.w * ZOOM {
            let color = canvas.get(x / ZOOM, y / ZOOM);
            data.extend_from_slice(&[color.0, color.1, color.2]);
        }
    }
    let file = BufWriter::new(File::create(path).expect("cannot create the output file"));
    let mut encoder = png::Encoder::new(file, (canvas.w * ZOOM) as u32, (canvas.h * ZOOM) as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("cannot write the PNG header");
    writer
        .write_image_data(&data)
        .expect("cannot write the PNG data");
}
