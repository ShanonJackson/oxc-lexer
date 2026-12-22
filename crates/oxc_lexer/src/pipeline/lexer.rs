use std::mem;

use oxc_simd::{Cpu, DynCpu, cpu_multiversion, cpu_version};
use oxc_span::Span;

use crate::{
    PAD,
    options::LexOptions,
    token::{TokenKind, kind_bytes},
    tokens::Tokens,
};

use crate::pipeline::{
    carve::carve,
    classify::{Planes, classify},
    coalesce::coalesce,
    compress::{Stage, compress, lanes_post},
    lex::{Lex, LexState},
    misc::{misc_post, misc_pre, retain_code_whitespace},
    source::Source,
};

pub struct Lexer {
    /// The memory of the [`Planes`].
    bitmaps: Vec<u64>,
    kinds: Vec<u8>,
    stage: Box<Stage>,
    pub(super) state: LexState,
    cpu: DynCpu,
}

impl Lexer {
    /// Create a new [`Lexer`].
    #[cpu_version(Generic)]
    pub fn new() -> Lexer {
        // Tests and conformance must use `Lexer::new_with_cpu` so that they test both AVX2
        // and generic implementations on x86_64, using the `DynCpu` provided by `#[test_cpus]`
        if cfg!(any(test, feature = "testing")) {
            panic!(
                "Tests must use `Lexer::new_with_cpu` or `testing::lex_with_cpu`, not `Lexer::new`"
            );
        }

        #[expect(clippy::disallowed_methods, reason = "tests call `new_with_cpu` instead")]
        let cpu = DynCpu::detect();
        Self::new_with_cpu(cpu)
    }

    /// Create a new [`Lexer`] with specified CPU feature set.
    ///
    /// Should only be called directly by tests. Use [`new`] for production code.
    ///
    /// [`new`]: Self::new
    #[cpu_version(Generic)]
    #[inline]
    pub(crate) fn new_with_cpu(cpu: DynCpu) -> Lexer {
        Lexer {
            bitmaps: Vec::new(),
            kinds: Vec::new(),
            stage: Box::new(Stage::new()),
            state: LexState::new(cpu),
            cpu,
        }
    }

    /// # Panics
    ///
    /// Panics if `src` does not extend at least [`PAD`] zeroed bytes past `n`.
    #[cpu_version(Generic)]
    pub fn lex(&mut self, src: &[u8], n: usize, options: LexOptions, tokens: &mut Tokens) {
        // `n.saturating_add(PAD)` not `n + PAD` to ensure this assertion catches
        // e.g. `src.len() == 100, n == usize::MAX`, where `n + PAD` would wrap around to `PAD - 1`
        // so `src.len() >= n + PAD` would be true.
        // Slices are at most `isize::MAX` bytes, so cannot be >= a saturated `usize::MAX`.
        assert!(
            src.len() >= n.saturating_add(PAD),
            "lexer: src must have >= {PAD} bytes of padding past len {n}"
        );
        let src = Source::new(src, n);
        // Lend the caller's lane buffers to the stages, so they fill them in place.
        self.state.begin(mem::take(&mut tokens.lanes), src.len(), &options, self.cpu);
        // A script that hides itself from browsers without JavaScript starts with `<!--`.
        self.state.html_comments = src.bytes().trim_ascii_start().starts_with(b"<!--");
        let (kinds, spans) = (&mut tokens.kinds, &mut tokens.spans);
        let count = self.lex_raw(src, kinds, spans, options, self.cpu).unwrap_or_else(|| {
            // Coalesce met an HTML-like comment that carve didn't look for.
            let lanes = mem::take(&mut self.state.lanes);
            self.state.begin(lanes, src.len(), &options, self.cpu);
            self.state.html_comments = true;
            self.lex_raw(src, kinds, spans, options, self.cpu).unwrap()
        });
        tokens.lanes =
            self.state.finish(src.bytes(), &tokens.kinds[..count], &tokens.spans[..count]);
    }

    /// Lex all but what [`LexState::finish`] does, and return the number of tokens, or None if carve
    /// has to look for HTML-like comments, which it didn't.
    #[cpu_multiversion]
    fn lex_raw(
        &mut self,
        src: Source,
        out_kinds: &mut Vec<TokenKind>,
        out_spans: &mut Vec<Span>,
        options: LexOptions,
        cpu: impl Cpu,
    ) -> Option<usize> {
        let mut planes = Planes::new(src.block_count(), &mut self.bitmaps, &mut self.kinds);
        classify(src, &options, &mut planes, cpu);
        let (bitmaps, kinds) = planes.share();
        let lex = Lex { src, bitmaps: &bitmaps, kinds, options: &options };
        if src.len() == 0 {
            return Some(compress(lex, &mut self.stage, out_kinds, out_spans, cpu));
        }
        let escaped_ident_count = misc_pre(lex, &mut self.state, cpu);
        carve(lex, &mut self.state, cpu);
        coalesce(lex, &mut self.state, cpu);
        if self.state.disambiguate.html_comment_met && !self.state.html_comments && !options.jsx {
            return None;
        }
        misc_post(lex, escaped_ident_count, cpu);
        if !self.state.lanes.irregular_whitespaces.is_empty() {
            let spans = &mut self.state.lanes.irregular_whitespaces;
            retain_code_whitespace(bitmaps.token_start, kinds, spans);
        }
        let count = compress(lex, &mut self.stage, out_kinds, out_spans, cpu);
        let (values, spans) = (kind_bytes(&out_kinds[..count]), &out_spans[..count]);
        lanes_post(src.padded(), values, spans, src.len() as u32, &mut self.state.lanes, cpu);
        Some(count)
    }
}

impl Default for Lexer {
    #[cpu_version(Generic)]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use oxc_simd::{DynCpu, test_cpus};

    use crate::{LexOptions, PAD, Tokens};

    use super::Lexer;

    #[test_cpus]
    #[should_panic(expected = "bytes of padding past len")]
    fn lex_panics_if_n_plus_pad_overflows(cpu: DynCpu) {
        let src = [0; PAD];
        let mut tokens = Tokens::new();
        Lexer::new_with_cpu(cpu).lex(&src, usize::MAX, LexOptions::default(), &mut tokens);
    }
}
