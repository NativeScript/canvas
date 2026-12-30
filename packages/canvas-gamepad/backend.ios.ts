import type { GamepadBackend } from './common';

export function createBackend(): GamepadBackend {
	return {
		start(buffer, onConnection) {
			NSCGamepadManager.shared.startWithBufferLengthListener(buffer as never, buffer.length, (index, connected, id) => onConnection(index, connected, id));
		},
		vibrate(index, strong, weak, leftTrigger, rightTrigger) {
			NSCGamepadManager.shared.vibrateStrongWeakLeftTriggerRightTrigger(index, strong, weak, leftTrigger, rightTrigger);
		},
	};
}
