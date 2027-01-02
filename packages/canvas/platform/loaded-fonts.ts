declare const fm_face_set_add_changed_listener: any, fm_face_path: any, fm_face_family: any;

// fm_change_t
const FACE_LOADED = 3;

/** Skia only knows the system's fonts and the ones it was given. */
export function onFontLoaded(registered: (path: string, family: string, useAlias?: boolean) => void): void {
	// Not the set's events: a face can finish loading before it is added.
	fm_face_set_add_changed_listener((reason: number, face: any) => {
		const path = reason === FACE_LOADED && fm_face_path(face);
		if (path) {
			registered(path, fm_face_family(face), true);
		}
	}, null);
}
