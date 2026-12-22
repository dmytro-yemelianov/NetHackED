//! Tokens with their lines.

use crate::error::Error;
use crate::value::{Str, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Name(Str),
    Int(i64),
    Float(f64),
    Str(Str),
    /// A reserved word or a punctuation mark.
    Sym(&'static str),
    Eof,
}

const WORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

/// Longest first, so that a prefix does not win.
const PUNCT: [&str; 34] = [
    "...", "..", "==", "~=", "<=", ">=", "<<", ">>", "//", "::", "+", "-", "*", "/", "%", "^", "#",
    "&", "~", "|", "<", ">", "=", "(", ")", "{", "}", "[", "]", ";", ":", ",", ".", "?",
];

pub struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    pub line: u32,
    chunk: &'a str,
}

impl<'a> Lexer<'a> {
    pub fn new(chunk: &'a str, src: &'a [u8]) -> Self {
        let mut pos = 0;
        if src.first() == Some(&b'#') {
            while pos < src.len() && src[pos] != b'\n' {
                pos += 1;
            }
        }
        Lexer {
            src,
            pos,
            line: 1,
            chunk,
        }
    }

    pub fn error(&self, msg: &str) -> Error {
        Error::msg(format!("{}:{}: {msg}", self.chunk, self.line))
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.src.get(self.pos + ahead).copied().unwrap_or(0)
    }

    /// Skips a newline of any of the four forms.
    fn newline(&mut self) {
        let c = self.peek(0);
        self.pos += 1;
        let d = self.peek(0);
        if (d == b'\n' || d == b'\r') && d != c {
            self.pos += 1;
        }
        self.line += 1;
    }

    /// The level of a long bracket opening here (`[==[` is 2).
    fn long_level(&self) -> Option<usize> {
        if self.peek(0) != b'[' {
            return None;
        }
        let mut n = 1;
        while self.peek(n) == b'=' {
            n += 1;
        }
        (self.peek(n) == b'[').then_some(n - 1)
    }

    fn long_bracket(&mut self, level: usize) -> Result<Vec<u8>, Error> {
        self.pos += level + 2;
        if matches!(self.peek(0), b'\n' | b'\r') {
            self.newline();
        }
        let mut out = Vec::new();
        while self.pos < self.src.len() {
            let c = self.peek(0);
            if c == b']' {
                let eq = (1..=level).all(|i| self.peek(i) == b'=');
                if eq && self.peek(level + 1) == b']' {
                    self.pos += level + 2;
                    return Ok(out);
                }
            }
            if c == b'\n' || c == b'\r' {
                self.newline();
                out.push(b'\n');
            } else {
                out.push(c);
                self.pos += 1;
            }
        }
        Err(self.error("unfinished long string or comment near <eof>"))
    }

