//! The workspace's one JSON reader, and the strict-field helpers built on it.
//!
//! Every fixture in the kit is parsed here. The reader is hand-written
//! because the repository's dependency rule is that the pinned set is the
//! set, and it is public because a second parser is worse than a public
//! module. Run refine-v040 measured the second parser: `ui-theme` read
//! tokens.json with `serde_json` and `ui_dioxus::node_plane::scene` read
//! orchestration.json with `serde_json`, so the gallery shipped two JSON
//! parsers and paid 57.4 KiB brotli for the one it did not need.
//!
//! Before that there were two copies of *this* reader as well, a private one
//! in `corpus.rs` and a `pub(crate) mod json` inside `resume.rs` that
//! `portfolio.rs` reached into as `crate::resume::json`. They were the same
//! 220 lines twice, apart from the error type they returned and one bug fix
//! that had landed in only one of them.
//!
//! One reader, six real callers: [`crate::corpus`], [`crate::resume`],
//! [`crate::portfolio`], [`crate::trajectory`] through the scene loader,
//! `ui_theme::tokens`, and `ui_dioxus::node_plane::scene`. Each maps
//! [`Syntax`] and [`Shape`] onto its own error enum, so a loader's errors
//! still name that loader's vocabulary.
//!
//! The reader is **total**: every path returns, none panics. Nesting is capped
//! at [`MAX_DEPTH`] because the parser is recursive and a stack overflow is an
//! abort rather than an `Err`.

/// A JSON syntax failure, with the byte it was noticed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Syntax {
    pub at: usize,
    pub what: &'static str,
}

/// A structural failure: the document parsed, but does not say what the
/// loader needs. Each loader maps this onto its own error enum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    NotAnObject {
        object: &'static str,
    },
    Missing {
        object: &'static str,
        field: &'static str,
    },
    WrongType {
        object: &'static str,
        field: &'static str,
        want: &'static str,
    },
    Unknown {
        object: &'static str,
        field: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Array(Vec<Json>),
    /// A Vec, not a map: key order is the document's, and these objects
    /// have a handful of keys, so linear lookup beats hashing.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// The object's fields in document order, or `None` if this is not an
    /// object. `ui_theme` walks the colour and motion tables with it; the
    /// loaders in this crate name their fields one at a time instead.
    pub fn entries(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Object(fields) => Some(fields.as_slice()),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn parse(src: &str) -> Result<Json, Syntax> {
        let bytes = src.as_bytes();
        let mut p = Parser {
            bytes,
            at: 0,
            depth: 0,
        };
        p.ws();
        let value = p.value()?;
        p.ws();
        if p.at != bytes.len() {
            return Err(p.err("trailing input"));
        }
        Ok(value)
    }
}

/// Reject any key the loader does not know. This is the whole point of the
/// module: a mistyped `"bulets"` must stop the load, not drop the bullets.
///
/// Every helper returns [`Shape`]; each loader's `From<Shape>` impl turns
/// it into that loader's own error at the `?`.
pub fn only(node: &Json, object: &'static str, allowed: &[&str]) -> Result<(), Shape> {
    let Json::Object(fields) = node else {
        return Err(Shape::NotAnObject { object });
    };
    for (key, _) in fields {
        if !allowed.contains(&key.as_str()) {
            return Err(Shape::Unknown {
                object,
                field: key.clone(),
            });
        }
    }
    Ok(())
}

pub fn field<'a>(
    node: &'a Json,
    object: &'static str,
    name: &'static str,
) -> Result<&'a Json, Shape> {
    node.get(name).ok_or(Shape::Missing {
        object,
        field: name,
    })
}

pub fn text(node: &Json, object: &'static str, name: &'static str) -> Result<String, Shape> {
    match field(node, object, name)? {
        Json::Str(s) => Ok(s.clone()),
        _ => Err(Shape::WrongType {
            object,
            field: name,
            want: "a string",
        }),
    }
}

