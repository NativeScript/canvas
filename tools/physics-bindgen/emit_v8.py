"""V8 binding (packages/canvas-rapier{3,2}d/platforms/ios/src/cpp/Rapier{3,2}DGenerated.cpp) over the C ABI.

Every member gets a slow callback that coerces arguments the way wasm-bindgen does; members whose
arguments are numbers, enums, class instances or scratch buffers also get a V8 fast call.
"""
from emit_c import VEC_C, c_ret
from model import SCALARS

U32ISH = {'uint32_t', 'uint16_t', 'uint8_t'}
I32ISH = {'int32_t', 'int8_t'}


def cid(cls):
    return f'CanvasRapierClass_{cls}'


def fast_ok(fn):
    if fn.role in ('constructor', 'field', 'getter', 'setter'):
        return False
    return all(t.kind in ('num', 'enum', 'ref', 'f32view') for _, t, _ in fn.params) and fn.ret.kind in ('void', 'num', 'enum')


def needs_call(fn):
    return any(t.kind in ('func', 'object') for _, t, _ in fn.params)


def slow_args(fn, fail):
    """(statements, C call arguments) converting info[i]."""
    st, args = [], []
    first = 0
    if fn.role == 'setter':
        pass
    for i, (n, t, rt) in enumerate(fn.params):
        a = f'info[{i + first}]'
        k = t.kind
        if k == 'num':
            ct = SCALARS[t.rust][0]
            st.append(f'auto {n} = rapier::Conv<{ct}>(rapier::Num(context, {a}));')
            args.append(n)
        elif k == 'enum':
            st.append(f'auto {n} = rapier::Conv<uint32_t>(rapier::Num(context, {a}));')
            args.append(n)
        elif k == 'opt_num':
            ct = SCALARS[t.rust][0]
            st.append(f'bool {n}_some = !{a}->IsNullOrUndefined();')
            st.append(f'{ct} {n} = {n}_some ? rapier::Conv<{ct}>(rapier::Num(context, {a})) : {ct}{{}};')
            args += [f'{n}_some', n]
        elif k == 'ref':
            st.append(f'void *{n} = rapier::Unwrap(isolate, {a}, {cid(t.rust)});')
            st.append(f'if ({n} == nullptr) {fail}')
            args.append(n)
        elif k == 'own':
            st.append(f'void *{n} = rapier::Take(isolate, {a}, {cid(t.rust)});')
            st.append(f'if ({n} == nullptr) {fail}')
            args.append(n)
        elif k == 'opt_own':
            st.append(f'void *{n} = nullptr;')
            st.append(f'if (!{a}->IsNullOrUndefined() && ({n} = rapier::Take(isolate, {a}, {cid(t.rust)})) == nullptr) {fail}')
            args.append(n)
        elif k == 'vec_own':
            st.append(f'std::vector<void *> {n};')
            st.append(f'if (!rapier::TakeAll(isolate, context, {a}, {cid(t.rust)}, {n})) {fail}')
            args += [f'{n}.data()', f'{n}.size()']
        elif k == 'func':
            st.append(f'rapier::Lent {n}_lent{{&call, {a}}};')
            args.append(f'{n}_lent.Function()')
        elif k == 'object':
            args.append(f'call.ToC({a})')
        elif k == 'f32view' or (k == 'vec' and rt == 'Uint8Array'):
            ct = 'float' if k == 'f32view' else 'uint8_t'
            arr = 'Float32Array' if k == 'f32view' else 'Uint8Array'
            st.append(f'{ct} *{n} = nullptr;')
            st.append(f'size_t {n}_len = 0;')
            st.append(f'if (!rapier::TypedData<{ct}>({a}, &{n}, &{n}_len)) {{ rapier::Throw(isolate, "expected a {arr}"); {fail} }}')
            args += [n, f'{n}_len']
        elif k == 'vec':
            ct = VEC_C[t.rust]
            st.append(f'std::vector<{ct}> {n};')
            st.append(f'if (!rapier::ReadVec<{ct}>(isolate, context, {a}, {n})) {fail}')
            args += [f'{n}.data()', f'{n}.size()']
        else:
            raise ValueError(k)
    return st, args


