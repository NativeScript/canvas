let mason: any;

/** @triniwiz/nativescript-masonkit, when the app has it. */
export function masonkit(): any {
	if (mason === undefined) {
		mason = null;
		try {
			mason = require('@triniwiz/nativescript-masonkit');
		} catch (e: any) {
			// A missing module is named in the message.
			if (!String(e?.message).includes('nativescript-masonkit')) {
				console.error(e);
			}
		}
	}
	return mason;
}
