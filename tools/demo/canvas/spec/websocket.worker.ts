import '@nativescript/core/globals';
import '@nativescript/canvas-polyfill/websocket';

declare const self: any;

function burst(url: string): Promise<boolean> {
	return new Promise((resolve) => {
		const socket = new WebSocket(url);
		socket.binaryType = 'arraybuffer';
		let next = 0;
		let ordered = true;
		socket.onmessage = ({ data }) => {
			const value = typeof data === 'string' ? Number(data) : new Uint16Array(data)[0];
			ordered = ordered && value === next++;
			if (next === 1000) {
				socket.close();
				// The timer only fires on the worker's own thread.
				setTimeout(() => resolve(ordered));
			}
		};
	});
}

self.onmessage = async ({ data }: any) => {
	const ordered = await burst(data + '/burst');
	const log: any[] = [ordered];
	const socket = new WebSocket(data + '/echo');
	socket.binaryType = 'arraybuffer';
	socket.onopen = () => {
		log.push('open');
		socket.send('from the worker');
		socket.send(new Uint8Array([1, 2, 3]));
	};
	socket.onmessage = (event) => {
		log.push(typeof event.data === 'string' ? event.data : Array.from(new Uint8Array(event.data)));
		if (log.length === 4) {
			socket.close(1000);
		}
	};
	socket.onclose = ({ code }) => self.postMessage([...log, code]);
};
