//! The locals and upvalues of the functions being parsed.

use std::sync::Arc;

use crate::ast::{Block, Expr, Proto, UpDesc};
use crate::value::Str;

use super::Parser;

pub struct FuncState {
    /// The names visible, innermost last, with their slots.
    active: Vec<(Str, u32)>,
    /// The length of `active` at the start of each block.
    marks: Vec<usize>,
    captured: Vec<bool>,
    upnames: Vec<Str>,
    upvalues: Vec<UpDesc>,
    pub vararg: bool,
    /// Loops around the statement being parsed, for `break`.
    pub loops: u32,
    pub height: usize,
    /// The syntax depth where the function starts.
    pub base: usize,
}

impl FuncState {
    pub fn new(vararg: bool, base: usize) -> Self {
        FuncState {
            active: Vec::new(),
            marks: Vec::new(),
            captured: Vec::new(),
            upnames: Vec::new(),
            upvalues: Vec::new(),
            vararg,
            loops: 0,
            height: 1,
            base,
        }
    }

    pub fn finish(self, chunk: Arc<str>, params: Vec<u32>, body: Block) -> Proto {
        Proto {
            chunk,
            params,
            vararg: self.vararg,
            captured: self.captured,
            upvalues: self.upvalues,
            body,
            height: self.height,
        }
    }

    fn find(&self, name: &[u8]) -> Option<u32> {
        let found = self.active.iter().rev().find(|(n, _)| &**n == name);
        found.map(|&(_, slot)| slot)
    }
}

impl Parser<'_> {
    fn fs(&mut self) -> &mut FuncState {
        self.funcs.last_mut().expect("inside a function")
    }

    pub(super) fn open_scope(&mut self) {
        let fs = self.fs();
        fs.marks.push(fs.active.len());
    }

    pub(super) fn close_scope(&mut self) {
        let fs = self.fs();
        let mark = fs.marks.pop().unwrap_or(0);
        fs.active.truncate(mark);
    }

    /// A new slot that no name sees yet.
    pub(super) fn new_slot(&mut self) -> u32 {
        let fs = self.fs();
        fs.captured.push(false);
        (fs.captured.len() - 1) as u32
    }

    pub(super) fn activate(&mut self, name: Str, slot: u32) {
        self.fs().active.push((name, slot));
    }

    /// The expression a name stands for.
    pub(super) fn resolve(&mut self, name: Str) -> Expr {
        if let Some(slot) = self.fs().find(&name) {
            return Expr::Local(slot, name);
        }
        match self.upvalue(self.funcs.len() - 1, &name) {
            Some(up) => Expr::Upvalue(up, name),
            None => Expr::Global(name),
        }
    }

    /// The index of `name` among the upvalues of function `level`.
    fn upvalue(&mut self, level: usize, name: &Str) -> Option<u32> {
        if level == 0 {
            return None;
        }
        if let Some(i) = self.funcs[level].upnames.iter().position(|n| n == name) {
            return Some(i as u32);
        }
        let desc = match self.funcs[level - 1].find(name) {
            Some(slot) => {
                self.funcs[level - 1].captured[slot as usize] = true;
                UpDesc::Local(slot)
            }
            None => UpDesc::Up(self.upvalue(level - 1, name)?),
        };
        let fs = &mut self.funcs[level];
        fs.upnames.push(name.clone());
        fs.upvalues.push(desc);
        Some((fs.upvalues.len() - 1) as u32)
    }
}
