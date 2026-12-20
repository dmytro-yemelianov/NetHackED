//! Every fn of the given Rust files: its path, name, owner type, line span and the
//! calls in its body, from syn's parse. One JSON object per line on stdout:
//!
//! {"file":"…","name":"savelife","owner":"Sim","start":40,"sig":42,"end":90,
//!  "test":false,"calls":["expels","unstuck",…]}
//!
//! `start` is the first line of the item with its attributes (doc comments are
//! attributes), `sig` the `fn` line. Calls are the last path segment of a call
//! (`a::b::expels(..)` -> `expels`), a method name (`self.expels(..)` ->
//! `expels`), and the same inside macro arguments that parse as expressions
//! (`assert!(f(x))`, `vec![g()]`). A path named without a call (`map(expels)`)
//! counts too: it is a callback. Calls inside closures and nested fns count for
//! the outer fn as well as for the nested one.
//!
//! Usage: rust-calls <root> <file.rs>...   (paths in the output are relative to root)

use proc_macro2::{TokenStream, TokenTree};
use std::collections::BTreeSet;
use std::path::Path;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Expr, Token};

struct Fn {
    name: String,
    owner: String,
    start: usize,
    sig: usize,
    end: usize,
    test: bool,
    calls: BTreeSet<String>,
}

struct Calls(BTreeSet<String>);

