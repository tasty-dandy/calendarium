//! Parser and evaluator for the rule DSL.
//!
//! Date rules (`RuleDate`) are evaluated for a *calendar year* and return the
//! matching Gregorian dates:
//!
//! ```text
//! "12-25"                      the 25th day of the 12th month (period calendar)
//! "[EASTER]"                   a named computed date (see the function registry)
//! "([EASTER]) + 39"            39 days after Easter Sunday
//! "((11-23) - 1) << WEDNESDAY" first Wednesday on/before 22 November
//! "*MONDAY"                    every Monday of the year
//! ```
//!
//! Observed rules (`RuleObserved`) transform a single date:
//!
//! ```text
//! "? (SATURDAY | SUNDAY) : >> MONDAY"   shifted to next Monday when it
//!                                       falls on a weekend
//! ```
//!
//! Several clauses can be chained with `;` -- the first clause whose weekday
//! condition matches is applied (used by countries with asymmetric substitute
//! rules, e.g. the United States):
//!
//! ```text
//! "? SATURDAY : << FRIDAY ; ? SUNDAY : >> MONDAY"
//! ```
//!
//! `>>` / `<<` move to the next / previous given weekday and *stay in place*
//! when the date already falls on it.

use std::fmt;

use chrono::{Datelike, NaiveDate, Weekday};

use crate::calendars::{add_days, Calendar};
use crate::error::{Error, Result};
use crate::functions;

/// Upper bound on the size of a rule: keeps the recursion depth of the parser
/// and evaluator bounded, whatever the origin of the configuration.
const MAX_TOKENS: usize = 500;

// ---------------------------------------------------------------------------
// Tokenizer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Number(u32),
    Ident(String),
    /// `>>`, `<<`, `|` (also written `||`), or one of `( ) [ ] : ; ? + - *`
    Symbol(&'static str),
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Token::Number(value) => write!(f, "{value}"),
            Token::Ident(name) => f.write_str(name),
            Token::Symbol(symbol) => f.write_str(symbol),
        }
    }
}

/// Source text and token of every symbol, longest first.
const SYMBOLS: [(&str, &str); 14] = [
    (">>", ">>"),
    ("<<", "<<"),
    ("||", "|"),
    ("(", "("),
    (")", ")"),
    ("[", "["),
    ("]", "]"),
    (":", ":"),
    (";", ";"),
    ("?", "?"),
    ("|", "|"),
    ("+", "+"),
    ("-", "-"),
    ("*", "*"),
];

fn syntax_error(rule: &str, message: impl Into<String>) -> Error {
    Error::RuleSyntax {
        rule: rule.to_owned(),
        message: message.into(),
    }
}

fn tokenize(source: &str) -> Result<Vec<Token>> {
    let text = source.to_uppercase();
    let mut tokens = Vec::new();
    let mut rest = text.trim_start();

    while let Some(c) = rest.chars().next() {
        let length;
        if c.is_ascii_digit() {
            length = prefix_length(rest, |c| c.is_ascii_digit());
            let value = rest[..length].parse().map_err(|_| {
                syntax_error(source, format!("number {} too large", &rest[..length]))
            })?;
            tokens.push(Token::Number(value));
        } else if c.is_ascii_uppercase() {
            length = prefix_length(rest, |c| {
                c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '_' | '$' | '#')
            });
            tokens.push(Token::Ident(rest[..length].to_owned()));
        } else if let Some((text, symbol)) = SYMBOLS.iter().find(|(text, _)| rest.starts_with(text))
        {
            length = text.len();
            tokens.push(Token::Symbol(symbol));
        } else {
            return Err(syntax_error(source, format!("unexpected character '{c}'")));
        }
        rest = rest[length..].trim_start();
    }

    if tokens.len() > MAX_TOKENS {
        return Err(syntax_error(source, "rule too long"));
    }
    Ok(tokens)
}

fn prefix_length(text: &str, accept: impl Fn(char) -> bool) -> usize {
    text.find(|c| !accept(c)).unwrap_or(text.len())
}

