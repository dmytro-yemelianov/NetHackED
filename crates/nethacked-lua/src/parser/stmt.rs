//! Statements.

use crate::ast::{Block, Expr, GenFor, NumFor, Stmt};
use crate::error::Error;
use crate::lexer::Tok;
use crate::value::Str;

use super::Parser;

impl Parser<'_> {
    fn block_ends(&self) -> bool {
        matches!(
            self.tok,
            Tok::Eof | Tok::Sym("end" | "else" | "elseif" | "until")
        )
    }

    /// Statements up to the word that closes the block.
    pub(super) fn statements(&mut self) -> Result<Block, Error> {
        let mut block = Vec::new();
        while !self.block_ends() {
            if self.accept(";")? {
                continue;
            }
            let is_return = self.is("return");
            block.push(self.statement()?);
            if is_return {
                self.accept(";")?;
                if !self.block_ends() {
                    return Err(self.near("'<eof>' expected"));
                }
            }
        }
        Ok(block)
    }

    pub(super) fn block(&mut self) -> Result<Block, Error> {
        self.open_scope();
        let block = self.statements();
        self.close_scope();
        block
    }

    fn statement(&mut self) -> Result<Stmt, Error> {
        self.enter()?;
        let stmt = match self.tok {
            Tok::Sym("if") => self.if_stmt(),
            Tok::Sym("while") => self.while_stmt(),
            Tok::Sym("do") => {
                self.advance()?;
                let body = self.block()?;
                self.expect("end")?;
                Ok(Stmt::Do(body))
            }
            Tok::Sym("for") => self.for_stmt(),
            Tok::Sym("repeat") => self.repeat_stmt(),
            Tok::Sym("function") => self.function_stmt(),
            Tok::Sym("local") => self.local_stmt(),
            Tok::Sym("return") => self.return_stmt(),
            Tok::Sym("break") => self.break_stmt(),
            Tok::Sym("goto") => Err(self.error("goto is not supported")),
            Tok::Sym("::") => Err(self.error("labels (goto) are not supported")),
            _ => self.expr_stmt(),
        };
        self.leave();
        stmt
    }

    fn if_stmt(&mut self) -> Result<Stmt, Error> {
        let mut arms = Vec::new();
        loop {
            self.advance()?;
            let cond = self.expr()?;
            self.expect("then")?;
            arms.push((cond, self.block()?));
            if !self.is("elseif") {
                break;
            }
        }
        let other = if self.accept("else")? {
            Some(self.block()?)
        } else {
            None
        };
        self.expect("end")?;
        Ok(Stmt::If(arms, other))
    }

    fn loop_body(&mut self) -> Result<Block, Error> {
        self.funcs.last_mut().expect("in a function").loops += 1;
        // after an error the functions left open stay, and the parse is over
        let body = self.statements()?;
        self.funcs.last_mut().expect("in a function").loops -= 1;
        Ok(body)
    }

    fn do_loop_body(&mut self) -> Result<Block, Error> {
        self.expect("do")?;
        self.open_scope();
        let body = self.loop_body();
        self.close_scope();
        self.expect("end")?;
        body
    }

    fn while_stmt(&mut self) -> Result<Stmt, Error> {
        self.advance()?;
        let cond = self.expr()?;
        Ok(Stmt::While(cond, self.do_loop_body()?))
    }

    /// The condition of `until` sees the locals of the body.
    fn repeat_stmt(&mut self) -> Result<Stmt, Error> {
        self.advance()?;
        self.open_scope();
        let body = self.loop_body()?;
        self.expect("until")?;
        let cond = self.expr()?;
        self.close_scope();
        Ok(Stmt::Repeat(body, cond))
    }

    fn for_stmt(&mut self) -> Result<Stmt, Error> {
        let line = self.line;
        self.advance()?;
        let first = self.name()?;
        if self.accept("=")? {
            return self.num_for(first, line);
        }
        let mut names = vec![first];
        while self.accept(",")? {
            names.push(self.name()?);
        }
        self.expect("in")?;
        let exprs = self.expr_list()?;
        self.open_scope();
        let vars = names.into_iter().map(|n| self.declare(n)).collect();
        let body = self.do_loop_body();
        self.close_scope();
        Ok(Stmt::GenFor(Box::new(GenFor {
            vars,
            exprs,
            body: body?,
            line,
        })))
    }

    fn num_for(&mut self, name: Str, line: u32) -> Result<Stmt, Error> {
        let start = self.expr()?;
        self.expect(",")?;
        let stop = self.expr()?;
        let step = if self.accept(",")? {
            Some(self.expr()?)
        } else {
            None
        };
        self.open_scope();
        let var = self.declare(name);
        let body = self.do_loop_body();
        self.close_scope();
        Ok(Stmt::NumFor(Box::new(NumFor {
            var,
            start,
            stop,
            step,
            body: body?,
            line,
        })))
    }

    pub(super) fn declare(&mut self, name: Str) -> u32 {
        let slot = self.new_slot();
        self.activate(name, slot);
        slot
    }

    /// `function a.b.c:m() ... end`.
    fn function_stmt(&mut self) -> Result<Stmt, Error> {
        let line = self.line;
        self.advance()?;
        let name = self.name()?;
        let mut target = self.resolve(name);
        let mut method = false;
        let mut height = 1;
        while !method && (self.is(".") || self.is(":")) {
            method = self.is(":");
            self.advance()?;
            let key = Expr::Str(self.name()?);
            target = Expr::Index(Box::new(target), Box::new(key), line);
            height += 1;
            self.check_height(self.depth + height)?;
        }
        let body = Expr::Function(self.function_body(method, line)?);
        Ok(Stmt::Assign(vec![target], vec![body], line))
    }

    fn local_stmt(&mut self) -> Result<Stmt, Error> {
        let line = self.line;
        self.advance()?;
        if self.accept("function")? {
            let name = self.name()?;
            let slot = self.declare(name);
            let body = self.function_body(false, line)?;
            return Ok(Stmt::LocalFunction(slot, body));
        }
        let mut names = Vec::new();
        loop {
            names.push(self.name()?);
            if self.is("<") {
                return Err(self.error("attributes <const> and <close> are not supported"));
            }
            if !self.accept(",")? {
                break;
            }
        }
        let exprs = if self.accept("=")? {
            self.expr_list()?
        } else {
            Vec::new()
        };
        // declared after the values: `local x = x` reads the outer x
        let slots = names.into_iter().map(|n| self.declare(n)).collect();
        Ok(Stmt::Local(slots, exprs))
    }

    fn return_stmt(&mut self) -> Result<Stmt, Error> {
        self.advance()?;
        if self.block_ends() || self.is(";") {
            return Ok(Stmt::Return(Vec::new()));
        }
        Ok(Stmt::Return(self.expr_list()?))
    }

    fn break_stmt(&mut self) -> Result<Stmt, Error> {
        if self.funcs.last().map_or(0, |f| f.loops) == 0 {
            return Err(self.near("break outside a loop"));
        }
        self.advance()?;
        Ok(Stmt::Break)
    }

    /// A call or an assignment.
    fn expr_stmt(&mut self) -> Result<Stmt, Error> {
        let line = self.line;
        let first = self.suffixed()?.0;
        if !self.is("=") && !self.is(",") {
            return match first {
                Expr::Call(call) => Ok(Stmt::Call(*call)),
                _ => Err(self.near("syntax error")),
            };
        }
        let mut targets = vec![first];
        while self.accept(",")? {
            targets.push(self.suffixed()?.0);
        }
        let assignable = |e: &Expr| {
            matches!(
                e,
                Expr::Local(..) | Expr::Upvalue(..) | Expr::Global(_) | Expr::Index(..)
            )
        };
        if !targets.iter().all(assignable) {
            return Err(self.near("syntax error"));
        }
        self.expect("=")?;
        Ok(Stmt::Assign(targets, self.expr_list()?, line))
    }
}
