"""A small parser for the #[wasm_bindgen] items of the rapier.js raw layer (rustfmt-formatted Rust)."""
import os
import re
from dataclasses import dataclass, field

TOKEN = re.compile(r"""
    (?P<ws>\s+)|
    (?P<line>//[^\n]*)|
    (?P<block>/\*.*?\*/)|
    (?P<str>"(?:\\.|[^"\\])*")|
    (?P<char>'(?:\\.|[^'\\])')|
    (?P<life>'[A-Za-z_]\w*)|
    (?P<num>\d[\w.]*)|
    (?P<id>[A-Za-z_]\w*)|
    (?P<op>::|->|=>|&&|\|\||[{}()\[\]<>,;:#!&*=+\-/.@|?^%~$])
""", re.S | re.X)


def tokenize(src):
    out = []
    for m in TOKEN.finditer(src):
        kind = m.lastgroup
        if kind in ('ws', 'line', 'block'):
            continue
        out.append(m.group())
    return out


@dataclass
class Param:
    name: str
    ty: str


@dataclass
class Method:
    name: str
    receiver: str  # '', '&self', '&mut self', 'self'
    params: list
    ret: str
    attrs: list


@dataclass
class Item:
    kind: str  # struct, enum, impl, fn
    name: str
    attrs: list
    body: object = None
    methods: list = field(default_factory=list)
    variants: list = field(default_factory=list)
    fields: list = field(default_factory=list)
    file: str = ''


def match_close(toks, i, open_='{', close='}'):
    depth = 0
    while i < len(toks):
        if toks[i] == open_:
            depth += 1
        elif toks[i] == close:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise ValueError('unbalanced')


def read_attrs(toks, i):
    attrs = []
    while i < len(toks) and toks[i] == '#':
        j = i + 1
        if toks[j] == '!':
            j += 1
        end = match_close(toks, j, '[', ']')
        attrs.append(' '.join(toks[j + 1:end]))
        i = end + 1
    return attrs, i


def split_top(toks, sep=','):
    parts, cur, depth = [], [], 0
    for t in toks:
        if t in '(<[{':
            depth += 1
        elif t in ')>]}':
            depth -= 1
        if t == sep and depth == 0:
            parts.append(cur)
            cur = []
        else:
            cur.append(t)
    if cur:
        parts.append(cur)
    return parts


def ty_str(toks):
    s = ''
    for t in toks:
        if t in ('mut',) and s.endswith('&'):
            s += 'mut '
        else:
            s += t
    return s.replace('js_sys::', '').replace("&'static", '&')


DIM = 3  # the dimension being bound; rapier.js gates the other one's items with cfg(feature)


def other_dim_only(attrs):
    """True for items that belong to the other dimension."""
    this, other = f'dim{DIM}', f'dim{5 - DIM}'
    return any('cfg' in a and ((other in a and 'not' not in a) or (this in a and 'not' in a)) for a in attrs)


def bindgen(attrs):
    return [a for a in attrs if a.startswith('wasm_bindgen')]


def parse_fn(toks, i, attrs):
    # toks[i] == 'fn'
    name = toks[i + 1]
    j = i + 2
    if toks[j] == '<':
        j = match_close(toks, j, '<', '>') + 1
    end = match_close(toks, j, '(', ')')
    params, receiver = [], ''
    for part in split_top(toks[j + 1:end]):
        if not part:
            continue
        if part[-1] == 'self':
            receiver = ''.join(part).replace('mut', 'mut ')
            continue
        k = part.index(':')
        params.append(Param(''.join(part[:k]).replace('mut', ''), ty_str(part[k + 1:])))
    k = end + 1
    ret = ''
    if toks[k] == '->':
        r = k + 1
        depth = 0
        while not (toks[r] == '{' and depth == 0) and toks[r] != ';' and toks[r] != 'where':
            if toks[r] == '<':
                depth += 1
            if toks[r] == '>':
                depth -= 1
            r += 1
        ret = ty_str(toks[k + 1:r])
        k = r
    while toks[k] not in ('{', ';'):
        k += 1
    stop = match_close(toks, k) if toks[k] == '{' else k
    return Method(name, receiver, params, ret, bindgen(attrs)), stop + 1