fn weekday_from_name(name: &str) -> Option<Weekday> {
    Some(match name {
        "MONDAY" => Weekday::Mon,
        "TUESDAY" => Weekday::Tue,
        "WEDNESDAY" => Weekday::Wed,
        "THURSDAY" => Weekday::Thu,
        "FRIDAY" => Weekday::Fri,
        "SATURDAY" => Weekday::Sat,
        "SUNDAY" => Weekday::Sun,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// AST
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum Node {
    /// `month-day`
    Mask(u32, u32),
    /// `[NAME]`
    Function(String),
    /// `*WEEKDAY`
    AllWeekdays(Weekday),
    Number(u32),
    Weekday(Weekday),
    Operation(Box<Node>, Operator, Box<Node>),
    /// The implicit input date of an observed rule.
    Current,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    Plus,
    Minus,
    Next,
    Previous,
}

impl Operator {
    fn from_token(token: &Token) -> Option<Self> {
        Some(match token {
            Token::Symbol("+") => Operator::Plus,
            Token::Symbol("-") => Operator::Minus,
            Token::Symbol(">>") => Operator::Next,
            Token::Symbol("<<") => Operator::Previous,
            _ => return None,
        })
    }
}

/// `? weekdays : expression`; no weekdays means unconditional.
#[derive(Debug, Clone)]
struct Clause {
    condition: Option<Vec<Weekday>>,
    expression: Node,
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

struct Parser<'a> {
    source: &'a str,
    tokens: Vec<Token>,
    position: usize,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Result<Self> {
        Ok(Parser {
            source,
            tokens: tokenize(source)?,
            position: 0,
        })
    }

    fn error(&self, message: impl Into<String>) -> Error {
        syntax_error(self.source, message)
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn next(&mut self) -> Result<Token> {
        let token = self
            .peek()
            .cloned()
            .ok_or_else(|| self.error("unexpected end of rule"))?;
        self.position += 1;
        Ok(token)
    }

    /// Consume the next token if it is `symbol`.
    fn accept(&mut self, symbol: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Symbol(s)) if *s == symbol);
        if found {
            self.position += 1;
        }
        found
    }

    fn expect(&mut self, symbol: &str) -> Result<()> {
        if self.accept(symbol) {
            return Ok(());
        }
        let token = self.next()?;
        Err(self.error(format!("expected '{symbol}', got '{token}'")))
    }

    fn expect_end(&self) -> Result<()> {
        match self.peek() {
            None => Ok(()),
            Some(token) => Err(self.error(format!("unexpected token '{token}'"))),
        }
    }

    fn parse_date_script(mut self) -> Result<Node> {
        let node = self.parse_operand_chain()?;
        self.expect_end()?;
        Ok(node)
    }

    /// Clauses are separated by `;`, the first matching one applies.
    fn parse_observed_script(mut self) -> Result<Vec<Clause>> {
        let mut clauses = vec![self.parse_clause()?];
        while self.accept(";") {
            clauses.push(self.parse_clause()?);
        }
        self.expect_end()?;
        Ok(clauses)
    }

    fn parse_clause(&mut self) -> Result<Clause> {
        let condition = if self.accept("?") {
            let days = self.parse_weekdays()?;
            self.expect(":")?;
            Some(days)
        } else {
            None
        };
        Ok(Clause {
            condition,
            expression: self.parse_operations(Node::Current)?,
        })
    }

    fn parse_weekdays(&mut self) -> Result<Vec<Weekday>> {
        if self.accept("(") {
            let days = self.parse_weekdays()?;
            self.expect(")")?;
            return Ok(days);
        }
        let mut days = vec![self.parse_weekday()?];
        while self.accept("|") {
            days.push(self.parse_weekday()?);
        }
        Ok(days)
    }

    fn parse_weekday(&mut self) -> Result<Weekday> {
        let token = self.next()?;
        match &token {
            Token::Ident(name) => weekday_from_name(name),
            _ => None,
        }
        .ok_or_else(|| self.error(format!("expected a weekday, got '{token}'")))
    }

    fn parse_operand_chain(&mut self) -> Result<Node> {
        let first = self.parse_primary()?;
        self.parse_operations(first)
    }

    /// Parse a left-associative chain of `<operator> <primary>`.
    fn parse_operations(&mut self, mut left: Node) -> Result<Node> {
        while let Some(operator) = self.peek().and_then(Operator::from_token) {
            self.position += 1;
            let right = self.parse_primary()?;
            left = Node::Operation(Box::new(left), operator, Box::new(right));
        }
        Ok(left)
    }

    fn parse_primary(&mut self) -> Result<Node> {
        match self.next()? {
            Token::Symbol("(") => {
                let inner = self.parse_operand_chain()?;
                self.expect(")")?;
                Ok(inner)
            }
            Token::Symbol("[") => {
                let name = match self.next()? {
                    Token::Ident(name) => name,
                    token => {
                        return Err(self.error(format!("expected a function name, got '{token}'")))
                    }
                };
                self.expect("]")?;
                if !functions::is_registered(&name) {
                    let known = functions::registered_functions().join(", ");
                    return Err(self.error(format!("unknown function [{name}]; known: {known}")));
                }
                Ok(Node::Function(name))
            }
            Token::Symbol("*") => Ok(Node::AllWeekdays(self.parse_weekday()?)),
            Token::Ident(name) => weekday_from_name(&name)
                .map(Node::Weekday)
                .ok_or_else(|| self.error(format!("unexpected identifier '{name}'"))),
            Token::Number(value) => {
                // either a mask `month-day` or a plain number operand
                if let [Token::Symbol("-"), Token::Number(day), ..] = self.tokens[self.position..] {
                    self.position += 2;
                    return Ok(Node::Mask(value, day));
                }
                Ok(Node::Number(value))
            }
            token => Err(self.error(format!("unexpected token '{token}'"))),
        }
    }
}

// ---------------------------------------------------------------------------
// Evaluation
// ---------------------------------------------------------------------------

enum Value {
    Dates(Vec<NaiveDate>),
    Number(u32),
    Weekday(Weekday),
}

struct Evaluator<'a> {
    source: &'a str,
    year: i32,
    calendar: Calendar,
    /// Input date of an observed rule.
    current: Option<NaiveDate>,
}

impl Evaluator<'_> {
    fn error(&self, message: &str) -> Error {
        Error::RuleEvaluation {
            rule: self.source.to_owned(),
            message: message.to_owned(),
        }
    }

    fn dates(&self, node: &Node) -> Result<Vec<NaiveDate>> {
        match self.eval(node)? {
            Value::Dates(dates) => Ok(dates),
            _ => Err(self.error("a date is expected")),
        }
    }

    fn eval(&self, node: &Node) -> Result<Value> {
        Ok(match node {
            Node::Number(value) => Value::Number(*value),
            Node::Weekday(day) => Value::Weekday(*day),
            Node::Mask(month, day) => {
                Value::Dates(vec![self.calendar.to_gregorian(self.year, *month, *day)?])
            }
            Node::Function(name) => Value::Dates(functions::call(name, self.year)?),
            Node::AllWeekdays(day) => Value::Dates(self.all_weekdays(*day)?),
            Node::Current => Value::Dates(self.current.into_iter().collect()),
            Node::Operation(left, operator, right) => {
                let dates = self.dates(left)?;
                let shift: Box<dyn Fn(NaiveDate) -> Result<NaiveDate>> =
                    match (operator, self.eval(right)?) {
                        (Operator::Plus, Value::Number(n)) => {
                            Box::new(move |d| add_days(d, n.into()))
                        }
                        (Operator::Minus, Value::Number(n)) => {
                            Box::new(move |d| add_days(d, -i64::from(n)))
                        }
                        (Operator::Next, Value::Weekday(w)) => {
                            Box::new(move |d| add_days(d, days_between(d.weekday(), w)))
                        }
                        (Operator::Previous, Value::Weekday(w)) => {
                            Box::new(move |d| add_days(d, -days_between(w, d.weekday())))
                        }
                        (Operator::Plus | Operator::Minus, _) => {
                            return Err(self.error("operators '+' and '-' expect a number"))
                        }
                        (Operator::Next | Operator::Previous, _) => {
                            return Err(self.error("operators '>>' and '<<' expect a weekday"))
                        }
                    };
                Value::Dates(dates.into_iter().map(shift).collect::<Result<_>>()?)
            }
        })
    }

    fn all_weekdays(&self, day: Weekday) -> Result<Vec<NaiveDate>> {
        let mut result = Vec::new();
        let mut d = self.calendar.to_gregorian(self.year, 1, 1)?;
        while self.calendar.year_of(d)? == self.year {
            if d.weekday() == day {
                result.push(d);
            }
            d = add_days(d, 1)?;
        }
        Ok(result)
    }
}

