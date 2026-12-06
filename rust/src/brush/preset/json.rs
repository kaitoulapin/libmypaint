// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

//! Read standard presets and the historical extensions accepted by json-c.

use super::{Problem, Target};
use alloc::{borrow::Cow, string::String};
use jsontape::{DuplicateKeys, Json, JsonError, JsonView, ParseOptions, Span, SyntaxKind};

pub(crate) trait StringNumbers {
    fn parse_int(text: &str) -> i32;
    fn parse_double(text: &str) -> f64;
}

pub(super) enum Number<'a> {
    Zero,
    Signed(i64),
    Unsigned(u64),
    Float(f64),
    String(&'a str),
}

impl Number<'_> {
    pub(super) fn into_int<N: StringNumbers>(self) -> i32 {
        match self {
            Self::Zero => 0,
            Self::Signed(value) => value.clamp(i32::MIN.into(), i32::MAX.into()) as i32,
            Self::Unsigned(value) => value.min(i32::MAX as u64) as i32,
            Self::Float(value) if value.is_nan() => i32::MIN,
            Self::Float(value) => value as i32,
            Self::String(value) => N::parse_int(value),
        }
    }

    pub(super) fn into_double<N: StringNumbers>(self) -> f64 {
        match self {
            Self::Zero => 0.0,
            Self::Signed(value) => value as f64,
            Self::Unsigned(value) => value as f64,
            Self::Float(value) => value,
            Self::String(value) => N::parse_double(value),
        }
    }
}

pub(super) trait Value<'a>: Copy {
    fn property(self, key: &str) -> Option<Self>;
    fn is_object(self) -> bool;
    fn number(self) -> Number<'a>;
    fn visit_properties(self, visit: impl FnMut(&'a str, Self) -> bool);
    fn array_len(self) -> Option<usize>;
    fn element(self, index: usize) -> Option<Self>;
}

impl<'a> Value<'a> for &'a serde_json::Value {
    fn property(self, key: &str) -> Option<Self> {
        self.get(key).filter(|value| !value.is_null())
    }

    fn is_object(self) -> bool {
        serde_json::Value::is_object(self)
    }

    fn number(self) -> Number<'a> {
        match self {
            serde_json::Value::Number(number) => Number::Float(number.as_f64().unwrap_or(0.0)),
            serde_json::Value::Bool(value) => Number::Unsigned(u64::from(*value)),
            serde_json::Value::String(value) => Number::String(value),
            _ => Number::Zero,
        }
    }

    fn visit_properties(self, mut visit: impl FnMut(&'a str, Self) -> bool) {
        if let Some(object) = self.as_object() {
            for (key, value) in object {
                if !visit(key, value) {
                    break;
                }
            }
        }
    }

    fn array_len(self) -> Option<usize> {
        self.as_array().map(|array| array.len())
    }

    fn element(self, index: usize) -> Option<Self> {
        self.get(index)
    }
}

impl<'a> Value<'a> for &'a Json {
    fn property(self, key: &str) -> Option<Self> {
        self.get(key).filter(|value| !matches!(value, Json::Null))
    }

    fn is_object(self) -> bool {
        matches!(self, Json::Object(_))
    }

    fn number(self) -> Number<'a> {
        match self {
            Json::Integer(value) => Number::Signed(*value),
            Json::Unsigned(value) => Number::Unsigned(*value),
            Json::Float(value) => Number::Float(*value),
            Json::Boolean(value) => Number::Unsigned(u64::from(*value)),
            Json::String(value) => Number::String(value.as_str()),
            Json::BigNumber(text) => number_from_token(text.as_str()),
            _ => Number::Zero,
        }
    }

    fn visit_properties(self, mut visit: impl FnMut(&'a str, Self) -> bool) {
        if let Some(object) = self.as_object() {
            for (key, value) in object {
                if !visit(key.as_str(), value) {
                    break;
                }
            }
        }
    }

    fn array_len(self) -> Option<usize> {
        self.as_array().map(<[_]>::len)
    }

    fn element(self, index: usize) -> Option<Self> {
        self.as_array()?.get(index)
    }
}

fn number_from_token(text: &str) -> Number<'_> {
    if text.contains(['.', 'e', 'E']) {
        Number::Float(text.parse().unwrap_or(0.0))
    } else if text.starts_with('-') {
        Number::Signed(text.parse().unwrap_or(i64::MIN))
    } else {
        Number::Unsigned(text.parse().unwrap_or(u64::MAX))
    }
}

// Serde's ordinary values cannot distinguish a bare -0 or an overflowing
// integer from a floating-point value. The fallback keeps these cases distinct.
const MAX_DEPTH: u32 = 31;

