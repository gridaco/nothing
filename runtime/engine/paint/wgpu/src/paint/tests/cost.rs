//! Release probe of the painter itself. See docs/performance/rendering.md.
use super::*;
use crate::testing::cost;
use nothing_picture::{
    Artwork, Edge, ImagePaint, ImageSource, Pen,
    filter::{Composite, Graph, Input, Operation, Region},
};
use std::{env, time::Instant};

const CELL: [u32; 2] = [96, 72];
const FRAME: [u32; 2] = [11 * 96, 8 * 72];

fn position(n: usize) -> Place {
    Place::HERE.moved([((n % 11) * 96) as f64, ((n / 11) * 72) as f64])
}

// Overlapping translucent shapes, edges both on and between pixels.
fn draw(items: &mut Items, n: usize, place: Place) {
    let mut path = Pen::default();
    path.start([4.5, 9.]);
    path.quad([48., 66.], [92., 8.]);
    path.line([48., 68.5]);
    path.close();
    let red = n as f32 / 127.;
    let base = plain(color(red, 0.55, 0.9, 0.65));
    items.push(place, drawing(rect([12, 16], [84, 58]), base));
    let top = plain(color(0.9, 0.35, 1. - red, 0.875));
    let outline = Outline::Trace(path.finish(Rule::NonZero));
    items.push(place, drawing(outline.into(), top));
}

fn cell(n: usize, size: [u32; 2]) -> ImageSource {
    let mut items = Items::default();
    draw(&mut items, n, Place::HERE);
    let mut picture = Picture::of(CELL, items);
    picture.size = size;
    picture.scale = [0, 1].map(|i| f64::from(size[i]) / f64::from(CELL[i]));
    picture.into()
}

fn branch(tile: ImageSource) -> ImageSource {
    let mut items = Items::default();
    let repeat = ImagePaint {
        edge: Edge::Repeat,
        ..ImagePaint::new(tile, Place::scaled([0.4; 2]).moved([-1.5, 2.]))
    };
    items.push(Place::HERE, artwork::coat(repeat, [96, 72]));
    let mut filters = Graph::default();
    let region = Region::grid(CELL);
    let a = filters
        .push(region, Operation::Alpha(Input::SOURCE))
        .unwrap();
    let b = filters.push(region, Operation::Offset(a, [2, 1])).unwrap();
    let overlay = Operation::Composite {
        source: Input::SOURCE,
        backdrop: b,
        operator: Composite::Over,
    };
    filters.push(region, overlay).unwrap();
    ImageSource::Artwork(
        Artwork {
            picture: Picture::of(CELL, items),
            filters,
        }
        .into(),
    )
}

fn sources(case: &str, size: [u32; 2]) -> Vec<ImageSource> {
    match case {
        "one" => vec![cell(0, size)],
        "shared" => vec![cell(0, size); 88],
        "many" | "changes" => (0..88).map(|n| cell(n, size)).collect(),
        "large" => {
            let mut items = Items::default();
            for n in 0..88 {
                draw(&mut items, n, position(n));
            }
            vec![Picture::of(FRAME, items).into()]
        }
        "mixed" => {
            let mut sources = sources("many", size);
            for n in (1..88).step_by(4) {
                sources[n] = branch(sources[n - 1].clone());
            }
            sources
        }
        _ => panic!("unknown ARTWORK_CASE {case}"),
    }
}

fn gallery(case: &str, sources: &[ImageSource], x: f64) -> Picture {
    let mut items = Items::default();
    for (n, source) in sources.iter().enumerate() {
        let size = if case == "large" { FRAME } else { CELL };
        let scale = [0, 1].map(|i| f64::from(size[i]) / f64::from(source.size()[i]));
        let place = position(n).moved([x, 0.]);
        let paint = ImagePaint::new(source.clone(), Place::scaled(scale));
        items.push(place, artwork::coat(paint, size.map(|n| n as i32)));
    }
    if case == "mixed" {
        let corners = vec![[0., 0.], [96., 0.], [96., 72.], [0., 72.]];
        let grid = Grid::new(corners.clone(), vec![[0, 1, 2], [0, 2, 3]]).unwrap();
        let mesh = Mesh::new(grid.into(), corners).unwrap();
        let image = sources[0].clone();
        items.push(
            Place::turned(10.).moved([82.5, 25.]),
            Kind::Bent(Bent { image, mesh }),
        );
    }
    Picture::of(FRAME, items)
}

