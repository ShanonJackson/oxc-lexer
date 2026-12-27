//! Runs the parsers over all files and counts what the oracle says.
use ast_common::{Design, Input};
use ast_oracle::{Nodes, differences, oxc};
use oxc_allocator::Allocator;
use oxc_lexer::Tokens;

use crate::input::File;

#[derive(Default)]
pub struct Tally {
    pub same: usize,
    pub different: usize,
    /// Accepts what `oxc_parser` refuses, and the other way round.
    pub laxer: usize,
    pub stricter: usize,
    pub nodes: usize,
    pub shown: usize,
}

/// What came of one program.
#[derive(Debug)]
pub enum Verdict {
    /// The design does not know the language.
    NotAsked,
    Same,
    Different(String),
    BothRefuse,
    /// Accepts what `oxc_parser` refuses, and why that one does.
    Laxer(String),
    /// Refuses what `oxc_parser` accepts, and where.
    Stricter(String),
}

/// One program through all designs.
pub fn verdicts(f: &File, designs: &mut [Box<dyn Design>], arenas: &mut [Allocator; 2]) -> Vec<Verdict> {
    thread_local!(static WORK: std::cell::RefCell<(Tokens, Vec<u8>)> = Default::default());
    let [theirs, ours] = arenas;
    theirs.reset();
    let want = oxc(theirs, f.text(), f.source_type);
    WORK.with_borrow_mut(|(tokens, pad)| {
        f.lex(tokens);
        let one = |d: &mut Box<dyn Design>| {
            if !d.takes(f.source_type) {
                return Verdict::NotAsked;
            }
            ours.reset();
            // SAFETY: the file has zeros at its end, and these are its tokens.
            let input = unsafe { Input::new(f.text(), ours, tokens, f.source_type, pad) };
            // What the lexer refuses never gets to a parser.
            let got = if tokens.diagnostics().is_empty() { d.parse(&input) } else { Err(input.n) };
            match (&got, &want) {
                (Ok(got), Ok(want)) => {
                    let bad = differences(got, want, true);
                    if bad.is_empty() { Verdict::Same } else { Verdict::Different(bad.join("\n    ")) }
                }
                (Err(i), Ok(_)) => {
                    let s = input.spans[(*i).min(input.n)];
                    let line = 1 + f.text()[..s.start as usize].matches('\n').count();
                    Verdict::Stricter(format!("refused at token {i}, line {line}: {:?}", f.text()[s.start as usize..].chars().take(50).collect::<String>()))
                }
                (Ok(_), Err(why)) => Verdict::Laxer(why.clone()),
                (Err(_), Err(_)) => Verdict::BothRefuse,
            }
        };
        designs.iter_mut().map(one).collect()
    })
}

/// All files; `shown` of a tally counts what was worth a line.
pub fn check(files: &[File], designs: &mut [Box<dyn Design>], show: usize) -> Vec<Tally> {
    let mut tallies: Vec<Tally> = designs.iter().map(|_| Tally::default()).collect();
    let mut arenas = Default::default();
    for f in files {
        let nodes = {
            let a = Allocator::default();
            oxc(&a, f.text(), f.source_type).map_or(0, |p| Nodes::of(&p).all.len())
        };
        let all = verdicts(f, designs, &mut arenas);
        for ((d, t), v) in designs.iter().zip(&mut tallies).zip(all) {
            t.nodes += nodes;
            let line = match v {
                Verdict::Same => {
                    t.same += 1;
                    continue;
                }
                Verdict::NotAsked | Verdict::BothRefuse => continue,
                Verdict::Different(what) => {
                    t.different += 1;
                    what
                }
                Verdict::Stricter(what) => {
                    t.stricter += 1;
                    what
                }
                Verdict::Laxer(why) => {
                    t.laxer += 1;
                    if std::env::var_os("LAX").is_none() {
                        continue;
                    }
                    format!("accepted, oxc_parser: {why}")
                }
            };
            t.shown += 1;
            if t.shown <= show {
                println!("  {}: {}\n    {line}", d.name(), f.path);
            }
        }
    }
    tallies
}