fn needs_legacy_parser(value: &serde_json::Value, depth: u32) -> bool {
    use serde_json::Value::*;
    match value {
        Number(number) if number.is_f64() => number.as_f64().is_some_and(|value| {
            value.to_bits() == (-0.0_f64).to_bits()
                || value >= u64::MAX as f64
                || value <= i64::MIN as f64
        }),
        Array(items) => {
            depth == 0
                || items
                    .iter()
                    .any(|item| needs_legacy_parser(item, depth - 1))
        }
        Object(entries) => {
            depth == 0
                || entries
                    .values()
                    .any(|item| needs_legacy_parser(item, depth - 1))
        }
        _ => false,
    }
}

pub(crate) fn load<N: StringNumbers>(
    target: &mut impl Target,
    text: &[u8],
    report: impl FnMut(Problem<'_>),
) -> bool {
    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(text)
        && !needs_legacy_parser(&value, MAX_DEPTH)
    {
        return !value.is_null() && super::apply::<N>(target, &value, report);
    }

    match parse_legacy(text) {
        Some(value) if !matches!(value, Json::Null) => super::apply::<N>(target, &value, report),
        _ => false,
    }
}

fn parse_legacy(text: &[u8]) -> Option<Json> {
    let mut options = ParseOptions::jsonc();
    options.max_depth = MAX_DEPTH;
    options.allow_single_quotes = true;
    options.allow_infinity_nan = true;
    options.allow_trailing_decimal = true;

    let mut source = Cow::Borrowed(text);
    loop {
        let parsed = jsontape::parse_with(&source, &options);
        match parsed {
            // An older brush may have been authored with non-UTF-8 descriptions.
            Err(JsonError::Syntax {
                kind: SyntaxKind::InvalidUtf8,
                ..
            }) => {
                if let Cow::Owned(valid) = String::from_utf8_lossy(&source) {
                    source = Cow::Owned(valid.into_bytes());
                    continue;
                }
            }
            // json_tokener_parse accepts the first complete JSON value.
            Err(JsonError::Syntax {
                offset,
                kind: SyntaxKind::TrailingData | SyntaxKind::UnterminatedComment,
            }) if source.get(offset) != Some(&b'/')
                || matches!(source.get(offset + 1), Some(b'/' | b'*')) =>
            {
                let prefix = &source[..offset];
                return checked_legacy_strings(
                    jsontape::parse_with(prefix, &options).ok()?,
                    prefix,
                    options,
                );
            }
            Err(JsonError::Syntax {
                offset,
                kind: SyntaxKind::UnexpectedByte | SyntaxKind::InvalidNumber,
            }) if normalize_legacy_number(&mut source, offset) => {
                continue;
            }
            _ => {}
        }
        return checked_legacy_strings(parsed.ok()?, &source, options);
    }
}

// The fallback parser enables some JSON5 escapes along with single quotes.
// Check only documents that could contain those escapes, using its string spans.
fn checked_legacy_strings(value: Json, source: &[u8], mut options: ParseOptions) -> Option<Json> {
    if source.contains(&b'\\')
        && source.windows(2).any(|pair| {
            pair[0] == b'\\'
                && !matches!(
                    pair[1],
                    b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' | b'u'
                )
        })
    {
        options.duplicate_keys = DuplicateKeys::KeepAll;
        let document = jsontape::view_with(source, &options).ok()?;
        if !legacy_strings(&document, source) {
            return None;
        }
    }
    Some(value)
}

fn legacy_strings(value: &JsonView, source: &[u8]) -> bool {
    match value {
        JsonView::String(span) => legacy_string(*span, source),
        JsonView::Array(items) => items.iter().all(|value| legacy_strings(value, source)),
        JsonView::Object(entries) => entries
            .iter()
            .all(|(name, value)| legacy_string(*name, source) && legacy_strings(value, source)),
        _ => true,
    }
}

fn legacy_string(span: Span, source: &[u8]) -> bool {
    let Some(text) = span.resolve(source) else {
        return false;
    };
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'\\'
            && !matches!(
                bytes.next(),
                Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' | b'u')
            )
        {
            return false;
        }
    }
    true
}

/// Repair only number spellings at the fault reported by the parser.
fn normalize_legacy_number(source: &mut Cow<'_, [u8]>, offset: usize) -> bool {
    if let Some(zero) = offset.checked_sub(1)
        && source.get(zero) == Some(&b'0')
        && source.get(offset).is_some_and(u8::is_ascii_digit)
    {
        let mut digits = offset;
        while source.get(digits) == Some(&b'0')
            && source.get(digits + 1).is_some_and(u8::is_ascii_digit)
        {
            digits += 1;
        }
        source.to_mut().drain(zero..digits);
        return true;
    }
    let start = offset + usize::from(source.get(offset) == Some(&b'-'));
    for literal in [b"NaN".as_slice(), b"Infinity"] {
        let end = start + literal.len();
        if source
            .get(start..end)
            .is_some_and(|text| text != literal && text.eq_ignore_ascii_case(literal))
        {
            source.to_mut()[start..end].copy_from_slice(literal);
            return true;
        }
    }
    false
}
