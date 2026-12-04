//! Repeatable wall-clock probes. All generated fixtures and results stay under target/.
use qview_core::{album::Album, decode, loader::Loader};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

fn fixture(root: &Path, count: usize) -> PathBuf {
    let directory = root.join(format!("album-{count}"));
    fs::create_dir_all(&directory).unwrap();
    let tiny = root.join("tiny.png");
    if !tiny.exists() {
        image::RgbaImage::new(32, 24).save(&tiny).unwrap();
    }
    for i in 0..count {
        let path = directory.join(format!("image{i:05}.png"));
        if !path.exists() {
            if i < 2 {
                image::RgbImage::from_fn(1920, 1280, |x, y| {
                    image::Rgb([
                        (x.wrapping_mul(13) ^ y.wrapping_mul(3)) as u8,
                        (y.wrapping_mul(7) ^ x) as u8,
                        (x.wrapping_mul(5) ^ y.wrapping_mul(11)) as u8,
                    ])
                })
                .save(&path)
                .unwrap();
            } else {
                fs::copy(&tiny, &path).unwrap();
            }
        }
    }
    directory
}

fn report(name: &str, mut times: Vec<f64>) {
    times.sort_by(f64::total_cmp);
    let median = times[times.len() / 2];
    let p95 = times[((times.len() as f64 * 0.95).ceil() as usize - 1).min(times.len() - 1)];
    println!(
        "{name},samples={},median_ms={median:.6},p95_ms={p95:.6}",
        times.len()
    );
}

fn main() {
    let root = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("Pass target/perf-data directory"),
    );
    fs::create_dir_all(&root).unwrap();
    println!(
        "metric=qview-core request-to-decoded-result; renderer and GPU upload excluded; release build"
    );
    for count in [24, 10_000] {
        let directory = fixture(&root, count);
        let a = directory.join("image00000.png");
        let b = directory.join("image00001.png");
        let mut scan = vec![];
        for _ in 0..7 {
            let start = Instant::now();
            std::hint::black_box(Album::open(&a).unwrap());
            scan.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        report(&format!("scan_{count}"), scan);
        let (tx, rx) = mpsc::channel();
        let mut loader = Loader::new(move || {
            let _ = tx.send(());
        })
        .unwrap();
        let mut times = vec![];
        for i in 0..42 {
            let start = Instant::now();
            loader.request(if i % 2 == 0 { a.clone() } else { b.clone() }, 16384, false);
            let loaded = loop {
                if let Some(done) = loader.poll() {
                    break done.result.unwrap();
                }
                rx.recv_timeout(Duration::from_secs(30)).unwrap();
            };
            assert_eq!((loaded.image.width, loaded.image.height), (1920, 1280));
            if i >= 2 {
                times.push(start.elapsed().as_secs_f64() * 1000.0);
            }
        }
        report(&format!("warm_navigation_{count}"), times);
    }
    let photo = root.join("photo24mp.jpg");
    if !photo.exists() {
        image::RgbImage::from_fn(6000, 4000, |x, y| {
            image::Rgb([
                (x ^ y) as u8,
                (x.wrapping_mul(7) ^ y.wrapping_mul(3)) as u8,
                (x.wrapping_mul(11) ^ y.wrapping_mul(5)) as u8,
            ])
        })
        .save(&photo)
        .unwrap();
    }
    let mut times = vec![];
    for _ in 0..7 {
        let start = Instant::now();
        std::hint::black_box(decode::decode(&photo, 16384).unwrap());
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    report("decode_jpeg_24mp", times);
}
