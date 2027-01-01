/** Undefined when the app does not have the plugin. */
export function pluginWebSocket(): any {
	try {
		return require('@valor/nativescript-websockets/websocket').WebSocket;
	} catch (e) {}
}
