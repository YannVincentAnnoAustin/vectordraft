//! The formulas of pattern and measure files: numbers, measures (`@Bu`), variables (`#Ease`),
//! lengths and angles of the drawing (`Line_A_B`), arithmetic, comparisons that give 1 or 0,
//! choices (`a ? b : c`) and functions with `;` between their arguments.
//!
//! A formula becomes a list of steps, so that working it out needs no recursion however long it is.

use super::measures::bare;
use super::names_measure;

/// The longest formula that is read (characters).
pub const LONGEST: usize = 4000;
/// How deep brackets and choices may lie in each other.
pub const DEEPEST: usize = 64;
/// The longest name in a formula (characters).
const LONGEST_NAME: usize = 200;

/// Why a formula gives no number.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FormulaError {
    #[error("The formula is empty")]
    Empty,
    #[error("The formula is too long")]
    TooLong,
    #[error("The formula has too many brackets in each other")]
    TooDeep,
    #[error("The formula ends too early")]
    Ends,
    #[error("“{found}” does not fit at character {at} of the formula")]
    Unexpected { found: String, at: usize },
    #[error("{0} is not known")]
    Unknown(String),
    #[error("The function {0} is not known")]
    Function(String),
    #[error("The function {name} cannot take {given} values")]
    Arguments { name: String, given: usize },
    #[error("{0} hangs on itself")]
    Circular(String),
    #[error("{0} stands for more than one thing")]
    Several(String),
    #[error("{0} could not be worked out")]
    Lost(String),
    #[error("The formula gives no number: {0}")]
    NoNumber(&'static str),
    #[error("The formula in cell {cell} has no value yet: open the file in Excel and save it once")]
    NotCalculated { cell: String },
    #[error("Cell {cell} shows the error {error}")]
    CellError { cell: String, error: String },
    #[error("Cell {cell} is no measure: {text}")]
    NotANumber { cell: String, text: String },
    #[error("In {name}: {why}")]
    In { name: String, why: Box<FormulaError> },
}