def set_return(fn):
    r = fn.ret
    k = r.kind
    if k == 'void':
        return []
    if k == 'num':
        ct = SCALARS[r.rust][0]
        if ct == 'bool':
            return ['info.GetReturnValue().Set(r);']
        if ct in U32ISH:
            return ['info.GetReturnValue().Set(static_cast<uint32_t>(r));']
        if ct in I32ISH:
            return ['info.GetReturnValue().Set(static_cast<int32_t>(r));']
        return ['info.GetReturnValue().Set(static_cast<double>(r));']
    if k == 'enum':
        return ['info.GetReturnValue().Set(r);']
    if k == 'opt_num':
        ct = SCALARS[r.rust][0]
        val = 'out_' if ct == 'bool' else 'static_cast<double>(out_)'
        return [f'if (r) info.GetReturnValue().Set({val}); else info.GetReturnValue().SetUndefined();']
    if k in ('own', 'opt_own'):
        return [f'info.GetReturnValue().Set(rapier::Wrap(isolate, context, {cid(r.rust)}, r));']
    if k in ('vec', 'opt_vec'):
        e = r.rust
        ct = VEC_C[e]
        arr = {'f32': 'Float32Array', 'u32': 'Uint32Array', 'i32': 'Int32Array', 'u8': 'Uint8Array'}[e]
        return [f'info.GetReturnValue().Set(rapier::TypedArrayOf<{ct}, v8::{arr}>(isolate, r, canvas_rapier_vec_{e}_data, canvas_rapier_vec_{e}_len, canvas_rapier_vec_{e}_free));']
    if k == 'string':
        return ['info.GetReturnValue().Set(v8::String::NewFromUtf8(isolate, r == nullptr ? "" : r).ToLocalChecked());',
                'canvas_rapier_string_free(r);']
    raise ValueError(k)


def slow(fn):
    name = f'S_{fn.symbol}'
    call = needs_call(fn)
    fail = 'return call.Bail();' if call else 'return;'
    out = [f'static void {name}(const v8::FunctionCallbackInfo<v8::Value> &info) {{',
           '  auto isolate = info.GetIsolate();']
    if call:
        out.append('  rapier::Call call(isolate);')
        out.append('  auto context = call.context;')
    else:
        out.append('  auto context = isolate->GetCurrentContext();')
    if fn.role == 'constructor':
        out.append('  if (!info.IsConstructCall()) {')
        out.append(f'    rapier::Throw(isolate, "Class constructor {fn.cls} cannot be invoked without \'new\'");')
        out.append('    return;')
        out.append('  }')
    args = []
    if fn.receiver:
        out.append(f'  void *this_ = rapier::Unwrap(isolate, info.This(), {cid(fn.cls)});')
        out.append(f'  if (this_ == nullptr) {fail}')
        args.append('this_')
    st, a = slow_args(fn, fail)
    out += ['  ' + s for s in st]
    args += a
    if fn.ret.kind == 'opt_num':
        out.append(f'  {SCALARS[fn.ret.rust][0]} out_{{}};')
        args.append('&out_')
    joined = ', '.join(args)
    if fn.ret.kind == 'void':
        out.append(f'  {fn.symbol}({joined});')
    else:
        out.append(f'  auto r = {fn.symbol}({joined});')
    out.append('  if (call.Failed()) return;' if call else '  if (rapier::ThrowPanic(isolate)) return;')
    if fn.role == 'constructor':
        out.append(f'  rapier::Attach(isolate, info.This(), {cid(fn.cls)}, r);')
    else:
        out += ['  ' + s for s in set_return(fn)]
    out.append('}')
    return out


def fast_type(t):
    if t.kind == 'enum':
        return 'uint32_t'
    return SCALARS[t.rust][1]


def fast(fn):
    rt = 'void' if fn.ret.kind == 'void' else fast_type(fn.ret)
    ret0 = 'return;' if rt == 'void' else 'return {};'
    params = ['v8::Local<v8::Object> receiver']
    for n, t, _ in fn.params:
        params.append(f'v8::Local<v8::Value> {n}_value' if t.kind in ('ref', 'f32view') else f'{fast_type(t)} {n}')
    params.append('v8::FastApiCallbackOptions &options')
    out = [f'static {rt} F_{fn.symbol}({", ".join(params)}) {{',
           '  auto isolate = options.isolate;']
    if any(t.kind == 'f32view' for _, t, _ in fn.params):
        out.append('  v8::HandleScope scope(isolate);')
    args = []
    if fn.receiver:
        out.append(f'  void *this_ = rapier::Unwrap(isolate, receiver, {cid(fn.cls)});')
        out.append(f'  if (this_ == nullptr) {ret0}')
        args.append('this_')
    for n, t, _ in fn.params:
        if t.kind == 'ref':
            out.append(f'  void *{n} = rapier::Unwrap(isolate, {n}_value, {cid(t.rust)});')
            out.append(f'  if ({n} == nullptr) {ret0}')
            args.append(n)
        elif t.kind == 'f32view':
            out.append(f'  float *{n} = nullptr;')
            out.append(f'  size_t {n}_len = 0;')
            out.append(f'  if (!rapier::TypedData<float>({n}_value, &{n}, &{n}_len)) {{ rapier::Throw(isolate, "expected a Float32Array"); {ret0} }}')
            args += [n, f'{n}_len']
        elif t.kind == 'enum':
            args.append(n)
        else:
            args.append(f'static_cast<{SCALARS[t.rust][0]}>({n})')
    joined = ', '.join(args)
    if rt == 'void':
        out.append(f'  {fn.symbol}({joined});')
        out.append('  rapier::ThrowPanic(isolate);')
    else:
        out.append(f'  auto r = {fn.symbol}({joined});')
        out.append('  rapier::ThrowPanic(isolate);')
        out.append(f'  return static_cast<{rt}>(r);')
    out.append('}')
    out.append(f'static const v8::CFunction kFast_{fn.symbol} = v8::CFunction::Make(F_{fn.symbol});')
    return out


