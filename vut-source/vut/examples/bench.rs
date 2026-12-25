//! Đo chỉ mục file, tìm kiếm và phân tích ngày giờ. Chạy: cargo run --release --example bench
use std::alloc::{GlobalAlloc, Layout, System};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Count;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let n = LIVE.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(n, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Count = Count;

fn mb(b: usize) -> f64 { b as f64 / 1048576.0 }

fn main() {
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
    let args: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let roots: Vec<PathBuf> = if args.is_empty() { ["Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music"].iter().map(|d| home.join(d)).collect() } else { args };
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    let t = Instant::now();
    let mut v = vut_core::files::scan(&roots, &vut_core::files::DEFAULT);
    let scan_ms = t.elapsed().as_secs_f64() * 1e3;
    let recent: Vec<PathBuf> = v.iter().step_by(97).take(150).map(|e| e.path().to_path_buf()).collect();
    let t = Instant::now();
    vut_core::files::mark_recent(&mut v, &recent);
    let recent_ms = t.elapsed().as_secs_f64() * 1e3;
    let held = LIVE.load(Relaxed) - base;
    println!("index: {} entries, scan {scan_ms:.0} ms, mark_recent {recent_ms:.1} ms", v.len());
    println!("index memory: {:.2} MB held ({:.0} B/entry), peak during build {:.2} MB", mb(held), held as f64 / v.len().max(1) as f64, mb(PEAK.load(Relaxed) - base));

    let qs = ["rep", "report", "doanh thu", "img 2026", "zzqq", "a", "pdf", "cv", "hoa don thang"];
    let t = Instant::now();
    let mut hits = 0;
    for _ in 0..20 { for q in qs { hits += vut_core::files::search(&v, &vut_core::search::fold(q), 80, 1_798_000_000).len(); } }
    println!("search: {:.3} ms/query ({hits} hits)", t.elapsed().as_secs_f64() * 1e3 / (20 * qs.len()) as f64);
    let t = Instant::now();
    for _ in 0..20 { let _ = vut_core::files::latest(&v, 60); }
    println!("latest: {:.3} ms", t.elapsed().as_secs_f64() * 1e3 / 20.0);

    let now = vut_core::dates::Now { unix: 1_798_000_000, off_min: 420, cal: vut_core::lunar::Cal::Vn };
    let dq = ["h", "ho", "hom nay", "tết", "rằm tháng 7", "thứ 6 tuần sau", "1990 tuổi gì", "giờ tokyo", "100 usd to vnd", "(120+80)*3", "còn bao nhiêu ngày đến tết", "notepad", "chrome", "từ 1/1/2026 đến 30/4/2026"];
    let t = Instant::now();
    for _ in 0..200 { for q in dq { let _ = vut_core::dates::eval(q, &now); } }
    println!("dates::eval: {:.1} µs/query", t.elapsed().as_secs_f64() * 1e6 / (200 * dq.len()) as f64);
    let t = Instant::now();
    for _ in 0..200 { for q in ["c", "cu", "cuoi", "tim", "mui ten"] { let _ = vut_core::emoji::search(q, 40); } }
    println!("emoji::search: {:.1} µs/query", t.elapsed().as_secs_f64() * 1e6 / 1000.0);
}
