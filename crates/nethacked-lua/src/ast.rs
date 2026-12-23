//! The syntax tree. Names are already resolved to locals, upvalues or
//! globals; a call or an operator keeps its line for error messages.

use std::sync::Arc;

use crate::value::Str;

pub type Block = Vec<Stmt>;

/// Where a closure takes an upvalue from, in the enclosing function.
pub enum UpDesc {
    Local(u32),
    Up(u32),
}

/// A function body.
pub struct Proto {
    pub chunk: Arc<str>,
    pub params: Vec<u32>,
    pub vararg: bool,
    /// Which locals a closure captures; one entry per local of the function.
    pub captured: Vec<bool>,
    pub upvalues: Vec<UpDesc>,
    pub body: Block,
    /// The deepest nesting of the body, charged against the depth limit.
    pub height: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    IDiv,
    Mod,
    Pow,
    Concat,
    BAnd,
    BOr,
    BXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    Len,
    BNot,
}

pub struct Call {
    pub func: Expr,
    /// `obj:name(...)`: `func` is then the object.
    pub method: Option<Str>,
    pub args: Vec<Expr>,
    pub line: u32,
}

pub enum Field {
    Item(Expr),
    Pair(Expr, Expr),
}

pub enum Expr {
    Nil,
    True,
    False,
    Int(i64),
    Float(f64),
    Str(Str),
    Vararg,
    Local(u32, Str),
    Upvalue(u32, Str),
    Global(Str),
    Index(Box<Expr>, Box<Expr>, u32),
    Call(Box<Call>),
    Function(Arc<Proto>),
    Table(Vec<Field>, u32),
    Binary(BinOp, Box<Expr>, Box<Expr>, u32),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Unary(UnOp, Box<Expr>, u32),
    /// Parentheses cut a call or `...` to one value.
    Paren(Box<Expr>),
}

pub struct NumFor {
    pub var: u32,
    pub start: Expr,
    pub stop: Expr,
    pub step: Option<Expr>,
    pub body: Block,
    pub line: u32,
}

pub struct GenFor {
    pub vars: Vec<u32>,
    pub exprs: Vec<Expr>,
    pub body: Block,
    pub line: u32,
}

pub enum Stmt {
    Call(Call),
    Local(Vec<u32>, Vec<Expr>),
    LocalFunction(u32, Arc<Proto>),
    Assign(Vec<Expr>, Vec<Expr>, u32),
    Do(Block),
    While(Expr, Block),
    Repeat(Block, Expr),
    If(Vec<(Expr, Block)>, Option<Block>),
    NumFor(Box<NumFor>),
    GenFor(Box<GenFor>),
    Return(Vec<Expr>),
    Break,
}
