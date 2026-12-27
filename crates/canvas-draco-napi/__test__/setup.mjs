import fs from 'node:fs';
import { createRequire, registerHooks } from 'node:module';
import path from 'node:path';
import process from 'node:process';
import url from 'node:url';

const here = path.dirname(url.fileURLToPath(import.meta.url));
export const root = path.resolve(here, '../../..');
const file = { win32: 'canvas_draco_napi.dll', darwin: 'libcanvas_draco_napi.dylib', linux: 'libcanvas_draco_napi.so' }[process.platform];
export const addon = [process.env.CANVAS_DRACO_NAPI_ADDON, path.join(root, 'target', 'debug', file), path.join(root, 'target', 'release-napi', file)].filter(Boolean).find((f) => fs.existsSync(f));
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
	return file && name === 'playcanvas' ? path.join(path.dirname(file), 'playcanvas/src/index.js') : file;
};

registerHooks({
	resolve(specifier, context, next) {
		if (specifier.startsWith('.') && context.parentURL?.endsWith('.ts') && !path.extname(specifier)) {
			return next(`${specifier}.ts`, context);
		}
		// Node ignores NODE_PATH for ES modules.
		if (/^(three|playcanvas)/.test(specifier) && context.parentURL?.includes('/packages/canvas-draco/')) {
			const file = optionalPath(specifier);
			return next(file ? url.pathToFileURL(file).href : specifier, context);
		}
		return next(specifier, context);
	},
});

export const load = (name) => import(url.pathToFileURL(path.join(root, 'packages/canvas-draco', name)).href);

export const testdata = path.join(root, 'crates/canvas-draco/draco/testdata');
export const read = (name) => new Int8Array(fs.readFileSync(path.join(testdata, name)));
