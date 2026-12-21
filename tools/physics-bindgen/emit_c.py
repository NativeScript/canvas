"""C ABI (crates/canvas-rapier-c/src/generated.rs) and its header, for the V8 bindings."""
from model import SCALARS

VEC_C = {'f32': 'float', 'u32': 'uint32_t', 'i32': 'int32_t', 'u8': 'uint8_t'}


def module_of(model, name, enum=False):
    info = model.enums[name] if enum else model.classes[name]
    rel = info['file'].split('/src/', 1)[1].removesuffix('.rs').removesuffix('/mod')
    return 'canvas_rapier::' + '::'.join(rel.split('/')) + f'::{name}'


def rust_scalar(t):
    return t.rust


def c_params(fn):
    """[(c_type, rust_type, name)] for the C signature, receiver first."""
    out = []
    if fn.receiver:
        out.append(('void *', '*mut c_void', 'this_'))
    for name, t, _ in fn.params:
        n = name
        k = t.kind
        if k == 'num':
            out.append((SCALARS[t.rust][0], rust_scalar(t), n))
        elif k == 'enum':
            out.append(('uint32_t', 'u32', n))
        elif k == 'opt_num':
            out.append(('bool', 'bool', f'{n}_some'))
            out.append((SCALARS[t.rust][0], rust_scalar(t), n))
        elif k in ('ref', 'own', 'opt_own'):
            out.append(('void *', '*mut c_void', n))
        elif k == 'vec_own':
            out.append(('void *const *', '*const *mut c_void', n))
            out.append(('size_t', 'usize', f'{n}_len'))
        elif k == 'func':
            out.append(('CanvasRapierFunction', 'CanvasRapierFunction', n))
        elif k == 'object':
            out.append(('CanvasRapierValue', 'CanvasRapierValue', n))
        elif k == 'f32view':
            out.append(('float *', '*mut f32', n))
            out.append(('size_t', 'usize', f'{n}_len'))
        elif k == 'vec':
            ct = VEC_C[t.rust]
            out.append((f'{ct} *', f'*mut {t.rust}', n))
            out.append(('size_t', 'usize', f'{n}_len'))
        else:
            raise ValueError(k)
    r = fn.ret
    if r.kind == 'opt_num':
        out.append((SCALARS[r.rust][0] + ' *', f'*mut {r.rust}', 'out_'))
    return out


def c_ret(fn):
    r = fn.ret
    if r.kind == 'void':
        return 'void', '()'
    if r.kind == 'num':
        return SCALARS[r.rust][0], r.rust
    if r.kind == 'enum':
        return 'uint32_t', 'u32'
    if r.kind == 'opt_num':
        return 'bool', 'bool'
    if r.kind in ('own', 'opt_own', 'vec', 'opt_vec'):
        return 'void *', '*mut c_void'
    if r.kind == 'string':
        return 'char *', '*mut c_char'
    raise ValueError(r.kind)


def default_of(rust_ret):
    return {'()': '()', 'bool': 'false', '*mut c_void': 'ptr::null_mut()', '*mut c_char': 'ptr::null_mut()', 'f32': '0.0', 'f64': '0.0', 'u32': '0', 'i32': '0', 'usize': '0', 'u16': '0', 'u8': '0', 'i8': '0'}[rust_ret]


def arg_expr(model, name, t, rust_ty):
    k = t.kind
    if k == 'num':
        return name
    if k == 'enum':
        return f'{t.rust}_from_u32({name})'
    if k == 'opt_num':
        return f'if {name}_some {{ Some({name}) }} else {{ None }}'
    if k == 'ref':
        path = module_of(model, t.rust)
        return f'&mut *({name} as *mut {path})' if t.mut else f'&*({name} as *const {path})'
    if k == 'own':
        return f'*Box::from_raw({name} as *mut {module_of(model, t.rust)})'
    if k == 'opt_own':
        return f'if {name}.is_null() {{ None }} else {{ Some(*Box::from_raw({name} as *mut {module_of(model, t.rust)})) }}'
    if k == 'vec_own':
        return f'slice({name}, {name}_len).iter().map(|p| *Box::from_raw(*p as *mut {module_of(model, t.rust)})).collect()'
    if k == 'func':
        return f'&crate::function({name})' if rust_ty.startswith('&') else f'crate::function({name})'
    if k == 'object':
        return f'js_sys::Object::from_value(crate::value_from_c({name}))'
    if k == 'f32view':
        v = f'js_sys::Float32Array::view({name}, {name}_len)'
        return f'&{v}' if rust_ty.startswith('&') else v
    if k == 'vec':
        if rust_ty == 'Uint8Array':
            return f'js_sys::Uint8Array::view({name}, {name}_len)'
        return f'slice({name}, {name}_len).to_vec()'
    raise ValueError(k)


