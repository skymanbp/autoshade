//! The formula language's parser: hand-written recursive descent over one
//! line at a time. `#` starts a comment; a line is empty or
//! `name = expression`.
//!
//! ```text
//! expr    := sum (("<" | ">" | "<=" | ">=") sum)?
//! sum     := product (("+" | "-") product)*
//! product := unary (("*" | "/") unary)*
//! unary   := "-" unary | primary
//! primary := number | name | name "(" (expr ("," expr)*)? ")" | "(" expr ")"
//! ```

use super::{refusal, Refusal, Why};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Expr {
    Num(f64),
    Name(String),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

/// One statement: its line (from 1), the name assigned, the expression.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Stmt {
    pub line: usize,
    pub name: String,
    pub expr: Expr,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    Le,
    Ge,
    Open,
    Close,
    Comma,
    Assign,
}

fn lex(text: &str, line: usize) -> Result<Vec<Tok>, Refusal> {
    let code = text.split('#').next().unwrap_or("");
    let chars: Vec<char> = code.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    i = j;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let s: String = chars[start..i].iter().collect();
            let v: f64 = s.parse().map_err(|_| refusal(Some(line), Why::Syntax(format!("\"{s}\" is not a number"))))?;
            out.push(Tok::Num(v));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push(Tok::Ident(chars[start..i].iter().collect()));
        } else {
            let next = chars.get(i + 1).copied();
            let tok = match (c, next) {
                ('<', Some('=')) => Some((Tok::Le, 2)),
                ('>', Some('=')) => Some((Tok::Ge, 2)),
                ('+' | '-' | '*' | '/' | '<' | '>', _) => Some((Tok::Op(c), 1)),
                ('(', _) => Some((Tok::Open, 1)),
                (')', _) => Some((Tok::Close, 1)),
                (',', _) => Some((Tok::Comma, 1)),
                ('=', _) => Some((Tok::Assign, 1)),
                _ => None,
            };
            let Some((t, n)) = tok else {
                return Err(refusal(Some(line), Why::Syntax(format!("\"{c}\" is not part of the language"))));
            };
            out.push(t);
            i += n;
        }
    }
    Ok(out)
}

struct Parser<'t> {
    toks: &'t [Tok],
    at: usize,
    line: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn bump(&mut self) -> Option<&Tok> {
        let t = self.toks.get(self.at);
        self.at += 1;
        t
    }

    fn err(&self, what: impl Into<String>) -> Refusal {
        refusal(Some(self.line), Why::Syntax(what.into()))
    }

    fn compare(&self) -> Option<Op> {
        match self.peek() {
            Some(Tok::Op('<')) => Some(Op::Lt),
            Some(Tok::Op('>')) => Some(Op::Gt),
            Some(Tok::Le) => Some(Op::Le),
            Some(Tok::Ge) => Some(Op::Ge),
            _ => None,
        }
    }

    fn expr(&mut self) -> Result<Expr, Refusal> {
        let left = self.sum()?;
        let Some(op) = self.compare() else { return Ok(left) };
        self.at += 1;
        let right = self.sum()?;
        if self.compare().is_some() {
            return Err(self.err("comparisons do not chain: put one in parentheses"));
        }
        Ok(Expr::Bin(op, Box::new(left), Box::new(right)))
    }

    fn sum(&mut self) -> Result<Expr, Refusal> {
        let mut e = self.product()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op('+')) => Op::Add,
                Some(Tok::Op('-')) => Op::Sub,
                _ => return Ok(e),
            };
            self.at += 1;
            e = Expr::Bin(op, Box::new(e), Box::new(self.product()?));
        }
    }

    fn product(&mut self) -> Result<Expr, Refusal> {
        let mut e = self.unary()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op('*')) => Op::Mul,
                Some(Tok::Op('/')) => Op::Div,
                _ => return Ok(e),
            };
            self.at += 1;
            e = Expr::Bin(op, Box::new(e), Box::new(self.unary()?));
        }
    }

    fn unary(&mut self) -> Result<Expr, Refusal> {
        if self.peek() == Some(&Tok::Op('-')) {
            self.at += 1;
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, Refusal> {
        match self.bump().cloned() {
            Some(Tok::Num(v)) => Ok(Expr::Num(v)),
            Some(Tok::Ident(name)) => {
                if self.peek() != Some(&Tok::Open) {
                    return Ok(Expr::Name(name));
                }
                self.at += 1;
                let mut args = Vec::new();
                if self.peek() == Some(&Tok::Close) {
                    self.at += 1;
                    return Ok(Expr::Call(name, args));
                }
                loop {
                    args.push(self.expr()?);
                    match self.bump() {
                        Some(Tok::Comma) => continue,
                        Some(Tok::Close) => return Ok(Expr::Call(name, args)),
                        _ => return Err(self.err(format!("the arguments of {name} are not closed with \")\""))),
                    }
                }
            }
            Some(Tok::Open) => {
                let e = self.expr()?;
                match self.bump() {
                    Some(Tok::Close) => Ok(e),
                    _ => Err(self.err("a \"(\" is not closed")),
                }
            }
            Some(_) => Err(self.err("an expression is expected here")),
            None => Err(self.err("the expression ends too early")),
        }
    }
}

/// The script's statements, or the first line that does not parse.
pub(super) fn parse(script: &str) -> Result<Vec<Stmt>, Refusal> {
    let mut out = Vec::new();
    for (i, text) in script.lines().enumerate() {
        let line = i + 1;
        let toks = lex(text, line)?;
        if toks.is_empty() {
            continue;
        }
        let (Some(Tok::Ident(name)), Some(Tok::Assign)) = (toks.first(), toks.get(1)) else {
            return Err(refusal(Some(line), Why::Syntax("a line is \"name = expression\"".into())));
        };
        let mut p = Parser { toks: &toks[2..], at: 0, line };
        let expr = p.expr()?;
        if p.at < p.toks.len() {
            return Err(p.err("something follows the end of the expression"));
        }
        out.push(Stmt { line, name: name.clone(), expr });
    }
    Ok(out)
}
