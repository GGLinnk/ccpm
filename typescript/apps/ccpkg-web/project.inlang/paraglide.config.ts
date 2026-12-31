import { defineConfig } from '@inlang/paraglide-js';

/** Compiler options shared by the `paraglide` script and the Vite plugin. */
export default defineConfig({
	outdir: './src/lib/paraglide',
	strategy: ['cookie', 'preferredLanguage', 'baseLocale']
});