impl FormulaError {
    /// The error as it is told where `name` is used, whose own formula it is in.
    pub(crate) fn within(self, name: &str) -> Self {
        // The innermost name is where the mistake is.
        if matches!(self, Self::In { .. } | Self::Circular(_)) { self } else { Self::In { name: name.to_owned(), why: Box::new(self) } }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Operator {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Equal,
    Unequal,
    Less,
    More,
    AtMost,
    AtLeast,
    And,
    Or,
}

impl Operator {
    /// How tightly it binds.
    fn rank(self) -> u8 {
        match self {
            Self::Or => 1,
            Self::And => 2,
            Self::Equal | Self::Unequal | Self::Less | Self::More | Self::AtMost | Self::AtLeast => 3,
            Self::Add | Self::Sub => 4,
            Self::Mul | Self::Div => 5,
            Self::Pow => POWER,
        }
    }

    fn of(self, a: f64, b: f64) -> f64 {
        let truth = |t: bool| if a.is_nan() || b.is_nan() { f64::NAN } else { f64::from(u8::from(t)) };
        match self {
            Self::Add => a + b,
            Self::Sub => a - b,
            Self::Mul => a * b,
            Self::Div => a / b,
            Self::Pow => a.powf(b),
            Self::Equal => truth(a == b),
            Self::Unequal => truth(a != b),
            Self::Less => truth(a < b),
            Self::More => truth(a > b),
            Self::AtMost => truth(a <= b),
            Self::AtLeast => truth(a >= b),
            Self::And => truth(a != 0.0 && b != 0.0),
            Self::Or => truth(a != 0.0 || b != 0.0),
        }
    }
}

const POWER: u8 = 7;
/// A sign binds tighter than `*` but not than `^`: -2^2 is -4.
const SIGN: u8 = 6;

/// A function, by its name in a formula, with the fewest and the most values it takes.
struct Function {
    name: &'static str,
    values: (usize, usize),
    run: fn(&[f64]) -> f64,
    /// What to say when it gives no number.
    not: &'static str,
}

/// The first value.
fn one(v: &[f64]) -> f64 {
    v.first().copied().unwrap_or(f64::NAN)
}

fn two(v: &[f64]) -> (f64, f64) {
    (one(v), v.get(1).copied().unwrap_or(f64::NAN))
}

/// The value that `better` keeps, or none when one of them is no number.
fn kept(v: &[f64], better: fn(f64, f64) -> f64) -> f64 {
    v.iter().copied().reduce(|a, b| if a.is_nan() || b.is_nan() { f64::NAN } else { better(a, b) }).unwrap_or(f64::NAN)
}

const FAR: &str = "a value is too large";
const ANGLE: &str = "a sine or cosine must be from -1 to 1";
const LOGARITHM: &str = "a logarithm needs a value above 0";
const MANY: usize = usize::MAX;

macro_rules! function {
    ($name:literal, $run:expr, $not:expr) => {
        Function { name: $name, values: (1, 1), run: $run, not: $not }
    };
    ($name:literal, $values:expr, $run:expr, $not:expr) => {
        Function { name: $name, values: $values, run: $run, not: $not }
    };
}

const FUNCTIONS: &[Function] = &[
    function!("sin", |v| one(v).sin(), FAR),
    function!("cos", |v| one(v).cos(), FAR),
    function!("tan", |v| one(v).tan(), FAR),
    function!("asin", |v| one(v).asin(), ANGLE),
    function!("acos", |v| one(v).acos(), ANGLE),
    function!("atan", |v| one(v).atan(), FAR),
    function!("sinD", |v| one(v).to_radians().sin(), FAR),
    function!("cosD", |v| one(v).to_radians().cos(), FAR),
    function!("tanD", |v| one(v).to_radians().tan(), FAR),
    function!("asinD", |v| one(v).asin().to_degrees(), ANGLE),
    function!("acosD", |v| one(v).acos().to_degrees(), ANGLE),
    function!("atanD", |v| one(v).atan().to_degrees(), FAR),
    function!("atan2", (2, 2), |v| two(v).0.atan2(two(v).1), FAR),
    function!("sinh", |v| one(v).sinh(), FAR),
    function!("cosh", |v| one(v).cosh(), FAR),
    function!("tanh", |v| one(v).tanh(), FAR),
    function!("asinh", |v| one(v).asinh(), FAR),
    function!("acosh", |v| one(v).acosh(), "acosh needs a value of 1 or more"),
    function!("atanh", |v| one(v).atanh(), "atanh needs a value between -1 and 1"),
    function!("exp", |v| one(v).exp(), FAR),
    function!("ln", |v| one(v).ln(), LOGARITHM),
    // The programs that write these files take both to the base 10.
    function!("log", |v| one(v).log10(), LOGARITHM),
    function!("log10", |v| one(v).log10(), LOGARITHM),
    function!("log2", |v| one(v).log2(), LOGARITHM),
    function!("sqrt", |v| one(v).sqrt(), "the square root of a value below 0"),
    function!("abs", |v| one(v).abs(), FAR),
    function!("sign", |v| if one(v) == 0.0 { 0.0 } else { one(v).signum() }, FAR),
    function!("rint", |v| one(v).round(), FAR),
    function!("round", |v| one(v).round(), FAR),
    function!("floor", |v| one(v).floor(), FAR),
    function!("ceil", |v| one(v).ceil(), FAR),
    function!("fmod", (2, 2), |v| two(v).0 % two(v).1, "a division by 0"),
    function!("degTorad", |v| one(v).to_radians(), FAR),
    function!("radTodeg", |v| one(v).to_degrees(), FAR),
    function!("min", (1, MANY), |v| kept(v, f64::min), FAR),
    function!("max", (1, MANY), |v| kept(v, f64::max), FAR),
    function!("sum", (1, MANY), |v| v.iter().sum(), FAR),
    function!("avg", (1, MANY), |v| v.iter().sum::<f64>() / v.len() as f64, FAR),
];

/// One step of working a formula out; values wait on a stack.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Push(f64),
    /// The value of the name at this place of the list of names.
    Load(usize),
    Negate,
    Not,
    /// 1 or 0.
    Truth,
    Two(Operator),
    /// The function at this place of [`FUNCTIONS`], with so many values.
    Call(usize, usize),
    /// Go on at this step when the value is 0.
    Unless(usize),
    Jump(usize),
}

/// A formula that was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    steps: Vec<Step>,
    names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    Name(String),
    Sign(&'static str),
}

/// Signs, longer ones before those they begin with.
const SIGNS: [&str; 20] = ["==", "!=", "<=", ">=", "&&", "||", "+", "-", "*", "/", "^", "(", ")", "<", ">", "?", ":", ";", "!", "="];

/// A name as it is compared: an umlaut may be written as one sign or as a letter with dots.
pub(crate) fn plain_name(name: &str) -> String {
    let mut out = name.trim().to_owned();
    if out.contains('\u{308}') {
        for (two, one) in [("a\u{308}", "ä"), ("o\u{308}", "ö"), ("u\u{308}", "ü"), ("A\u{308}", "Ä"), ("O\u{308}", "Ö"), ("U\u{308}", "Ü")] {
            out = out.replace(two, one);
        }
    }
    out
}

/// The tokens of `text`, each with the place it begins at (characters from 1).
fn tokens(text: &str) -> Result<Vec<(Token, usize)>, FormulaError> {
    let mut out = vec![];
    let (mut rest, mut at) = (text, 1);
    let ends_name = |c: char| c.is_whitespace() || c.is_control() || "+-*/^()<>=!&|?:;,.\"".contains(c);
    loop {
        let bare = rest.trim_start();
        at += rest.chars().count() - bare.chars().count();
        rest = bare;
        let Some(first) = rest.chars().next() else { return Ok(out) };
        let (token, length) = if first.is_ascii_digit() || ".,".contains(first) {
            let length = number_length(rest);
            let digits = rest.get(..length).unwrap_or_default().replace(',', ".");
            let value = digits.parse::<f64>().ok().filter(|v| v.is_finite());
            (Token::Number(value.ok_or(FormulaError::Unexpected { found: first.to_string(), at })?), length)
        } else if let Some(sign) = SIGNS.iter().find(|s| rest.starts_with(**s)) {
            (Token::Sign(sign), sign.len())
        } else {
            let length = rest.find(ends_name).unwrap_or(rest.len());
            let name = rest.get(..length).unwrap_or_default();
            if name.is_empty() || name.chars().count() > LONGEST_NAME {
                return Err(FormulaError::Unexpected { found: first.to_string(), at });
            }
            (Token::Name(plain_name(name)), length)
        };
        out.push((token, at));
        at += rest.get(..length).map_or(0, |s| s.chars().count());
        rest = rest.get(length..).unwrap_or_default();
    }
}

/// How many bytes of `text` are one number. It may be written with a point or a comma.
fn number_length(text: &str) -> usize {
    let digits = |from: usize| text.bytes().skip(from).take_while(u8::is_ascii_digit).count();
    let mut end = digits(0);
    if text.get(end..).is_some_and(|r| r.starts_with(['.', ','])) {
        end += 1 + digits(end + 1);
    }
    if let Some(power) = text.get(end..).and_then(|r| r.strip_prefix(['e', 'E'])) {
        let sign = usize::from(power.starts_with(['+', '-']));
        let more = digits(end + 1 + sign);
        if more > 0 {
            end += 1 + sign + more;
        }
    }
    end
}

struct Parser {
    tokens: Vec<(Token, usize)>,
    next: usize,
    /// How many expressions, and how many operators, lie in each other here.
    depth: usize,
    held: usize,
    steps: Vec<Step>,
    names: Vec<String>,
}

impl Parser {
    fn sign(&self) -> Option<&'static str> {
        if let Some((Token::Sign(s), _)) = self.tokens.get(self.next) { Some(s) } else { None }
    }

