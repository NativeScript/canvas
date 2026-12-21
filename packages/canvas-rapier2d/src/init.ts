import { rapierModule } from '../native';

// Nothing to fetch or compile; kept so code written for the -compat builds runs unchanged.
export async function init() {
	rapierModule();
}
