import type { XRReferenceSpaceType, XRSessionMode } from './types';

export type XRDOMExceptionName = 'NotSupportedError' | 'InvalidStateError' | 'SecurityError' | 'NotAllowedError' | 'AbortError' | 'OperationError';

export const XR_SESSION_MODES: ReadonlySet<string> = new Set<XRSessionMode>(['inline', 'immersive-vr', 'immersive-ar']);
export const XR_REFERENCE_SPACE_TYPES: ReadonlySet<string> = new Set<XRReferenceSpaceType>(['viewer', 'local', 'local-floor', 'bounded-floor', 'unbounded']);

class XRDOMExceptionFallback extends Error {
	override readonly name: string;
	readonly code: number;

	constructor(message: string, name: string) {
		super(message);
		this.name = name;
		this.code = name === 'NotSupportedError' ? 9 : name === 'InvalidStateError' ? 11 : name === 'SecurityError' ? 18 : 0;
		Object.setPrototypeOf(this, new.target.prototype);
	}
}

export function createDOMException(message: string, name: XRDOMExceptionName | string): Error {
	const GlobalDOMException = (globalThis as any).DOMException;
	if (typeof GlobalDOMException === 'function') {
		try {
			const ex = new GlobalDOMException(message, name);
			if (ex && ex.name === name) {
				return ex;
			}
		} catch {
			// Fall through to Error subclass fallback
		}
	}
	return new XRDOMExceptionFallback(message, name);
}

const KNOWN_DOM_EXCEPTION_PREFIXES: XRDOMExceptionName[] = ['NotSupportedError', 'InvalidStateError', 'SecurityError', 'NotAllowedError', 'AbortError', 'OperationError'];

export function mapNativeError(err: unknown, fallbackName: XRDOMExceptionName = 'OperationError'): Error {
	if (err && typeof err === 'object') {
		const rec = err as any;
		if (rec.error && typeof rec.error === 'object' && typeof rec.error.name === 'string') {
			return createDOMException(String(rec.error.message ?? rec.error.name), rec.error.name);
		}
		if (typeof rec.name === 'string' && KNOWN_DOM_EXCEPTION_PREFIXES.includes(rec.name as XRDOMExceptionName)) {
			return rec instanceof Error ? rec : createDOMException(String(rec.message ?? rec.name), rec.name);
		}
	}
	const msg = err instanceof Error ? err.message : String(err ?? '');
	for (const prefix of KNOWN_DOM_EXCEPTION_PREFIXES) {
		const token = `${prefix}:`;
		const idx = msg.indexOf(token);
		if (idx !== -1) {
			const detail = msg.slice(idx + token.length).trim();
			return createDOMException(detail || msg, prefix);
		}
	}
	if (err instanceof TypeError) {
		return err;
	}
	return createDOMException(msg || fallbackName, fallbackName);
}

export function assertValidSessionMode(mode: unknown): asserts mode is XRSessionMode {
	if (typeof mode !== 'string' || !XR_SESSION_MODES.has(mode)) {
		throw new TypeError(`Invalid XRSessionMode: '${String(mode)}'`);
	}
}

export function assertValidReferenceSpaceType(type: unknown): asserts type is XRReferenceSpaceType {
	if (typeof type !== 'string' || !XR_REFERENCE_SPACE_TYPES.has(type)) {
		throw new TypeError(`Invalid XRReferenceSpaceType: '${String(type)}'`);
	}
}