    fn take(&mut self, sign: &str) -> bool {
        let there = self.sign() == Some(sign);
        self.next += usize::from(there);
        there
    }

    fn expect(&mut self, sign: &str) -> Result<(), FormulaError> {
        if self.take(sign) { Ok(()) } else { Err(self.unexpected()) }
    }

    fn unexpected(&self) -> FormulaError {
        let Some((token, at)) = self.tokens.get(self.next) else { return FormulaError::Ends };
        let found = match token {
            Token::Number(v) => v.to_string(),
            Token::Name(n) => n.clone(),
            Token::Sign(s) => (*s).to_owned(),
        };
        FormulaError::Unexpected { found, at: *at }
    }

    /// The step after the last one.
    fn here(&self) -> usize {
        self.steps.len()
    }

    /// Put a step in now whose goal is told later.
    fn hold(&mut self) -> usize {
        self.steps.push(Step::Jump(0));
        self.steps.len() - 1
    }

    fn fill(&mut self, held: usize, step: Step) {
        self.steps.iter_mut().skip(held).take(1).for_each(|s| *s = step);
    }

    /// A whole expression, with its choices.
    fn expression(&mut self) -> Result<(), FormulaError> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(FormulaError::TooDeep);
        }
        self.binary(0)?;
        if self.take("?") {
            let otherwise = self.hold();
            self.expression()?;
            self.expect(":")?;
            let end = self.hold();
            self.fill(otherwise, Step::Unless(self.here()));
            self.expression()?;
            self.fill(end, Step::Jump(self.here()));
        }
        self.depth -= 1;
        Ok(())
    }

    fn operator(&self) -> Option<Operator> {
        Some(match self.sign()? {
            "+" => Operator::Add,
            "-" => Operator::Sub,
            "*" => Operator::Mul,
            "/" => Operator::Div,
            "^" => Operator::Pow,
            "==" => Operator::Equal,
            "!=" => Operator::Unequal,
            "<" => Operator::Less,
            ">" => Operator::More,
            "<=" => Operator::AtMost,
            ">=" => Operator::AtLeast,
            "&&" => Operator::And,
            "||" => Operator::Or,
            _ => return None,
        })
    }

    /// What operators that bind tighter than `than` hold together.
    fn binary(&mut self, than: u8) -> Result<(), FormulaError> {
        self.held += 1;
        if self.held > 6 * DEEPEST {
            return Err(FormulaError::TooDeep);
        }
        let sign = self.sign().filter(|s| ["-", "+", "!"].contains(s));
        if let Some(sign) = sign {
            self.next += 1;
            self.binary(SIGN)?;
            match sign {
                "-" => self.steps.push(Step::Negate),
                "!" => self.steps.push(Step::Not),
                _ => {}
            }
        } else {
            self.value()?;
        }
        while let Some(op) = self.operator().filter(|op| op.rank() > than) {
            self.next += 1;
            match op {
                Operator::And | Operator::Or => {
                    // The second value only counts when the first one does not settle it.
                    let held = self.hold();
                    let settled = if op == Operator::Or {
                        self.steps.push(Step::Push(1.0));
                        let end = self.hold();
                        self.fill(held, Step::Unless(self.here()));
                        Some(end)
                    } else {
                        None
                    };
                    self.binary(op.rank())?;
                    self.steps.push(Step::Truth);
                    if let Some(end) = settled {
                        self.fill(end, Step::Jump(self.here()));
                    } else {
                        let end = self.hold();
                        self.fill(held, Step::Unless(self.here()));
                        self.steps.push(Step::Push(0.0));
                        self.fill(end, Step::Jump(self.here()));
                    }
                }
                // 2^3^2 is 2^9.
                Operator::Pow => {
                    self.binary(POWER - 1)?;
                    self.steps.push(Step::Two(op));
                }
                _ => {
                    self.binary(op.rank())?;
                    self.steps.push(Step::Two(op));
                }
            }
        }
        self.held -= 1;
        Ok(())
    }

    fn value(&mut self) -> Result<(), FormulaError> {
        match self.tokens.get(self.next).cloned() {
            Some((Token::Number(v), _)) => {
                self.next += 1;
                self.steps.push(Step::Push(v));
            }
            Some((Token::Name(name), _)) => {
                self.next += 1;
                if self.take("(") {
                    return self.call(name);
                }
                match name.as_str() {
                    "_pi" => self.steps.push(Step::Push(std::f64::consts::PI)),
                    "_e" => self.steps.push(Step::Push(std::f64::consts::E)),
                    _ => {
                        let known = self.names.iter().position(|n| *n == name);
                        self.steps.push(Step::Load(known.unwrap_or(self.names.len())));
                        if known.is_none() {
                            self.names.push(name);
                        }
                    }
                }
            }
            Some((Token::Sign("("), _)) => {
                self.next += 1;
                self.expression()?;
                self.expect(")")?;
            }
            _ => return Err(self.unexpected()),
        }
        Ok(())
    }

    fn call(&mut self, name: String) -> Result<(), FormulaError> {
        let Some((index, function)) = FUNCTIONS.iter().enumerate().find(|(_, f)| f.name == name) else {
            return Err(FormulaError::Function(name));
        };
        let mut given = 0;
        if !self.take(")") {
            loop {
                self.expression()?;
                given += 1;
                if !self.take(";") {
                    break;
                }
            }
            self.expect(")")?;
        }
        if given < function.values.0 || given > function.values.1 {
            return Err(FormulaError::Arguments { name, given });
        }
        self.steps.push(Step::Call(index, given));
        Ok(())
    }
}