def ret_expr(model, fn, call):
    r = fn.ret
    k = r.kind
    if k in ('void', 'num'):
        return call
    if k == 'enum':
        return f'{call} as u32'
    if k == 'opt_num':
        return f'match {call} {{ Some(v) => {{ *out_ = v; true }} None => false }}'
    if k == 'own':
        return f'Box::into_raw(Box::new({call})) as *mut c_void'
    if k == 'opt_own':
        return f'{call}.map_or(ptr::null_mut(), |v| Box::into_raw(Box::new(v)) as *mut c_void)'
    if k == 'vec':
        conv = '.to_vec()' if fn.ret_rust in ('Float32Array', 'Uint8Array') else ''
        return f'Box::into_raw(Box::new({call}{conv})) as *mut c_void'
    if k == 'opt_vec':
        conv = '.to_vec()' if 'Uint8Array' in fn.ret_rust else ''
        return f'{call}.map_or(ptr::null_mut(), |v| Box::into_raw(Box::new(v{conv})) as *mut c_void)'
    if k == 'string':
        return f'CString::new({call}).unwrap_or_default().into_raw()'
    raise ValueError(k)


def emit_rust(model, fns):
    out = ['// Generated by tools/physics-bindgen/rapier.py; do not edit.',
           '#![allow(non_snake_case, unused_unsafe, dead_code, clippy::all)]',
           'use std::ffi::{c_char, c_void, CString};',
           'use std::ptr;',
           '',
           'use crate::{guard, slice, CanvasRapierFunction, CanvasRapierValue};',
           '']
    for name, info in sorted(model.enums.items()):
        path = module_of(model, name, True)
        out.append(f'fn {name}_from_u32(v: u32) -> {path} {{')
        out.append('  match v {')
        n = 0
        for var, disc in info['variants']:
            if disc is not None:
                n = int(disc)
            out.append(f'    {n} => {path}::{var},')
            n += 1
        out.append(f'    _ => panic!("{{v}} is not a valid {name}"),')
        out.append('  }')
        out.append('}')
        out.append('')
    for cls in sorted(model.classes):
        path = module_of(model, cls)
        out.append('#[no_mangle]')
        out.append(f'pub unsafe extern "C" fn canvas_rapier_{cls}_free(this_: *mut c_void) {{')
        out.append(f'  if !this_.is_null() {{ drop(Box::from_raw(this_ as *mut {path})); }}')
        out.append('}')
        out.append('')
    for fn in fns:
        params = c_params(fn)
        cret, rret = c_ret(fn)
        sig = ', '.join(f'{n}: {rt}' for _, rt, n in params)
        args = ', '.join(arg_expr(model, n, t, rt) for n, t, rt in fn.params)
        if fn.role == 'field':
            call = f'(*(this_ as *const {module_of(model, fn.cls)})).{fn.name}.clone()'
        elif fn.receiver:
            cast = '*mut' if 'mut' in fn.receiver else '*const'
            call = f'(*(this_ as {cast} {module_of(model, fn.cls)})).{fn.name}({args})'
        elif fn.cls:
            call = f'{module_of(model, fn.cls)}::{fn.name}({args})'
        else:
            call = f'{fn.path}::{fn.name}({args})'
        body = ret_expr(model, fn, call)
        rsig = '' if rret == '()' else f' -> {rret}'
        out.append('#[no_mangle]')
        out.append(f'pub unsafe extern "C" fn {fn.symbol}({sig}){rsig} {{')
        if fn.cls == 'RawPhysicsPipeline' and fn.name.startswith('step'):
            # The only calls that reach Rapier's parallel code; see `step` in canvas-rapier-c.
            js = ' || '.join(f'{n}.call.is_some()' for n, t, _ in fn.params if t.kind == 'func') or 'false'
            out.append(f'  guard({default_of(rret)}, || crate::step({js}, || unsafe {{ {body} }}))')
        else:
            out.append(f'  guard({default_of(rret)}, || unsafe {{ {body} }})')
        out.append('}')
        out.append('')
    out.append('/// Moves a native value handed to a JS callback into a C value the binding wraps.')
    out.append('pub(crate) fn native_into_c(value: Box<dyn std::any::Any>) -> CanvasRapierValue {')
    for i, cls in enumerate(sorted(model.classes)):
        out.append(f'  let value = match value.downcast::<{module_of(model, cls)}>() {{')
        out.append(f'    Ok(v) => return CanvasRapierValue::native(Box::into_raw(v) as *mut c_void, {i}),')
        out.append('    Err(v) => v,')
        out.append('  };')
    out.append('  drop(value);')
    out.append('  CanvasRapierValue::undefined()')
    out.append('}')
    return '\n'.join(out) + '\n'


