//! Static CLI descriptions shared by selected business crates and management.
//! Every current command has a literal head and at most two trailing values.
use std::{collections::BTreeSet, net::Ipv4Addr};

pub type Output = Result<String, String>;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Any,
    Exec,
    Config,
    Interface,
}
impl Mode {
    fn accepts(self, active: Self) -> bool {
        self == Self::Any || self == active || (self == Self::Config && active == Self::Interface)
    }
}
#[derive(Clone, Copy)]
pub enum Param {
    Text(&'static str),
    Interface(fn(&str) -> Result<(), &'static str>),
    Integer(&'static str, u64, u64),
    Address,
    Cidr,
    Prefix,
    Choice(&'static [&'static str]),
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Value<'a> {
    Text(&'a str),
    Interface(&'a str),
    Integer(u64),
    Address(Ipv4Addr),
    Cidr(Ipv4Addr, u8),
    Prefix(Ipv4Addr, u8),
    Choice(&'static str),
}
impl Param {
    fn label(self) -> String {
        match self {
            Self::Text(name) => name.into(),
            Self::Interface(_) => "NAME".into(),
            Self::Integer(name, lo, hi) => format!("{name}<{lo}..{hi}>"),
            Self::Address => "GATEWAY".into(),
            Self::Cidr => "IPv4/LEN".into(),
            Self::Prefix => "PREFIX".into(),
            Self::Choice(list) => list.join("|"),
        }
    }
    fn parse(self, s: &str) -> Result<Value<'_>, String> {
        Ok(match self {
            Self::Text(_) => Value::Text(s),
            Self::Interface(check) => {
                check(s)?;
                Value::Interface(s)
            }
            Self::Integer(name, lo, hi) => Value::Integer(
                s.parse()
                    .ok()
                    .filter(|v| (lo..=hi).contains(v))
                    .ok_or_else(|| format!("invalid {name}, expected {lo}..{hi}"))?,
            ),
            Self::Address => Value::Address(s.parse().map_err(|_| "invalid gateway")?),
            Self::Choice(list) => Value::Choice(
                list.iter()
                    .find(|&&v| v == s)
                    .ok_or_else(|| format!("expected {}", self.label()))?,
            ),
            Self::Cidr | Self::Prefix => {
                let (ip, len) = s.split_once('/').ok_or("expected IPv4/LEN")?;
                let ip = ip.parse().map_err(|_| "invalid IPv4 address")?;
                let len = len.parse().map_err(|_| "invalid prefix length")?;
                if len > 32 {
                    return Err("IPv4 prefix length exceeds 32".into());
                }
                if matches!(self, Self::Prefix) {
                    Value::Prefix(ip, len)
                } else {
                    Value::Cidr(ip, len)
                }
            }
        })
    }
}
#[derive(Clone, Copy)]
pub struct Command<H> {
    mode: Mode,
    words: &'static [&'static str],
    params: &'static [Param],
    optional: bool,
    help: &'static str,
    handler: H,
}
impl<H> Command<H> {
    pub const fn new(
        mode: Mode,
        words: &'static [&'static str],
        params: &'static [Param],
        help: &'static str,
        handler: H,
    ) -> Self {
        Self {
            mode,
            words,
            params,
            optional: false,
            help,
            handler,
        }
    }
    pub const fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
    fn syntax(&self) -> String {
        let mut s = self.words.join(" ");
        for (i, p) in self.params.iter().enumerate() {
            s.push(' ');
            if self.optional && i + 1 == self.params.len() {
                s.push_str(&format!("[{}]", p.label()))
            } else {
                s.push_str(&p.label())
            }
        }
        s
    }
}
/// Arity buckets hold indices, never independent syntax or handler copies.
pub struct Registry<H> {
    commands: Vec<Command<H>>,
    by_len: Vec<Vec<usize>>,
}
impl<H: Copy> Default for Registry<H> {
    fn default() -> Self {
        Self {
            commands: Vec::new(),
            by_len: Vec::new(),
        }
    }
}
impl<H: Copy> Registry<H> {
    pub fn register<T: Copy>(
        &mut self,
        commands: &[Command<T>],
        bind: impl Fn(T) -> H,
    ) -> Result<(), String> {
        let mut pending = Vec::new();
        for &Command {
            mode,
            words,
            params,
            optional,
            help,
            handler,
        } in commands
        {
            let c = Command {
                mode,
                words,
                params,
                optional,
                help,
                handler: bind(handler),
            };
            if words.is_empty()
                || words
                    .iter()
                    .any(|w| w.is_empty() || w.contains(char::is_whitespace))
                || params.len() > 2
                || (optional && params.is_empty())
            {
                return Err("invalid command declaration".into());
            }
            if self
                .commands
                .iter()
                .chain(&pending)
                .any(|old| old.words == words && (old.mode.accepts(mode) || mode.accepts(old.mode)))
            {
                return Err(format!("duplicate or ambiguous command {}", c.syntax()));
            }
            pending.push(c);
        }
        for c in pending {
            let max = c.words.len() + c.params.len();
            if self.by_len.len() <= max {
                self.by_len.resize_with(max + 1, Vec::new);
            }
            // Include missing arguments so a literal like "rollback to" wins
            // over the shorter head with an optional value.
            for len in c.words.len()..=max {
                self.by_len[len].push(self.commands.len());
            }
            self.commands.push(c);
        }
        for bucket in &mut self.by_len {
            bucket.sort_by_key(|&i| std::cmp::Reverse(self.commands[i].words.len()));
        }
        Ok(())
    }
    pub fn help(&self, mode: Mode) -> String {
        self.commands
            .iter()
            .filter(|c| c.mode.accepts(mode))
            .map(|c| format!("{}  {}", c.syntax(), c.help))
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn complete(&self, mode: Mode, input: &str) -> String {
        let mut words: Vec<_> = input.split_whitespace().collect();
        let part = if input.ends_with(char::is_whitespace) {
            ""
        } else {
            words.pop().unwrap_or("")
        };
        let mut result = BTreeSet::new();
        for c in self.commands.iter().filter(|c| c.mode.accepts(mode)) {
            let n = c.words.len().min(words.len());
            if words[..n] != c.words[..n] {
                continue;
            }
            if let Some(word) = c.words.get(n) {
                if word.starts_with(part) {
                    result.insert(word.to_string());
                }
                continue;
            }
            let args = &words[n..];
            if args.len() > c.params.len()
                || args.iter().zip(c.params).any(|(s, p)| p.parse(s).is_err())
            {
                continue;
            }
            if let Some(p) = c.params.get(args.len()) {
                if let Param::Choice(list) = p {
                    result.extend(
                        list.iter()
                            .filter(|v| v.starts_with(part))
                            .map(|v| v.to_string()),
                    );
                } else {
                    result.insert(format!("<{}>", p.label()));
                }
            }
            if part.is_empty() && args.len() >= c.params.len() - usize::from(c.optional) {
                result.insert("<cr>".into());
            }
        }
        if !part.is_empty() && result.iter().any(|s| !s.starts_with('<')) {
            result.retain(|s| !s.starts_with('<'));
        }
        result.into_iter().collect::<Vec<_>>().join("\n")
    }
    pub fn resolve(&self, mode: Mode, words: &[&str]) -> Result<&Command<H>, String> {
        // Prefer literal keywords to values (e.g. "show interface status").
        if let Some(bucket) = self.by_len.get(words.len()) {
            for &index in bucket {
                let c = &self.commands[index];
                if c.mode.accepts(mode) && words.starts_with(c.words) {
                    return Ok(c);
                }
            }
        }
        Err(self.diagnostic(mode, words))
    }

    fn diagnostic(&self, mode: Mode, words: &[&str]) -> String {
        let mut inactive = None;
        let mut missing = false;
        for c in &self.commands {
            if !c.mode.accepts(mode) {
                if words.starts_with(c.words) {
                    inactive = Some(c.mode)
                }
            } else if c.words.starts_with(words) {
                missing = true;
            }
        }

        if missing {
            format!(
                "expected {}",
                self.complete(mode, &format!("{} ", words.join(" ")))
                    .replace('\n', " or ")
            )
        } else if let Some(required) = inactive {
            match (mode, required) {
                (_, Mode::Exec) => "candidate already open",
                (Mode::Config, Mode::Interface) => "select interface first",
                _ => "configure terminal first",
            }
            .into()
        } else {
            "unknown command or arguments, use help".into()
        }
    }
}
impl<H: Copy> Command<H> {
    pub fn validate<'a>(&self, words: &[&'a str]) -> Result<(H, Vec<Value<'a>>), String> {
        let args = words.strip_prefix(self.words).ok_or("command mismatch")?;
        if args.len() > self.params.len() {
            return Err("unexpected argument".into());
        }
        let mut values = Vec::with_capacity(args.len());
        for (i, p) in self.params.iter().enumerate() {
            if let Some(s) = args.get(i) {
                values.push(p.parse(s)?)
            } else if !self.optional || i + 1 != self.params.len() {
                return Err(format!("expected {}", p.label()));
            }
        }
        Ok((self.handler, values))
    }
}
pub fn timed<T>(ns: &mut u64, f: impl FnOnce() -> T) -> T {
    let start = std::time::Instant::now();
    let value = f();
    *ns += start.elapsed().as_nanos() as u64;
    value
}

#[cfg(test)]
mod tests {
    use super::*;
    use Mode::*;
    const ADD: Command<u8> = Command::new(
        Config,
        &["add"],
        &[Param::Prefix, Param::Address],
        "route",
        1,
    );
    const FLAG: Command<u8> = Command::new(
        Interface,
        &["set"],
        &[Param::Choice(&["on", "off"])],
        "toggle",
        2,
    )
    .optional();
    #[test]
    fn duplicate_and_ambiguous_registration_is_atomic() {
        let mut r = Registry::default();
        assert!(r.register(&[ADD, ADD], |v| v).is_err());
        assert!(r.help(Config).is_empty());
        r.register(&[FLAG], |v| v).unwrap();
        let overlap = Command::new(Any, &["set"], &[Param::Text("value")], "text", 3);
        assert!(r.register(&[overlap], |v| v).is_err());
        assert!(r.resolve(Exec, &["set"]).is_err());
    }
    #[test]
    fn typed_and_missing() {
        let mut r = Registry::default();
        r.register(&[ADD, FLAG], |v| v).unwrap();
        let args = ["add", "10.0.0.0/8", "192.0.2.1"];
        assert_eq!(
            r.resolve(Interface, &args).unwrap().validate(&args),
            Ok((
                1,
                vec![
                    Value::Prefix([10, 0, 0, 0].into(), 8),
                    Value::Address([192, 0, 2, 1].into())
                ]
            ))
        );
        for bad in [
            ["add", "0/0", "x"],
            ["add", "1.2.3.4/33", "1.2.3.4"],
            ["add", "1.2.3.4/32", "a"],
        ] {
            assert!(ADD.validate(&bad).is_err())
        }
        assert_eq!(ADD.validate(&args[..2]).unwrap_err(), "expected GATEWAY");
        assert_eq!(FLAG.validate(&["set"]), Ok((2, vec![])));
        assert_eq!(
            FLAG.validate(&["set", "on"]),
            Ok((2, vec![Value::Choice("on")]))
        );
        assert!(FLAG.validate(&["set", "o"]).is_err());
        assert_eq!(Param::Text("label").parse("abc"), Ok(Value::Text("abc")));
    }
    #[test]
    fn help_completion_and_limits() {
        let mut r = Registry::default();
        r.register(&[ADD, FLAG], |v| v).unwrap();
        assert_eq!(r.complete(Interface, "set o"), "off\non");
        assert_eq!(r.complete(Config, "set o"), "");
        assert_eq!(r.complete(Config, "add 1.2.3.4/24 "), "<GATEWAY>");
        assert_eq!(r.complete(Config, "add 1.2.3.4/36 "), "");
        assert!(r.help(Interface).contains("set [on|off]"));
        let n = Param::Integer("n", 68, 65535);
        for s in ["67", "65536", "-1", "x"] {
            assert!(n.parse(s).is_err())
        }
        for s in ["68", "65535"] {
            assert!(n.parse(s).is_ok())
        }
    }
}
