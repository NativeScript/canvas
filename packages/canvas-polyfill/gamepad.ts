import { dispatchWindowEvent } from './windowEvent';

let gamepadModule: { getGamepads(): unknown[] } | null | undefined;

export function gamepads() {
	if (gamepadModule === undefined) {
		gamepadModule = null;
		try {
			// @ts-ignore
			const module = require('@nativescript/canvas-gamepad');
			module.gamepads.addListener((event) => dispatchWindowEvent(event.type, { gamepad: event.gamepad }));
			gamepadModule = module;
		} catch (_e) {}
	}
	return gamepadModule;
}

export function hookGamepadListeners() {
	for (const host of new Set([global as any, (global as any).window])) {
		const add = host?.addEventListener;
		if (typeof add !== 'function' || add.__gamepadHook) {
			continue;
		}
		const hooked = function (this: unknown, type: string, ...rest: unknown[]) {
			const result = add.call(this, type, ...rest);
			// Register first: starting the backend reports already-connected pads synchronously.
			if (type === 'gamepadconnected' || type === 'gamepaddisconnected') {
				gamepads();
			}
			return result;
		};
		hooked.__gamepadHook = true;
		host.addEventListener = hooked;
	}
}
