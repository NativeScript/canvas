import { Heap } from './heap';

type Constructor = { new (length: any): any; BYTES_PER_ELEMENT: number };

export function createRuntime(Module: any) {
	const heap = new Heap(Module);

	const geometry = { writes: 0 };

	function WrapperObject() {}
	WrapperObject.prototype.__class__ = WrapperObject;
	(WrapperObject as any).__cache__ = new Map();

	function defineClass(cls: any, parent: any, name: string) {
		cls.prototype = Object.create(parent.prototype);
		cls.prototype.constructor = cls;
		cls.prototype.__class__ = cls;
		cls.__cache__ = new Map();
		Module[name] = cls;
	}

	function getCache(cls?: any): Map<number, any> {
		return (cls || WrapperObject).__cache__;
	}

	function wrapPointer(ptr: number, cls?: any) {
		const cache = getCache(cls);
		let object = cache.get(ptr);
		if (!object) {
			object = Object.create((cls || WrapperObject).prototype);
			object.ptr = ptr;
			cache.set(ptr, object);
		}
		return object;
	}

	function own(object: any, ptr: number) {
		object.ptr = ptr;
		getCache(object.__class__).set(ptr, object);
	}

	function borrow(owner: any, ptr: number, cls: any) {
		const cached = getCache(cls).has(ptr);
		const object = wrapPointer(ptr, cls);
		if (!cached && ptr !== 0 && typeof owner === 'object') {
			(owner.__borrowed || (owner.__borrowed = [])).push(object);
		}
		return object;
	}

	function forgetBorrowed(object: any) {
		const borrowed = object.__borrowed;
		object.__borrowed = undefined;
		if (borrowed) {
			borrowed.forEach(forget);
		}
	}

	function forget(object: any) {
		geometry.writes++;
		forgetBorrowed(object);
		object.__faces = object.__values = undefined;
		getCache(object.__class__).delete(object.ptr);
	}

	function pointer(value: any) {
		return value && typeof value === 'object' ? value.ptr : value || 0;
	}

	function written(value: any, cls: any) {
		const object = value && typeof value === 'object' ? value : getCache(cls).get(value);
		if (!object) {
			return value || 0;
		}
		object.__faces = object.__values = undefined;
		forgetBorrowed(object);
		return object.ptr;
	}

	function decodedInto(value: any, cls: any) {
		geometry.writes++;
		return written(value, cls);
	}

	function values(array: any, type: Constructor, native: any) {
		const out = new type(native.size(array.ptr));
		native.values(array.ptr, out);
		return out;
	}

	function triangles(mesh: any, decoder: any) {
		const out = new Uint32Array(mesh.num_faces() * 3);
		decoder.GetTrianglesUInt32Array(mesh, out.byteLength, out);
		return out;
	}

	function input(type: Constructor, ...same: string[]) {
		return (value: any) => {
			if (typeof value === 'number') {
				return heap.at(value);
			}
			return value && same.indexOf(value[Symbol.toStringTag]) >= 0 ? value : new type(value || 0);
		};
	}
	const bytes = ['Int8Array', 'Uint8Array', 'Uint8ClampedArray'];
	const arrays = {
		int8: input(Int8Array, ...bytes),
		uint8: input(Uint8Array, ...bytes),
		int16: input(Int16Array, 'Int16Array', 'Uint16Array'),
		uint16: input(Uint16Array, 'Int16Array', 'Uint16Array'),
		int32: input(Int32Array, 'Int32Array', 'Uint32Array'),
		uint32: input(Uint32Array, 'Int32Array', 'Uint32Array'),
		float32: input(Float32Array, 'Float32Array'),
		out: (value: any) => (ArrayBuffer.isView(value) ? value : heap.at(pointer(value))),
	};

	Module.WrapperObject = WrapperObject;
	Module.getCache = getCache;
	Module.wrapPointer = wrapPointer;
	Module.castObject = (object: any, cls: any) => wrapPointer(object.ptr, cls);
	Module.NULL = wrapPointer(0);
	Module.destroy = (object: any) => {
		if (!object.__destroy__) throw 'Error: Cannot destroy object. (Did you create it yourself?)';
		object.__destroy__();
		getCache(object.__class__).delete(object.ptr);
	};
	Module.compare = (a: any, b: any) => a.ptr === b.ptr;
	Module.getPointer = (object: any) => object.ptr;
	Module.getClass = (object: any) => object.__class__;
	Module._webidl_malloc = Module._malloc = (size: number) => heap.malloc(size);
	Module._webidl_free = Module._free = (ptr: number) => heap.release(ptr);
	Module.isVersionSupported = (version: any) => {
		if (typeof version !== 'string') return false;
		const [major, minor, ...rest] = version.split('.') as any[];
		if (minor === undefined || rest.length > 1) return false;
		return (major == 1 && minor >= 0 && minor <= 5) || (major == 0 && !(minor > 10));
	};

	defineClass(
		function VoidPtr() {
			throw 'cannot construct a VoidPtr, no constructor in IDL';
		},
		WrapperObject,
		'VoidPtr',
	);

	return { arrays, borrow, decodedInto, defineClass, forget, geometry, own, pointer, triangles, values, written, WrapperObject };
}
