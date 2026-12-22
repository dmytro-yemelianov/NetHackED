//! The parser: recursive descent to the syntax tree, resolving names as it
//! goes. Nesting and tree height are limited, so no source overflows a stack.

mod expr;
mod scope;
mod stmt;

use std::sync::Arc;

use crate::ast::Proto;
use crate::error::Error;
use crate::lexer::{Lexer, Tok};
use crate::value::Str;

use scope::FuncState;

/// The deepest syntax nesting (C Lua's `LUAI_MAXCCALLS` is 200).
const MAX_DEPTH: usize = 200;

pub struct Parser<'a> {
    lex: Lexer<'a>,
    tok: Tok,
    line: u32,
    peeked: Option<(Tok, u32)>,
    chunk: Arc<str>,
    funcs: Vec<FuncState>,
    depth: usize,
}

/// Parses a chunk: the body of a vararg function.
pub fn parse(chunkname: &str, source: &[u8]) -> Result<Arc<Proto>, Error> {
    let mut p = Parser {
        lex: Lexer::new(chunkname, source),
        tok: Tok::Eof,
        line: 1,
        peeked: None,
        chunk: Arc::from(chunkname),
        funcs: vec![FuncState::new(true, 0)],
        depth: 0,
    };
    p.advance()?;
    let body = p.block()?;
    if p.tok != Tok::Eof {
        return Err(p.near("'<eof>' expected"));
    }
    let fs = p.funcs.pop().expect("the chunk's function");
    Ok(Arc::new(fs.finish(p.chunk.clone(), Vec::new(), body)))
}

impl Parser<'_> {
    fn advance(&mut self) -> Result<(), Error> {
        let (tok, line) = match self.peeked.take() {
            Some(t) => t,
            None => self.lex.next_token()?,
        };
        self.tok = tok;
        self.line = line;
        Ok(())
    }

    /// The token after the current one.
    fn peek(&mut self) -> Result<&Tok, Error> {
        if self.peeked.is_none() {
            self.peeked = Some(self.lex.next_token()?);
        }
        Ok(&self.peeked.as_ref().expect("just filled").0)
    }

    fn error(&self, msg: &str) -> Error {
        Error::msg(format!("{}:{}: {msg}", self.chunk, self.line))
    }

    fn near(&self, msg: &str) -> Error {
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let near = match &self.tok {
            Tok::Name(n) | Tok::Str(n) => format!("'{}'", text(n)),
            Tok::Int(i) => format!("'{i}'"),
            Tok::Float(f) => format!("'{}'", crate::numfmt::float_to_string(*f)),
            Tok::Sym(s) => format!("'{s}'"),
            Tok::Eof => "<eof>".to_string(),
        };
        self.error(&format!("{msg} near {near}"))
    }

    fn is(&self, sym: &str) -> bool {
        matches!(self.tok, Tok::Sym(s) if s == sym)
    }

    fn accept(&mut self, sym: &str) -> Result<bool, Error> {
        let found = self.is(sym);
        if found {
            self.advance()?;
        }
        Ok(found)
    }

    fn expect(&mut self, sym: &str) -> Result<(), Error> {
        if self.accept(sym)? {
            Ok(())
        } else {
            Err(self.near(&format!("'{sym}' expected")))
        }
    }

    fn name(&mut self) -> Result<Str, Error> {
        match &self.tok {
            Tok::Name(n) => {
                let n = n.clone();
                if &*n == b"coroutine" {
                    return Err(self.error("coroutines are not supported (coroutine)"));
                }
                self.advance()?;
                Ok(n)
            }
            _ => Err(self.near("<name> expected")),
        }
    }

    fn enter(&mut self) -> Result<(), Error> {
        self.depth += 1;
        self.check_height(self.depth)
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn check_height(&mut self, height: usize) -> Result<(), Error> {
        if height > MAX_DEPTH {
            return Err(self.error("chunk has too many syntax levels"));
        }
        let fs = self.funcs.last_mut().expect("inside a function");
        fs.height = fs.height.max(height.saturating_sub(fs.base));
        Ok(())
    }
}
