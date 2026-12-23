//! Expressions. Each function returns the node and its height.

use std::sync::Arc;

use crate::ast::{BinOp, Call, Expr, Field, Proto, UnOp};
use crate::error::Error;
use crate::lexer::Tok;

use super::scope::FuncState;
use super::Parser;

type Node = Result<(Expr, usize), Error>;

/// The binding powers of a binary operator, left and right.
fn binary(tok: &Tok) -> Option<(&'static str, u8, u8)> {
    let Tok::Sym(s) = tok else { return None };
    let (l, r) = match *s {
        "or" => (1, 1),
        "and" => (2, 2),
        "<" | ">" | "<=" | ">=" | "~=" | "==" => (3, 3),
        "|" => (4, 4),
        "~" => (5, 5),
        "&" => (6, 6),
        "<<" | ">>" => (7, 7),
        ".." => (9, 8),
        "+" | "-" => (10, 10),
        "*" | "/" | "//" | "%" => (11, 11),
        "^" => (14, 13),
        _ => return None,
    };
    Some((s, l, r))
}

const UNARY_POWER: u8 = 12;

fn combine(op: &str, a: Expr, b: Expr, line: u32) -> Expr {
    let (a, b) = (Box::new(a), Box::new(b));
    let op = match op {
        "and" => return Expr::And(a, b),
        "or" => return Expr::Or(a, b),
        "+" => BinOp::Add,
        "-" => BinOp::Sub,
        "*" => BinOp::Mul,
        "/" => BinOp::Div,
        "//" => BinOp::IDiv,
        "%" => BinOp::Mod,
        "^" => BinOp::Pow,
        ".." => BinOp::Concat,
        "&" => BinOp::BAnd,
        "|" => BinOp::BOr,
        "~" => BinOp::BXor,
        "<<" => BinOp::Shl,
        ">>" => BinOp::Shr,
        "==" => BinOp::Eq,
        "~=" => BinOp::Ne,
        "<" => BinOp::Lt,
        "<=" => BinOp::Le,
        ">" => BinOp::Gt,
        _ => BinOp::Ge,
    };
    Expr::Binary(op, a, b, line)
}

