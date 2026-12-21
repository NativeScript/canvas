"""Node-API binding (crates/canvas-rapier-napi/src/generated.rs) over the C ABI."""
from emit_c import c_params

NUM_JS = {'f32': 'f64', 'f64': 'f64', 'usize': 'f64', 'u32': 'u32', 'u16': 'u32', 'u8': 'u32', 'i32': 'i32', 'i8': 'i32', 'bool': 'bool'}
VEC_TYPED = {'f32': 'Float32Array', 'u32': 'Uint32Array', 'i32': 'Int32Array', 'u8': 'Uint8Array'}


def js_param(name, t):
    k = t.kind
    if k in ('num', 'enum'):
        return f'{name}: crate::Num'
    if k == 'opt_num':
        return f'{name}: Option<crate::Num>'
    if k in ('ref', 'own'):
        return f'{name}: &{t.rust}'
    if k == 'opt_own':
        return f'{name}: Option<&{t.rust}>'
    if k in ('vec_own', 'func', 'object', 'f32view', 'vec'):
        return f'{name}: Unknown<\'_>'
    raise ValueError(k)


def prelude(name, t, rust_ty):
    """Statements turning the JS argument into the C ABI arguments; returns (stmts, [c args])."""
    k = t.kind
    if k == 'num':
        return [], [f'{name}.{t.rust}()']
    if k == 'enum':
        return [], [f'{name}.u32()']
    if k == 'opt_num':
        return [], [f'{name}.is_some()', f'{name}.map_or(Default::default(), |v| v.{t.rust}())']
    if k == 'ref':
        return [f'let {name} = {name}.ptr()?;'], [name]
    if k == 'own':
        return [f'let {name} = {name}.take()?;'], [name]
    if k == 'opt_own':
        return [f'let {name} = match {name} {{ Some(v) => v.take()?, None => std::ptr::null_mut() }};'], [name]
    if k == 'vec_own':
        return [f'let {name} = crate::take_all({name}, {t.rust}::take)?;'], [f'{name}.as_ptr()', f'{name}.len()']
    if k == 'func':
        return [f'let {name}_ctx = crate::CallCtx::new({name});'], [f'{name}_ctx.function()']
    if k == 'object':
        return [], [f'crate::value_to_c({name})?']
    if k == 'f32view':
        return [f'let ({name}_ptr, {name}_len) = crate::typed_array::<f32>({name})?;'], [f'{name}_ptr', f'{name}_len']
    if k == 'vec':
        if rust_ty == 'Uint8Array':
            return [f'let ({name}_ptr, {name}_len) = crate::typed_array::<u8>({name})?;'], [f'{name}_ptr', f'{name}_len']
        return [f'let mut {name} = crate::read_vec::<{t.rust}>({name})?;'], [f'{name}.as_mut_ptr()', f'{name}.len()']
    raise ValueError(k)


def js_ret(fn):
    r = fn.ret
    k = r.kind
    if k == 'void':
        return '()'
    if k == 'num':
        return NUM_JS[r.rust]
    if k == 'enum':
        return 'u32'
    if k == 'opt_num':
        return f'Either<{NUM_JS[r.rust]}, Undefined>'
    if k == 'own':
        return r.rust
    if k == 'opt_own':
        return f'Either<{r.rust}, Undefined>'
    if k == 'vec':
        return VEC_TYPED[r.rust]
    if k == 'opt_vec':
        return f'Either<{VEC_TYPED[r.rust]}, Undefined>'
    if k == 'string':
        return 'String'
    raise ValueError(k)


def ret_conv(fn):
    r = fn.ret
    k = r.kind
    if k == 'void':
        return '()'
    if k == 'num':
        return 'r as _' if NUM_JS[r.rust] != 'bool' else 'r'
    if k == 'enum':
        return 'r'
    if k == 'opt_num':
        return 'if r { Either::A(out_ as _) } else { Either::B(()) }'
    if k == 'own':
        return f'{r.rust}::from_ptr(r)'
    if k == 'opt_own':
        return f'if r.is_null() {{ Either::B(()) }} else {{ Either::A({r.rust}::from_ptr(r)) }}'
    if k == 'vec':
        return f'unsafe {{ crate::take_vec_{r.rust}(r) }}'
    if k == 'opt_vec':
        return f'if r.is_null() {{ Either::B(()) }} else {{ Either::A(unsafe {{ crate::take_vec_{r.rust}(r) }}) }}'
    if k == 'string':
        return 'unsafe { crate::take_string(r) }'
    raise ValueError(k)


