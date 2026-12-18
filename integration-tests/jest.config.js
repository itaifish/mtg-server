// Every test talks to a server, so the 5 s default that suits unit tests
// fails tests on a loaded machine. A test that needs more sets a timeout
// from its round trips (see test-helpers.ts).
const TEST_TIMEOUT_MS = 30_000;

/** @type {import('ts-jest').JestConfigWithTsJest} */
module.exports = {
	preset: 'ts-jest',
	testEnvironment: 'node',
	roots: ['<rootDir>/src'],
	testMatch: ['**/*.test.ts'],
	testTimeout: TEST_TIMEOUT_MS,
	setupFilesAfterEnv: ['<rootDir>/src/close-clients.setup.ts'],
};
