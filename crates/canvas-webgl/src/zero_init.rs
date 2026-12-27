//! Shader variables start at zero in WebGL but are undefined in GLES.

fn zero(ty: &str) -> Option<String> {
    let scalar = |ty: &str| match ty {
        "float" => Some("0.0"),
        "int" => Some("0"),
        "uint" => Some("0u"),
        "bool" => Some("false"),
        _ => None,
    };
    if let Some(value) = scalar(ty) {
        return Some(value.to_string());
    }
    let value = match ty {
        "vec2" | "vec3" | "vec4" | "mat2" | "mat3" | "mat4" | "mat2x2" | "mat2x3" | "mat2x4"
        | "mat3x2" | "mat3x3" | "mat3x4" | "mat4x2" | "mat4x3" | "mat4x4" => "0.0",
        "ivec2" | "ivec3" | "ivec4" => "0",
        "uvec2" | "uvec3" | "uvec4" => "0u",
        "bvec2" | "bvec3" | "bvec4" => "false",
        _ => return None,
    };
    Some(format!("{ty}({value})"))
}

fn is_ident(token: &str) -> bool {
    token.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}

fn uninitialized(tokens: &[(&str, usize)], out: &mut Vec<(usize, String)>) {
    let tokens = match tokens {
        [("highp" | "mediump" | "lowp", _), rest @ ..] => rest,
        tokens => tokens,
    };
    let [(ty, _), declarators @ ..] = tokens else {
        return;
    };
    let Some(value) = zero(ty) else {
        return;
    };
    let mark = out.len();
    let mut depth = 0;
    let declarators = declarators.split(|(token, _)| {
        match *token {
            "(" | "[" => depth += 1,
            ")" | "]" => depth -= 1,
            _ => {}
        }
        depth == 0 && *token == ","
    });
    for declarator in declarators {
        match declarator {
            [(name, end)] if is_ident(name) => out.push((*end, format!(" = {value}"))),
            [(name, _), ("=" | "[", _), ..] if is_ident(name) => {}
            // A prototype or a macro.
            _ => return out.truncate(mark),
        }
    }
}

/// Keeps line numbers for the compiler's messages.
pub(crate) fn rewrite(source: &str) -> Option<String> {
    let bytes = source.as_bytes();
    let mut inserts = Vec::new();
    let mut statement: Vec<(&str, usize)> = Vec::new();
    let mut has_directive = false;
    let mut members = Vec::new();
    let mut parens = 0;
    let mut line_start = true;
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        match bytes[i] {
            b'\n' => {
                line_start = true;
                i += 1;
                continue;
            }
            c if c.is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i = source[i..].find('\n').map_or(bytes.len(), |n| i + n);
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i = source[i + 2..]
                    .find("*/")
                    .map_or(bytes.len(), |n| i + n + 4);
                continue;
            }
            b'#' if line_start => {
                loop {
                    let Some(end) = source[i..].find('\n').map(|n| i + n) else {
                        i = bytes.len();
                        break;
                    };
                    i = end + 1;
                    if !source[..end].trim_end_matches('\r').ends_with('\\') {
                        break;
                    }
                }
                has_directive = !statement.is_empty();
                continue;
            }
            c if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' => {
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'.'))
                {
                    i += 1;
                }
            }
            c if c.is_ascii() => i += 1,
            _ => return None,
        }
        line_start = false;
        let token = &source[start..i];
        match token {
            "{" => {
                members.push(
                    parens == 0
                        && statement.last().is_some_and(|(last, _)| {
                            is_ident(last) && *last != "else" && *last != "do"
                        }),
                );
            }
            "}" => {
                members.pop();
            }
            "(" => parens += 1,
            ")" => parens -= 1,
            ";" if parens == 0 => {
                if !has_directive && members.last() != Some(&true) {
                    uninitialized(&statement, &mut inserts);
                }
            }
            _ => {
                statement.push((token, i));
                continue;
            }
        }
        if parens == 0 && matches!(token, "{" | "}" | ";") {
            statement.clear();
            has_directive = false;
        } else {
            statement.push((token, i));
        }
    }
    if inserts.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(source.len() + inserts.len() * 14);
    let mut rest = 0;
    for (at, value) in inserts {
        out.push_str(&source[rest..at]);
        out.push_str(&value);
        rest = at;
    }
    out.push_str(&source[rest..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::rewrite;

    fn check(source: &str, expected: &str) {
        assert_eq!(rewrite(source).as_deref().unwrap_or(source), expected);
    }

    #[test]
    fn variables_without_a_value_get_zero() {
        check(
            "#version 300 es\nvec3 light;\nhighp float a, b = 1.0, c;\nvoid main() {\n\tmat4 m; // m;\n\tuint n; bvec2 t;\n\tlight += a;\n}\n",
            "#version 300 es\nvec3 light = vec3(0.0);\nhighp float a = 0.0, b = 1.0, c = 0.0;\nvoid main() {\n\tmat4 m = mat4(0.0); // m;\n\tuint n = 0u; bvec2 t = bvec2(false);\n\tlight += a;\n}\n",
        );
    }

    #[test]
    fn in_every_kind_of_block() {
        check(
            "void f(int a, float b) { if (a > 0) { int x; } else { int y; } do { int z; } while (false); for (int i = 0; i < 2; i++) { float w; } { vec2 v; } }",
            "void f(int a, float b) { if (a > 0) { int x = 0; } else { int y = 0; } do { int z = 0; } while (false); for (int i = 0; i < 2; i++) { float w = 0.0; } { vec2 v = vec2(0.0); } }",
        );
    }

    #[test]
    fn everything_else_is_left_alone() {
        for source in [
            "precision highp float;\nuniform vec3 u;\nin vec2 i;\nout vec4 o;\nvarying float v;\nattribute vec4 p;\nconst float k = 1.0;\n",
            "struct Light { vec3 color; float range; };\nlayout(std140) uniform View { mat4 view; vec4 size; } view;\nuniform Block { float a; };\nuniform struct S { float x; } s[2];\n",
            "float f(vec3 a, float b);\nvec3 list[2];\nfloat g() { return 1.0; }\nLight light;\nvec3 q = vec3(1.0, 2.0, 3.0);\n",
            "#define DECLARE vec3 x; \\\n vec3 y;\n/* float a; */ // float b;\n",
            "vec3 x\n#ifdef A\n= vec3(1.0)\n#endif\n;\n",
            "vec3 x MACRO;\nfloat y(3), z;\n",
        ] {
            assert_eq!(rewrite(source), None, "{source}");
        }
    }

    #[test]
    fn branches_may_leave_braces_open() {
        check(
            "#ifdef A\nvoid main() {\n#else\nvoid main(void) {\n#endif\nfloat a; }\nfloat b;",
            "#ifdef A\nvoid main() {\n#else\nvoid main(void) {\n#endif\nfloat a = 0.0; }\nfloat b = 0.0;",
        );
    }

    #[test]
    fn unfinished_sources_do_not_panic() {
        for source in [
            "",
            "vec3 a",
            "/* open",
            "#define A \\",
            "}}}; float",
            "float é;",
            "// é\nfloat",
        ] {
            assert_eq!(rewrite(source), None, "{source}");
        }
    }
}