/// A string that may be `null`. `null` means "genuinely absent", which the
/// portfolio renders as missing rather than as an empty row.
pub fn maybe_text(
    node: &Json,
    object: &'static str,
    name: &'static str,
) -> Result<Option<String>, Shape> {
    match field(node, object, name)? {
        Json::Str(s) => Ok(Some(s.clone())),
        Json::Null => Ok(None),
        _ => Err(Shape::WrongType {
            object,
            field: name,
            want: "a string or null",
        }),
    }
}

pub fn flag(node: &Json, object: &'static str, name: &'static str) -> Result<bool, Shape> {
    match field(node, object, name)? {
        Json::Bool(b) => Ok(*b),
        _ => Err(Shape::WrongType {
            object,
            field: name,
            want: "a boolean",
        }),
    }
}

pub fn array<'a>(
    node: &'a Json,
    object: &'static str,
    name: &'static str,
) -> Result<&'a [Json], Shape> {
    match field(node, object, name)? {
        Json::Array(items) => Ok(items.as_slice()),
        _ => Err(Shape::WrongType {
            object,
            field: name,
            want: "an array",
        }),
    }
}

pub fn strings(
    node: &Json,
    object: &'static str,
    name: &'static str,
) -> Result<Vec<String>, Shape> {
    let mut out = Vec::new();
    for item in array(node, object, name)? {
        match item {
            Json::Str(s) => out.push(s.clone()),
            _ => {
                return Err(Shape::WrongType {
                    object,
                    field: name,
                    want: "an array of strings",
                });
            }
        }
    }
    Ok(out)
}

/// A finite number. `ui_theme` reads millisecond durations with it and the
/// node-plane reads plate coordinates; both refuse a NaN rather than drawing
/// one. [`percent`] is the narrower reader for a 0..=100 share.
pub fn num(node: &Json, object: &'static str, name: &'static str) -> Result<f64, Shape> {
    match field(node, object, name)? {
        Json::Num(n) if n.is_finite() => Ok(*n),
        _ => Err(Shape::WrongType {
            object,
            field: name,
            want: "a finite number",
        }),
    }
}