impl Calls {
    fn tokens(&mut self, ts: TokenStream) {
        // macro arguments: a comma list of expressions, else look for nested groups
        let parser = Punctuated::<Expr, Token![,]>::parse_terminated;
        if let Ok(list) = syn::parse::Parser::parse2(parser, ts.clone()) {
            for e in list {
                self.visit_expr(&e);
            }
            return;
        }
        // `format!("{}", f(x))`-like forms parse above; others (`matches!(x, P)`) do not:
        // take every `ident (` inside as a call
        let toks: Vec<TokenTree> = ts.into_iter().collect();
        for (i, t) in toks.iter().enumerate() {
            match t {
                TokenTree::Group(g) => self.tokens(g.stream()),
                TokenTree::Ident(id) => {
                    if let Some(TokenTree::Group(g)) = toks.get(i + 1) {
                        if g.delimiter() == proc_macro2::Delimiter::Parenthesis {
                            self.0.insert(id.to_string());
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl<'a> Visit<'a> for Calls {
    fn visit_expr_call(&mut self, c: &'a syn::ExprCall) {
        if let Expr::Path(p) = &*c.func {
            if let Some(s) = p.path.segments.last() {
                self.0.insert(s.ident.to_string());
            }
        }
        visit::visit_expr_call(self, c);
    }
    fn visit_expr_method_call(&mut self, m: &'a syn::ExprMethodCall) {
        self.0.insert(m.method.to_string());
        visit::visit_expr_method_call(self, m);
    }
    fn visit_expr_path(&mut self, p: &'a syn::ExprPath) {
        // a fn named as a value (a callback): `map(expels)`, `Self::expels`
        if let Some(s) = p.path.segments.last() {
            let n = s.ident.to_string();
            if n.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && p.path.segments.len() > 1 {
                self.0.insert(n);
            }
        }
        visit::visit_expr_path(self, p);
    }
    fn visit_macro(&mut self, m: &'a syn::Macro) {
        self.tokens(m.tokens.clone());
        visit::visit_macro(self, m);
    }
}

struct Items<'s> {
    owner: Vec<String>,
    test: Vec<bool>,
    out: Vec<Fn>,
    _src: &'s str,
}

fn is_test_attr(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        let p = a.path();
        if p.is_ident("test") {
            return true;
        }
        if p.is_ident("cfg") {
            let s = a.meta.to_token_stream_string();
            return s.contains("test");
        }
        false
    })
}

trait MetaString {
    fn to_token_stream_string(&self) -> String;
}
impl MetaString for syn::Meta {
    fn to_token_stream_string(&self) -> String {
        quote::ToTokens::to_token_stream(self).to_string()
    }
}

impl<'s> Items<'s> {
    fn push(&mut self, name: String, attrs: &[syn::Attribute], sig_span: proc_macro2::Span, whole: proc_macro2::Span, block: &syn::Block) {
        let mut c = Calls(BTreeSet::new());
        c.visit_block(block);
        let start = attrs.iter().map(|a| a.span().start().line).min().unwrap_or(whole.start().line).min(whole.start().line);
        self.out.push(Fn {
            name,
            owner: self.owner.last().cloned().unwrap_or_default(),
            start,
            sig: sig_span.start().line,
            end: whole.end().line,
            test: self.test.iter().any(|t| *t) || is_test_attr(attrs),
            calls: c.0,
        });
    }
}

fn type_name(t: &syn::Type) -> String {
    match t {
        syn::Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()).unwrap_or_default(),
        syn::Type::Reference(r) => type_name(&r.elem),
        _ => String::new(),
    }
}

impl<'a, 's> Visit<'a> for Items<'s> {
    fn visit_item_mod(&mut self, m: &'a syn::ItemMod) {
        self.test.push(is_test_attr(&m.attrs));
        visit::visit_item_mod(self, m);
        self.test.pop();
    }
    fn visit_item_impl(&mut self, i: &'a syn::ItemImpl) {
        self.owner.push(type_name(&i.self_ty));
        self.test.push(is_test_attr(&i.attrs));
        visit::visit_item_impl(self, i);
        self.test.pop();
        self.owner.pop();
    }
    fn visit_item_trait(&mut self, t: &'a syn::ItemTrait) {
        self.owner.push(t.ident.to_string());
        visit::visit_item_trait(self, t);
        self.owner.pop();
    }
    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) {
        self.push(f.sig.ident.to_string(), &f.attrs, f.sig.fn_token.span, f.span(), &f.block);
        self.owner.push(String::new());
        visit::visit_item_fn(self, f);
        self.owner.pop();
    }
    fn visit_impl_item_fn(&mut self, f: &'a syn::ImplItemFn) {
        self.push(f.sig.ident.to_string(), &f.attrs, f.sig.fn_token.span, f.span(), &f.block);
        visit::visit_impl_item_fn(self, f);
    }
    fn visit_trait_item_fn(&mut self, f: &'a syn::TraitItemFn) {
        if let Some(b) = &f.default {
            self.push(f.sig.ident.to_string(), &f.attrs, f.sig.fn_token.span, f.span(), b);
        }
        visit::visit_trait_item_fn(self, f);
    }
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = args.next().expect("usage: rust-calls <root> <file.rs>...");
    let root = Path::new(&root);
    let mut failed = 0;
    for f in args {
        let p = Path::new(&f);
        let rel = p.strip_prefix(root).unwrap_or(p).to_string_lossy().into_owned();
        let src = match std::fs::read_to_string(p) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{rel}: {e}");
                failed += 1;
                continue;
            }
        };
        let file = match syn::parse_file(&src) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("{rel}: parse error: {e}");
                failed += 1;
                continue;
            }
        };
        let mut it = Items { owner: vec![], test: vec![], out: vec![], _src: &src };
        it.visit_file(&file);
        for x in it.out {
            let calls: Vec<String> = x.calls.iter().map(|c| format!("\"{}\"", esc(c))).collect();
            println!(
                "{{\"file\":\"{}\",\"name\":\"{}\",\"owner\":\"{}\",\"start\":{},\"sig\":{},\"end\":{},\"test\":{},\"calls\":[{}]}}",
                esc(&rel), esc(&x.name), esc(&x.owner), x.start, x.sig, x.end, x.test, calls.join(",")
            );
        }
    }
    if failed > 0 {
        eprintln!("{failed} file(s) not parsed");
        std::process::exit(1);
    }
}
