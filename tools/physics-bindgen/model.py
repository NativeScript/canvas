"""Binding model for the rapier.js raw layer: what each #[wasm_bindgen] signature means to JS."""
from dataclasses import dataclass

from rustparse import build_model

# Rust scalar -> (C type, V8 fast-call type, JS conversion family)
SCALARS = {
    'f32': ('float', 'float', 'number'),
    'Real': ('float', 'float', 'number'),
    'f64': ('double', 'double', 'number'),
    'FlatHandle': ('double', 'double', 'number'),
    'usize': ('size_t', 'double', 'number'),
    'u32': ('uint32_t', 'uint32_t', 'uint32'),
    'u16': ('uint16_t', 'uint32_t', 'uint32'),
    'u8': ('uint8_t', 'uint32_t', 'uint32'),
    'i32': ('int32_t', 'int32_t', 'int32'),
    'i8': ('int8_t', 'int32_t', 'int32'),
    'bool': ('bool', 'bool', 'bool'),
}

RUST_SCALAR = {'Real': 'f32', 'FlatHandle': 'f64'}

VEC_ELEMS = {'f32': 'f32', 'Real': 'f32', 'u32': 'u32', 'i32': 'i32', 'u8': 'u8'}


@dataclass
class T:
    kind: str
    rust: str = ''  # Rust scalar / element type, or class name
    mut: bool = False

    @property
    def c(self):
        return SCALARS[self.rust][0] if self.kind in ('num', 'opt_num') else None


def unwrap(ty, prefix, suffix='>'):
    return ty[len(prefix):-len(suffix)] if ty.startswith(prefix) and ty.endswith(suffix) else None


def classify(ty, cls, model, is_return=False):
    if ty in ('', '()'):
        return T('void')
    if ty == 'Self':
        return T('own', cls)
    if ty in SCALARS:
        return T('num', RUST_SCALAR.get(ty, ty))
    if ty in model.enums:
        return T('enum', ty)
    if ty in model.classes:
        return T('own', ty)
    if ty.startswith('&') and ty.lstrip('&').replace('mut ', '') in model.classes:
        return T('ref', ty.lstrip('&').replace('mut ', ''), ty.startswith('&mut'))
    if ty in ('Function', '&Function'):
        return T('func')
    if ty == 'Object':
        return T('object')
    if ty == '&Float32Array':
        return T('f32view')
    if ty == 'Float32Array':
        return T('vec', 'f32') if is_return else T('f32view')
    if ty == 'Uint8Array':
        return T('vec', 'u8')
    if ty == 'String':
        return T('string')
    inner = unwrap(ty, 'Vec<')
    if inner is not None:
        if inner in model.classes:
            return T('vec_own', inner)
        return T('vec', VEC_ELEMS[inner])
    inner = unwrap(ty, 'Option<')
    if inner is not None:
        t = classify(inner, cls, model, is_return)
        if t.kind == 'num':
            return T('opt_num', t.rust)
        if t.kind == 'own':
            return T('opt_own', t.rust)
        if t.kind == 'vec':
            return T('opt_vec', t.rust)
    raise ValueError(f'unsupported type {ty!r} in {cls}')


@dataclass
class Fn:
    cls: str  # '' for free functions
    name: str  # Rust name
    js: str  # JS property name
    role: str  # method, static, constructor, getter, setter, field
    receiver: str
    params: list  # [(name, T, rust_ty)]
    ret: T
    ret_rust: str
    path: str = 'canvas_rapier'  # module of a free function

    @property
    def symbol(self):
        return f'canvas_rapier_{self.cls}_{self.name}' if self.cls else f'canvas_rapier_{self.name}'

    @property
    def fast(self):
        """V8 fast-call eligible: no allocation, no JS re-entry, no ownership transfer."""
        if self.role in ('constructor', 'field'):
            return False
        return all(p[1].kind in ('num', 'enum', 'ref') for p in self.params) and self.ret.kind in ('void', 'num', 'enum')


def load(root):
    model = build_model(root)
    fns = []
    for cls, info in model.classes.items():
        for m in info['methods']:
            role = 'static' if not m.receiver else 'method'
            js = m.name
            if 'wasm_bindgen ( constructor )' in m.attrs:
                role = 'constructor'
            elif 'wasm_bindgen ( getter )' in m.attrs:
                role = 'getter'
            elif 'wasm_bindgen ( setter )' in m.attrs:
                role = 'setter'
                js = m.name[4:] if m.name.startswith('set_') else m.name
            params = [(p.name, classify(p.ty, cls, model), p.ty) for p in m.params]
            fns.append(Fn(cls, m.name, js, role, m.receiver, params, classify(m.ret, cls, model, True), m.ret))
        for name, ty, _ in info['fields']:
            fns.append(Fn(cls, name, name, 'field', '&self', [], classify(ty, cls, model, True), ty))
    for f in model.functions:
        rel = f.file.split('/src/', 1)[1].removesuffix('.rs').removesuffix('/mod')
        path = 'canvas_rapier' if rel == 'lib' else 'canvas_rapier::' + '::'.join(rel.split('/'))
        fns.append(Fn('', f.name, f.name, 'static', '', [(p.name, classify(p.ty, '', model), p.ty) for p in f.params], classify(f.ret, '', model, True), f.ret, path))
    return model, fns


def fields_of(model):
    """Structs whose pub fields wasm-bindgen exposes (getter_with_clone)."""
    return {c for c, i in model.classes.items() if i['fields']}