def emit_header(model, fns):
    classes = sorted(model.classes)
    out = ['// Generated by tools/physics-bindgen/rapier.py; do not edit.',
           '#pragma once',
           '#include <stdbool.h>',
           '#include <stddef.h>',
           '#include <stdint.h>',
           '',
           '#ifdef __cplusplus',
           'extern "C" {',
           '#endif',
           '',
           '/// kind: 0 undefined, 1 null, 2 bool (number is 0 or 1), 3 number, 4 native (ptr is an owned',
           '/// object of class_id), 5 host (ptr is the binding\'s handle, valid for the call).',
           'typedef struct CanvasRapierValue {',
           '  uint32_t kind;',
           '  uint32_t class_id;',
           '  double number;',
           '  void *ptr;',
           '} CanvasRapierValue;',
           '',
           '/// Calls back into JS; returns false if it threw. A null `call` is not a function.',
           'typedef bool (*CanvasRapierCall)(void *ctx, const CanvasRapierValue *this_, const CanvasRapierValue *args, size_t argc, CanvasRapierValue *result);',
           '',
           'typedef struct CanvasRapierFunction {',
           '  void *ctx;',
           '  CanvasRapierCall call;',
           '} CanvasRapierFunction;',
           '',
           'enum CanvasRapierClass {']
    for i, cls in enumerate(classes):
        out.append(f'  CanvasRapierClass_{cls} = {i},')
    out.append(f'  CanvasRapierClass_Count = {len(classes)},')
    out.append('};')
    out.append('')
    out.append('/// The message of a panic in the last call on this thread, or null. Free with canvas_rapier_string_free.')
    out.append('char *canvas_rapier_take_panic(void);')
    out.append('void canvas_rapier_string_free(char *s);')
    for e, ct in VEC_C.items():
        out.append(f'const {ct} *canvas_rapier_vec_{e}_data(const void *v);')
        out.append(f'size_t canvas_rapier_vec_{e}_len(const void *v);')
        out.append(f'void canvas_rapier_vec_{e}_free(void *v);')
    out.append('')
    for cls in classes:
        out.append(f'void canvas_rapier_{cls}_free(void *this_);')
    out.append('')
    for fn in fns:
        cret, _ = c_ret(fn)
        params = ', '.join(f'{ct} {n}' for ct, _, n in c_params(fn)) or 'void'
        out.append(f'{cret} {fn.symbol}({params});')
    out += ['', '#ifdef __cplusplus', '}', '#endif', '']
    return '\n'.join(out)


def emit_values(model):
    out = ['// Generated by tools/physics-bindgen/rapier.py; do not edit.',
           '// wasm-bindgen derives these for every exported struct; the native shim needs them spelled out.',
           'use wasm_bindgen::JsValue;', '']
    for cls in sorted(model.classes):
        path = module_of(model, cls).replace('canvas_rapier::', 'crate::')
        out.append(f'impl From<{path}> for JsValue {{')
        out.append(f'  fn from(value: {path}) -> Self {{')
        out.append('    JsValue::native(value)')
        out.append('  }')
        out.append('}')
        out.append('')
    return '\n'.join(out)
