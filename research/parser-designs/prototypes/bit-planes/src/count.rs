//! Event counters for `--features count`; nothing otherwise.
#[cfg(feature = "count")]
pub static COUNTS: std::sync::Mutex<std::collections::BTreeMap<&'static str, u64>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

#[macro_export]
macro_rules! count {
    ($name:expr) => {
        $crate::count!($name, 1)
    };
    ($name:expr, $n:expr) => {
        #[cfg(feature = "count")]
        {
            *$crate::count::COUNTS.lock().unwrap().entry($name).or_default() += $n as u64;
        }
    };
}

/// Names of the results of `skel_tables` that need a look around, from `op::RARE` on.
pub const RARE_NAMES: [&str; 16] =
    ["class", "comma", "nstar", "star", "keyword", "array target", "object target", "for head", "keyword name", "get set", "case", "?", "?", "?", "?", "?"];

pub fn kind_name(k: u8) -> &'static str {
    use crate::kinds as n;
    match k {
        n::KwFunction => "kw function *",
        n::KwDo => "kw do",
        n::KwAsync => "kw async",
        n::KwStatic => "kw static",
        n::KwImport => "kw import",
        n::KwExport => "kw export",
        n::KwDefault => "kw default",
        n::KwAwait => "kw await",
        n::KwYield => "kw yield",
        _ => "kw ?",
    }
}
pub fn mark_name(k: u8) -> &'static str {
    use crate::kinds as n;
    match k {
        n::KwVar | n::KwLet | n::KwConst => "mark var",
        n::KwReturn => "mark return",
        n::KwThrow => "mark throw",
        n::KwNew => "mark new",
        n::KwYield => "mark yield",
        n::Colon => "mark label",
        _ => "mark ?",
    }
}
