const ARKUI_TO_WEB_KEY: Record<number, [key: string, code?: string]> = {
	2012: ['ArrowUp'],
	2013: ['ArrowDown'],
	2014: ['ArrowLeft'],
	2015: ['ArrowRight'],
	2016: ['Enter'],
	2045: ['Alt', 'AltLeft'],
	2046: ['Alt', 'AltRight'],
	2047: ['Shift', 'ShiftLeft'],
	2048: ['Shift', 'ShiftRight'],
	2049: ['Tab'],
	2050: [' ', 'Space'],
	2054: ['Enter'],
	2055: ['Backspace'],
	2067: ['ContextMenu'],
	2068: ['PageUp'],
	2069: ['PageDown'],
	2070: ['Escape'],
	2071: ['Delete'],
	2072: ['Control', 'ControlLeft'],
	2073: ['Control', 'ControlRight'],
	2074: ['CapsLock'],
	2075: ['ScrollLock'],
	2076: ['Meta', 'MetaLeft'],
	2077: ['Meta', 'MetaRight'],
	2079: ['PrintScreen'],
	2080: ['Pause'],
	2081: ['Home'],
	2082: ['End'],
	2083: ['Insert'],
	2102: ['NumLock'],
	2119: ['Enter', 'NumpadEnter'],
};

const ARKUI_TO_WEB_PUNCTUATION: Record<number, [key: string, code: string]> = {
	2043: [',', 'Comma'],
	2044: ['.', 'Period'],
	2056: ['`', 'Backquote'],
	2057: ['-', 'Minus'],
	2058: ['=', 'Equal'],
	2059: ['[', 'BracketLeft'],
	2060: [']', 'BracketRight'],
	2061: ['\\', 'Backslash'],
	2062: [';', 'Semicolon'],
	2063: ["'", 'Quote'],
	2064: ['/', 'Slash'],
	2113: ['/', 'NumpadDivide'],
	2114: ['*', 'NumpadMultiply'],
	2115: ['-', 'NumpadSubtract'],
	2116: ['+', 'NumpadAdd'],
	2117: ['.', 'NumpadDecimal'],
};

const DIGIT_0 = 2000;
const KEY_A = 2017;
const F1 = 2090;
const NUMPAD_0 = 2103;

export function harmonyKey(keyCode: number, unicode: number): { key: string; code: string } {
	const named = ARKUI_TO_WEB_KEY[keyCode];
	if (named) {
		return { key: named[0], code: named[1] ?? named[0] };
	}
	const typed = unicode >= 32 && unicode !== 127 ? String.fromCodePoint(unicode) : null;
	const within = (first: number, count: number) => keyCode >= first && keyCode < first + count;
	if (within(DIGIT_0, 10)) {
		const digit = `${keyCode - DIGIT_0}`;
		return { key: typed ?? digit, code: `Digit${digit}` };
	}
	if (within(NUMPAD_0, 10)) {
		const digit = `${keyCode - NUMPAD_0}`;
		return { key: typed ?? digit, code: `Numpad${digit}` };
	}
	if (within(KEY_A, 26)) {
		const letter = String.fromCharCode(97 + keyCode - KEY_A);
		return { key: typed ?? letter, code: `Key${letter.toUpperCase()}` };
	}
	if (within(F1, 12)) {
		const name = `F${keyCode - F1 + 1}`;
		return { key: name, code: name };
	}
	const [key, code] = ARKUI_TO_WEB_PUNCTUATION[keyCode] ?? ['Unidentified', 'Unidentified'];
	return { key: typed ?? key, code };
}
