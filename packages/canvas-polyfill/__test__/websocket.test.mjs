import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';
import { startServer } from '../../../tools/demo/canvas/spec/websocket-server.mjs';

const require = createRequire(import.meta.url);
const Client = require('ws');
const NodeWebSocket = globalThis.WebSocket;

/** Behaves as @valor/nativescript-websockets does: a failure closes without a code. */
class FakePlugin {
	listeners = {};

	constructor(url, protocols) {
		const options = { handshakeTimeout: 1000, perMessageDeflate: false };
		this.socket = protocols.length ? new Client(url, protocols, options) : new Client(url, options);
		const emit = (type, init) => this.listeners[type]?.forEach((listener) => listener({ type, ...init }));
		let failed = false;
		const fail = (message) => {
			failed = true;
			emit('error', { message });
			emit('close', { message });
		};
		this.socket.on('open', () => {
			this.protocol = this.socket.protocol;
			emit('open');
		});
		this.socket.on('message', (data, binary) => emit('message', { data: binary ? new Uint8Array(data).buffer : String(data) }));
		this.socket.on('error', (error) => fail(error.message));
		this.socket.on('close', (code, reason) => {
			if (!failed) {
				code === 1006 ? fail('dropped') : emit('close', { code, reason: String(reason), wasClean: true });
			}
		});
	}

	addEventListener(type, listener) {
		(this.listeners[type] ??= []).push(listener);
	}

	send(data) {
		this.socket.send(data);
	}

	close(code, reason) {
		this.socket.close(code, reason);
	}
}

function bundle(platform, plugins) {
	return build({
		entryPoints: [fileURLToPath(new URL('../websocket.ts', import.meta.url))],
		bundle: true,
		format: 'esm',
		write: false,
		platform: 'neutral',
		resolveExtensions: [`.${platform}.ts`, '.ts', '.js'],
		define: { __ANDROID__: String(platform === 'android') },
		plugins,
	});
}