#[test]
#[ignore = "release timing, run one workload per process"]
fn sampled_pictures() {
    let case = env::var("ARTWORK_CASE").unwrap_or_else(|_| "many".into());
    let quality = match env::var("ARTWORK_QUALITY").as_deref() {
        Ok("draft") => Quality::Draft,
        Ok("finished") | Err(_) => Quality::Finished,
        _ => panic!("unknown ARTWORK_QUALITY"),
    };
    let raw = env::var_os("ARTWORK_RAW");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let mut wanted = wgpu::DeviceDescriptor::default();
    if env::var_os("ARTWORK_TIMESTAMPS").is_some() {
        wanted.required_features = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
    }
    let gpu = pollster::block_on(adapter.request_device(&wanted)).unwrap();
    let (device, queue) = &gpu;
    let adapter = device.adapter_info();
    let start = Instant::now();
    let mut painter = painter_on(&gpu);
    println!(
        "{} {:?} {quality:?} painter_us={}",
        adapter.name,
        adapter.backend,
        start.elapsed().as_micros()
    );
    println!(
        "case,frame,step,paint_us,read_us,plan_us,pipeline_us,record_us,submit_us,wait_us,finish_us,gpu_us,timed,grids,hits,misses,targets,pool_allocs,depths,peak_bytes,retained_bytes,passes,submits,waits"
    );
    let mut index = 0;
    let mut frame = |step: &str, inputs: &[ImageSource], x: f64, room: Room| {
        let picture = gallery(&case, inputs, x);
        cost::begin(device, painter.textures.bytes(), painter.pool.bytes());
        let start = Instant::now();
        let output = within(&mut painter, &picture, quality, room).unwrap();
        let cpu = start.elapsed();
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        painter.finished().unwrap();
        let paint = start.elapsed();
        let f = cost::end();
        let start = Instant::now();
        let data = bytes_on(&gpu, &output);
        let read = start.elapsed();
        let (gpu_us, timed) = f.gpu_us(device, queue).map_or_else(
            || ("-".into(), 0),
            |(us, count)| (format!("{us:.1}"), count),
        );
        let record = cpu - f.plan - f.pipelines - f.submit - f.wait;
        let kept = painter.textures.bytes() + painter.pool.bytes();
        let grids = f.distinct();
        let hits = grids - f.misses;
        println!(
            "{case},{index},{step},{},{},{},{},{},{},{},{},{gpu_us},{timed},{grids},{hits},{},{},{},{},{},{kept},{},{},{}",
            paint.as_micros(),
            read.as_micros(),
            f.plan.as_micros(),
            f.pipelines.as_micros(),
            record.as_micros(),
            f.submit.as_micros(),
            f.wait.as_micros(),
            (paint - cpu).as_micros(),
            f.misses,
            f.targets,
            f.pooled,
            f.depths,
            f.peak,
            f.passes,
            f.submits,
            f.waits
        );
        if let Some(dir) = &raw {
            let name = format!("{case}-{index:03}.rgba");
            std::fs::write(
                std::path::Path::new(dir).join(name),
                bytemuck::cast_slice(&data),
            )
            .unwrap();
        }
        index += 1;
    };
    let room = Room::of(ROOM);
    let usual = sources(&case, CELL);
    frame("first", &usual, 0., room);
    if case == "changes" {
        let mut edited = usual.clone();
        edited[30] = cell(109, CELL);
        frame("edit", &edited, 0., room);
        frame("undo", &usual, 0., room);
        let large = sources(&case, [121, 91]);
        for _ in 0..3 {
            frame("zoom", &large, 0., room);
            frame("return", &usual, 0., room);
        }
        let mut tight = room;
        tight.bytes = 6 << 20;
        frame("tight", &usual, 0., tight);
        frame("restore", &large, 0., room);
    } else {
        let moves = env::var("ARTWORK_WARM").map_or(24, |v| v.parse::<usize>().unwrap());
        for n in 0..moves {
            frame("move", &usual, (n % 12 + 1) as f64, room);
        }
    }
}
