/** The part of a `Worker` the engines use, answering from native code. */
export abstract class NativeWorker {
	private listeners: Record<string, ((event: any) => void)[]> = {};

	abstract postMessage(message: any): void;

	addEventListener(type: string, listener: (event: any) => void) {
		(this.listeners[type] ??= []).push(listener);
	}

	removeEventListener(type: string, listener: (event: any) => void) {
		this.listeners[type] = (this.listeners[type] ?? []).filter((other) => other !== listener);
	}

	terminate() {}

	protected send(data: any) {
		this.listeners.message?.slice().forEach((listener) => listener({ data }));
	}
}