def method(fn):
    lines = []
    params = []
    if fn.receiver:
        params.append('&self')
    params += [js_param(n, t) for n, t, _ in fn.params]
    stmts, cargs = [], []
    if fn.receiver:
        stmts.append('let this_ = self.ptr()?;')
        cargs.append('this_')
    for n, t, rt in fn.params:
        s, a = prelude(n, t, rt)
        stmts += s
        cargs += a
    if fn.ret.kind == 'opt_num':
        stmts.append('let mut out_ = Default::default();')
        cargs.append('&mut out_')
    if fn.role == 'constructor':
        attr = '#[napi(constructor)]'
        ret = 'Self'
    elif fn.role == 'getter' or fn.role == 'field':
        attr = f'#[napi(getter, js_name = "{fn.js}")]'
        ret = js_ret(fn)
    elif fn.role == 'setter':
        attr = f'#[napi(setter, js_name = "{fn.js}")]'
        ret = '()'
    else:
        attr = f'#[napi(js_name = "{fn.js}")]'
        ret = js_ret(fn)
    ident = f'm_{fn.name}' if fn.role != 'constructor' else 'new'
    lines.append(f'  {attr}')
    lines.append(f'  pub fn {ident}({", ".join(params)}) -> Result<{ret}> {{')
    for s in stmts:
        lines.append(f'    {s}')
    lines.append(f'    let r = unsafe {{ {fn.symbol}({", ".join(cargs)}) }};')
    for n, t, _ in fn.params:
        if t.kind == 'func':
            lines.append(f'    {n}_ctx.finish()?;')
    lines.append('    crate::check()?;')
    if fn.role == 'constructor':
        lines.append('    Ok(Self::from_ptr(r))')
    else:
        lines.append(f'    Ok({ret_conv(fn)})')
    lines.append('  }')
    return lines


def emit(model, fns):
    classes = sorted(model.classes)
    out = ['// Generated by tools/physics-bindgen/rapier.py; do not edit.',
           '#![allow(non_snake_case, unused_variables, unused_mut, dead_code, clippy::all)]',
           'use std::cell::Cell;',
           'use std::ffi::c_void;',
           '',
           'use canvasrapier::generated::*;',
           'use napi::bindgen_prelude::*;',
           'use napi_derive::napi;',
           '']
    by_cls = {}
    for fn in fns:
        by_cls.setdefault(fn.cls, []).append(fn)
    for cls in classes:
        out.append(f'#[napi(js_name = "{cls}")]')
        out.append(f'pub struct {cls} {{')
        out.append('  ptr: Cell<*mut c_void>,')
        out.append('}')
        out.append('')
        out.append(f'impl {cls} {{')
        out.append('  pub(crate) fn from_ptr(ptr: *mut c_void) -> Self {')
        out.append('    Self { ptr: Cell::new(ptr) }')
        out.append('  }')
        out.append('')
        out.append('  pub(crate) fn ptr(&self) -> Result<*mut c_void> {')
        out.append('    let p = self.ptr.get();')
        out.append('    if p.is_null() { Err(Error::from_reason("null pointer passed to rust")) } else { Ok(p) }')
        out.append('  }')
        out.append('')
        out.append('  /// Moves the object into Rust; the JS object is spent, as with wasm-bindgen.')
        out.append('  pub(crate) fn take(&self) -> Result<*mut c_void> {')
        out.append('    let p = self.ptr()?;')
        out.append('    self.ptr.set(std::ptr::null_mut());')
        out.append('    Ok(p)')
        out.append('  }')
        out.append('}')
        out.append('')
        out.append(f'impl Drop for {cls} {{')
        out.append('  fn drop(&mut self) {')
        out.append(f'    unsafe {{ canvas_rapier_{cls}_free(self.ptr.replace(std::ptr::null_mut())) }}')
        out.append('  }')
        out.append('}')
        out.append('')
        out.append('#[napi]')
        out.append(f'impl {cls} {{')
        out.append('  #[napi(js_name = "free")]')
        out.append('  pub fn m_free(&self) {')
        out.append(f'    unsafe {{ canvas_rapier_{cls}_free(self.ptr.replace(std::ptr::null_mut())) }}')
        out.append('  }')
        for fn in by_cls.get(cls, []):
            out.append('')
            out += method(fn)
        out.append('}')
        out.append('')
    for fn in by_cls.get('', []):
        lines = method(fn)
        out += [l[2:] for l in lines]
        out.append('')
    out.append('/// Wraps a native object a callback receives in its JS class.')
    out.append('pub(crate) unsafe fn native_to_napi(env: napi::sys::napi_env, class_id: u32, ptr: *mut c_void) -> Result<napi::sys::napi_value> {')
    out.append('  match class_id {')
    for i, cls in enumerate(classes):
        out.append(f'    {i} => ToNapiValue::to_napi_value(env, {cls}::from_ptr(ptr)),')
    out.append('    _ => Err(Error::from_reason("unknown native class")),')
    out.append('  }')
    out.append('}')
    out.append('')
    out.append('/// Frees a native object a callback was handed but never wrapped.')
    out.append('pub(crate) unsafe fn native_free(class_id: u32, ptr: *mut c_void) {')
    out.append('  match class_id {')
    for i, cls in enumerate(classes):
        out.append(f'    {i} => canvas_rapier_{cls}_free(ptr),')
    out.append('    _ => {}')
    out.append('  }')
    out.append('}')
    return '\n'.join(out) + '\n'