impl Formula {
    pub fn read(text: &str) -> Result<Self, FormulaError> {
        if text.chars().nth(LONGEST).is_some() {
            return Err(FormulaError::TooLong);
        }
        let mut parser = Parser { tokens: tokens(text)?, next: 0, depth: 0, held: 0, steps: vec![], names: vec![] };
        if parser.tokens.is_empty() {
            return Err(FormulaError::Empty);
        }
        parser.expression()?;
        if parser.next < parser.tokens.len() {
            return Err(parser.unexpected());
        }
        Ok(Self { steps: parser.steps, names: parser.names })
    }

    /// The measures, variables and lengths it uses, each once.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The measures it uses, without their `@`.
    pub(crate) fn measures(&self) -> Vec<String> {
        self.names.iter().filter(|n| names_measure(n)).map(|n| bare(n)).collect()
    }

    /// How many steps it takes at most.
    pub(crate) fn len(&self) -> usize {
        self.steps.len()
    }

    /// Its value, where `value` tells what a name stands for. Only names that count are asked for:
    /// not those of the way a choice does not take.
    pub fn value(&self, mut value: impl FnMut(&str) -> Result<f64, FormulaError>) -> Result<f64, FormulaError> {
        let mut stack: Vec<f64> = vec![];
        // What first gave no number.
        let mut trouble = None;
        let mut at = 0;
        while let Some(step) = self.steps.get(at) {
            at += 1;
            let mut pop = || stack.pop().unwrap_or(f64::NAN);
            let (result, not) = match *step {
                Step::Push(v) => (v, FAR),
                Step::Load(i) => (value(self.names.get(i).map_or("", String::as_str))?, FAR),
                Step::Negate => (-pop(), FAR),
                Step::Not => (Operator::Equal.of(pop(), 0.0), FAR),
                Step::Truth => (Operator::Unequal.of(pop(), 0.0), FAR),
                Step::Two(op) => {
                    let (b, a) = (pop(), pop());
                    let not = match op {
                        Operator::Div => "a division by 0",
                        Operator::Pow => "a power that does not exist",
                        _ => FAR,
                    };
                    (op.of(a, b), not)
                }
                Step::Call(index, given) => {
                    let values = stack.split_off(stack.len().saturating_sub(given));
                    let Some(function) = FUNCTIONS.get(index) else { return Err(FormulaError::Ends) };
                    ((function.run)(&values), function.not)
                }
                Step::Unless(goal) => {
                    let v = pop();
                    if v.is_nan() {
                        return Err(FormulaError::NoNumber(trouble.unwrap_or(FAR)));
                    }
                    if v == 0.0 {
                        at = goal;
                    }
                    continue;
                }
                Step::Jump(goal) => {
                    at = goal;
                    continue;
                }
            };
            if !result.is_finite() {
                trouble = trouble.or(Some(not));
            }
            stack.push(result);
        }
        stack.pop().filter(|v| v.is_finite()).ok_or(FormulaError::NoNumber(trouble.unwrap_or(FAR)))
    }
}
