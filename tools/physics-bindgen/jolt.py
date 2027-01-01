#!/usr/bin/env python3
"""Regenerates the @nativescript/canvas-jolt bindings from JoltPhysics.js's JoltJS.idl.

    python3 tools/physics-bindgen/jolt.py

Follows emscripten's WebIDL binder: the same C++ calls, the same JS object model (`ptr`, per-class
caches, `[Value]` returns in a static temp, JSImplementation classes that call back into JS). The
native side is flat: every entry point takes numbers (pointers encoded as doubles), booleans or
strings, so most of them can be V8 fast calls.
"""
import os
import re
import sys
from dataclasses import dataclass, field

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))

import webidl  # noqa: E402

CRATE = 'crates/canvas-jolt'
PKG = 'packages/canvas-jolt'

INTS = {
    'long': ('int32_t', 'cj_i32({})'),
    'unsigned long': ('uint32_t', 'cj_u32({})'),
    'short': ('int16_t', 'static_cast<int16_t>(cj_i32({}))'),
    'unsigned short': ('uint16_t', 'static_cast<uint16_t>(cj_u32({}))'),
    'byte': ('int8_t', 'static_cast<int8_t>(cj_i32({}))'),
    'octet': ('uint8_t', 'static_cast<uint8_t>(cj_u32({}))'),
}
FLOATS = {'float': 'float', 'double': 'double'}

# Classes whose methods can reach a JS listener (AddBody activates bodies, Step runs every listener,
# queries take filters). Their getters cannot, so those still get fast calls.
SYSTEM = {
    'JoltInterface', 'PhysicsSystem', 'BodyInterface', 'NarrowPhaseQuery', 'BroadPhaseQuery',
    'CharacterBase', 'Character', 'CharacterVirtual', 'CharacterVsCharacterCollisionSimple',
    'VehicleConstraint', 'Ragdoll', 'RagdollSettings', 'BodyLockInterface', 'BodyLockInterfaceLocking',
    'BodyLockInterfaceNoLock', 'SoftBodyMotionProperties', 'VehicleCollisionTester',
    'VehicleCollisionTesterRay', 'VehicleCollisionTesterCastSphere', 'VehicleCollisionTesterCastCylinder',
}
GETTER = re.compile(r'^(Get|Is|Has|Can)[A-Z0-9]')


