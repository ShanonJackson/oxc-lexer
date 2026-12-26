//! `stale <languages> <seconds> <seed> [cases]`: what an earlier program left in the output must not matter. Every program is parsed once
//! for each role that there is, with that role in the whole output before; verdict and tree have to stay the same.
//! Programs: those of the file of cases, then random ones from the grammar, whole, damaged and cut off anywhere.
use generator::check::{Check, Lang, watch};
use generator::damage::damage;
use generator::grammar::Gen;
use generator::shrink::render;
use automaton::lean::Nodes;
use automaton::roles::{ATTRS, HAS_LINK, NAMES, WITH, norm};

const PARSERS: usize = 3;
const ROLES: usize = 256;
fn name(_: usize, role: usize) -> &'static str {
    NAMES[role]
}
fn run(c: &mut Check, who: usize, role: u8, way: usize) -> Result<Vec<(u8, u32)>, usize> {
    let n = c.text.n;
    let o = if who == 0 { &mut c.a } else { &mut c.b };
    o.role.clear();
    o.role.resize(n + 64, role);
    links(&mut o.link, n, way);
    c.engine.streams = 1;
    let t = c.text.tape();
    match who {
        0 => automaton::rdt::parse(&t, &mut c.a)?,
        1 => c.engine.parse(&t, &mut c.b).map_err(|s| s.0)?,
        _ => c.engine.fall_back(&t, &mut c.b)?,
    }
    let o = if who == 0 { &c.a } else { &c.b };
    let ast = (who != 0).then(|| c.engine.ast(&t, c.b.role.as_ptr()));
    Ok((0..n)
        .map(|i| {
            let r = norm(o.role[i]);
            let bare = !HAS_LINK[r as usize] || r == WITH && o.role[i + 1] == ATTRS;
            (r, if bare { 0 } else if let Some(a) = &ast { a.full_link(i) as u32 } else { o.link[i] })
        })
        .collect())
}
fn links(o: &mut Vec<u32>, n: usize, way: usize) {
    o.clear();
    o.extend((0..n as u32 + 64).map(|i| match way {
        0 => 0,
        1 => i.min(n as u32),
        2 => (i + 1).min(n as u32),
        3 => n as u32,
        4 => (i + 2).min(n as u32),
        _ => i.saturating_sub(1),
    }));
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let langs: Vec<Lang> = a[1].split(',').map(|s| Lang::from(s).expect("a language")).collect();
    let (seconds, mut seed): (f64, u64) = (a[2].parse().unwrap(), a[3].parse::<u64>().unwrap() << 32);
    watch(20);
    let mut checks: Vec<Check> = langs.iter().map(|&l| Check::new(l)).collect();
    let (mut programs, mut runs, mut wrong, mut places) = (0usize, 0usize, 0usize, 0usize);
    let mut look = |c: &mut Check, text: &str, programs: &mut usize| {
        c.text.lex(text.as_bytes());
        *programs += 1;
        for who in 0..PARSERS {
            let first = run(c, who, 0x77, 0);
            for role in (0..ROLES).filter(|&r| !name(who, r).is_empty()) {
                let next = run(c, who, role as u8, role % 6);
                runs += 1;
                let same = match (&first, &next) {
                    (Ok(x), Ok(y)) => x == y,
                    (Err(x), Err(y)) => {
                        places += (x != y) as usize;
                        true
                    }
                    _ => false,
                };
                if !same {
                    wrong += 1;
                    if wrong <= 40 {
                        let show = |r: &Result<Vec<(u8, u32)>, usize>| match r { Ok(_) => "accepted".to_string(), Err(i) => format!("refused at {i}") };
                        println!("parser {who} {} {text:?}: {} after {}, {} after nothing", c.text.lang.name(), show(&next), name(who, role), show(&first));
                    }
                    break;
                }
            }
        }
    };
    if let Some(path) = a.get(4) {
        for line in std::fs::read_to_string(path).unwrap().lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let mut p = line.splitn(3, ' ');
            let (lang, _, text) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap().replace("\\n", "\n"));
            let Some(lang) = Lang::from(lang) else { continue };
            look(&mut Check::new(lang), &text, &mut programs);
        }
        println!("{programs} cases");
    }
    let start = std::time::Instant::now();
    'all: loop {
        for c in checks.iter_mut() {
            if start.elapsed().as_secs_f64() > seconds {
                break 'all;
            }
            seed += 1;
            let mut g = Gen::new(seed, c.text.lang);
            let size = 1 + g.r.below(24);
            g.program(size as i32);
            let mut p = std::mem::take(&mut g.out);
            match g.r.below(4) {
                0 => p = damage(&p, &mut g.r, c.text.lang.ts),
                1 => {}
                _ => p.truncate(1 + g.r.below(p.len().max(1))),
            }
            look(c, &render(&p), &mut programs);
        }
    }
    println!("{programs} programs, {runs} runs, {wrong} with another verdict or tree, {places} refused at another place");
}
