//! Rotation files: an optional opener, then a priority list with conditions.
use crate::class::{Buff, Class, Skill};
use crate::config::{in_file, read_text};
use crate::library::{Library, DEFAULT};
use std::fmt;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Cast(Skill),
    /// Whichever step of the main chain comes next.
    Chain,
    /// Cast nothing while the condition holds.
    Wait,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Var {
    Time,
    Remaining,
    Mp,
    MpPct,
    TargetHp,
    Chain,
    ChainRemains,
    Up(Buff),
    Remains(Buff),
    Stacks(Buff),
    Ready(Skill),
    Cooldown(Skill),
    Casts(Skill),
    Uses(Skill),
    Last(Skill),
}
impl Var {
    /// A state such as `wish.up`, not a number.
    fn is_yes_no(self) -> bool {
        matches!(self, Var::Up(_) | Var::Ready(_) | Var::Last(_))
    }
    /// The skill it asks about, if any.
    pub fn skill(self, c: &Class) -> Option<Skill> {
        match self {
            Var::Up(b) | Var::Remains(b) | Var::Stacks(b) => c.buffs[b].from,
            Var::Ready(s) | Var::Cooldown(s) | Var::Casts(s) | Var::Uses(s) | Var::Last(s) => Some(s),
            _ => None,
        }
    }
    /// As written in a rotation file.
    fn text(self, c: &Class) -> String {
        let (buff, skill) = (|b: Buff| &c.buffs[b].name, |s: Skill| &c.skills[s].name);
        match self {
            Var::Time => "time".into(),
            Var::Remaining => "remaining".into(),
            Var::Mp => "mp".into(),
            Var::MpPct => "mp_pct".into(),
            Var::TargetHp => "target_hp".into(),
            Var::Chain => "chain".into(),
            Var::ChainRemains => "chain.remains".into(),
            Var::Up(b) => format!("{}.up", buff(b)),
            Var::Remains(b) => format!("{}.remains", buff(b)),
            Var::Stacks(b) => format!("{}.stacks", buff(b)),
            Var::Uses(s) => format!("{}.uses", skill(s)),
            Var::Ready(s) => format!("{}.ready", skill(s)),
            Var::Cooldown(s) => format!("{}.cooldown", skill(s)),
            Var::Casts(s) => format!("{}.casts", skill(s)),
            Var::Last(s) => format!("{}.last", skill(s)),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    Or,
    And,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    Add,
    Sub,
    Mul,
    Div,
}
/// Loosest first: a level is split before the ones below it.
const LEVELS: [&[(&str, Op)]; 5] = [
    &[("or", Op::Or)],
    &[("and", Op::And)],
    &[("<=", Op::Le), (">=", Op::Ge), ("<", Op::Lt), (">", Op::Gt), ("==", Op::Eq), ("!=", Op::Ne)],
    &[("+", Op::Add), ("-", Op::Sub)],
    &[("*", Op::Mul), ("/", Op::Div)],
];
#[derive(Clone, Debug)]
pub enum Expr {
    Num(f64),
    Var(Var),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
}
impl Expr {
    /// As written in a rotation file, with brackets around everything inside, needed or not.
    pub fn text(&self, c: &Class) -> String {
        let part = |e: &Expr| if matches!(e, Expr::Bin(..)) { format!("({})", e.text(c)) } else { e.text(c) };
        match self {
            Expr::Num(x) => x.to_string(),
            Expr::Var(v) => v.text(c),
            Expr::Not(e) => format!("not {}", part(e)),
            Expr::Neg(e) => format!("-{}", part(e)),
            Expr::Bin(op, l, r) => {
                let word = LEVELS.concat().iter().find(|x| x.1 == *op).unwrap().0;
                format!("{} {word} {}", part(l), part(r))
            }
        }
    }
    /// Yes/no (true) or a number (false)? An error if the two are mixed up anywhere inside.
    fn is_yes_no(&self, c: &Class) -> Result<bool, String> {
        Ok(match self {
            Expr::Num(_) => false,
            Expr::Var(v) => v.is_yes_no(),
            Expr::Not(e) => e.must_be(true, c)?,
            Expr::Neg(e) => e.must_be(false, c)?,
            Expr::Bin(Op::Or | Op::And, l, r) => l.must_be(true, c)? && r.must_be(true, c)?,
            Expr::Bin(op, l, r) => {
                l.must_be(false, c)?;
                r.must_be(false, c)?;
                !matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div)
            }
        })
    }
    fn must_be(&self, yes_no: bool, c: &Class) -> Result<bool, String> {
        match (self.is_yes_no(c)?, yes_no) {
            (false, true) => {
                let me = self.text(c);
                let example = if let Expr::Num(x) = self { format!("time < {x}") } else { format!("{me} < 3") };
                Err(format!("'{me}' is a number, not a yes/no condition; did you forget to compare it, as in `{example}`?"))
            }
            (true, false) => {
                let me = self.text(c);
                Err(format!("'{me}' is yes or no, not a number; write `{me}` or `not {me}`"))
            }
            (x, _) => Ok(x),
        }
    }
    /// Every name in it.
    pub fn vars(&self) -> Vec<Var> {
        match self {
            Expr::Num(_) => vec![],
            Expr::Var(v) => vec![*v],
            Expr::Not(e) | Expr::Neg(e) => e.vars(),
            Expr::Bin(_, l, r) => [l.vars(), r.vars()].concat(),
        }
    }
    pub fn eval(&self, get: &dyn Fn(Var) -> f64) -> f64 {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        match self {
            Expr::Num(x) => *x,
            Expr::Var(v) => get(*v),
            Expr::Not(e) => b(e.eval(get) == 0.0),
            Expr::Neg(e) => -e.eval(get),
            Expr::Bin(Op::Or, l, r) => b(l.eval(get) != 0.0 || r.eval(get) != 0.0),
            Expr::Bin(Op::And, l, r) => b(l.eval(get) != 0.0 && r.eval(get) != 0.0),
            Expr::Bin(op, l, r) => {
                let (l, r) = (l.eval(get), r.eval(get));
                match op {
                    Op::Lt => b(l < r),
                    Op::Le => b(l <= r),
                    Op::Gt => b(l > r),
                    Op::Ge => b(l >= r),
                    Op::Eq => b(l == r),
                    Op::Ne => b(l != r),
                    Op::Add => l + r,
                    Op::Sub => l - r,
                    Op::Mul => l * r,
                    Op::Div => l / r,
                    Op::Or | Op::And => unreachable!(),
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Word(String),
    Sym(&'static str),
}
impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Tok::Num(x) => write!(f, "{x}"),
            Tok::Word(w) => write!(f, "{w}"),
            Tok::Sym(s) => write!(f, "{s}"),
        }
    }
}
/// Longer conditions would use up the stack.
const LONGEST: usize = 200;
fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = vec![];
    'next: while i < c.len() {
        if c[i].is_whitespace() {
            i += 1;
        } else if c[i].is_ascii_digit() {
            let j = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            let t: String = c[j..i].iter().collect();
            out.push(Tok::Num(t.parse().map_err(|_| format!("bad number {t}"))?));
        } else if c[i].is_ascii_alphabetic() {
            let j = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_' || c[i] == '.') {
                i += 1;
            }
            out.push(Tok::Word(c[j..i].iter().collect()));
        } else {
            for sym in ["<=", ">=", "==", "!=", "<", ">", "+", "-", "*", "/", "(", ")"] {
                if c[i..].iter().take(sym.len()).copied().eq(sym.chars()) {
                    out.push(Tok::Sym(sym));
                    i += sym.len();
                    continue 'next;
                }
            }
            return Err(format!("unexpected '{}'", c[i]));
        }
    }
    if out.len() > LONGEST {
        return Err(format!("the condition has {} words and signs, at most {LONGEST} fit; split it over several lines", out.len()));
    }
    Ok(out)
}
struct Parser<'a> {
    class: &'a Class,
    t: Vec<Tok>,
    i: usize,
}
impl Parser<'_> {
    fn op(&mut self, table: &[(&str, Op)]) -> Option<Op> {
        let name = match self.t.get(self.i)? {
            Tok::Word(w) => w.as_str(),
            Tok::Sym(s) => s,
            _ => return None,
        };
        let o = table.iter().find(|x| x.0 == name)?.1;
        self.i += 1;
        Some(o)
    }
    fn level(&mut self, n: usize) -> Result<Expr, String> {
        if n == LEVELS.len() {
            return self.atom();
        }
        if n == 2 && self.t.get(self.i) == Some(&Tok::Word("not".into())) {
            self.i += 1;
            return Ok(Expr::Not(Box::new(self.level(2)?)));
        }
        let mut l = self.level(n + 1)?;
        while let Some(o) = self.op(LEVELS[n]) {
            // "and not x" and "or not x" go back through the "not" level.
            let r = self.level(n + 1)?;
            l = Expr::Bin(o, Box::new(l), Box::new(r));
            if n == 2 {
                if self.op(LEVELS[2]).is_some() {
                    return Err("comparisons cannot be chained; join them with 'and'".into());
                }
                break;
            }
        }
        Ok(l)
    }
    fn atom(&mut self) -> Result<Expr, String> {
        let t = self.t.get(self.i).cloned().ok_or("the condition ends too early")?;
        self.i += 1;
        match t {
            Tok::Num(x) => Ok(Expr::Num(x)),
            Tok::Sym("-") => Ok(Expr::Neg(Box::new(self.atom()?))),
            Tok::Sym("(") => {
                let e = self.level(0)?;
                if self.t.get(self.i) != Some(&Tok::Sym(")")) {
                    return Err("missing )".into());
                }
                self.i += 1;
                Ok(e)
            }
            Tok::Word(w) => var(self.class, &w).map(Expr::Var),
            Tok::Sym(s) => Err(format!("unexpected '{s}'")),
        }
    }
}
fn var(c: &Class, w: &str) -> Result<Var, String> {
    let simple = match w {
        "time" => Some(Var::Time),
        "remaining" => Some(Var::Remaining),
        "mp" => Some(Var::Mp),
        "mp_pct" => Some(Var::MpPct),
        "target_hp" => Some(Var::TargetHp),
        "chain" => Some(Var::Chain),
        "chain.remains" => Some(Var::ChainRemains),
        _ => None,
    };
    if let Some(v) = simple {
        return Ok(v);
    }
    let (a, b) = w.split_once('.').ok_or(format!(
        "unknown name {w}; use time, remaining, mp, mp_pct, target_hp, chain or chain.remains, or a skill or buff with .up .remains .stacks .ready .cooldown .uses .casts or .last"
    ))?;
    let bad_skill = || format!("{w}: {a} is not a skill; use one of {}", list(c.skills.iter().map(|x| &x.name)));
    let bad_buff = || format!("{w}: {a} is not a buff or debuff; use one of {}", list(c.buffs.iter().map(|x| &x.name)));
    Ok(match b {
        "up" => Var::Up(c.buff(a).ok_or_else(bad_buff)?),
        "remains" => Var::Remains(c.buff(a).ok_or_else(bad_buff)?),
        "stacks" => Var::Stacks(c.buff(a).ok_or_else(bad_buff)?),
        "uses" => Var::Uses(c.skill(a).ok_or_else(bad_skill)?),
        "ready" => Var::Ready(c.skill(a).ok_or_else(bad_skill)?),
        "cooldown" => Var::Cooldown(c.skill(a).ok_or_else(bad_skill)?),
        "casts" => Var::Casts(c.skill(a).ok_or_else(bad_skill)?),
        "last" => Var::Last(c.skill(a).ok_or_else(bad_skill)?),
        _ => return Err(format!("{w}: use .up .remains .stacks .ready .cooldown .uses .casts or .last")),
    })
}
fn list<'a>(names: impl Iterator<Item = &'a String>) -> String {
    names.map(String::as_str).collect::<Vec<_>>().join(", ")
}
/// Reads a formula without asking whether it makes sense as a condition.
pub fn expr(class: &Class, s: &str) -> Result<Expr, String> {
    let mut p = Parser { class, t: lex(s)?, i: 0 };
    let e = p.level(0)?;
    match p.t.get(p.i) {
        None => Ok(e),
        Some(t) => Err(format!("unexpected '{t}' after the condition")),
    }
}