impl Parser<'_> {
    pub(super) fn expr(&mut self) -> Result<Expr, Error> {
        Ok(self.sub_expr(0)?.0)
    }

    pub(super) fn expr_list(&mut self) -> Result<Vec<Expr>, Error> {
        let mut list = vec![self.expr()?];
        while self.accept(",")? {
            list.push(self.expr()?);
        }
        Ok(list)
    }

    /// Operators that bind tighter than `limit`.
    fn sub_expr(&mut self, limit: u8) -> Node {
        self.enter()?;
        let node = self.sub_expr_in(limit);
        self.leave();
        node
    }

    fn sub_expr_in(&mut self, limit: u8) -> Node {
        let unary = match self.tok {
            Tok::Sym("not") => Some(UnOp::Not),
            Tok::Sym("-") => Some(UnOp::Neg),
            Tok::Sym("#") => Some(UnOp::Len),
            Tok::Sym("~") => Some(UnOp::BNot),
            _ => None,
        };
        let (mut e, mut height) = match unary {
            Some(op) => {
                let line = self.line;
                self.advance()?;
                let (e, h) = self.sub_expr(UNARY_POWER)?;
                (Expr::Unary(op, Box::new(e), line), h + 1)
            }
            None => self.simple()?,
        };
        while let Some((op, left, right)) = binary(&self.tok) {
            if left <= limit {
                break;
            }
            let line = self.line;
            self.advance()?;
            let (b, h) = self.sub_expr(right)?;
            height = height.max(h) + 1;
            self.check_height(self.depth + height)?;
            e = combine(op, e, b, line);
        }
        Ok((e, height))
    }

    fn simple(&mut self) -> Node {
        let e = match &self.tok {
            Tok::Int(i) => Expr::Int(*i),
            Tok::Float(f) => Expr::Float(*f),
            Tok::Str(s) => Expr::Str(s.clone()),
            Tok::Sym("nil") => Expr::Nil,
            Tok::Sym("true") => Expr::True,
            Tok::Sym("false") => Expr::False,
            Tok::Sym("...") => {
                if !self.funcs.last().is_some_and(|f| f.vararg) {
                    return Err(self.near("cannot use '...' outside a vararg function"));
                }
                Expr::Vararg
            }
            Tok::Sym("{") => return self.constructor(),
            Tok::Sym("function") => {
                let line = self.line;
                self.advance()?;
                let body = self.function_body(false, line)?;
                return Ok((Expr::Function(body), 1));
            }
            _ => return self.suffixed(),
        };
        self.advance()?;
        Ok((e, 1))
    }

    fn primary(&mut self) -> Node {
        if self.accept("(")? {
            let (e, h) = self.sub_expr(0)?;
            self.expect(")")?;
            return Ok((Expr::Paren(Box::new(e)), h + 1));
        }
        if !matches!(self.tok, Tok::Name(_)) {
            return Err(self.near("unexpected symbol"));
        }
        let name = self.name()?;
        Ok((self.resolve(name), 1))
    }

    /// A name or parenthesis with its `.x`, `[x]`, `:m()` and calls.
    pub(super) fn suffixed(&mut self) -> Node {
        let (mut e, mut height) = self.primary()?;
        loop {
            let line = self.line;
            match self.tok {
                Tok::Sym(".") => {
                    self.advance()?;
                    let key = Expr::Str(self.name()?);
                    e = Expr::Index(Box::new(e), Box::new(key), line);
                    height += 1;
                }
                Tok::Sym("[") => {
                    self.advance()?;
                    let (key, h) = self.sub_expr(0)?;
                    self.expect("]")?;
                    e = Expr::Index(Box::new(e), Box::new(key), line);
                    height = height.max(h) + 1;
                }
                Tok::Sym(":") => {
                    self.advance()?;
                    let method = Some(self.name()?);
                    let (args, h) = self.args()?;
                    e = Expr::Call(Box::new(Call {
                        func: e,
                        method,
                        args,
                        line,
                    }));
                    height = height.max(h) + 1;
                }
                Tok::Sym("(" | "{") | Tok::Str(_) => {
                    let (args, h) = self.args()?;
                    e = Expr::Call(Box::new(Call {
                        func: e,
                        method: None,
                        args,
                        line,
                    }));
                    height = height.max(h) + 1;
                }
                _ => return Ok((e, height)),
            }
            self.check_height(self.depth + height)?;
        }
    }

    fn args(&mut self) -> Result<(Vec<Expr>, usize), Error> {
        match &self.tok {
            Tok::Str(s) => {
                let s = s.clone();
                self.advance()?;
                Ok((vec![Expr::Str(s)], 1))
            }
            Tok::Sym("{") => {
                let (t, h) = self.constructor()?;
                Ok((vec![t], h))
            }
            Tok::Sym("(") => {
                self.advance()?;
                let mut args = Vec::new();
                let mut height = 1;
                while !self.is(")") {
                    let (e, h) = self.sub_expr(0)?;
                    args.push(e);
                    height = height.max(h);
                    if !self.accept(",")? {
                        break;
                    }
                    if self.is(")") {
                        return Err(self.near("unexpected symbol"));
                    }
                }
                self.expect(")")?;
                Ok((args, height))
            }
            _ => Err(self.near("function arguments expected")),
        }
    }

    fn constructor(&mut self) -> Node {
        let line = self.line;
        self.expect("{")?;
        let mut fields = Vec::new();
        let mut height = 1;
        while !self.is("}") {
            let (field, h) = self.field()?;
            fields.push(field);
            height = height.max(h + 1);
            if !self.accept(",")? && !self.accept(";")? {
                break;
            }
        }
        self.expect("}")?;
        Ok((Expr::Table(fields, line), height))
    }

    fn field(&mut self) -> Result<(Field, usize), Error> {
        if self.accept("[")? {
            let (k, h1) = self.sub_expr(0)?;
            self.expect("]")?;
            self.expect("=")?;
            let (v, h2) = self.sub_expr(0)?;
            return Ok((Field::Pair(k, v), h1.max(h2)));
        }
        if matches!(self.tok, Tok::Name(_)) && *self.peek()? == Tok::Sym("=") {
            let k = Expr::Str(self.name()?);
            self.advance()?;
            let (v, h) = self.sub_expr(0)?;
            return Ok((Field::Pair(k, v), h));
        }
        let (e, h) = self.sub_expr(0)?;
        Ok((Field::Item(e), h))
    }

    /// Parameters and body, after `function`.
    pub(super) fn function_body(&mut self, method: bool, line: u32) -> Result<Arc<Proto>, Error> {
        self.enter()?;
        self.funcs.push(FuncState::new(false, self.depth));
        let mut params = Vec::new();
        if method {
            params.push(self.declare(b"self"[..].into()));
        }
        self.expect("(")?;
        while !self.is(")") {
            if self.accept("...")? {
                self.funcs.last_mut().expect("just pushed").vararg = true;
                break;
            }
            let name = self.name()?;
            params.push(self.declare(name));
            if !self.accept(",")? {
                break;
            }
        }
        self.expect(")")?;
        let body = self.statements()?;
        if !self.accept("end")? {
            return Err(self.near(&format!(
                "'end' expected (to close function at line {line})"
            )));
        }
        let fs = self.funcs.pop().expect("this function");
        self.leave();
        Ok(Arc::new(fs.finish(self.chunk.clone(), params, body)))
    }
}
