//! `cases <file>`: lines `<language> <ok|no|?> <text with \n>`; prints those where a parser says something else, or where
//! two of them do not agree on the tree. ALL=1 prints every line.
use generator::check::{Check, Lang};
use std::collections::BTreeMap;
fn main() {
    let text = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let all = std::env::var("ALL").is_ok();
    let mut checks: BTreeMap<String, Check> = BTreeMap::new();
    let (mut n, mut bad, mut alone) = (0, 0, 0);
    for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut p = line.splitn(3, ' ');
        let (lang, want, text) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap().replace("\\n", "\n"));
        let c = checks.entry(lang.into()).or_insert_with(|| Check::new(Lang::from(lang).expect("a language")));
        c.limit = 60;
        let found = c.all(text.as_bytes());
        let (rdt, v5, oxc) = c.last;
        let v6 = c.v6(1).is_ok();
        n += 1;
        alone += v6 as usize;
        let ok = match want {
            "ok" => rdt && v5,
            "fb" => rdt,
            "no" => !rdt && !v5 && !v6,
            _ => true,
        };
        if all || !ok || !found.is_empty() {
            bad += (!ok || !found.is_empty()) as usize;
            let say = |x: bool| if x { "yes" } else { "no " };
            println!("{} {line}\n     rdt {} v5 {} v6 {} oxc {}", if ok && found.is_empty() { "  " } else { "!!" }, say(rdt), say(v5), say(v6), say(oxc));
            for f in found {
                println!("     {}: {}", f.key, f.detail.chars().take(160).collect::<String>());
            }
        }
    }
    println!("{n} cases, {bad} not as they should be; v6 alone accepts {alone}");
}