/// One line of a priority list.
#[derive(Clone)]
pub struct Line {
    pub action: Action,
    /// Pressed by a person, so it can come late. Everything else is held down or in the game's own Macro.
    pub by_hand: bool,
    pub cond: Option<Expr>,
}
#[derive(Clone)]
pub struct Rotation {
    pub name: String,
    /// The class it is for.
    pub class: String,
    /// Its file without folder and ending, to tell two of the same name apart.
    pub file: String,
    /// What a build must have besides every skill the rotation casts.
    pub requires: Vec<Need>,
    /// Skills it may cast but can do without: their lines are skipped.
    pub optional: Vec<Skill>,
    pub opener: Vec<Skill>,
    pub list: Vec<Line>,
}
/// One line of `requires:`.
#[derive(Clone, PartialEq, Debug)]
pub struct Need {
    pub skill: Skill,
    pub level: i64,
    pub specs: Vec<u8>,
}
#[derive(Clone, Copy, PartialEq)]
enum Section {
    Requires,
    Optional,
    Opener,
    Priority,
}
/// Reads `skill`, `skill level 10`, `skill spec 4 5` or `skill level 20 spec 4 5`.
fn need(c: &Class, l: &str) -> Result<Need, String> {
    let mut words = l.split_whitespace();
    let head = words.next().unwrap_or_default();
    let skill = first_or_skill(c, head).ok_or_else(|| unknown_skill(c, head, &first(c)))?;
    let def = &c.skills[skill];
    if def.leader != skill {
        return Err(format!("{head} comes with {}; name that one", c.skills[def.leader].name));
    }
    let mut need = Need { skill, level: 1, specs: vec![] };
    let mut in_specs = false;
    while let Some(w) = words.next() {
        match w {
            "level" => {
                let level = words.next().and_then(|x| x.parse().ok()).filter(|x| *x >= 1);
                need.level = level.ok_or_else(|| format!("level needs a number, as in `{head} level 16`"))?;
                in_specs = false;
            }
            "spec" if def.stigma => return Err(format!("{head} is a stigma; its bonuses come with its level, so write `{head} level 10`")),
            "spec" => in_specs = true,
            _ if in_specs => need.specs.push(w.parse().ok().filter(|x| (1..=5).contains(x)).ok_or(format!("{w} is not a specialisation from 1 to 5"))?),
            _ => return Err(format!("unexpected {w}; write `{head} level 16` or `{head} spec 4 5`")),
        }
    }
    if in_specs && need.specs.is_empty() {
        return Err(format!("spec needs numbers, as in `{head} spec 4 5`"));
    }
    Ok(need)
}
/// Skills that are only cast through their chain, so rotations do not name them: every step of the main one, the later steps of others.
fn chained(c: &Class) -> impl Iterator<Item = Skill> + '_ {
    c.chains.iter().flat_map(|x| &x.steps[usize::from(!x.main)..]).copied()
}
/// The name of the first skill of the main chain. Empty without such a chain.
fn first(c: &Class) -> String {
    c.main_chain().map_or(String::new(), |x| c.skills[x.steps[0]].name.clone())
}
/// A skill by its name. The main chain's name stands for its first skill.
fn first_or_skill(c: &Class, name: &str) -> Option<Skill> {
    c.main_chain().filter(|x| x.name == name).map(|x| x.steps[0]).or(c.skill(name))
}
/// `also` are names that work here besides those of skills.
fn unknown_skill(c: &Class, s: &str, also: &str) -> String {
    let own = c.skills.ids().filter(|k| !chained(c).any(|x| x == *k)).map(|k| c.skills[k].name.as_str());
    let names: Vec<_> = Some(also).filter(|x| !x.is_empty()).into_iter().chain(own).collect();
    format!("unknown skill {s}; use one of {}", names.join(", "))
}
fn action(c: &Class, s: &str) -> Result<Action, String> {
    if s == "wait" {
        return Ok(Action::Wait);
    }
    let skill = c.skill(s);
    for chain in &c.chains {
        let step = skill.and_then(|k| chain.steps.iter().position(|x| *x == k));
        match step {
            _ if chain.main && s == chain.name => return Ok(Action::Chain),
            Some(0) if chain.main => return Ok(Action::Chain),
            Some(1..) if chain.main => return Err(format!("use {}; it casts the next step by itself", chain.name)),
            Some(i @ 1..) => return Err(format!("use {}; it casts {} by itself", chain.name, c.skills[chain.steps[i]].label)),
            _ => {}
        }
    }
    let also = c.main_chain().map_or("wait".into(), |x| format!("wait, {}", x.name));
    Ok(Action::Cast(skill.ok_or_else(|| unknown_skill(c, s, &also))?))
}
/// What follows a word at the start, if that word is there and ends there.
fn after<'a>(l: &'a str, word: &str) -> Option<&'a str> {
    l.trim_start().strip_prefix(word).filter(|x| x.is_empty() || x.starts_with(|x: char| x.is_whitespace() || x == '('))
}
/// Splits `skill by hand if condition` into the skill, whether it is by hand, and the condition.
fn split<'a>(c: &Class, l: &'a str) -> Result<(&'a str, bool, Option<Expr>), String> {
    let Some((head, rest)) = l.split_once(char::is_whitespace) else { return Ok((l, false, None)) };
    let marked = after(rest, "by").and_then(|x| after(x, "hand"));
    let rest = marked.unwrap_or(rest).trim();
    if marked.is_some() && rest.is_empty() {
        return Ok((head, true, None));
    }
    let cond = after(rest, "if").ok_or(format!("only `if` and a condition can follow {head}, or `by hand` before them"))?;
    if cond.trim_end().ends_with("by hand") {
        return Err(format!("`by hand` goes before the condition: `{head} by hand if ...`"));
    }
    let e = expr(c, cond)?;
    e.must_be(true, c)?;
    Ok((head, marked.is_some(), Some(e)))
}
/// Errors list every bad line. `file` is the file's name without folder and ending.
pub fn parse(c: &Class, file: &str, text: &str) -> Result<Rotation, String> {
    let mut r = Rotation { name: file.into(), class: c.name.clone(), file: file.into(), requires: vec![], optional: vec![], opener: vec![], list: vec![] };
    let mut section = Section::Priority;
    let mut errors = vec![];
    for (n, raw) in text.lines().enumerate() {
        let l = raw.split('#').next().unwrap().trim();
        if let Err(e) = r.line(c, l, &mut section) {
            errors.push(format!("line {}: {e}", n + 1));
        }
    }
    if r.list.is_empty() && errors.is_empty() {
        errors.push("no priority lines".into());
    }
    for n in r.requires.iter().filter(|n| r.optional.contains(&n.skill)) {
        errors.push(format!("{} is both required and optional", c.skills[n.skill].name));
    }
    if errors.is_empty() {
        Ok(r)
    } else {
        Err(errors.join("\n"))
    }
}
impl Rotation {
    fn line(&mut self, c: &Class, l: &str, section: &mut Section) -> Result<(), String> {
        if l.is_empty() {
            return Ok(());
        }
        let header = match l {
            "requires:" => Some(Section::Requires),
            "optional:" => Some(Section::Optional),
            "opener:" => Some(Section::Opener),
            "priority:" => Some(Section::Priority),
            _ => None,
        };
        if let Some(x) = header {
            *section = x;
            return Ok(());
        }
        if let Some(x) = l.strip_prefix("class:").map(str::trim) {
            return if x == c.name { Ok(()) } else { Err(format!("this is for the class {x}, not {}", c.name)) };
        }
        if let Some(x) = l.strip_prefix("name:") {
            self.name = x.trim().into();
            return Ok(());
        }
        if *section == Section::Requires {
            self.requires.push(need(c, l)?);
            return Ok(());
        }
        if *section == Section::Optional {
            self.optional.push(c.skill(l).ok_or_else(|| unknown_skill(c, l, &first(c)))?);
            return Ok(());
        }
        let (head, by_hand, cond) = split(c, l)?;
        if *section == Section::Opener {
            if cond.is_some() {
                return Err("opener lines take no condition".into());
            }
            if by_hand {
                return Err("opener lines take no `by hand`; you know the opener by heart, so it is never late".into());
            }
            self.opener.push(first_or_skill(c, head).ok_or_else(|| unknown_skill(c, head, &first(c)))?);
            return Ok(());
        }
        let action = action(c, head)?;
        if action == Action::Wait && cond.is_none() {
            return Err("wait needs a condition, or nothing below it is ever cast".into());
        }
        if action == Action::Wait && by_hand {
            return Err("wait presses nothing, so it cannot be by hand".into());
        }
        self.list.push(Line { action, by_hand, cond });
        Ok(())
    }
    /// Whether late presses change anything.
    pub fn by_hand(&self) -> bool {
        self.list.iter().any(|l| l.by_hand)
    }
    /// Every skill the rotation can cast.
    pub fn skills(&self) -> Vec<Skill> {
        let l = self.list.iter().filter_map(|x| match x.action {
            Action::Cast(s) => Some(s),
            _ => None,
        });
        self.opener.iter().copied().chain(l).collect()
    }
}

