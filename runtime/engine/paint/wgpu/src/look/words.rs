//! What stands in the text of a shader, without understanding it.

/// What ends a line in WGSL.
const ENDS: [char; 7] = [
    '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
];

/// Every word and every sign, and where it begins. A number is a word. What
/// stands in comments isn't there.
pub(super) fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        loop {
            let rest = &text[at..];
            let first = rest.chars().next()?;
            let long = if rest.starts_with("//") {
                at += rest.find(ENDS).unwrap_or(rest.len());
                continue;
            } else if rest.starts_with("/*") {
                at += comment(rest);
                continue;
            } else if is_part(first) {
                rest.find(|part| !is_part(part)).unwrap_or(rest.len())
            } else {
                first.len_utf8()
            };
            at += long;
            if !first.is_whitespace() {
                return Some((at - long, &rest[..long]));
            }
        }
    })
}

fn is_part(letter: char) -> bool {
    letter == '_' || letter.is_alphanumeric()
}

/// How long the comment is that a text begins with. It can hold others.
fn comment(text: &str) -> usize {
    let mut depth = 0;
    let mut at = 0;
    while let Some(letter) = text[at..].chars().next() {
        if text[at..].starts_with("/*") {
            depth += 1;
            at += 2;
        } else if text[at..].starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                break;
            }
        } else {
            at += letter.len_utf8();
        }
    }
    at
}

/// A name that all functions of a text see.
pub(super) struct Declared<'t> {
    /// The word that begins its declaration.
    pub(super) kind: &'t str,
    pub(super) at: usize,
    pub(super) name: &'t str,
}

/// The names that a text declares for all of its functions.
pub(super) fn declared(text: &str) -> impl Iterator<Item = Declared<'_>> {
    let mut words = words(text).peekable();
    let mut depth = 0;
    std::iter::from_fn(move || {
        loop {
            let (_, kind) = words.next()?;
            match kind {
                "{" => depth += 1,
                "}" => depth -= 1,
                "alias" | "const" | "fn" | "override" | "struct" | "var" if depth == 0 => {
                    // `var<private> name`
                    if words.next_if(|(_, word)| *word == "<").is_some() {
                        words.find(|(_, word)| *word == ">");
                    }
                    let (at, name) = words.next()?;
                    return Some(Declared { kind, at, name });
                }
                _ => {}
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_are_left_out() {
        let text = "/* fn a /* b */ c */ fn half(두께: f32) // half\r\n -> 1.5e3f;/* z";
        let found: Vec<_> = words(text).map(|(_, word)| word).collect();
        let expected = "fn half ( 두께 : f32 ) - > 1 . 5e3f ;";
        assert_eq!(found, expected.split(' ').collect::<Vec<_>>());
        for (at, word) in words(text) {
            assert!(text[at..].starts_with(word));
        }
    }

    #[test]
    fn only_what_every_function_sees_is_declared() {
        let text = "alias Ink = vec4f; struct Tone { alias: f32, var: f32 }\n\
                    var<private, read_write> tone: Tone; var plain = 1.0; const fn_ = 2;\n\
                    @must_use fn half(x: f32) -> f32 { const two = 2.0; var y = x; return y; }\n\
                    override last = 1; // fn no() {}";
        let found: Vec<_> = declared(text).map(|it| [it.kind, it.name]).collect();
        let expected = "alias Ink struct Tone var tone var plain const fn_ fn half override last";
        let expected: Vec<_> = expected.split(' ').collect();
        assert_eq!(found.concat(), expected);
        for Declared { at, name, .. } in declared(text) {
            assert!(text[at..].starts_with(name));
        }
    }
}
