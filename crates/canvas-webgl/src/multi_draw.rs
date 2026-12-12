//! `gl_DrawID` on drivers without GL_ANGLE_multi_draw: shaders read a uniform the draw loop sets.

// WebGL reserves the `webgl_` prefix, so app shaders cannot clash.
pub(crate) const DRAW_ID: &str = "webgl_DrawID";
pub(crate) const DRAW_ID_C: &std::ffi::CStr = c"webgl_DrawID";
const MACRO: &str = "webgl_ANGLE_multi_draw";

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn rename(line: &str, from: &str, to: &str, out: &mut String) {
    let bytes = line.as_bytes();
    let mut rest = 0;
    let mut search = 0;
    while let Some(found) = line[search..].find(from) {
        let start = search + found;
        let end = start + from.len();
        let bounded = (start == 0 || !is_ident(bytes[start - 1]))
            && (end == bytes.len() || !is_ident(bytes[end]));
        if bounded {
            out.push_str(&line[rest..start]);
            out.push_str(to);
            rest = end;
        }
        search = end;
    }
    out.push_str(&line[rest..]);
}

/// `source` with every whole-identifier `from` replaced by `to`.
pub(crate) fn rename_identifier(source: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(source.len() + 8);
    rename(source, from, to, &mut out);
    out
}

fn extension_directive(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start().strip_prefix('#')?.trim_start();
    let rest = rest.strip_prefix("extension")?;
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let (name, behaviour) = rest.split_once(':')?;
    let behaviour = behaviour.split("//").next().unwrap_or_default();
    Some((name.trim(), behaviour.trim()))
}

/// The directive becomes a macro (drivers reject `GL_` macro names); vertex shaders declare the
/// uniform after the last `#extension`.
pub(crate) fn rewrite(source: &str, vertex: bool) -> Option<String> {
    let mut enables = false;
    let mut last_extension = None;
    for (index, line) in source.split_inclusive('\n').enumerate() {
        if let Some((name, behaviour)) = extension_directive(line) {
            last_extension = Some(index);
            if name == "GL_ANGLE_multi_draw" && behaviour != "disable" {
                enables = true;
            }
        }
    }
    if !enables {
        return None;
    }
    let last_extension = last_extension?;

    let mut out = String::with_capacity(source.len() + 64);
    for (index, line) in source.split_inclusive('\n').enumerate() {
        match extension_directive(line) {
            Some(("GL_ANGLE_multi_draw", _)) => {
                out.push_str("#define ");
                out.push_str(MACRO);
                out.push_str(" 1");
                if line.ends_with('\n') {
                    out.push('\n');
                }
            }
            _ => {
                let mut renamed = String::with_capacity(line.len());
                rename(line, "GL_ANGLE_multi_draw", MACRO, &mut renamed);
                if vertex {
                    rename(&renamed, "gl_DrawID", DRAW_ID, &mut out);
                } else {
                    out.push_str(&renamed);
                }
            }
        }
        if index == last_extension && vertex {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("uniform int ");
            out.push_str(DRAW_ID);
            out.push_str(";\n");
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREE: &str = "#version 300 es\n#extension GL_ANGLE_clip_cull_distance : require\n#extension GL_ANGLE_multi_draw : require\nprecision highp float;\n#if ! defined( GL_ANGLE_multi_draw )\n#define gl_DrawID _gl_DrawID\nuniform int _gl_DrawID;\n#endif\nvoid main() { gl_Position = vec4(float(gl_DrawID)); }\n";

    #[test]
    fn vertex_reads_the_uniform() {
        let out = rewrite(THREE, true).unwrap();
        assert_eq!(
            out,
            "#version 300 es\n#extension GL_ANGLE_clip_cull_distance : require\n#define webgl_ANGLE_multi_draw 1\nuniform int webgl_DrawID;\nprecision highp float;\n#if ! defined( webgl_ANGLE_multi_draw )\n#define webgl_DrawID _gl_DrawID\nuniform int _gl_DrawID;\n#endif\nvoid main() { gl_Position = vec4(float(webgl_DrawID)); }\n"
        );
    }

    #[test]
    fn fragment_only_loses_the_directive() {
        let src = "#version 300 es\n#extension GL_ANGLE_multi_draw : enable\n#ifdef GL_ANGLE_multi_draw\n#endif\n";
        assert_eq!(
            rewrite(src, false).unwrap(),
            "#version 300 es\n#define webgl_ANGLE_multi_draw 1\n#ifdef webgl_ANGLE_multi_draw\n#endif\n"
        );
    }

    #[test]
    fn untouched_without_the_directive() {
        assert!(rewrite("void main() { gl_Position = vec4(0); }", true).is_none());
        assert!(rewrite("#extension GL_ANGLE_multi_draw : disable\n", true).is_none());
        assert!(rewrite("#extension GL_OES_standard_derivatives : enable\n", true).is_none());
    }

    #[test]
    fn whole_identifiers_only() {
        let src = "#extension GL_ANGLE_multi_draw:require // multi\nint my_gl_DrawID = gl_DrawIDs + gl_DrawID;";
        assert_eq!(
            rewrite(src, true).unwrap(),
            "#define webgl_ANGLE_multi_draw 1\nuniform int webgl_DrawID;\nint my_gl_DrawID = gl_DrawIDs + webgl_DrawID;"
        );
    }

    #[test]
    fn webgl1_without_version() {
        let src = "#extension GL_ANGLE_multi_draw : require\nvoid main() { gl_Position = vec4(float(gl_DrawID)); }";
        assert_eq!(
            rewrite(src, true).unwrap(),
            "#define webgl_ANGLE_multi_draw 1\nuniform int webgl_DrawID;\nvoid main() { gl_Position = vec4(float(webgl_DrawID)); }"
        );
    }
}