/// The class a rotation file says it is for.
pub fn class_of(text: &str) -> Option<&str> {
    text.lines().find_map(|l| l.split('#').next().unwrap().trim().strip_prefix("class:")).map(str::trim)
}
pub fn load(library: &Library, p: &Path) -> Result<Rotation, String> {
    let file = p.file_stem().unwrap_or_default().to_string_lossy();
    let text = read_text(p)?;
    let named = class_of(&text);
    let c = library.class(named.unwrap_or(DEFAULT)).map_err(|e| in_file(p, &e))?;
    parse(c, &file, &text).map_err(|e| {
        let guessed = named.is_none() && library.names().len() > 1;
        in_file(p, &if guessed { format!("{e}\nit does not say its class, so it was read as one for the {}; add a line such as `class: {}`", c.label, c.name) } else { e })
    })
}
pub fn load_casts(c: &Class, p: &Path) -> Result<Vec<(f64, Skill)>, String> {
    parse_casts(c, &read_text(p)?).map_err(|e| in_file(p, &e))
}
/// One cast per line: seconds, then the skill. Lines starting with # are ignored.
pub fn parse_casts(c: &Class, t: &str) -> Result<Vec<(f64, Skill)>, String> {
    let (mut v, mut errors) = (vec![], vec![]);
    for (n, l) in t.lines().enumerate() {
        let l = l.split('#').next().unwrap().trim();
        let read = || {
            let (time, name) = l.split_once(char::is_whitespace).ok_or("expected \"<seconds> <skill>\"")?;
            let t = time.parse::<f64>().ok().filter(|t| t.is_finite() && *t >= 0.0).ok_or(format!("{time} is not a time of 0 or more seconds"))?;
            let name = name.trim();
            Ok::<_, String>((t, c.skill(name).ok_or_else(|| unknown_skill(c, name, &chained(c).map(|s| c.skills[s].name.as_str()).collect::<Vec<_>>().join(", ")))?))
        };
        match read() {
            _ if l.is_empty() => {}
            Ok(x) => v.push(x),
            Err(e) => errors.push(format!("line {}: {e}", n + 1)),
        }
    }
    if v.is_empty() && errors.is_empty() {
        errors.push("no casts".into());
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(v)
}