    fn skip_space(&mut self) -> Result<(), Error> {
        loop {
            match self.peek(0) {
                b'\n' | b'\r' => self.newline(),
                b' ' | 9 | 11 | 12 => self.pos += 1,
                b'-' if self.peek(1) == b'-' => {
                    self.pos += 2;
                    if let Some(level) = self.long_level() {
                        self.long_bracket(level)?;
                    } else {
                        while self.pos < self.src.len() && !matches!(self.peek(0), b'\n' | b'\r') {
                            self.pos += 1;
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    pub fn next_token(&mut self) -> Result<(Tok, u32), Error> {
        self.skip_space()?;
        let line = self.line;
        if self.pos >= self.src.len() {
            return Ok((Tok::Eof, line));
        }
        let c = self.peek(0);
        let tok = if c.is_ascii_alphabetic() || c == b'_' {
            self.name()
        } else if c.is_ascii_digit() || (c == b'.' && self.peek(1).is_ascii_digit()) {
            self.number()?
        } else if c == b'"' || c == b'\'' {
            Tok::Str(self.quoted(c)?.into())
        } else if let Some(level) = self.long_level() {
            Tok::Str(self.long_bracket(level)?.into())
        } else {
            self.punct()?
        };
        Ok((tok, line))
    }

    fn name(&mut self) -> Tok {
        let start = self.pos;
        while self.peek(0).is_ascii_alphanumeric() || self.peek(0) == b'_' {
            self.pos += 1;
        }
        let word = &self.src[start..self.pos];
        match WORDS.iter().find(|w| w.as_bytes() == word) {
            Some(w) => Tok::Sym(w),
            None => Tok::Name(word.into()),
        }
    }

    fn number(&mut self) -> Result<Tok, Error> {
        let start = self.pos;
        let hex = self.peek(0) == b'0' && matches!(self.peek(1), b'x' | b'X');
        let exp: &[u8] = if hex { b"pP" } else { b"eE" };
        loop {
            let c = self.peek(0);
            if exp.contains(&c) && matches!(self.peek(1), b'+' | b'-') {
                self.pos += 2;
            } else if c.is_ascii_alphanumeric() || c == b'.' || c == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = std::str::from_utf8(&self.src[start..self.pos]).unwrap_or("?");
        match crate::numfmt::parse_unsigned(text) {
            Some(Value::Int(i)) => Ok(Tok::Int(i)),
            Some(Value::Float(f)) => Ok(Tok::Float(f)),
            _ => Err(self.error(&format!("malformed number near '{text}'"))),
        }
    }

    fn quoted(&mut self, quote: u8) -> Result<Vec<u8>, Error> {
        self.pos += 1;
        let mut out = Vec::new();
        loop {
            if self.pos >= self.src.len() || matches!(self.peek(0), b'\n' | b'\r') {
                return Err(self.error("unfinished string"));
            }
            let c = self.peek(0);
            self.pos += 1;
            if c == quote {
                return Ok(out);
            }
            if c == b'\\' {
                self.escape(&mut out)?;
            } else {
                out.push(c);
            }
        }
    }

    fn escape(&mut self, out: &mut Vec<u8>) -> Result<(), Error> {
        let c = self.peek(0);
        let simple = match c {
            b'a' => Some(7),
            b'b' => Some(8),
            b'f' => Some(12),
            b'n' => Some(10),
            b'r' => Some(13),
            b't' => Some(9),
            b'v' => Some(11),
            b'\\' | b'"' | b'\'' => Some(c),
            _ => None,
        };
        if let Some(b) = simple {
            out.push(b);
            self.pos += 1;
            return Ok(());
        }
        match c {
            b'\n' | b'\r' => {
                self.newline();
                out.push(b'\n');
            }
            b'z' => {
                self.pos += 1;
                while matches!(self.peek(0), b' ' | 9..=13) {
                    if matches!(self.peek(0), b'\n' | b'\r') {
                        self.newline();
                    } else {
                        self.pos += 1;
                    }
                }
            }
            b'x' => {
                self.pos += 1;
                let h = self.digit(16)?;
                let l = self.digit(16)?;
                out.push((h * 16 + l) as u8);
            }
            b'u' => self.unicode(out)?,
            b'0'..=b'9' => {
                let mut v = 0;
                for _ in 0..3 {
                    if !self.peek(0).is_ascii_digit() {
                        break;
                    }
                    v = v * 10 + self.digit(10)?;
                }
                let b = u8::try_from(v).map_err(|_| self.error("decimal escape too large"))?;
                out.push(b);
            }
            _ => return Err(self.error("invalid escape sequence")),
        }
        Ok(())
    }

    fn digit(&mut self, radix: u32) -> Result<u32, Error> {
        let d = (self.peek(0) as char)
            .to_digit(radix)
            .ok_or_else(|| self.error("hexadecimal digit expected"))?;
        self.pos += 1;
        Ok(d)
    }

    /// `\u{XXX}` as UTF-8 (only code points that are characters).
    fn unicode(&mut self, out: &mut Vec<u8>) -> Result<(), Error> {
        self.pos += 1;
        if self.peek(0) != b'{' {
            return Err(self.error("missing '{'"));
        }
        self.pos += 1;
        let mut v: u32 = self.digit(16)?;
        while self.peek(0) != b'}' {
            v = v
                .checked_mul(16)
                .and_then(|v| Some(v + self.digit(16).ok()?))
                .ok_or_else(|| self.error("UTF-8 value too large"))?;
        }
        self.pos += 1;
        let ch = char::from_u32(v).ok_or_else(|| self.error("UTF-8 value too large"))?;
        out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
        Ok(())
    }

    fn punct(&mut self) -> Result<Tok, Error> {
        let rest = &self.src[self.pos..];
        match PUNCT.iter().find(|p| rest.starts_with(p.as_bytes())) {
            Some(p) => {
                self.pos += p.len();
                Ok(Tok::Sym(p))
            }
            None => Err(self.error("unexpected symbol")),
        }
    }
}