async function loadPolyfill() {
	const { outputFiles } = await bundle('ios', [
		{
			name: 'fake-plugin',
			setup(b) {
				b.onResolve({ filter: /^@valor\// }, () => ({ path: 'fake', namespace: 'fake' }));
				b.onLoad({ filter: /.*/, namespace: 'fake' }, () => ({ contents: 'exports.WebSocket = globalThis.FakePlugin' }));
			},
		},
	]);
	globalThis.FakePlugin = FakePlugin;
	delete globalThis.WebSocket;
	return import(`data:text/javascript;base64,${Buffer.from(outputFiles[0].text).toString('base64')}`);
}

const { WebSocket } = await loadPolyfill();
const server = await startServer(0);
test.after(() => server.close());

/** What a page would see, until the socket closes. */
function record(Socket, path, { protocols, setup, on = {} } = {}) {
	return new Promise((resolve, reject) => {
		const log = [];
		const socket = protocols === undefined ? new Socket(server.url + path) : new Socket(server.url + path, protocols);
		setup?.(socket);
		const timer = setTimeout(() => reject(new Error(`${path} timed out: ${JSON.stringify(log)}`)), 5000);
		for (const type of ['open', 'message', 'error', 'close']) {
			socket.addEventListener(type, async (event) => {
				const entry = [type, event.type, socket.readyState, event.target === socket];
				if (type === 'open') entry.push(socket.protocol, socket.url);
				if (type === 'message') entry.push(event.origin, typeof event.data === 'string' ? event.data : [event.data.constructor.name, ...new Uint8Array(event.data instanceof ArrayBuffer ? event.data : await event.data.arrayBuffer())]);
				if (type === 'close') entry.push(event.code, event.reason, event.wasClean);
				log.push(entry);
				on[type]?.(socket, event, log);
				if (type === 'close') {
					clearTimeout(timer);
					setTimeout(() => resolve(log), 20);
				}
			});
		}
	});
}

const SCENARIOS = {
	'text and binary echo': ['/echo', { setup: (s) => (s.binaryType = 'arraybuffer'), on: { open: (s) => (s.send('héllo 👋'), s.send(new Uint8Array([9, 1, 2, 3, 9]).subarray(1, 4)), s.send(new Uint8Array([4, 5]).buffer), s.send(''), s.send(new Uint8Array(0)), s.send(42)), message: (s, e, log) => log.length === 7 && s.close(1000, 'done') } }],
	'binary arrives as a Blob by default': ['/echo', { on: { open: (s) => s.send(new Uint8Array([1, 2, 3])), message: (s) => s.close(3001) } }],
	'unpaired surrogates': ['/echo', { on: { open: (s) => s.send('a\ud800b'), message: (s) => s.close() } }],
	'the server closes with a code': ['/close4001', {}],
	'the server closes without one': ['/closeempty', {}],
	'close() without a code': ['/echo', { on: { open: (s) => s.close() } }],
	'close with a code and reason': ['/echo', { on: { open: (s) => s.close(4999, 'é'.repeat(61)) } }],
	'messages after close() are dropped': ['/burst', { on: { message: (s, e, log) => log.length === 4 && s.close() } }],
	subprotocol: ['/echo', { protocols: ['one', 'two'], on: { open: (s) => s.close() } }],
	'the connection drops': ['/drop', {}],
	'refused by the server': ['/reject', {}],
};

for (const [name, [path, options]] of Object.entries(SCENARIOS)) {
	test(`same events as Node: ${name}`, async () => {
		const [ours, theirs] = await Promise.all([record(WebSocket, path, options), record(NodeWebSocket, path, options)]);
		assert.deepEqual(ours, theirs);
		assert.equal(ours.at(-1)[0], 'close');
	});
}

test('close() while connecting fails the connection', async () => {
	const log = await record(WebSocket, '/echo', { setup: (socket) => socket.close() });
	assert.deepEqual(log, [
		['error', 'error', 3, true],
		['close', 'close', 3, true, 1006, '', false],
	]);
});

test('a subprotocol the client did not ask for, or a missing one, fails the connection', async () => {
	for (const [path, protocols] of [
		['/badprotocol', ['one']],
		['/noprotocol', ['one']],
	]) {
		const log = await record(WebSocket, path, { protocols });
		assert.deepEqual(
			log.map((entry) => entry[0]),
			['error', 'close'],
		);
		assert.deepEqual(log[1].slice(4), [1006, '', false]);
	}
});

test('bad arguments throw what a browser throws', async () => {
	const names = (Socket) => {
		const url = server.url + '/echo';
		const attempts = [() => new Socket('nonsense'), () => new Socket('ftp://host/'), () => new Socket(url + '#part'), () => new Socket(url, 'has space'), () => new Socket(url, ['a', 'a']), () => new Socket(url).send('early'), () => new Socket(url).close(1001), () => new Socket(url).close(5000), () => new Socket(url).close(1000, 'é'.repeat(62))];
		return attempts.map((attempt) => {
			try {
				attempt()?.close();
				return 'nothing';
			} catch (e) {
				return e.name;
			}
		});
	};
	assert.deepEqual(names(WebSocket), ['SyntaxError', 'SyntaxError', 'SyntaxError', 'SyntaxError', 'SyntaxError', 'InvalidStateError', 'InvalidAccessError', 'InvalidAccessError', 'SyntaxError']);
});

test('http URLs become ws ones', () => {
	const socket = new WebSocket(server.url.replace('ws:', 'http:') + '/echo');
	assert.equal(socket.url, server.url + '/echo');
	socket.close();
});

test('bufferedAmount counts what a closed socket was given', async () => {
	const socket = new WebSocket(server.url + '/echo');
	await new Promise((resolve) => (socket.onopen = resolve));
	assert.equal(socket.bufferedAmount, 0);
	socket.close();
	socket.send('é👋');
	socket.send(new Uint8Array(10).subarray(2, 5));
	assert.equal(socket.bufferedAmount, 9);
	await new Promise((resolve) => (socket.onclose = resolve));
	assert.equal(socket.bufferedAmount, 9);
});

test('handlers and listeners run in the order they were added', async () => {
	const socket = new WebSocket(server.url + '/closeempty');
	const calls = [];
	const listener = { handleEvent: () => calls.push('object') };
	socket.addEventListener('close', () => calls.push('first'), { once: true });
	socket.onclose = () => calls.push('replaced');
	socket.addEventListener('close', listener);
	socket.addEventListener('close', listener);
	const removed = () => calls.push('removed');
	socket.addEventListener('close', removed);
	socket.removeEventListener('close', removed);
	socket.onclose = () => calls.push('handler');
	await new Promise((resolve) => socket.addEventListener('close', resolve));
	assert.deepEqual(calls, ['first', 'handler', 'object']);
	socket.onclose = null;
	assert.equal(socket.onclose, null);
	assert.deepEqual([WebSocket.CONNECTING, WebSocket.OPEN, socket.CLOSING, socket.CLOSED, String(socket)], [0, 1, 2, 3, '[object WebSocket]']);
});

test('only the iOS and Android bundles refer to the plugin', async () => {
	for (const platform of ['android', 'ios', 'windows', 'linux', 'harmonyos']) {
		const requested = [];
		await bundle(platform, [
			{
				name: 'record-plugin',
				setup(b) {
					b.onResolve({ filter: /^@valor\// }, ({ path }) => {
						requested.push(path);
						return { path, external: true };
					});
				},
			},
		]);
		assert.equal(requested.length, platform === 'android' || platform === 'ios' ? 1 : 0, platform);
	}
});
