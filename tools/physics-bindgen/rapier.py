#!/usr/bin/env python3
"""Regenerates @nativescript/canvas-rapier3d and canvas-rapier2d from the vendored rapier.js.

    python3 tools/physics-bindgen/rapier.py

Reads crates/canvas-rapier/src (upstream rapier.js src/, unchanged but for the `bindgen_values` and
`threads` modules) and src.ts, and writes for each dimension the C ABI, its header, the V8 and
Node-API bindings and the TypeScript wrapper. canvas-rapier2d's platform glue is derived from
canvas-rapier3d's.
"""
import glob
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))

from model import load  # noqa: E402
import emit_c  # noqa: E402


def write(rel, text):
    path = os.path.join(ROOT, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    old = open(path).read() if os.path.exists(path) else None
    if old != text:
        with open(path, 'w') as f:
            f.write(text)
        print('wrote', rel)


def publish_modules(src):
    """wasm-bindgen ignores Rust visibility; the bindings name every raw type by its file path."""
    for dirpath, _, files in os.walk(src):
        for f in files:
            if f in ('mod.rs', 'lib.rs'):
                path = os.path.join(dirpath, f)
                text = open(path).read()
                new = re.sub(r'(?m)^mod (\w+);', r'pub mod \1;', text)
                if new != text:
                    write(os.path.relpath(path, ROOT), new)


def export_names(rust, dim):
    """Both dimensions can load into one iOS app, so each exports its own C symbols."""
    return re.sub(r'#\[no_mangle\]\n(pub unsafe extern "C" fn canvas_rapier_(\w+))',
                  lambda m: f'#[export_name = "canvas_rapier{dim}d_{m.group(2)}"]\n{m.group(1)}', rust)


def cxx_names(text, dim):
    """The C header and V8 binding of one dimension, named apart from the other's."""
    text = re.sub(r'canvas_rapier_', f'canvas_rapier{dim}d_', text)
    text = text.replace('canvas_rapier.h', f'canvas_rapier{dim}d.h')
    text = re.sub(r'CanvasRapier(?![23]D)', f'CanvasRapier{dim}D', text)
    text = text.replace('RapierRuntime.h', f'Rapier{dim}DRuntime.h')
    text = re.sub(r'namespace rapier\b', f'namespace rapier{dim}d', text)
    return re.sub(r'\brapier::', f'rapier{dim}d::', text)


def preprocess_ts(dim):
    """rapier.js's own step (rapier-compat/gen_src.sh): drop the other dimension's #if blocks."""
    src = os.path.join(ROOT, 'crates', 'canvas-rapier', 'src.ts')
    files = {}
    for dirpath, _, names in os.walk(src):
        for name in names:
            path = os.path.join(dirpath, name)
            out, skipping = [], False
            for line in open(path).read().split('\n'):
                if not skipping and f'#if DIM{5 - dim}' in line:
                    skipping = True
                if not skipping:
                    out.append(line)
                elif '#endif' in line:
                    skipping = False
            files[os.path.relpath(path, src)] = '\n'.join(out)
    files['init.ts'] = open(os.path.join(ROOT, 'crates', 'canvas-rapier', 'compat', 'init.ts')).read()
    files['poses.ts'] = open(os.path.join(ROOT, 'crates', 'canvas-rapier', 'compat', 'poses.ts')).read()
    files['raw.ts'] = "export * from './poses';"
    # rapier.js compiles from rapier.ts, so a file only the other dimension imports (the 3D vehicle
    # controller) is never built; the package's tsconfig takes every file, so leave those out.
    seen, todo = set(), ['rapier.ts']
    while todo:
        rel = todo.pop()
        if rel in seen:
            continue
        seen.add(rel)
        for spec in re.findall(r'from\s+["\'](\.[^"\']*)["\']', files[rel]):
            base = os.path.normpath(os.path.join(os.path.dirname(rel), spec))
            todo += [p for p in (base + '.ts', os.path.join(base, 'index.ts')) if p in files][:1]
    return {rel: ts for rel, ts in files.items() if rel in seen and rel != 'raw.ts'}


def pose_writers(src):
    """RawRigidBodySet methods whose Rust code can move or remove the body their handle names."""
    found = set()
    for path in glob.glob(os.path.join(src, 'dynamics', 'rigid_body*.rs')):
        text = open(path).read()
        for m in re.finditer(r'pub fn (\w+)\s*\(', text):
            start = text.index('{', m.end())
            depth, end = 0, start
            for end in range(start, len(text)):
                depth += {'{': 1, '}': -1}.get(text[end], 0)
                if depth == 0:
                    break
            if re.search(r'set_(translation|rotation|position|body_type|enabled)\b|position_mut|\.remove\(', text[start:end]):
                found.add(m.group(1))
    return found


def derive_2d_package():
    """canvas-rapier2d's glue is canvas-rapier3d's with the names swapped."""
    base = os.path.join(ROOT, 'packages', 'canvas-rapier3d')
    skip = ('src/', 'README.md', 'package.json', 'platforms/ios/src/cpp/Rapier3DGenerated.cpp',
            'platforms/ios/src/cpp/canvas_rapier3d.h', 'platforms/ios/NativeScriptV8', 'platforms/harmonyos/lib/')
    tracked = subprocess.run(['git', 'ls-files', '-z', 'packages/canvas-rapier3d'], cwd=ROOT,
                             capture_output=True, check=True).stdout.decode().split('\0')
    for path in filter(None, tracked):
        rel = os.path.relpath(path, 'packages/canvas-rapier3d')
        if rel.startswith(skip) or not os.path.exists(os.path.join(ROOT, path)):
            continue
        target = os.path.join('packages', 'canvas-rapier2d', rel.replace('3d', '2d').replace('3D', '2D'))
        data = open(os.path.join(ROOT, path), 'rb').read()
        try:
            text = data.decode()
        except UnicodeDecodeError:
            os.makedirs(os.path.dirname(os.path.join(ROOT, target)), exist_ok=True)
            open(os.path.join(ROOT, target), 'wb').write(data)
            continue
        write(target, text.replace('rapier3d', 'rapier2d').replace('Rapier3D', 'Rapier2D').replace('RAPIER3D', 'RAPIER2D').replace('Rapier3d', 'Rapier2d'))
        os.chmod(os.path.join(ROOT, target), os.stat(os.path.join(ROOT, path)).st_mode)


def main():
    import emit_napi
    import emit_ts
    import emit_v8
    import rustparse

    src = os.path.join(ROOT, 'crates', 'canvas-rapier', 'src')
    publish_modules(src)
    lib = os.path.join(src, 'lib.rs')
    text = open(lib).read()
    for module in ('bindgen_values', 'threads', 'poses'):
        if f'mod {module};' not in text:
            text = text.rstrip('\n') + f'\npub mod {module};\n'
    write('crates/canvas-rapier/src/lib.rs', text)

    values = {}
    for dim in (3, 2):
        rustparse.DIM = dim
        model, fns = load(src)
        pkg = f'packages/canvas-rapier{dim}d'
        for block in emit_c.emit_values(model).split('\n\n')[1:]:
            values.setdefault(block.strip('\n'), []).append(dim)
        write(f'crates/canvas-rapier-c/src/generated{dim}d.rs', export_names(emit_c.emit_rust(model, fns), dim))
        write(f'crates/canvas-rapier-napi/src/generated{dim}d.rs', emit_napi.emit(model, fns))
        write(f'{pkg}/platforms/ios/src/cpp/canvas_rapier{dim}d.h', cxx_names(emit_c.emit_header(model, fns), dim))
        write(f'{pkg}/platforms/ios/src/cpp/Rapier{dim}DGenerated.cpp', cxx_names(emit_v8.emit(model, fns), dim))
        for rel, ts in preprocess_ts(dim).items():
            write(f'{pkg}/src/{rel}', ts)
        write(f'{pkg}/src/raw.ts', emit_ts.emit(model, fns, dim, pose_writers(src)))

    head = emit_c.emit_values(model).split('\n\n')[0]
    blocks = [b if len(dims) == 2 else f'#[cfg(feature = "dim{dims[0]}")]\n{b}' for b, dims in values.items()]
    write('crates/canvas-rapier/src/bindgen_values.rs', '\n\n'.join([head] + blocks) + '\n')
    derive_2d_package()


if __name__ == '__main__':
    main()
