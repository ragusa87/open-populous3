//! Script source to `cpscr` file, and back: the community editor's dialect (docs/specs/ai-scripts.md "Source language"),
//! compiled the way the shipped files look ("Writing scripts the way the originals look"). Our own levels' scripts are
//! written in it.

use crate::ast::{self, AssignOp, AstError, BinOp, Block, Cond, Stmt};
use crate::field::{Field, INTERNAL_VAR_NAMES, InternalVar, UserVar};
use crate::raw::{CODE_WORDS, FIELD_COUNT, RawField, RawScript, USER_VAR_COUNT};
use crate::token::{
    Arg, AttackType, CmpOp, CommandId, GuardType, OneShotType, ParamKind, TargetType, Team,
    TeamColor, TeamWild, VehicleType, word,
};
use std::fmt;

/// The format's version word.
const VERSION: u16 = 12;
/// What fills an unused field, type and value.
const UNUSED: i32 = 0x0303_0303;
const NAME_LENGTH: usize = 32;
const PERIODS: std::ops::RangeInclusive<i32> = 2..=8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceError {
    /// From 1.
    pub line: usize,
    pub what: String,
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.what)
    }
}

impl std::error::Error for SourceError {}

/// The source cut into words, each with its line; comments left out.
fn words(source: &str) -> Result<Vec<(usize, &str)>, SourceError> {
    const OPERATORS: [&str; 6] = ["==", "!=", ">=", "<=", "&&", "||"];
    const BREAKS: &[char] = &['{', '}', '(', ')', '=', '!', '<', '>', '&', '|'];
    let mut found = Vec::new();
    let (mut rest, mut line) = (source, 1);
    while let Some(c) = rest.chars().next() {
        let length = if c.is_whitespace() {
            line += usize::from(c == '\n');
            rest = &rest[c.len_utf8()..];
            continue;
        } else if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
            continue;
        } else if rest.starts_with("/*") {
            let end = rest.find("*/").ok_or(SourceError {
                line,
                what: "comment never closed".into(),
            })?;
            line += rest[..end].matches('\n').count();
            rest = &rest[end + 2..];
            continue;
        } else if OPERATORS.iter().any(|o| rest.starts_with(o)) {
            2
        } else if BREAKS.contains(&c) {
            1
        } else {
            let end = |c: char| c.is_whitespace() || c == '/' || BREAKS.contains(&c);
            // At least the word's first character: a lone `/` is a word nothing knows.
            rest.char_indices()
                .skip(1)
                .find(|&(_, c)| end(c))
                .map_or(rest.len(), |(at, _)| at)
        };
        found.push((line, &rest[..length]));
        rest = &rest[length..];
    }
    Ok(found)
}

struct Compiler<'a> {
    words: Vec<(usize, &'a str)>,
    at: usize,
    code: Vec<u16>,
    fields: Vec<Field>,
    vars: Vec<&'a str>,
}

type Compiled<T = ()> = Result<T, SourceError>;

