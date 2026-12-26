//! The real 0.8.1 beside the version under review.
mod small;
mod wide;
use std::path::PathBuf;

pub struct Folder(pub PathBuf);
impl Folder {
    pub fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!("review-lab-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    pub fn file(&self) -> PathBuf { self.0.join("wishtory.db") }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("wide") => wide::run(args.get(1).map_or(1, |n| n.parse().unwrap()), args.get(2).map_or(500, |n| n.parse().unwrap())),
        Some("restore_loop") => small::restore_loop(&args[1]),
        Some(name) => small::run(name),
        None => small::run(""),
    }
}
