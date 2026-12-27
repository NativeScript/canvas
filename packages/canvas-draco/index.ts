import { dracoNative } from './native';
import { createDecoder, createEncoder } from './src/glue';
import type { DecoderModule, EncoderModule } from './src/types';

export * from './decode';
export type * from './src/types';

export interface DracoModuleOptions<T> {
	onModuleLoaded?(module: T): void;
	[key: string]: any;
}

function load<T>(create: (native: any, module: any) => T, options: DracoModuleOptions<T>): Promise<T> {
	return Promise.resolve().then(() => {
		const module = create(dracoNative(), options);
		options.onModuleLoaded?.(module);
		return module;
	});
}

export function createDecoderModule(options: DracoModuleOptions<DecoderModule> = {}): Promise<DecoderModule> {
	return load(createDecoder, options);
}

export function createEncoderModule(options: DracoModuleOptions<EncoderModule> = {}): Promise<EncoderModule> {
	return load(createEncoder, options);
}

export { createDecoderModule as DracoDecoderModule, createEncoderModule as DracoEncoderModule };

export default { createDecoderModule, createEncoderModule };
