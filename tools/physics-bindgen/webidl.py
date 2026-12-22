"""The WebIDL subset emscripten's WebIDL binder accepts (and JoltJS.idl uses)."""
import re
from dataclasses import dataclass, field

TOKEN = re.compile(r'''
    (?P<ws>\s+)|
    (?P<line>//[^\n]*)|
    (?P<block>/\*.*?\*/)|
    (?P<str>"[^"]*")|
    (?P<num>-?\d+(?:\.\d+)?)|
    (?P<id>[A-Za-z_][A-Za-z0-9_]*)|
    (?P<op>[{}()\[\];:,=<>?])
''', re.S | re.X)

MULTI = ['unsigned long long', 'long long', 'unsigned long', 'unsigned short', 'unrestricted double', 'unrestricted float']


@dataclass
class Type:
    name: str  # 'float', 'unsigned long', 'DOMString', 'VoidPtr', an interface or enum name
    array: bool = False  # T[]
    ext: dict = field(default_factory=dict)  # Const, Ref, Value, ...

    def has(self, key):
        return key in self.ext


@dataclass
class Arg:
    name: str
    type: Type
    optional: bool = False


@dataclass
class Operation:
    name: str
    ret: Type
    args: list
    static: bool = False
    ext: dict = field(default_factory=dict)


@dataclass
class Attribute:
    name: str
    type: Type
    readonly: bool = False
    static: bool = False


@dataclass
class Interface:
    name: str
    ext: dict
    ops: list = field(default_factory=list)
    attrs: list = field(default_factory=list)
    parents: list = field(default_factory=list)  # from `X implements Y;`


@dataclass
class Enum:
    name: str
    values: list


def tokenize(src):
    out = []
    for m in TOKEN.finditer(src):
        if m.lastgroup in ('ws', 'line', 'block'):
            continue
        out.append(m.group())
    return out


class Parser:
    def __init__(self, src):
        self.t = tokenize(src)
        self.i = 0

    def peek(self, k=0):
        return self.t[self.i + k] if self.i + k < len(self.t) else None

    def take(self, expect=None):
        tok = self.t[self.i]
        if expect is not None and tok != expect:
            raise SyntaxError(f'expected {expect!r}, got {tok!r} near {" ".join(self.t[max(0, self.i - 5):self.i + 5])}')
        self.i += 1
        return tok

    def ext_attrs(self):
        ext = {}
        if self.peek() != '[':
            return ext
        self.take('[')
        while self.peek() != ']':
            key = self.take()
            value = True
            if self.peek() == '=':
                self.take('=')
                value = self.take().strip('"')
            ext[key] = value
            if self.peek() == ',':
                self.take(',')
        self.take(']')
        return ext

    def type_name(self):
        for multi in MULTI:
            words = multi.split()
            if all(self.peek(k) == w for k, w in enumerate(words)):
                self.i += len(words)
                return multi.replace('unrestricted ', '')
        return self.take()

    def type(self, ext):
        name = self.type_name()
        array = False
        if self.peek() == '[' and self.peek(1) == ']':
            self.take('[')
            self.take(']')
            array = True
        if self.peek() == '?':
            self.take('?')
        return Type(name, array, ext)

    def parse(self):
        interfaces, enums, implements = {}, {}, []
        while self.peek() is not None:
            ext = self.ext_attrs()
            tok = self.take()
            if tok == 'interface':
                iface = self.interface(ext)
                interfaces[iface.name] = iface
            elif tok == 'enum':
                name = self.take()
                self.take('{')
                values = []
                while self.peek() != '}':
                    values.append(self.take().strip('"'))
                    if self.peek() == ',':
                        self.take(',')
                self.take('}')
                self.take(';')
                enums[name] = Enum(name, values)
            else:
                # X implements Y;
                child = tok
                self.take('implements')
                parent = self.take()
                self.take(';')
                implements.append((child, parent))
        for child, parent in implements:
            interfaces[child].parents.append(parent)
        return interfaces, enums

    def interface(self, ext):
        name = self.take()
        iface = Interface(name, ext)
        if self.peek() == ':':
            self.take(':')
            iface.parents.append(self.take())
        self.take('{')
        while self.peek() != '}':
            mext = self.ext_attrs()
            static = False
            if self.peek() == 'static':
                self.take('static')
                static = True
            readonly = False
            if self.peek() == 'readonly':
                self.take('readonly')
                readonly = True
            if self.peek() == 'attribute':
                self.take('attribute')
                t = self.type(mext)
                attr = self.take()
                self.take(';')
                iface.attrs.append(Attribute(attr, t, readonly, static))
                continue
            ret = self.type({k: v for k, v in mext.items() if k in ('Const', 'Ref', 'Value')})
            op_name = self.take()
            self.take('(')
            args = []
            while self.peek() != ')':
                aext = self.ext_attrs()
                optional = False
                if self.peek() == 'optional':
                    self.take('optional')
                    optional = True
                at = self.type(aext)
                an = self.take()
                if self.peek() == '=':
                    # Defaults stay with the C++ declaration; the binder only drops trailing args.
                    self.take('=')
                    self.take()
                args.append(Arg(an, at, optional))
                if self.peek() == ',':
                    self.take(',')
            self.take(')')
            self.take(';')
            iface.ops.append(Operation(op_name, ret, args, static, mext))
        self.take('}')
        self.take(';')
        return iface


def parse(src):
    return Parser(src).parse()
