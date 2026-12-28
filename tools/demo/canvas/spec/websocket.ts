import { arrayEqual, equal, ok, skipTest, suite, test } from './harness';

declare const Worker: any;

// tools/demo/canvas/spec/websocket-server.mjs on the computer running the simulator or emulator.
const SERVER = `ws://${__ANDROID__ ? '10.0.2.2' : 'localhost'}:8787`;

type Entry = [string, ...any[]];

function record(path: string, on: { open?: (socket: WebSocket) => void; message?: (socket: WebSocket, log: Entry[]) => void } = {}, protocols?: string[]): Promise<Entry[]> {
	return new Promise((resolve, reject) => {
		const log: Entry[] = [];
		const socket = new WebSocket(SERVER + path, protocols);
		socket.binaryType = 'arraybuffer';
		const timer = setTimeout(() => reject(new Error(`timed out after ${log.map((entry) => entry[0])}`)), 10000);
		socket.onopen = () => {
			log.push(['open', socket.protocol]);
			on.open?.(socket);
		};
		socket.onmessage = ({ data }) => {
			log.push(['message', data]);
			on.message?.(socket, log);
		};
		socket.onerror = () => log.push(['error']);
		socket.onclose = ({ code, reason, wasClean }) => {
			clearTimeout(timer);
			log.push(['close', code, reason, wasClean]);
			equal(socket.readyState, WebSocket.CLOSED, 'readyState');
			resolve(log);
		};
	});
}

const same = (actual: any, expected: any, message: string) => equal(JSON.stringify(actual), JSON.stringify(expected), message);

export function registerWebSocketSpec() {
	suite('websocket', () => {
		let up = false;

		test('connects', async () => {
			const log = await record('/echo', { open: (socket) => socket.close(1000, 'done') });
			if (log[0][0] === 'error') {
				skipTest(`no server at ${SERVER}`);
			}
			up = true;
			same(
				log,
				[
					['open', ''],
					['close', 1000, 'done', true],
				],
				'events',
			);
		});

		const online = (name: string, body: () => Promise<void>) => test(name, () => (up ? body() : skipTest('no server')));

		online('echoes text and binary', async () => {
			const log = await record('/echo', {
				open: (socket) => {
					socket.send('héllo 👋');
					socket.send(new Uint8Array([9, 1, 2, 3, 9]).subarray(1, 4));
					socket.send(new Uint8Array([4, 5]).buffer);
					socket.send(new Blob([new Uint8Array([6, 7, 8, 9]).subarray(1, 3)]));
					socket.send('');
					socket.send(new Uint8Array(0));
				},
				message: (socket, log) => log.length === 7 && socket.close(),
			});
			const values = log.slice(1, -1).map(([, data]) => (typeof data === 'string' ? data : Array.from(new Uint8Array(data))));
			same(values, ['héllo 👋', [1, 2, 3], [4, 5], [7, 8], '', []], 'messages');
			same(log[log.length - 1], ['close', 1005, '', true], 'close');
		});

		online('binary messages are Blobs by default', async () => {
			const socket = new WebSocket(SERVER + '/echo');
			equal(socket.binaryType, 'blob', 'binaryType');
			const blob = await new Promise<any>((resolve, reject) => {
				socket.onopen = () => socket.send(new Uint8Array([1, 2, 3]));
				socket.onmessage = (event) => resolve(event.data);
				socket.onclose = () => reject(new Error('closed'));
			});
			socket.close();
			ok(blob instanceof Blob, 'a Blob');
			const buffer = await blob.arrayBuffer();
			ok(buffer instanceof ArrayBuffer, 'an ArrayBuffer');
			arrayEqual(new Uint8Array(buffer), [1, 2, 3], 'bytes');
		});

		online('close codes and subprotocols', async () => {
			same(
				await record('/close4001'),
				[
					['open', ''],
					['close', 4001, 'bye é', true],
				],
				'from the server',
			);
			same(
				await record('/closeempty'),
				[
					['open', ''],
					['close', 1005, '', true],
				],
				'without a code',
			);
			same(
				await record('/echo', { open: (socket) => socket.close(4999, 'é'.repeat(61)) }, ['one', 'two']),
				[
					['open', 'one'],
					['close', 4999, 'é'.repeat(61), true],
				],
				'to the server',
			);
		});

		online('failures end in error and close', async () => {
			const failed = [['error'], ['close', 1006, '', false]];
			const [reject, bad, missing, drop] = await Promise.all([record('/reject'), record('/badprotocol', {}, ['one']), record('/noprotocol', {}, ['one']), record('/drop')]);
			same(reject, failed, 'refused');
			same(bad, failed, 'wrong subprotocol');
			same(missing, failed, 'no subprotocol');
			same(drop, [['open', ''], ...failed], 'dropped');
		});

		online('close() while connecting', async () => {
			const socket = new WebSocket(SERVER + '/echo');
			const log: string[] = [];
			const closed = new Promise<number>((resolve) => {
				socket.onopen = () => log.push('open');
				socket.onerror = () => log.push('error');
				socket.onclose = ({ code }) => resolve(code);
			});
			socket.close();
			equal(socket.readyState, WebSocket.CLOSING, 'readyState');
			equal(await closed, 1006, 'code');
			same(log, ['error'], 'events');
		});

		online('a thousand messages arrive in order', async () => {
			const log = await record('/burst', { message: (socket, log) => log.length === 1001 && socket.close() });
			const values = log.slice(1, -1).map(([, data]) => {
				const pair = typeof data === 'string' ? null : new Uint8Array(data);
				return pair ? pair[0] | (pair[1] << 8) : Number(data);
			});
			same(
				values,
				values.map((_, i) => i),
				'order',
			);
			equal(values.length, 1000, 'count');
		});

		online('large messages', async () => {
			const big = new Uint8Array(6 * 1024 * 1024);
			for (let i = 0; i < big.length; i += 1000) {
				big[i] = i / 1000;
			}
			const log = await record('/echo', { open: (socket) => socket.send(big), message: (socket) => socket.close() });
			const echoed = new Uint8Array(log[1][1]);
			equal(echoed.length, big.length, 'length');
			ok(
				big.every((value, i) => i % 1000 !== 0 || echoed[i] === value),
				'content',
			);
		});

		online('what is queued goes out before close()', async () => {
			let buffered = 0;
			await record('/count', {
				open: (socket) => {
					for (let i = 0; i < 50; i++) {
						socket.send(new Uint8Array(100000));
					}
					buffered = socket.bufferedAmount;
					socket.close();
				},
			});
			// Only OkHttp reports it.
			ok(!__ANDROID__ || (buffered > 0 && buffered <= 5000000), `bufferedAmount ${buffered}`);
			await new Promise((resolve) => setTimeout(resolve, 200));
			const log = await record('/counted', { message: (socket) => socket.close() });
			equal(log[1][1], '5000000', 'bytes the server got');
		});

		online('works in a worker', async () => {
			const worker = new Worker('./websocket.worker.ts');
			try {
				const result = await new Promise<any>((resolve, reject) => {
					worker.onmessage = (event: any) => resolve(event.data);
					worker.onerror = (error: any) => reject(new Error(error?.message ?? String(error)));
					worker.postMessage(SERVER);
				});
				same(result, [true, 'open', 'from the worker', [1, 2, 3], 1000], 'events');
			} finally {
				worker.terminate();
			}
		});
	});
}