impl<'a> Compiler<'a> {
    fn peek(&self) -> &'a str {
        self.words.get(self.at).map_or("", |w| w.1)
    }

    /// An error at the word just read.
    fn wrong<T>(&self, what: impl Into<String>) -> Compiled<T> {
        let last = self.at.saturating_sub(1).min(self.words.len().max(1) - 1);
        Err(SourceError {
            line: self.words.get(last).map_or(1, |w| w.0),
            what: what.into(),
        })
    }

    fn next(&mut self) -> Compiled<&'a str> {
        let w = self.peek();
        if w.is_empty() {
            return self.wrong("the script stops early");
        }
        self.at += 1;
        Ok(w)
    }

    fn expect(&mut self, wanted: &str) -> Compiled {
        match self.next()? {
            w if w == wanted => Ok(()),
            w => self.wrong(format!("`{wanted}` expected, not `{w}`")),
        }
    }

    /// The operand word of `field`, added to the table at its first use.
    fn field(&mut self, field: Field) -> Compiled<u16> {
        let at = match self.fields.iter().position(|f| *f == field) {
            Some(at) => at,
            None if self.fields.len() == FIELD_COUNT => {
                return self.wrong(format!("more than {FIELD_COUNT} different values"));
            }
            None => {
                self.fields.push(field);
                self.fields.len() - 1
            }
        };
        Ok(at as u16)
    }

    fn value(&mut self) -> Compiled<Field> {
        let w = self.next()?;
        if let Some(name) = w.strip_prefix('$') {
            if name.is_empty() || name.chars().count() > NAME_LENGTH {
                return self.wrong(format!("a name has 1 to {NAME_LENGTH} characters: `{w}`"));
            }
            let at = match self.vars.iter().position(|v| *v == name) {
                Some(at) => at,
                None if self.vars.len() == USER_VAR_COUNT => {
                    return self.wrong(format!("more than {USER_VAR_COUNT} variables"));
                }
                None => {
                    self.vars.push(name);
                    self.vars.len() - 1
                }
            };
            return Ok(Field::UserVar(UserVar(at as u8)));
        }
        if let Some(&(at, _)) = INTERNAL_VAR_NAMES.iter().find(|v| v.1 == w) {
            return Ok(Field::Internal(InternalVar(at)));
        }
        match w.parse() {
            Ok(n) => Ok(Field::Const(n)),
            Err(_) => self.wrong(format!(
                "a number, a $variable or an INT_ name expected, not `{w}`"
            )),
        }
    }

    fn operand(&mut self) -> Compiled {
        let field = self.value()?;
        let word = self.field(field)?;
        self.code.push(word);
        Ok(())
    }

    fn destination(&mut self) -> Compiled {
        match self.value()? {
            Field::Const(_) => self.wrong("a number cannot be changed"),
            Field::Internal(v) if !v.is_attribute() => {
                self.wrong("only $variables and INT_ATTR_ names can be changed")
            }
            field => {
                let word = self.field(field)?;
                self.code.push(word);
                Ok(())
            }
        }
    }

    fn block(&mut self) -> Compiled {
        self.expect("{")?;
        self.code.push(word::BEGIN);
        while self.peek() != "}" {
            self.statement()?;
        }
        self.expect("}")?;
        self.code.push(word::END);
        Ok(())
    }

    fn statement(&mut self) -> Compiled {
        match self.next()? {
            "DO" => self.call(),
            "EVERY" => self.every(),
            "IF" => {
                self.code.push(word::IF);
                self.condition()?;
                self.block()?;
                if self.peek() == "ELSE" {
                    self.next()?;
                    self.code.push(word::ELSE);
                    self.block()?;
                }
                self.expect("ENDIF")?;
                self.code.push(word::ENDIF);
                Ok(())
            }
            w @ ("SET" | "INCREMENT" | "DECREMENT" | "MULTIPLY" | "DIVIDE") => {
                let (code, operands) = match w {
                    "SET" => (word::SET, 1),
                    "INCREMENT" => (word::INCREMENT, 1),
                    "DECREMENT" => (word::DECREMENT, 1),
                    "MULTIPLY" => (word::MULTIPLY, 2),
                    _ => (word::DIVIDE, 2),
                };
                self.code.push(code);
                self.destination()?;
                (0..operands).try_for_each(|_| self.operand())
            }
            w => self.wrong(format!("no statement starts with `{w}`")),
        }
    }

    fn every(&mut self) -> Compiled {
        self.code.push(word::EVERY);
        match self.value()? {
            Field::Const(n) if PERIODS.contains(&n) && n.count_ones() == 1 => {
                let word = self.field(Field::Const(n - 1))?;
                self.code.push(word);
            }
            _ => return self.wrong("EVERY takes a power of two from 2 to 8192"),
        }
        if self.peek() != "{" {
            match self.value()? {
                Field::Const(n) => {
                    let word = self.field(Field::Const(n.saturating_sub(1)))?;
                    self.code.push(word);
                }
                _ => return self.wrong("EVERY's offset is a number"),
            }
        }
        self.block()
    }

    /// `( a == b && c > d || ... )`, joined from the left as in the shipped files. `&&` after `||` would then not mean what
    /// it does anywhere else: refused.
    fn condition(&mut self) -> Compiled {
        self.expect("(")?;
        let start = self.code.len();
        self.comparison()?;
        let mut either = false;
        while self.peek() != ")" {
            let join = match self.next()? {
                "&&" if either => {
                    return self
                        .wrong("`&&` after `||`: put it first, or use an IF inside another");
                }
                "&&" => word::AND,
                "||" => {
                    either = true;
                    word::OR
                }
                w => return self.wrong(format!("`&&`, `||` or `)` expected, not `{w}`")),
            };
            self.code.insert(start, join);
            self.comparison()?;
        }
        self.expect(")")
    }

    fn comparison(&mut self) -> Compiled {
        let at = self.code.len();
        self.operand()?;
        let op = match self.next()? {
            "==" => word::EQ,
            "!=" => word::NE,
            ">" => word::GT,
            "<" => word::LT,
            ">=" => word::GE,
            "<=" => word::LE,
            w => return self.wrong(format!("a comparison expected, not `{w}`")),
        };
        self.code.insert(at, op);
        self.operand()
    }

    fn call(&mut self) -> Compiled {
        let name = self.next()?;
        let Some(command) = CommandId::from_name(name) else {
            return self.wrong(format!("no command `{name}`"));
        };
        self.code.extend([word::DO, command.0]);
        for &kind in command.params() {
            self.argument(kind)?;
        }
        Ok(())
    }

    fn argument(&mut self, kind: ParamKind) -> Compiled {
        const TEAMS: &[(&str, u16)] = &[
            ("BLUE", word::BLUE),
            ("RED", word::RED),
            ("YELLOW", word::YELLOW),
            ("GREEN", word::GREEN),
        ];
        let (keywords, or_value): (&[(&str, u16)], bool) = match kind {
            ParamKind::Field => (&[], true),
            ParamKind::VarField => {
                return match self.value()? {
                    field @ Field::UserVar(_) => {
                        let word = self.field(field)?;
                        self.code.push(word);
                        Ok(())
                    }
                    _ => self.wrong("a $variable expected, to hold the answer"),
                };
            }
            ParamKind::OnOff => (&[("ON", word::ON), ("OFF", word::OFF)], false),
            ParamKind::Team => (TEAMS, true),
            ParamKind::TeamWild if self.peek() == "COUNT_WILD" => {
                (&[("COUNT_WILD", word::COUNT_WILD)], false)
            }
            ParamKind::TeamWild => (TEAMS, true),
            ParamKind::TargetType => (
                &[
                    ("ATTACK_MARKER", word::ATTACK_MARKER),
                    ("ATTACK_BUILDING", word::ATTACK_BUILDING),
                    ("ATTACK_PERSON", word::ATTACK_PERSON),
                ],
                false,
            ),
            ParamKind::AttackType => (
                &[
                    ("ATTACK_NORMAL", word::ATTACK_NORMAL),
                    ("ATTACK_BY_BOAT", word::ATTACK_BY_BOAT),
                    ("ATTACK_BY_BALLOON", word::ATTACK_BY_BALLOON),
                ],
                false,
            ),
            ParamKind::GuardType => (
                &[
                    ("GUARD_NORMAL", word::GUARD_NORMAL),
                    ("GUARD_WITH_GHOSTS", word::GUARD_WITH_GHOSTS),
                ],
                false,
            ),
            ParamKind::OneShotType => (
                &[
                    ("SPELL_TYPE", word::SPELL_TYPE),
                    ("BUILDING_TYPE", word::BUILDING_TYPE),
                ],
                false,
            ),
            ParamKind::VehicleType => (
                &[
                    ("BOAT_TYPE", word::BOAT_TYPE),
                    ("BALLOON_TYPE", word::BALLOON_TYPE),
                ],
                false,
            ),
        };
        if let Some(&(_, code)) = keywords.iter().find(|k| k.0 == self.peek()) {
            self.next()?;
            self.code.push(code);
            return Ok(());
        }
        if or_value {
            return self.operand();
        }
        let w = self.next()?;
        let names: Vec<&str> = keywords.iter().map(|k| k.0).collect();
        self.wrong(format!("{} expected, not `{w}`", names.join(" or ")))
    }
}

