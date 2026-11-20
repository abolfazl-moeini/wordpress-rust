// M6 measurement config (harness/m6). Copied next to Gutenberg's own
// test/e2e/playwright.config.ts; same suite, Chromium only, one worker per
// site, offline: wordpress.org hosts resolve nowhere in the browser.
const path = require( 'path' );
const { defineConfig, devices } = require( '@playwright/test' );

const target = process.env.M6_TARGET; // 'php' or 'wprs'
const artifacts = process.env.WP_ARTIFACTS_PATH;
process.env.STORAGE_STATE_PATH = path.join( artifacts, 'storage-states/admin.json' );

module.exports = defineConfig( {
	testDir: './specs',
	testIgnore: [ '**/specs/editor/collaboration/websocket-only/**' ],
	outputDir: path.join( artifacts, 'test-results' ),
	snapshotPathTemplate: '{testDir}/{testFileDir}/__snapshots__/{arg}-{projectName}{ext}',
	workers: 1,
	retries: 0,
	timeout: parseInt( process.env.TIMEOUT || '', 10 ) || 100_000,
	reportSlowTests: null,
	globalSetup: require.resolve( './wprs-m6-global-setup.js' ),
	reporter: [
		[ 'json', { outputFile: path.join( artifacts, 'results.json' ) } ],
		[ 'line' ],
	],
	use: {
		baseURL: process.env.WP_BASE_URL,
		headless: true,
		viewport: { width: 960, height: 700 },
		locale: 'en-US',
		contextOptions: { reducedMotion: 'reduce', strictSelectors: true },
		storageState: process.env.STORAGE_STATE_PATH,
		actionTimeout: 10_000,
		trace: 'off',
		screenshot: 'off',
		video: 'off',
		launchOptions: {
			args: [
				'--host-resolver-rules=MAP *.wordpress.org 0.0.0.0, MAP wordpress.org 0.0.0.0, MAP *.w.org 0.0.0.0, MAP w.org 0.0.0.0, MAP *.gravatar.com 0.0.0.0',
			],
		},
	},
	projects: [
		{
			name: 'chromium',
			use: { ...devices[ 'Desktop Chrome' ] },
			grepInvert: /-chromium/,
		},
	],
	metadata: { target },
} );
