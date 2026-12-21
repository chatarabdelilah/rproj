use gpui_kit::{HighlightStyle, rgb};
use std::ops::Range;

const KEYWORD: u32 = 0xff78b3;
const VARIABLE: u32 = 0x50ddff;
const FUNCTION: u32 = 0xffae53;
const STRING: u32 = 0xc1f66b;
const PLAIN: u32 = 0xe6e7ec;

// Presentation only. Cover the short strings, line comments and calls used in
// bundled examples. Ranges index the original UTF-8 bytes, including whitespace.
pub(super) fn highlights(code: &str) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut spans = Vec::new();
    let mut rest = code;
    while let Some(first) = rest.chars().next() {
        let start = code.len() - rest.len();
        let (len, color) = if rest.starts_with("--") {
            (rest.find('\n').unwrap_or(rest.len()), 0xb5b5bf)
        } else if matches!(first, '"' | '\'') {
            let mut chars = rest.char_indices().skip(1);
            let mut end = rest.len();
            while let Some((i, c)) = chars.next() {
                if c == '\\' {
                    chars.next();
                } else if c == first {
                    end = i + 1;
                    break;
                }
            }
            (end, STRING)
        } else if first.is_ascii_alphabetic() || first == '_' {
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let color = match &rest[..end] {
                "and" | "break" | "continue" | "do" | "else" | "elseif" | "end" | "false"
                | "for" | "function" | "if" | "in" | "local" | "nil" | "not" | "or" | "repeat"
                | "return" | "then" | "true" | "until" | "while" => KEYWORD,
                _ if rest[end..].trim_start().starts_with('(') => FUNCTION,
                _ => VARIABLE,
            };
            (end, color)
        } else {
            (first.len_utf8(), PLAIN)
        };
        spans.push((
            start..start + len,
            HighlightStyle {
                color: Some(rgb(color).into()),
                ..Default::default()
            },
        ));
        rest = &rest[len..];
    }
    spans
}

#[test]
fn colors_calls_escaped_strings_and_comments_without_changing_bytes() {
    let code = r#"local x = print("a\"世界") -- if"#;
    let spans = highlights(code);
    let mut joined = String::new();
    for (range, style) in spans {
        let token = &code[range];
        joined.push_str(token);
        let expected = match token {
            "local" => KEYWORD,
            "x" => VARIABLE,
            "print" => FUNCTION,
            r#""a\"世界""# => STRING,
            "-- if" => 0xb5b5bf,
            " " | "=" | "(" | ")" => PLAIN,
            _ => panic!("Unexpected token {token}"),
        };
        assert_eq!(style.color, Some(rgb(expected).into()));
    }
    assert_eq!(joined, code);
}
