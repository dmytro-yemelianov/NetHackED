//! 100,000 mutated and truncated copies of the project's own scripts, from a
//! fixed seed: each parses and runs, or fails with an error. No panic.

use nethacked_lua::{Error, Lua, Value};

const INPUTS: usize = 100_000;

const SCRIPTS: [&str; 8] = [
    include_str!("lua/order.lua"),
    include_str!("lua/numbers.lua"),
    include_str!("lua/closures.lua"),
    include_str!("lua/tables.lua"),
    include_str!("lua/control.lua"),
    include_str!("lua/strings.lua"),
    include_str!("lua/errors.lua"),
    include_str!("lua/meta.lua"),
];

/// Pieces that a mutation puts in: the parts a parser can trip over.
const PIECES: [&str; 40] = [
    "(",
    ")",
    "{",
    "}",
    "[",
    "]",
    "[[",
    "]]",
    "[==[",
    "\"",
    "'",
    "\\",
    "--",
    "--[[",
    "end",
    "function",
    "local",
    "for",
    "in",
    "=",
    "==",
    ",",
    ";",
    ".",
    "..",
    "...",
    ":",
    "#",
    "-",
    "^",
    "%",
    "0x",
    "1e",
    "9223372036854775807",
    "nil",
    "repeat",
    "until",
    "%b",
    "\\u{",
    "\0",
];

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// A slice of a script (a short one, so the run stays under a minute), then a
/// few edits or a truncation.
fn mutant(rng: &mut Rng) -> Vec<u8> {
    let script = SCRIPTS[rng.below(SCRIPTS.len())].as_bytes();
    let lines: Vec<&[u8]> = script.split_inclusive(|&c| c == b'\n').collect();
    let from = rng.below(lines.len());
    let count = 1 + rng.below(30);
    let mut s: Vec<u8> = lines
        .iter()
        .skip(from)
        .take(count)
        .copied()
        .collect::<Vec<_>>()
        .concat();
    // some keep the head of the script, where its functions are defined
    if rng.below(3) == 0 {
        s = [&script[..script.len() / 4], &s].concat();
    }
    for _ in 0..rng.below(5) {
        let at = rng.below(s.len() + 1);
        let len = (1 + rng.below(20)).min(s.len() - at);
        match rng.below(5) {
            0 => drop(s.drain(at..at + len)),
            1 => drop(s.splice(at..at, PIECES[rng.below(PIECES.len())].bytes())),
            2 => {
                let part = s[at..at + len].to_vec();
                let to = rng.below(s.len() + 1);
                drop(s.splice(to..to, part));
            }
            3 if at < s.len() => s[at] = rng.below(256) as u8,
            _ => s.truncate(at),
        }
    }
    s
}

fn print(_: &mut Lua<()>, _: &mut (), _: Vec<Value>) -> Result<Vec<Value>, Error> {
    Ok(Vec::new())
}

#[test]
fn mutated_inputs_do_not_panic() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut parsed, mut ran) = (0, 0);
    let mut lua = Lua::<()>::new();
    for i in 0..INPUTS {
        // a fresh state now and then, as mutants overwrite globals
        if i % 100 == 0 {
            lua = Lua::new();
            lua.set_step_limit(2000);
            let f = lua.function(print);
            lua.set_global("print", f);
        }
        let source = mutant(&mut rng);
        let Ok(f) = lua.load("m.lua", &source) else {
            continue;
        };
        parsed += 1;
        ran += usize::from(lua.call(&mut (), &f, Vec::new()).is_ok());
        lua.collect();
    }
    println!("{INPUTS} inputs, {parsed} parsed, {ran} ran to their end");
    assert!(parsed > INPUTS / 10 && ran > INPUTS / 50);
}
