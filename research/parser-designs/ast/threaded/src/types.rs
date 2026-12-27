//! Types, and everything else that only TypeScript has, as functions like those in rare.rs.
use crate::engine::*;
use crate::rare::{Listed, Modifiers};

impl Core {
    pub(crate) unsafe fn annotation(&mut self, p: usize, _ctx: u32) -> (usize, u64) {
        self.nothing(p)
    }
    pub(crate) unsafe fn returned(&mut self, p: usize, _ctx: u32) -> (usize, u64) {
        self.nothing(p)
    }
    pub(crate) unsafe fn return_type(&mut self, _to: *mut u8, p: usize, _ctx: u32) -> usize {
        self.fail(p)
    }
    pub(crate) unsafe fn returns_ahead(&mut self, _open: usize, _e: usize, _ctx: u32) -> bool {
        false
    }
    pub(crate) unsafe fn arrow_with_type(&mut self, _p: usize, _ctx: u32) -> usize {
        0
    }
    pub(crate) unsafe fn type_parameters(&mut self, _to: *mut u8, p: usize, _ctx: u32) -> usize {
        self.fail(p)
    }
    pub(crate) unsafe fn this_parameter(&mut self, p: usize, _ctx: u32) -> usize {
        self.fail(p)
    }
    pub(crate) unsafe fn parameter_modifiers(&mut self, p: usize, _ctx: u32) -> (usize, Listed, u64) {
        (self.fail(p), Listed::default(), NO_ACCESS << 8)
    }
    pub(crate) unsafe fn implements_ahead(&mut self, _p: usize) -> bool {
        false
    }
    pub(crate) unsafe fn implements(&mut self, _x: *mut u8, p: usize, _ctx: u32) -> usize {
        self.fail(p)
    }
    pub(crate) unsafe fn class_index(&mut self, p: usize, _start: u32, _m: &Modifiers, _ctx: u32) -> usize {
        self.fail(p)
    }
    pub(crate) unsafe fn ts_statement(&mut self, p: usize, _ctx: u32) -> usize {
        self.fail(p)
    }
    pub(crate) unsafe fn ts_export(&mut self, p: usize, _q: usize, _ctx: u32) -> usize {
        self.fail(p)
    }
    pub(crate) unsafe fn ts_export_default(&mut self, p: usize, _ctx: u32) -> usize {
        self.fail(p)
    }
    pub(crate) unsafe fn import_equals(&mut self, _p: usize, q: usize) -> usize {
        self.fail(q)
    }
}