def write(rel, text):
    path = os.path.join(ROOT, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    old = open(path).read() if os.path.exists(path) else None
    if old != text:
        with open(path, 'w') as f:
            f.write(text)
        print('wrote', rel)


@dataclass
class Fn:
    iface: 'Iface'
    name: str  # the JS member name (`GetX`, `get_mX`, `__destroy__`, the class name for constructors)
    kind: str  # ctor, method, static, get, set, destroy
    sigs: dict  # arg count -> [webidl.Arg]
    ret: webidl.Type
    ref: bool = False
    value: bool = False
    const: bool = False
    operator: str = None
    bind_to: str = None
    attr: webidl.Attribute = None
    ops: list = field(default_factory=list)

    def c_name(self, n):
        return f'canvas_jolt_{self.iface.name}_{self.name}_{n}'

    def js_name(self, n):
        return f'{self.name}_{n}'


@dataclass
class Iface:
    name: str
    cname: str
    parent: str
    js_impl: str
    no_delete: bool
    idl: webidl.Interface
    fns: list = field(default_factory=list)
    impl_ops: list = field(default_factory=list)  # ops a JSImplementation forwards to JS


class Model:
    def __init__(self, interfaces, enums):
        self.idl = interfaces
        self.enums = enums
        self.ifaces = {}
        for name, i in interfaces.items():
            parent = i.ext.get('JSImplementation') or (i.parents[0] if i.parents else None)
            self.ifaces[name] = Iface(name, i.ext.get('Prefix', '') + name, parent, i.ext.get('JSImplementation'),
                                      'NoDelete' in i.ext, i)
        self.order = sorted(self.ifaces.values(), key=lambda i: (self.depth(i.name), i.name))
        self.js_impls = [i for i in self.order if i.js_impl]
        self.risky = set()
        for i in self.js_impls:
            p = i.js_impl
            while p:
                self.risky.add(p)
                p = self.ifaces[p].parent
        for i in self.order:
            self.build(i)

    def depth(self, name):
        d = 0
        while self.ifaces[name].parent:
            name = self.ifaces[name].parent
            d += 1
        return d

    def build(self, i):
        groups = {}
        for op in i.idl.ops:
            groups.setdefault(op.name, []).append(op)
        for name, ops in groups.items():
            ctor = name == i.name
            sigs = {}
            for op in ops:
                for n in range(len(op.args) + 1):
                    if n == len(op.args) or op.args[n].optional:
                        assert n not in sigs, f'{i.name}.{name}: overloads must differ in arg count'
                        sigs[n] = op.args[:n]
            op = ops[0]
            kind = 'ctor' if ctor else 'static' if op.static else 'method'
            ret = webidl.Type(i.name) if ctor else op.ret
            i.fns.append(Fn(i, name, kind, sigs, ret, 'Ref' in op.ext, 'Value' in op.ext, 'Const' in op.ext,
                            op.ext.get('Operator'), op.ext.get('BindTo'), ops=ops))
            if i.js_impl and not ctor:
                i.impl_ops.append(Fn(i, name, kind, sigs, op.ret, const='Const' in op.ext))
        for a in i.idl.attrs:
            elem = webidl.Type(a.type.name, False, a.type.ext)
            index = [webidl.Arg('arg0', webidl.Type('long'))] if a.type.array else []
            i.fns.append(Fn(i, 'get_' + a.name, 'get', {len(index): index}, elem, const='Const' in a.type.ext, attr=a))
            if not a.readonly:
                value = webidl.Arg('arg1' if index else 'arg0', webidl.Type(a.type.name, False, {}))
                i.fns.append(Fn(i, 'set_' + a.name, 'set', {len(index) + 1: index + [value]},
                                webidl.Type('void'), attr=a))
        if not i.no_delete:
            i.fns.append(Fn(i, '__destroy__', 'destroy', {0: []}, webidl.Type('void')))

    def is_iface(self, t):
        return t.name in self.ifaces

    def is_enum(self, t):
        return t.name in self.enums

    def fast(self, fn, args):
        """Whether the entry point may run as a V8 fast call, which must never call back into JS."""
        i = fn.iface
        if fn.ret.name == 'DOMString' or any(a.type.name == 'DOMString' for a in args):
            return False
        if i.js_impl or i.name in self.risky:
            return False
        if fn.kind in ('get', 'set'):
            return True
        if i.name in SYSTEM and not (fn.kind == 'method' and GETTER.match(fn.name)):
            return False
        return not any(a.type.name in self.risky for a in args)


# C ABI

def abi_arg(t):
    return 'const char *' if t.name == 'DOMString' else 'bool' if t.name == 'boolean' else 'double'


def abi_ret(t):
    return 'void' if t.name == 'void' else 'const char *' if t.name == 'DOMString' else 'double'


def c_params(fn, args):
    params = [] if fn.kind in ('ctor', 'static') else ['double self_']
    params += [f'{abi_arg(a.type)}{"" if abi_arg(a.type).endswith("*") else " "}a{j}' for j, a in enumerate(args)]
    return ', '.join(params) or 'void'


def c_proto(fn, n, args):
    ret = abi_ret(fn.ret)
    return f'{ret}{"" if ret.endswith("*") else " "}{fn.c_name(n)}({c_params(fn, args)})'


class CEmitter:
    def __init__(self, m):
        self.m = m

    def ctype(self, t, const=False):
        """emscripten's type_to_c for a value crossing the C++ call."""
        c = 'const ' if const else ''
        if t.name in self.m.ifaces:
            return f'{c}{self.m.ifaces[t.name].cname} *'
        if t.name in INTS:
            return INTS[t.name][0]
        if t.name in FLOATS:
            return FLOATS[t.name]
        if t.name == 'boolean':
            return 'bool'
        if t.name in ('any', 'VoidPtr'):
            return f'{c}void *'
        if t.name == 'DOMString':
            return 'const char *'
        return t.name  # enums

    def fail(self, fn, message):
        r = abi_ret(fn.ret)
        call = f'cj_fail("{fn.iface.name}.{fn.name}: {message}")'
        if r == 'void':
            return f'{{ {call}; return; }}'
        if r == 'double':
            return f'return {call};'
        return f'{{ {call}; return nullptr; }}'

    def arg(self, fn, j, a, lines, deref):
        t = a.type
        v = f'a{j}'
        if t.name in self.m.ifaces:
            ptr = self.ctype(t, 'Const' in t.ext)
            lines.append(f'  auto *p{j} = static_cast<{ptr}>(cj_ptr({v}));')
            if deref:
                lines.append(f'  if (!p{j}) {self.fail(fn, f"argument {j + 1} is null")}')
                return f'*p{j}'
            return f'p{j}'
        if t.name in INTS:
            return INTS[t.name][1].format(v)
        if t.name in FLOATS:
            return f'static_cast<{FLOATS[t.name]}>({v})' if t.name == 'float' else v
        if t.name == 'boolean' or t.name == 'DOMString':
            return v
        if t.name in ('any', 'VoidPtr'):
            return f'cj_ptr({v})'
        if t.name in self.m.enums:
            return f'static_cast<{t.name}>(cj_i32({v}))'
        raise ValueError(f'{fn.iface.name}.{fn.name}: unsupported argument type {t.name}')

    def function(self, fn, n, args):
        i = fn.iface
        lines = [f'CJ_EXPORT {c_proto(fn, n, args)} {{']
        if fn.kind not in ('ctor', 'static'):
            lines.append(f'  auto *self = static_cast<{i.cname} *>(cj_ptr(self_));')
            lines.append(f'  if (!self) {self.fail(fn, "this is null")}')
        op = (fn.operator or '').strip()
        call_args = []
        for j, a in enumerate(args):
            deref = 'Ref' in a.type.ext or (op and j == 0 and ('Value' in a.type.ext))
            if fn.kind == 'set' and j == len(args) - 1 and fn.attr is not None:
                deref = 'Ref' in fn.attr.type.ext or 'Value' in fn.attr.type.ext
            call_args.append(self.arg(fn, j, a, lines, deref))
        joined = ', '.join(call_args)
        ret = fn.ret
        if fn.kind == 'ctor':
            lines.append(f'  return cj_from_ptr(new {i.cname}({joined}));')
            lines.append('}')
            return '\n'.join(lines)
        if fn.kind == 'destroy':
            call = 'delete self'
        elif fn.kind == 'get':
            a = fn.attr
            index = f'[{call_args[0]}]' if a.type.array else ''
            amp = '&' if ('Ref' in a.type.ext or 'Value' in a.type.ext) else ''
            call = f'{amp}self->{a.name}{index}'
        elif fn.kind == 'set':
            a = fn.attr
            index = f'[{call_args[0]}]' if a.type.array else ''
            call = f'self->{a.name}{index} = {call_args[-1]}'
        elif op:
            if op == '[]':
                call = f'((*self)[{call_args[0]}])'
            else:
                call = f'(*self {op} {call_args[0]})'
        else:
            target = fn.bind_to or fn.name
            call = f'{i.cname}::{target}({joined})' if fn.kind == 'static' else f'self->{target}({joined})'
        lines += self.ret(fn, call)
        lines.append('}')
        return '\n'.join(lines)

    def ret(self, fn, call):
        t = fn.ret
        if t.name == 'void':
            return [f'  {call};']
        if t.name in self.m.ifaces:
            cname = self.m.ifaces[t.name].cname
            if fn.value:
                return [f'  static thread_local {cname} temp;', f'  temp = {call};', '  return cj_from_ptr(&temp);']
            if fn.ref:
                return [f'  return cj_from_ptr(&{call});']
            return [f'  {self.ctype(t, fn.const)}r = {call};', '  return cj_from_ptr(r);']
        if t.name == 'DOMString':
            return [f'  return {call};']
        if t.name == 'boolean':
            return [f'  return ({call}) ? 1.0 : 0.0;']
        if t.name in ('any', 'VoidPtr'):
            return [f'  return cj_from_ptr({call});']
        if t.name in self.m.enums:
            return [f'  return static_cast<double>(static_cast<int>({call}));']
        return [f'  return static_cast<double>({call});']

    def impl_class(self, i, impl_index):
        base = self.m.ifaces[i.js_impl].cname
        out = [f'class {i.name} : public {base} {{', 'public:', '  CJLive cj_live_;']
        for mid, fn in enumerate(i.impl_ops):
            args = fn.sigs[max(fn.sigs)]
            decl, enc = [], []
            for a in args:
                t = a.type
                c = 'const ' if 'Const' in t.ext else ''
                if t.name in self.m.ifaces:
                    cn = self.m.ifaces[t.name].cname
                    if 'Ref' in t.ext:
                        decl.append(f'{c}{cn} &{a.name}')
                        enc.append(f'cj_from_ptr(&{a.name})')
                    elif 'Value' in t.ext:
                        decl.append(f'{c}{cn} {a.name}')
                        enc.append(f'cj_from_ptr(&{a.name})')
                    else:
                        decl.append(f'{c}{cn} *{a.name}')
                        enc.append(f'cj_from_ptr({a.name})')
                elif t.name == 'DOMString':
                    decl.append(f'const char *{a.name}')
                    enc.append(f'cj_from_ptr({a.name})')
                elif t.name in ('any', 'VoidPtr'):
                    decl.append(f'{c}void *{a.name}')
                    enc.append(f'cj_from_ptr({a.name})')
                elif t.name == 'boolean':
                    decl.append(f'bool {a.name}')
                    enc.append(f'({a.name} ? 1.0 : 0.0)')
                elif t.name in self.m.enums:
                    decl.append(f'{t.name} {a.name}')
                    enc.append(f'static_cast<double>(static_cast<int>({a.name}))')
                else:
                    decl.append(f'{self.ctype(t)} {a.name}')
                    enc.append(f'static_cast<double>({a.name})')
            r = fn.ret.name
            if r == 'void':
                rtype, wrap = 'void', '{}'
            elif r == 'boolean':
                rtype, wrap = 'bool', 'cj_i32({}) != 0'
            elif r in INTS:
                rtype, wrap = INTS[r][0], f'static_cast<{INTS[r][0]}>({INTS[r][1]})'
            elif r in FLOATS:
                rtype, wrap = FLOATS[r], f'static_cast<{FLOATS[r]}>({{}})'
            elif r in self.m.enums:
                rtype, wrap = r, f'static_cast<{r}>(cj_i32({{}}))'
            else:
                raise ValueError(f'{i.name}.{fn.name}: a JS implementation cannot return {r}')
            const = ' const' if fn.const else ''
            argv = 'nullptr'
            out.append(f'  {rtype} {fn.name}({", ".join(decl)}){const} {{')
            if enc:
                out.append(f'    const double cj_args[] = {{{", ".join(enc)}}};')
                argv = 'cj_args'
            call = f'cj_dispatch({impl_index}, this, {mid}, {argv}, {len(enc)})'
            out.append(f'    {"" if r == "void" else "return "}{wrap.format(call)};')
            out.append('  }')
        out.append('};')
        return '\n'.join(out)

    def emit(self):
        m = self.m
        out = ['// Generated by tools/physics-bindgen/jolt.py from JoltJS.idl. Do not edit.', '']
        for k, i in enumerate(m.js_impls):
            out.append(self.impl_class(i, k))
            out.append('')
        out.append('extern "C" {')
        for i in m.order:
            out.append(f'\n// {i.name}\n')
            for fn in i.fns:
                for n, args in sorted(fn.sigs.items()):
                    out.append(self.function(fn, n, args))
        values = [v for e in m.enums.values() for v in e.values]
        out.append('\nstatic const int kEnumValues[] = {')
        out += [f'  static_cast<int>({v}),' for v in values]
        out.append('};')
        out.append(f'CJ_EXPORT uint32_t canvas_jolt_enum_count(void) {{ return {len(values)}; }}')
        out.append('CJ_EXPORT const int *canvas_jolt_enum_values(void) { return kEnumValues; }')
        out.append('\n}  // extern "C"\n')
        return '\n'.join(out)

    def header(self):
        m = self.m
        out = ['// Generated by tools/physics-bindgen/jolt.py from JoltJS.idl. Do not edit.',
               '#pragma once', '', '#include <stdbool.h>', '#include <stdint.h>', '',
               '#include "canvas_jolt_runtime.h"', '', '#ifdef __cplusplus', 'extern "C" {', '#endif', '']
        for i in m.order:
            for fn in i.fns:
                for n, args in sorted(fn.sigs.items()):
                    out.append(f'{c_proto(fn, n, args)};')
        out += ['', 'uint32_t canvas_jolt_enum_count(void);', 'const int *canvas_jolt_enum_values(void);', '',
                '#ifdef __cplusplus', '}', '#endif', '']
        return '\n'.join(out)


def entries(m):
    """Every entry point as (group, iface, fn, n, args), grouped per interface."""
    out = []
    for gi, i in enumerate(m.order):
        for fn in i.fns:
            for n, args in sorted(fn.sigs.items()):
                out.append((gi, i, fn, n, args))
    return out


# V8

def emit_v8(m):
    out = ['// Generated by tools/physics-bindgen/jolt.py from JoltJS.idl. Do not edit.',
           '#include "JoltRuntime.h"', '', 'namespace jolt {', '',
           'const char *const kGroups[] = {']
    out += [f'    "{i.name}",' for i in m.order]
    out += ['};', f'const uint32_t kGroupCount = {len(m.order)};', '', 'const Entry kEntries[] = {']
    fast = 0
    total = 0
    for gi, i, fn, n, args in entries(m):
        total += 1
        c = fn.c_name(n)
        argc = len(args) + (0 if fn.kind in ('ctor', 'static') else 1)
        f = 'nullptr'
        if m.fast(fn, args):
            f = f'&Bind<decltype(&{c}), &{c}>::kFast'
            fast += 1
        out.append(f'    {{{gi}, "{fn.js_name(n)}", &Bind<decltype(&{c}), &{c}>::Slow, {f}, {argc}}},')
    out += ['};', f'const uint32_t kEntryCount = {total};', '', '}  // namespace jolt', '']
    print(f'v8: {fast} of {total} entry points have fast calls')
    return '\n'.join(out)


# Node-API (napi-rs crate, raw sys calls)

def emit_napi(m):
    out = ['// Generated by tools/physics-bindgen/jolt.py from JoltJS.idl. Do not edit.',
           '#![allow(non_snake_case, clippy::all)]', '',
           'use napi::sys::{napi_callback_info, napi_env, napi_value};', '',
           'use crate::rt::*;', '', 'unsafe extern "C" {']
    rs = {'double': 'f64', 'bool': 'bool', 'const char *': '*const c_char', 'void': '()'}
    es = entries(m)
    for gi, i, fn, n, args in es:
        params = [] if fn.kind in ('ctor', 'static') else ['self_: f64']
        params += [f'a{j}: {rs[abi_arg(a.type)]}' for j, a in enumerate(args)]
        r = rs[abi_ret(fn.ret)]
        out.append(f'    fn {fn.c_name(n)}({", ".join(params)}){"" if r == "()" else " -> " + r};')
    out += ['}', '']
    for k, (gi, i, fn, n, args) in enumerate(es):
        argc = len(args) + (0 if fn.kind in ('ctor', 'static') else 1)
        conv = []
        types = ([] if fn.kind in ('ctor', 'static') else ['double']) + [abi_arg(a.type) for a in args]
        pre = []
        for j, t in enumerate(types):
            if t == 'double':
                conv.append(f'num(env, a[{j}])')
            elif t == 'bool':
                conv.append(f'flag(env, a[{j}])')
            else:
                pre.append(f'    let s{j} = string(env, a[{j}]);')
                conv.append(f's{j}.as_ptr()')
        r = abi_ret(fn.ret)
        call = f'{fn.c_name(n)}({", ".join(conv)})'
        body = [f'unsafe extern "C" fn f{k}(env: napi_env, {"info" if argc else "_info"}: napi_callback_info) -> napi_value {{',
                '  unsafe {'] + ([f'    let a = args::<{argc}>(env, info);'] if argc else []) + pre
        if r == 'void':
            body += [f'    {call};', '    done(env, undefined(env))']
        elif r == 'double':
            body += [f'    let r = {call};', '    done(env, number(env, r))']
        else:
            body += [f'    let r = {call};', '    done(env, cstring(env, r))']
        body += ['  }', '}']
        out += body
    out += ['', 'pub const GROUPS: &[&str] = &[']
    out += [f'    "{i.name}",' for i in m.order]
    out += ['];', '', 'pub const ENTRIES: &[(u16, &str, Callback)] = &[']
    for k, (gi, i, fn, n, args) in enumerate(es):
        out.append(f'    ({gi}, "{fn.js_name(n)}", f{k}),')
    out += ['];', '']
    return '\n'.join(out)


# JS glue

class JSEmitter:
    def __init__(self, m):
        self.m = m

    def function(self, fn):
        i = fn.iface
        lo, hi = min(fn.sigs), max(fn.sigs)
        all_args = fn.sigs[hi]
        names = [a.name if a.name else f'arg{j}' for j, a in enumerate(all_args)]
        body = []
        instance = fn.kind not in ('ctor', 'static')
        pre = ['self'] if instance else []
        if instance:
            body.append('  const self = this.ptr;')
        for j, a in enumerate(all_args):
            t = a.type
            if t.name in self.m.ifaces or t.name in ('any', 'VoidPtr', 'DOMString'):
                body.append(f'  if ({names[j]} && typeof {names[j]} === "object") {names[j]} = {names[j]}.ptr;')
        g = f'G{self.m.order.index(i)}'
        ctor = fn.kind == 'ctor'
        ret = fn.ret.name

        def call(n):
            c = f'{g}.{fn.js_name(n)}({", ".join(pre + names[:n])})'
            if ctor:
                return f'this.ptr = {c}; {i.name}.__cache__.set(this.ptr, this)'
            if ret == 'void':
                return c
            if ret in self.m.ifaces:
                return f'return wrapPointer({c}, {ret})'
            if ret == 'boolean':
                return f'return !!{c}'
            return f'return {c}'
        for n in range(lo, hi):
            if n in fn.sigs:
                tail = '; return' if ctor or ret == 'void' else ''
                body.append(f'  if ({names[n]} === undefined) {{ {call(n)}{tail}; }}')
        body.append(f'  {call(hi)};')
        return f'function{" " + i.name if ctor else ""}({", ".join(names)}) {{\n' + '\n'.join(body) + '\n}'

    def emit(self):
        m = self.m
        out = ['// Generated by tools/physics-bindgen/jolt.py from JoltJS.idl. Do not edit.',
               '// @ts-nocheck', '/* eslint-disable */', '',
               'export function createJolt(native) {', '  const Module = {};',
               '  const rt = native.__runtime;']
        for gi, i in enumerate(m.order):
            out.append(f'  const G{gi} = native.{i.name};')
        out.append(PRELUDE)
        for i in m.order:
            out.append(f'\n  // {i.name}')
            ctor = next((f for f in i.fns if f.kind == 'ctor'), None)
            if ctor:
                out.append(indent(self.function(ctor), 2))
            else:
                out.append(f'  function {i.name}() {{ throw "cannot construct a {i.name}, no constructor in IDL"; }}')
            parent = i.parent or 'WrapperObject'
            out.append(f'  defineClass({i.name}, {parent}, "{i.name}");')
            for fn in i.fns:
                if fn.kind == 'ctor':
                    continue
                proto = f'{i.name}.prototype'
                out.append(f'  {proto}.{fn.name} = ' + indent(self.function(fn), 2).lstrip() + ';')
                if fn.kind == 'static':
                    out.append(f'  {i.name}.{fn.name} = {proto}.{fn.name};')
            for fn in i.fns:
                if fn.kind == 'get':
                    a = fn.attr
                    setter = '' if a.readonly else f', set: {i.name}.prototype.set_{a.name}'
                    out.append(f'  Object.defineProperty({i.name}.prototype, "{a.name}", '
                               f'{{ get: {i.name}.prototype.get_{a.name}{setter} }});')
        values = [v for e in m.enums.values() for v in e.values]
        out.append('\n  const enumValues = rt.enumValues();')
        out.append('  ' + json_list(values) + '.forEach((name, i) => { Module[name] = enumValues[i]; });')
        impls = ', '.join(f'[{i.name}, {json_list([f.name for f in i.impl_ops])}]' for i in m.js_impls)
        out.append(f'  const impls = [{impls}];')
        out.append(DISPATCH)
        out.append('  return Module;')
        out.append('}')
        return '\n'.join(out) + '\n'


class TSEmitter:
    """Declarations in the shape of JoltPhysics.js's types.d.ts: `Jolt.Body` and friends."""

    def __init__(self, m):
        self.m = m

    def type(self, t, impl=False):
        n = t.name
        if n in self.m.ifaces:
            return 'number' if impl else n
        if n in INTS or n in FLOATS or n in ('any', 'VoidPtr'):
            return 'number'
        if n == 'boolean':
            return 'number' if impl else 'boolean'
        if n == 'DOMString':
            return 'number' if impl else 'string'
        if n == 'void':
            return 'void'
        if n in self.m.enums:
            return n
        raise ValueError(n)

    def params(self, args, impl=False):
        out = []
        for a in args:
            out.append(f'{a.name}{"?" if a.optional else ""}: {self.type(a.type, impl)}')
        return ', '.join(out)

    def emit(self):
        m = self.m
        out = ['// Generated by tools/physics-bindgen/jolt.py from JoltJS.idl. Do not edit.', '',
               'declare namespace Jolt {']
        out.append(TS_PRELUDE)
        for e in m.enums.values():
            out.append(f'  type {e.name} = number;')
            for v in e.values:
                out.append(f'  const {v}: {e.name};')
        for i in m.order:
            ext = f' extends {i.parent}' if i.parent else ''
            out.append(f'  class {i.name}{ext} {{')
            impl_names = {f.name for f in i.impl_ops}
            for fn in i.fns:
                if fn.kind == 'ctor':
                    for op in fn.ops:
                        out.append(f'    constructor({self.params(op.args)});')
                elif fn.kind in ('method', 'static'):
                    impl = fn.name in impl_names
                    for op in fn.ops:
                        sig = f"{fn.name}({self.params(op.args, impl)}): {self.type(fn.ret)};"
                        out.append(f'    {sig}')
                        if fn.kind == 'static':
                            out.append(f'    static {sig}')
                elif fn.kind == 'get':
                    a = fn.attr
                    t = self.type(fn.ret)
                    index = 'arg0: number' if a.type.array else ''
                    out.append(f'    {fn.name}({index}): {t};')
                    if not a.type.array:
                        out.append(f'    {"readonly " if a.readonly else ""}{a.name}: {t};')
                elif fn.kind == 'set':
                    a = fn.attr
                    t = self.type(webidl.Type(a.type.name))
                    index = 'arg0: number, arg1' if a.type.array else 'arg0'
                    out.append(f'    {fn.name}({index}: {t}): void;')
                elif fn.kind == 'destroy':
                    out.append('    __destroy__(): void;')
            out.append('  }')
        out.append('}')
        out.append('')
        out.append('export default Jolt;')
        return '\n'.join(out) + '\n'


TS_PRELUDE = """  type Class<T> = { prototype: T };
  function destroy(obj: any): void;
  function wrapPointer<T>(ptr: number, cls: Class<T>): T;
  function castObject<T>(obj: any, cls: Class<T>): T;
  function compare(a: any, b: any): boolean;
  function getPointer(obj: any): number;
  function getClass(obj: any): Function;
  function getCache(cls?: Function): Map<number, any>;
  const NULL: any;
  function UTF8ToString(ptr: number, maxBytesToRead?: number): string;
  function _malloc(size: number): number;
  function _free(ptr: number): void;
  function _webidl_malloc(size: number): number;
  function _webidl_free(ptr: number): void;
  /** Views `byteLength` bytes of native memory at `ptr`, without copying; stands in for `HEAPF32.buffer` and friends. */
  function memoryView(ptr: number, byteLength: number): ArrayBuffer;
  /**
   * Writes where the bodies are to `out`, a column-major 4x4 matrix each: the layout of three.js's
   * `InstancedMesh.instanceMatrix.array`. Returns how many of them changed.
   *
   * `ids` holds `body.GetID().GetIndexAndSequenceNumber()` of each body, and `scales` one or three
   * numbers per body. The matrix of a body that was destroyed stays as it is.
   */
  function writeBodyMatrices(system: PhysicsSystem, ids: Uint32Array, out: Float32Array, scales?: Float32Array): number;"""


def json_list(items):
    return '[' + ', '.join(f'"{x}"' for x in items) + ']'


def indent(text, n):
    pad = ' ' * n
    return '\n'.join(pad + line if line else line for line in text.split('\n'))


PRELUDE = r'''
  function WrapperObject() {}
  WrapperObject.prototype.__class__ = WrapperObject;
  WrapperObject.__cache__ = new Map();
  Module.WrapperObject = WrapperObject;

  function defineClass(cls, parent, name) {
    cls.prototype = Object.create(parent.prototype);
    cls.prototype.constructor = cls;
    cls.prototype.__class__ = cls;
    cls.__cache__ = new Map();
    Module[name] = cls;
  }

  function getCache(cls) {
    return (cls || WrapperObject).__cache__;
  }
  function wrapPointer(ptr, cls) {
    const cache = getCache(cls);
    let ret = cache.get(ptr);
    if (ret) return ret;
    ret = Object.create((cls || WrapperObject).prototype);
    ret.ptr = ptr;
    cache.set(ptr, ret);
    return ret;
  }
  function castObject(obj, cls) {
    return wrapPointer(obj.ptr, cls);
  }
  function destroy(obj) {
    if (!obj.__destroy__) throw 'Error: Cannot destroy object. (Did you create it yourself?)';
    obj.__destroy__();
    getCache(obj.__class__).delete(obj.ptr);
  }
  Module.getCache = getCache;
  Module.wrapPointer = wrapPointer;
  Module.castObject = castObject;
  Module.NULL = wrapPointer(0);
  Module.destroy = destroy;
  Module.compare = (a, b) => a.ptr === b.ptr;
  Module.getPointer = (obj) => obj.ptr;
  Module.getClass = (obj) => obj.__class__;
  Module.UTF8ToString = (ptr, maxBytesToRead) => rt.UTF8ToString(ptr, maxBytesToRead);
  Module._webidl_malloc = Module._malloc = (size) => rt.malloc(size);
  Module._webidl_free = Module._free = (ptr) => rt.free(ptr);
  // Native memory is not one heap; this views `byteLength` bytes at a pointer without copying.
  Module.memoryView = (ptr, byteLength) => rt.memoryView(ptr, byteLength);
  Module.writeBodyMatrices = (system, ids, out, scales) => {
    if (!(ids instanceof Uint32Array) || !(out instanceof Float32Array) || (scales && !(scales instanceof Float32Array))) {
      throw new TypeError('writeBodyMatrices takes a Uint32Array of body ids and Float32Arrays');
    }
    return rt.writeBodyMatrices(system.ptr, ids, out, scales);
  };
'''

DISPATCH = r'''
  rt.setDispatcher(function (impl, ptr, method, ...args) {
    const [cls, names] = impls[impl];
    const self = cls.__cache__.get(ptr);
    const name = names[method];
    if (!self || !Object.prototype.hasOwnProperty.call(self, name)) {
      throw 'a JSImplementation must implement all functions, you forgot ' + cls.name + '::' + name + '.';
    }
    return self[name](...args);
  });
'''


def main():
    interfaces, enums = webidl.parse(open(os.path.join(ROOT, CRATE, 'JoltJS.idl')).read())
    m = Model(interfaces, enums)
    c = CEmitter(m)
    write(f'{CRATE}/JoltBindings.inc', c.emit())
    header = c.header()
    write(f'{CRATE}/canvas_jolt.h', header)
    write(f'{PKG}/platforms/ios/src/cpp/canvas_jolt.h', header)
    write(f'{PKG}/platforms/ios/src/cpp/canvas_jolt_runtime.h', open(os.path.join(ROOT, CRATE, 'canvas_jolt_runtime.h')).read())
    write(f'{PKG}/platforms/ios/src/cpp/JoltGenerated.cpp', emit_v8(m))
    write('crates/canvas-jolt-napi/src/generated.rs', emit_napi(m))
    write(f'{PKG}/src/glue.ts', JSEmitter(m).emit())
    write(f'{PKG}/src/types.d.ts', TSEmitter(m).emit())


if __name__ == '__main__':
    main()
