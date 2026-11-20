// Gutenberg's test/e2e/config/global-setup.ts without the RTC WebSocket
// provider, recording each reset step instead of aborting on the first
// failure, so a missing capability shows up in setup-report.json.
const fs = require( 'fs' );
const path = require( 'path' );
const { request } = require( '@playwright/test' );
const { RequestUtils } = require( '@wordpress/e2e-test-utils-playwright' );

module.exports = async function globalSetup( config ) {
	const { storageState, baseURL } = config.projects[ 0 ].use;
	const requestContext = await request.newContext( { baseURL } );
	const requestUtils = new RequestUtils( requestContext, {
		storageStatePath: typeof storageState === 'string' ? storageState : undefined,
	} );
	const report = {};
	try {
		await requestUtils.setupRest();
		report.setupRest = 'ok';
	} catch ( error ) {
		report.setupRest = String( error && error.message ? error.message : error ).slice( 0, 2000 );
	}
	const steps = {
		activateTheme: () => requestUtils.activateTheme( 'twentytwentyone' ),
		deactivatePlugin: () =>
			requestUtils.deactivatePlugin( 'gutenberg-test-plugin-disables-the-css-animations' ),
		deleteAllPosts: () => requestUtils.deleteAllPosts(),
		deleteAllPages: () => requestUtils.deleteAllPages(),
		deleteAllBlocks: () => requestUtils.deleteAllBlocks(),
		resetPreferences: () => requestUtils.resetPreferences(),
	};
	for ( const [ name, step ] of Object.entries( steps ) ) {
		try {
			await step();
			report[ name ] = 'ok';
		} catch ( error ) {
			report[ name ] = String( error && error.message ? error.message : JSON.stringify( error ) ).slice( 0, 2000 );
		}
	}
	fs.writeFileSync( path.join( process.env.WP_ARTIFACTS_PATH, 'setup-report.json' ), JSON.stringify( report, null, 2 ) );
	await requestContext.dispose();
};