/// The script `source` describes. What follows `SCRIPT_END` is ignored, as in the original's compiler.
pub fn compile(source: &str) -> Result<RawScript, SourceError> {
    let mut c = Compiler {
        words: words(source)?,
        at: 0,
        code: vec![VERSION],
        fields: Vec::new(),
        vars: Vec::new(),
    };
    c.block()?;
    c.expect("SCRIPT_END")?;
    c.code.push(word::SCRIPT_END);
    if c.code.len() > CODE_WORDS {
        return c.wrong(format!("the script is too long: {} words", c.code.len()));
    }
    c.code.resize(CODE_WORDS, 0);
    let mut fields: Vec<RawField> = c.fields.into_iter().map(Field::encode).collect();
    fields.resize(
        FIELD_COUNT,
        RawField {
            ty: UNUSED as u32,
            value: UNUSED,
        },
    );
    Ok(RawScript {
        version: VERSION,
        code: c.code,
        fields,
        user_vars: [0; USER_VAR_COUNT],
    })
}

/// `raw` as source `compile` reads, its variables named by their number (their names are not in the file). An internal
/// variable without a known name is written `INT_<index>`, which does not compile.
pub fn print(raw: &RawScript) -> Result<String, AstError> {
    let mut out = String::from("{\n");
    print_block(&ast::parse_plain(raw)?.block, 1, &mut out);
    out.push_str("}\nSCRIPT_END\n");
    Ok(out)
}