def parse_file(path):
    toks = tokenize(open(path).read())
    items, i = [], 0
    while i < len(toks):
        attrs, i = read_attrs(toks, i)
        if i >= len(toks):
            break
        j = i
        if toks[j] == 'pub':
            j += 1
            if toks[j] == '(':
                j = match_close(toks, j, '(', ')') + 1
        t = toks[j]
        if t in ('struct', 'enum'):
            name = toks[j + 1]
            k = j + 2
            if toks[k] == '<':
                k = match_close(toks, k, '<', '>') + 1
            item = Item(t, name, attrs, file=path)
            if toks[k] == '{':
                end = match_close(toks, k)
                inner = toks[k + 1:end]
                if t == 'enum':
                    for part in split_top(inner):
                        a, p = read_attrs(part, 0)
                        if p < len(part):
                            item.variants.append((part[p], ''.join(part[p + 2:]) if '=' in part else None))
                else:
                    for part in split_top(inner):
                        a, p = read_attrs(part, 0)
                        part = part[p:]
                        if len(part) > 2 and part[0] == 'pub' and part[1] != '(' and part[2] == ':':
                            item.fields.append((part[1], ty_str(part[3:]), bindgen(a)))
                i = end + 1
            elif toks[k] == '(':
                end = match_close(toks, k, '(', ')')
                i = end + 1
                while toks[i] != ';':
                    i += 1
                i += 1
            else:
                i = k + 1
            items.append(item)
        elif t == 'impl':
            k = j + 1
            if toks[k] == '<':
                k = match_close(toks, k, '<', '>') + 1
            head = []
            while toks[k] != '{':
                head.append(toks[k])
                k += 1
            end = match_close(toks, k)
            name = head[-1] if 'for' not in head else None
            item = Item('impl', name or ' '.join(head), attrs, file=path)
            p = k + 1
            while p < end:
                a, p = read_attrs(toks, p)
                q = p
                vis = toks[q] == 'pub'
                if vis:
                    q += 1
                    if toks[q] == '(':
                        vis = False
                        q = match_close(toks, q, '(', ')') + 1
                while toks[q] in ('const', 'unsafe', 'async', 'extern'):
                    q += 1
                if toks[q] == 'fn':
                    m, p = parse_fn(toks, q, a)
                    if vis and not other_dim_only(a):
                        item.methods.append(m)
                elif p < end:
                    # Associated consts and types: skip to the end of the statement.
                    while p < end and toks[p] != ';':
                        if toks[p] == '{':
                            p = match_close(toks, p)
                        p += 1
                    p += 1
            items.append(item)
            i = end + 1
        elif t == 'fn':
            m, i = parse_fn(toks, j, attrs)
            items.append(Item('fn', m.name, attrs, body=m, file=path))
        elif t == 'mod' or t == 'use' or t == 'extern' or t == 'type' or t == 'const' or t == 'static' or t == 'macro_rules':
            while toks[i] not in (';', '{'):
                i += 1
            if toks[i] == '{':
                i = match_close(toks, i)
            i += 1
        else:
            i += 1
    return items


def parse_tree(root):
    # Modules declared under the other dimension's cfg are not compiled at all.
    gated = set()
    for dirpath, _, files in os.walk(root):
        for f in files:
            if f in ('mod.rs', 'lib.rs'):
                text = open(os.path.join(dirpath, f)).read()
                for dim, name in re.findall(r'#\[cfg\(feature = "dim(\d)"\)\]\s*(?:pub )?mod (\w+);', text):
                    if int(dim) != DIM:
                        gated.add(os.path.join(dirpath, name))
    items = []
    for dirpath, _, files in sorted(os.walk(root)):
        for f in sorted(files):
            path = os.path.join(dirpath, f)
            if f.endswith('.rs') and not any(path == g + '.rs' or path.startswith(g + os.sep) for g in gated):
                items.extend(parse_file(path))
    return items


@dataclass
class Model:
    classes: dict
    enums: dict
    functions: list


def build_model(root):
    items = parse_tree(root)
    classes, enums, functions = {}, {}, []
    for it in items:
        if other_dim_only(it.attrs) or not bindgen(it.attrs):
            continue
        if it.kind == 'struct':
            exported = it.fields if any('getter_with_clone' in a for a in it.attrs) else []
            classes.setdefault(it.name, {'methods': [], 'fields': exported, 'file': it.file})
        elif it.kind == 'enum':
            enums[it.name] = {'variants': it.variants, 'file': it.file}
        elif it.kind == 'fn':
            it.body.file = it.file
            functions.append(it.body)
    for it in items:
        if it.kind == 'impl' and bindgen(it.attrs) and not other_dim_only(it.attrs) and it.name in classes:
            classes[it.name]['methods'].extend(it.methods)
    return Model(classes, enums, functions)


if __name__ == '__main__':
    import sys
    from collections import Counter
    m = build_model(sys.argv[1])
    types = Counter()
    for c, info in m.classes.items():
        for meth in info['methods']:
            for p in meth.params:
                types['P ' + p.ty] += 1
            types['R ' + (meth.ret or '()')] += 1
        for f in info['fields']:
            types['F ' + f[1]] += 1
    print(len(m.classes), 'classes', sum(len(i['methods']) for i in m.classes.values()), 'methods', len(m.enums), 'enums', [f.name for f in m.functions])
    for t, n in sorted(types.items()):
        print(f'{n:4} {t}')
    for c, info in m.classes.items():
        if info['fields']:
            print('fields', c, info['fields'])
