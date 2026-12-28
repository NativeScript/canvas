// The server the websocket specs talk to: node tools/demo/canvas/spec/websocket-server.mjs [port]
import http from 'node:http';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';

const { WebSocketServer } = createRequire(import.meta.url)('ws');

export function startServer(port = 8787) {
	const server = http.createServer((_request, response) => response.writeHead(404).end());
	const sockets = new WebSocketServer({ noServer: true, handleProtocols: (protocols, { url }) => (url === '/badprotocol' ? 'other' : url === '/noprotocol' ? false : [...protocols][0]) });
	server.on('upgrade', (request, socket, head) => {
		if (request.url === '/reject') {
			socket.end('HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n');
			return;
		}
		sockets.handleUpgrade(request, socket, head, (client) => {
			client.on('error', () => {});
			switch (request.url) {
				case '/close4001':
					client.close(4001, 'bye é');
					break;
				case '/closeempty':
					client.close();
					break;
				case '/drop':
					setTimeout(() => socket.destroy(), 50);
					break;
				case '/burst':
					for (let i = 0; i < 1000; i++) {
						client.send(i % 2 ? String(i) : Buffer.from([i & 255, i >> 8]));
					}
					break;
				case '/count': {
					let bytes = 0;
					client.on('message', (data) => (bytes += data.length));
					client.on('close', () => counts.push(bytes));
					break;
				}
				case '/counted':
					client.send(String(counts.shift()));
					break;
				default:
					client.on('message', (data, binary) => client.send(data, { binary }));
			}
		});
	});
	const counts = [];
	return new Promise((resolve) =>
		server.listen(port, () => {
			resolve({
				url: `ws://localhost:${server.address().port}`,
				close() {
					sockets.clients.forEach((client) => client.terminate());
					server.close();
				},
			});
		}),
	);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
	const { url } = await startServer(Number(process.argv[2]) || undefined);
	console.log(`listening on ${url}`);
}