fn field_source(f: Field) -> String {
    match f {
        Field::Const(n) => n.to_string(),
        Field::UserVar(v) => format!("$v{}", v.0),
        Field::Internal(v) => v.name().map_or(format!("INT_{}", v.0), str::to_string),
    }
}

fn team_source(t: Team) -> String {
    match t {
        Team::Color(TeamColor::Blue) => "BLUE".into(),
        Team::Color(TeamColor::Red) => "RED".into(),
        Team::Color(TeamColor::Yellow) => "YELLOW".into(),
        Team::Color(TeamColor::Green) => "GREEN".into(),
        Team::Field(f) => field_source(f),
    }
}

fn arg_source(a: Arg) -> String {
    match a {
        Arg::Field(f) => return field_source(f),
        Arg::VarField(v) => return field_source(Field::UserVar(v)),
        Arg::Team(t) | Arg::TeamWild(TeamWild::Team(t)) => return team_source(t),
        Arg::TeamWild(TeamWild::Wild) => "COUNT_WILD",
        Arg::OnOff(true) => "ON",
        Arg::OnOff(false) => "OFF",
        Arg::TargetType(TargetType::Marker) => "ATTACK_MARKER",
        Arg::TargetType(TargetType::Building) => "ATTACK_BUILDING",
        Arg::TargetType(TargetType::Person) => "ATTACK_PERSON",
        Arg::AttackType(AttackType::Normal) => "ATTACK_NORMAL",
        Arg::AttackType(AttackType::ByBoat) => "ATTACK_BY_BOAT",
        Arg::AttackType(AttackType::ByBalloon) => "ATTACK_BY_BALLOON",
        Arg::GuardType(GuardType::Normal) => "GUARD_NORMAL",
        Arg::GuardType(GuardType::WithGhosts) => "GUARD_WITH_GHOSTS",
        Arg::OneShotType(OneShotType::Spell) => "SPELL_TYPE",
        Arg::OneShotType(OneShotType::Building) => "BUILDING_TYPE",
        Arg::VehicleType(VehicleType::Boat) => "BOAT_TYPE",
        Arg::VehicleType(VehicleType::Balloon) => "BALLOON_TYPE",
    }
    .into()
}