def tmpl(fn, data='v8::Local<v8::Value>()'):
    c = f'&kFast_{fn.symbol}' if fast_ok(fn) else 'nullptr'
    argc = len(fn.params)
    return f'v8::FunctionTemplate::New(isolate, S_{fn.symbol}, {data}, v8::Local<v8::Signature>(), {argc}, v8::ConstructorBehavior::kThrow, v8::SideEffectType::kHasSideEffect, {c})'


def emit(model, fns):
    classes = sorted(model.classes)
    out = ['// Generated by tools/physics-bindgen/rapier.py; do not edit.',
           '#include "RapierRuntime.h"',
           '',
           'namespace rapier {',
           '',
           'const FreeFn kFree[CanvasRapierClass_Count] = {']
    out += [f'    canvas_rapier_{c}_free,' for c in classes]
    out += ['};', '', 'const char *const kClassNames[CanvasRapierClass_Count] = {']
    out += [f'    "{c}",' for c in classes]
    out += ['};', '', '}  // namespace rapier', '', 'namespace {', '']
    for fn in fns:
        out += slow(fn)
        out.append('')
        if fast_ok(fn):
            out += fast(fn)
            out.append('')
    out += ['}  // namespace', '',
            'namespace rapier {', '',
            'void RegisterClasses(v8::Isolate *isolate, v8::Local<v8::Context> context, v8::Local<v8::Object> module, Templates &templates) {']
    by_cls = {}
    for fn in fns:
        by_cls.setdefault(fn.cls, []).append(fn)
    for cls in classes:
        members = by_cls.get(cls, [])
        ctor = next((f for f in members if f.role == 'constructor'), None)
        out.append('  {')
        if ctor:
            out.append(f'    auto t = v8::FunctionTemplate::New(isolate, S_{ctor.symbol});')
        else:
            out.append('    auto t = v8::FunctionTemplate::New(isolate);')
        out.append(f'    t->SetClassName(Str(isolate, "{cls}"));')
        out.append('    t->InstanceTemplate()->SetInternalFieldCount(1);')
        out.append('    auto proto = t->PrototypeTemplate();')
        out.append('    proto->Set(Str(isolate, "free"), v8::FunctionTemplate::New(isolate, rapier::Free));')
        getters = {f.js: f for f in members if f.role in ('getter', 'field')}
        setters = {f.js: f for f in members if f.role == 'setter'}
        for js in list(getters) + [s for s in setters if s not in getters]:
            g = getters.get(js)
            s = setters.get(js)
            gt = tmpl(g) if g else 'v8::Local<v8::FunctionTemplate>()'
            stt = tmpl(s) if s else 'v8::Local<v8::FunctionTemplate>()'
            out.append(f'    proto->SetAccessorProperty(Str(isolate, "{js}"), {gt}, {stt});')
        for fn in members:
            if fn.role == 'method':
                out.append(f'    proto->Set(Str(isolate, "{fn.js}"), {tmpl(fn)});')
            elif fn.role == 'static':
                out.append(f'    t->Set(Str(isolate, "{fn.js}"), {tmpl(fn)});')
        out.append(f'    templates.classes[{cid(cls)}].Reset(isolate, t);')
        out.append(f'    module->Set(context, Str(isolate, "{cls}"), t->GetFunction(context).ToLocalChecked()).Check();')
        out.append('  }')
    for fn in by_cls.get('', []):
        out.append(f'  module->Set(context, Str(isolate, "{fn.js}"), {tmpl(fn)}->GetFunction(context).ToLocalChecked()).Check();')
    out += ['}', '', '}  // namespace rapier', '']
    return '\n'.join(out)
