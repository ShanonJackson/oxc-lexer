//! Whether the parser's memory lies on huge pages.
use lab::pda::auto::Pda;
fn main() {
    let p = Pda::default();
    std::hint::black_box(&p);
    let text = std::fs::read_to_string("/proc/self/smaps").unwrap();
    let mut head = "";
    let mut rss = 0;
    for line in text.lines() {
        if line.split(' ').next().is_some_and(|w| w.contains('-') && !w.contains(':')) {
            head = line;
        }
        if let Some(x) = line.strip_prefix("Rss:") {
            rss = x.trim().trim_end_matches(" kB").parse::<usize>().unwrap();
        }
        if let Some(x) = line.strip_prefix("AnonHugePages:") {
            if rss > 1000 {
                println!("{:>8} kB resident, {:>10} on huge pages: {}", rss, x.trim(), head);
            }
        }
    }
}
