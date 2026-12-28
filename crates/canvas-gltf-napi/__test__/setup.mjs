import fs from 'node:fs';
import { createRequire, registerHooks } from 'node:module';
import path from 'node:path';
import process from 'node:process';
import url from 'node:url';

const here = path.dirname(url.fileURLToPath(import.meta.url));
export const root = path.resolve(here, '../../..');
const file = { win32: 'canvas_gltf_napi.dll', darwin: 'libcanvas_gltf_napi.dylib', linux: 'libcanvas_gltf_napi.so' }[process.platform];
export const addon = [process.env.CANVAS_GLTF_NAPI_ADDON, path.join(root, 'target', 'debug', file), path.join(root, 'target', 'release-napi', file)].filter(Boolean).find((f) => fs.existsSync(f));
export const native = { exports: {} };
process.dlopen(native, addon);

const requires = [...(process.env.NODE_PATH ?? '').split(path.delimiter).filter(Boolean), root].map((dir) => createRequire(path.join(dir, 'x.js')));
const tryResolve = (require, name) => {
	try {
		return require.resolve(name);
	} catch {}
};
export const optional = (name) => {
	for (const require of requires) {
		try {
			return require(name);
		} catch {}
	}
};

export const optionalPath = (name) => {
	const file = requires.map((require) => tryResolve(require, name)).find(Boolean);
	if (file && name === 'playcanvas') {
		return path.join(path.dirname(file), 'playcanvas/src/index.js');
	}
	return name === 'three' ? file?.replace(/three\.cjs$/, 'three.module.js') : file;
};

/** A path of `optionalPath`, imported. */
export const importFile = (file) => import(url.pathToFileURL(file).href);

registerHooks({
	resolve(specifier, context, next) {
		if (specifier.startsWith('.') && context.parentURL?.endsWith('.ts') && !path.extname(specifier)) {
			return next(`${specifier}.ts`, context);
		}
		// Node ignores NODE_PATH for ES modules.
		if (/^(three|playcanvas)/.test(specifier) && context.parentURL?.includes('/packages/canvas-gltf/')) {
			const file = optionalPath(specifier);
			return next(file ? url.pathToFileURL(file).href : specifier, context);
		}
		return next(specifier, context);
	},
});

export const load = (name) => import(url.pathToFileURL(path.join(root, 'packages/canvas-gltf', name)).href);

export const read = (name) => new Uint8Array(fs.readFileSync(path.join(here, 'fixtures', name)));

/** three's WebAssembly transcoder. */
export async function wasmBasis() {
	const file = optionalPath('three/examples/jsm/libs/basis/basis_transcoder.js');
	if (!file) {
		return;
	}
	const BASIS = new Function('module', 'exports', 'require', '__dirname', '__filename', `${fs.readFileSync(file, 'utf8')}\nreturn BASIS;`)({ exports: {} }, {}, createRequire(file), path.dirname(file), file);
	const module = await BASIS({ wasmBinary: fs.readFileSync(file.replace(/js$/, 'wasm')) });
	module.initializeBasis();
	return module;
}