/// Days from a weekday to the next `to`, 0 when they are the same.
fn days_between(from: Weekday, to: Weekday) -> i64 {
    i64::from((to.num_days_from_monday() + 7 - from.num_days_from_monday()) % 7)
}

/// A compiled `RuleDate`.
#[derive(Debug, Clone)]
pub struct DateRule {
    source: String,
    expression: Node,
}

impl DateRule {
    pub fn parse(source: &str) -> Result<Self> {
        Ok(DateRule {
            source: source.to_owned(),
            expression: Parser::new(source)?.parse_date_script()?,
        })
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// The named computed date the rule starts from, if any.
    pub(crate) fn function(&self) -> Option<&str> {
        let mut node = &self.expression;
        // operations only accept a date on their left
        while let Node::Operation(left, ..) = node {
            node = left;
        }
        match node {
            Node::Function(name) => Some(name),
            _ => None,
        }
    }

    /// Gregorian dates of the rule for a year expressed in `calendar` (e.g.
    /// the Hijri year when the period uses the Hijri calendar).
    pub fn evaluate(&self, year: i32, calendar: Calendar) -> Result<Vec<NaiveDate>> {
        Evaluator {
            source: &self.source,
            year,
            calendar,
            current: None,
        }
        .dates(&self.expression)
    }
}

/// A compiled `RuleObserved` (or `RuleDuration`).
///
/// Each clause (`? (SATURDAY | SUNDAY) : >> MONDAY`) applies its expression
/// when the input date falls on one of the listed weekdays; the first matching
/// clause wins, and the date is returned unchanged when none matches.
#[derive(Debug, Clone)]
pub struct ObservedRule {
    source: String,
    clauses: Vec<Clause>,
}

impl ObservedRule {
    pub fn parse(source: &str) -> Result<Self> {
        Ok(ObservedRule {
            source: source.to_owned(),
            clauses: Parser::new(source)?.parse_observed_script()?,
        })
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn evaluate(&self, d: NaiveDate) -> Result<NaiveDate> {
        let matches = |clause: &&Clause| match &clause.condition {
            Some(days) => days.contains(&d.weekday()),
            None => true,
        };
        let Some(clause) = self.clauses.iter().find(matches) else {
            return Ok(d);
        };
        let evaluator = Evaluator {
            source: &self.source,
            year: d.year(),
            calendar: Calendar::Gregorian,
            current: Some(d),
        };
        // operations map one input date to exactly one date
        Ok(evaluator.dates(&clause.expression)?[0])
    }
}