/// A whole percentage in `0..=100`. The inner `Err(found)` carries the
/// offending number so the caller can name the row it belongs to; a
/// non-number is a [`Shape::WrongType`] instead.
pub fn percent(
    node: &Json,
    object: &'static str,
    name: &'static str,
) -> Result<Result<u8, f64>, Shape> {
    match field(node, object, name)? {
        Json::Num(n) => {
            let v = *n;
            if !v.is_finite() || v.fract() != 0.0 || !(0.0..=100.0).contains(&v) {
                return Ok(Err(v));
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            Ok(Ok(v as u8))
        }
        _ => Err(Shape::WrongType {
            object,
            field: name,
            want: "a number",
        }),
    }
}

/// How deep a fixture may nest. The reader is recursive, so without a
/// ceiling a deeply nested document exhausts the stack instead of
/// returning an error — and a stack overflow is an abort, not an `Err`.
pub const MAX_DEPTH: usize = 64;

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn err(&self, what: &'static str) -> Syntax {
        Syntax { at: self.at, what }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn enter(&mut self) -> Result<(), Syntax> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.err("nesting is too deep"));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn lit(&mut self, word: &str) -> bool {
        if self.bytes[self.at..].starts_with(word.as_bytes()) {
            self.at += word.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> Result<Json, Syntax> {
        match self.peek() {
            None => Err(self.err("unexpected end of input")),
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b't') if self.lit("true") => Ok(Json::Bool(true)),
            Some(b'f') if self.lit("false") => Ok(Json::Bool(false)),
            Some(b'n') if self.lit("null") => Ok(Json::Null),
            Some(_) => self.number(),
        }
    }

    fn object(&mut self) -> Result<Json, Syntax> {
        self.enter()?;
        self.at += 1; // '{'
        let mut fields: Vec<(String, Json)> = Vec::new();
        self.ws();
        if self.peek() == Some(b'}') {
            self.at += 1;
            self.leave();
            return Ok(Json::Object(fields));
        }
        loop {
            self.ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("expected a key"));
            }
            let key = self.string()?;
            if fields.iter().any(|(k, _)| *k == key) {
                // A repeated key means one of the two values is being
                // dropped. Which one is a parser detail; either way the
                // author wrote something the document does not say.
                return Err(self.err("duplicate key"));
            }
            self.ws();
            if self.peek() != Some(b':') {
                return Err(self.err("expected ':'"));
            }
            self.at += 1;
            self.ws();
            let value = self.value()?;
            fields.push((key, value));
            self.ws();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    self.leave();
                    return Ok(Json::Object(fields));
                }
                _ => return Err(self.err("expected ',' or '}'")),
            }
        }
    }

    fn array(&mut self) -> Result<Json, Syntax> {
        self.enter()?;
        self.at += 1; // '['
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some(b']') {
            self.at += 1;
            self.leave();
            return Ok(Json::Array(items));
        }
        loop {
            self.ws();
            items.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    self.leave();
                    return Ok(Json::Array(items));
                }
                _ => return Err(self.err("expected ',' or ']'")),
            }
        }
    }

    fn string(&mut self) -> Result<String, Syntax> {
        self.at += 1; // opening quote
        let mut out = String::new();
        loop {
            let Some(b) = self.peek() else {
                return Err(self.err("unterminated string"));
            };
            self.at += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let Some(esc) = self.peek() else {
                        return Err(self.err("unterminated escape"));
                    };
                    self.at += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => out.push(self.unicode_escape()?),
                        _ => return Err(self.err("unknown escape")),
                    }
                }
                _ => {
                    // Copy the whole UTF-8 sequence this byte starts.
                    let start = self.at - 1;
                    let end = start + utf8_len(b);
                    if end > self.bytes.len() {
                        return Err(self.err("truncated UTF-8"));
                    }
                    match core::str::from_utf8(&self.bytes[start..end]) {
                        Ok(s) => out.push_str(s),
                        Err(_) => return Err(self.err("invalid UTF-8")),
                    }
                    self.at = end;
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, Syntax> {
        let end = self.at + 4;
        if end > self.bytes.len() {
            return Err(self.err("truncated \\u escape"));
        }
        let mut v = 0u32;
        for &d in &self.bytes[self.at..end] {
            let n = match d {
                b'0'..=b'9' => u32::from(d - b'0'),
                b'a'..=b'f' => u32::from(d - b'a') + 10,
                b'A'..=b'F' => u32::from(d - b'A') + 10,
                _ => return Err(self.err("bad hex in \\u escape")),
            };
            v = v * 16 + n;
        }
        self.at = end;
        Ok(v)
    }

    fn unicode_escape(&mut self) -> Result<char, Syntax> {
        let hi = self.hex4()?;
        if (0xD800..0xDC00).contains(&hi) {
            if !(self.peek() == Some(b'\\') && self.bytes.get(self.at + 1) == Some(&b'u')) {
                return Err(self.err("lone leading surrogate"));
            }
            self.at += 2;
            let lo = self.hex4()?;
            if !(0xDC00..0xE000).contains(&lo) {
                return Err(self.err("bad trailing surrogate"));
            }
            let c = 0x1_0000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
            return char::from_u32(c).ok_or_else(|| self.err("bad surrogate pair"));
        }
        char::from_u32(hi).ok_or_else(|| self.err("bad \\u escape"))
    }

    fn number(&mut self) -> Result<Json, Syntax> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        while matches!(
            self.peek(),
            Some(b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
        ) {
            self.at += 1;
        }
        if start == self.at {
            return Err(self.err("expected a value"));
        }
        // The slice is ASCII digits and signs by construction.
        let text = core::str::from_utf8(&self.bytes[start..self.at])
            .map_err(|_| self.err("bad number"))?;
        text.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| self.err("bad number"))
    }
}

fn utf8_len(lead: u8) -> usize {
    if lead < 0x80 {
        1
    } else if lead >> 5 == 0b110 {
        2
    } else if lead >> 4 == 0b1110 {
        3
    } else {
        4
    }
}