/// The chain read from the left, as the shipped files nest it; a comparison group on the right, which none has, in
/// brackets.
fn cond_source(c: &Cond) -> String {
    let joined = |a: &Cond, join: &str, b: &Cond| {
        let right = match b {
            Cond::Cmp { .. } => cond_source(b),
            _ => format!("({})", cond_source(b)),
        };
        format!("{} {join} {right}", cond_source(a))
    };
    match c {
        Cond::Cmp { op, a, b } => {
            let op = match op {
                CmpOp::Eq => "==",
                CmpOp::Ne => "!=",
                CmpOp::Gt => ">",
                CmpOp::Lt => "<",
                CmpOp::Ge => ">=",
                CmpOp::Le => "<=",
            };
            format!("{} {op} {}", field_source(*a), field_source(*b))
        }
        Cond::And(a, b) => joined(a, "&&", b),
        Cond::Or(a, b) => joined(a, "||", b),
    }
}

fn print_block(block: &Block, depth: usize, out: &mut String) {
    let line = |out: &mut String, text: &str| {
        out.push_str(&"  ".repeat(depth));
        out.push_str(text);
        out.push('\n');
    };
    for stmt in &block.0 {
        match stmt {
            Stmt::Do(call) => {
                let mut words = vec!["DO".to_string(), call.id.name().to_string()];
                words.extend(call.args.iter().map(|&a| arg_source(a)));
                line(out, &words.join(" "));
            }
            Stmt::Every {
                period,
                offset,
                block,
            } => {
                let offset = offset.map_or(String::new(), |o| format!("{o} "));
                line(out, &format!("EVERY {period} {offset}{{"));
                print_block(block, depth + 1, out);
                line(out, "}");
            }
            Stmt::Assign { op, dest, src } => {
                let op = match op {
                    AssignOp::Set => "SET",
                    AssignOp::Increment => "INCREMENT",
                    AssignOp::Decrement => "DECREMENT",
                };
                let [dest, src] = [*dest, *src].map(field_source);
                line(out, &format!("{op} {dest} {src}"));
            }
            Stmt::AssignBinary { op, dest, a, b } => {
                let op = match op {
                    BinOp::Multiply => "MULTIPLY",
                    BinOp::Divide => "DIVIDE",
                };
                let [dest, a, b] = [*dest, *a, *b].map(field_source);
                line(out, &format!("{op} {dest} {a} {b}"));
            }
            Stmt::If { cond, then_, else_ } => {
                line(out, &format!("IF ({}) {{", cond_source(cond)));
                print_block(then_, depth + 1, out);
                if let Some(block) = else_ {
                    line(out, "} ELSE {");
                    print_block(block, depth + 1, out);
                }
                line(out, "} ENDIF");
            }
            Stmt::Flyby(_) => unreachable!("not folded by `parse_plain`"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{Call, parse};

    const SCRIPT: &str = "
// the shape every script has
{
  IF (INT_GAME_TURN == 0) {
    DO STATE_CONSTRUCT_BUILDING ON
    SET INT_ATTR_MAX_ATTACKS 999 /* as
    many as it likes */
    SET $attacks 0
  } ELSE {
    EVERY 256 12 {
      IF (INT_MY_NUM_PEOPLE > 30 && $attacks < 3 || INT_BLUE_PEOPLE <= 5) {
        DO ATTACK BLUE 10 ATTACK_BUILDING INT_NO_SPECIFIC_BUILDING 500 INT_NO_SPECIFIC_SPELL
          INT_NO_SPECIFIC_SPELL INT_NO_SPECIFIC_SPELL ATTACK_NORMAL 0 5 -1 -1
        INCREMENT $attacks 1
      } ENDIF
      DO COUNT_PEOPLE_IN_MARKER COUNT_WILD 3 4 $wild
      MULTIPLY $wild $wild 2
    }
  } ENDIF
}
SCRIPT_END
whatever";

    fn internal(name: &str) -> Field {
        Field::Internal(InternalVar(
            INTERNAL_VAR_NAMES.iter().find(|v| v.1 == name).unwrap().0,
        ))
    }

    #[test]
    fn a_script_reads_back_as_it_was_written() {
        let raw = compile(SCRIPT).unwrap();
        let read = RawScript::parse(&raw.to_bytes()).unwrap();
        assert_eq!(read, raw);
        let script = parse(&read).unwrap();
        let [Stmt::If { cond, then_, else_ }] = &script.block.0[..] else {
            panic!("{script:?}");
        };
        let turn_zero = Cond::Cmp {
            op: CmpOp::Eq,
            a: internal("INT_GAME_TURN"),
            b: Field::Const(0),
        };
        assert_eq!(*cond, turn_zero);
        assert_eq!(then_.0.len(), 3);
        let attacks = Field::UserVar(UserVar(0));
        assert_eq!(
            then_.0[2],
            Stmt::Assign {
                op: AssignOp::Set,
                dest: attacks,
                src: Field::Const(0)
            }
        );
        let [
            Stmt::Every {
                period: 256,
                offset: Some(12),
                block: Block(every),
            },
        ] = &else_.as_ref().unwrap().0[..]
        else {
            panic!("{else_:?}");
        };
        let Stmt::If { cond, then_, .. } = &every[0] else {
            panic!("{every:?}");
        };
        let cmp = |op, a, b| Box::new(Cond::Cmp { op, a, b });
        let both = Cond::And(
            cmp(CmpOp::Gt, internal("INT_MY_NUM_PEOPLE"), Field::Const(30)),
            cmp(CmpOp::Lt, attacks, Field::Const(3)),
        );
        let few = cmp(CmpOp::Le, internal("INT_BLUE_PEOPLE"), Field::Const(5));
        assert_eq!(*cond, Cond::Or(Box::new(both), few), "joined from the left");
        let Stmt::Do(Call { args, .. }) = &then_.0[0] else {
            panic!("{then_:?}");
        };
        assert_eq!(args.len(), 13);
        assert_eq!(args[0], Arg::Team(Team::Color(TeamColor::Blue)));
        assert_eq!(args[2], Arg::TargetType(TargetType::Building));
        assert_eq!(args[8], Arg::AttackType(AttackType::Normal));
        assert_eq!(args[12], Arg::Field(Field::Const(-1)));
        let Stmt::Do(Call { args, .. }) = &every[1] else {
            panic!("{every:?}");
        };
        assert_eq!(args[0], Arg::TeamWild(TeamWild::Wild));
        assert_eq!(args[3], Arg::VarField(UserVar(1)), "by order of first use");
    }

    #[test]
    fn a_printed_script_compiles_back_to_the_same_file() {
        let calls = "{ DO FLYBY_CREATE_NEW DO FLYBY_SET_EVENT_POS 1 2 3 4 DO FLYBY_START
            DO GUARD_AT_MARKER 1 2 3 4 5 GUARD_WITH_GHOSTS DO I_HAVE_ONE_SHOT BUILDING_TYPE 3 $x
            DO VEHICLE_PATROL 1 2 3 4 5 BALLOON_TYPE DO GIVE_ONE_SHOT 3 GREEN DO GIVE_ONE_SHOT 3 $x
            EVERY 2 { DIVIDE $x 3 $y DECREMENT INT_ATTR_EXPANSION -1 } } SCRIPT_END";
        for source in [SCRIPT, calls] {
            let raw = compile(source).unwrap();
            let printed = print(&raw).unwrap();
            assert_eq!(compile(&printed).unwrap(), raw, "{printed}");
        }
        let printed = print(&compile(SCRIPT).unwrap()).unwrap();
        assert!(printed.starts_with("{\n  IF (INT_GAME_TURN == 0) {\n    DO STATE_"));
        assert!(printed.contains("\n    EVERY 256 12 {\n"), "{printed}");
    }

    #[test]
    fn it_is_laid_out_as_the_shipped_files() {
        // The spec's worked example (ai-scripts.md "Code").
        let raw = compile(
            "{ IF (INT_GAME_TURN == 0) { DO SET_REINCARNATION OFF DO DELAY_MAIN_DRUM_TOWER SET $v0 0 } ENDIF } SCRIPT_END",
        )
        .unwrap();
        let start = [
            12, 1003, 1000, 1014, 0, 1, 1003, 1006, 1164, 1023, 1006, 1109, 1007, 2, 1, 1004, 1002,
            1004, 1019, 0,
        ];
        assert_eq!(raw.code[..start.len()], start);
        let field = |ty, value| RawField { ty, value };
        assert_eq!(raw.fields[..3], [field(2, 0), field(0, 0), field(1, 0)]);
        assert_eq!(raw.fields[3], field(0x0303_0303, 0x0303_0303), "unused");
        assert_eq!(raw.fields.len(), FIELD_COUNT);
        assert_eq!(raw.to_bytes().len(), crate::raw::DAT_SIZE);
    }

    #[test]
    fn a_mistake_is_told_with_its_line() {
        let told = |body: &str| {
            let e = compile(&format!("{{\n{body}\n}}\nSCRIPT_END")).unwrap_err();
            (e.line, e.what)
        };
        for (body, line, what) in [
            ("DO FLY ON", 2, "no command `FLY`"),
            ("\nDO STATE_DEFEND 1", 3, "ON or OFF expected, not `1`"),
            ("SET 3 4", 2, "a number cannot be changed"),
            ("SET INT_GAME_TURN 4", 2, "only $variables"),
            ("SET $a b", 2, "a number, a $variable or an INT_ name"),
            ("EVERY 100 { }", 2, "a power of two"),
            ("EVERY 64 $a { }", 2, "offset is a number"),
            ("IF ($a = 1) { } ENDIF", 2, "a comparison expected, not `=`"),
            ("IF ($a == 1) { }", 3, "`ENDIF` expected, not `}`"),
            (
                "IF ($a == 1 || $b == 1 && $c == 1) { } ENDIF",
                2,
                "`&&` after `||`",
            ),
            ("DO GET_MSG_ID 3", 2, "a $variable expected"),
            ("$a 3", 2, "no statement starts with `$a`"),
            ("SET $a / 2", 2, "not `/`"),
        ] {
            let (at, said) = told(body);
            assert!(said.contains(what), "{body}: {said}");
            assert_eq!(at, line, "{body}");
        }
        assert_eq!(compile("").unwrap_err().what, "the script stops early");
        assert_eq!(compile("{ /* ").unwrap_err().what, "comment never closed");
        assert!(compile("{ }").is_err(), "no SCRIPT_END");
    }

    #[test]
    fn the_file_s_limits_are_kept() {
        let vars: String = (0..=USER_VAR_COUNT)
            .map(|n| format!("SET $v{n} 0\n"))
            .collect();
        let values: String = (0..=FIELD_COUNT).map(|n| format!("SET $v {n}\n")).collect();
        let long = "SET $v 0\n".repeat(CODE_WORDS / 3);
        for (body, what) in [(vars, "variables"), (values, "values"), (long, "too long")] {
            let e = compile(&format!("{{ {body} }} SCRIPT_END")).unwrap_err();
            assert!(e.what.contains(what), "{e}");
        }
    }
}
