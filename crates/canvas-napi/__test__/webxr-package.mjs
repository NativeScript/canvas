// @nativescript/canvas-webxr on top of the addon's `webxr` module. The package is transpiled
// file by file: CI only installs typescript here, found through NODE_PATH.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import { CanvasModule } from './addon.mjs';

const require = createRequire(import.meta.url);
const ts = require('typescript');
const pkg = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../../packages/canvas-webxr');
const out = fs.mkdtempSync(path.join(os.tmpdir(), 'canvas-webxr-'));
process.on('exit', () => fs.rmSync(out, { recursive: true, force: true }));

function write(name, source) {
	const file = path.join(out, name);
	fs.mkdirSync(path.dirname(file), { recursive: true });
	fs.writeFileSync(file, source);
}

for (const file of ['index', 'common', 'backend', 'platform', ...fs.readdirSync(path.join(pkg, 'src')).map((f) => `src/${f.replace(/\.ts$/, '')}`)]) {
	const { outputText } = ts.transpileModule(fs.readFileSync(path.join(pkg, `${file}.ts`), 'utf8'), {
		compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
	});
	write(`${file}.js`, outputText);
}
write('node_modules/@nativescript/canvas/helpers.js', 'exports.Helpers = { initialize() {} };');

export const webxr = require(path.join(out, 'index.js'));
export const backend = new webxr.NativeBackend(CanvasModule.webxr);
webxr.__setXRBackendForTesting(backend);
export { CanvasModule };
