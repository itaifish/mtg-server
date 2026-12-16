import { readLoadConfig } from './config';

describe('readLoadConfig', () => {
	it('defaults to 50 games for 5 minutes', () => {
		expect(readLoadConfig({})).toEqual({
			games: 50,
			minutes: 5,
			turnCap: 20,
			reportPath: undefined,
		});
	});

	it('reads every setting from the environment', () => {
		const config = readLoadConfig({
			LOAD_GAMES: '200',
			LOAD_MINUTES: '30',
			LOAD_TURN_CAP: '40',
			LOAD_REPORT: 'report.json',
		});

		expect(config).toEqual({ games: 200, minutes: 30, turnCap: 40, reportPath: 'report.json' });
	});

	it('refuses a setting that is not a positive number', () => {
		expect(() => readLoadConfig({ LOAD_GAMES: '0' })).toThrow('LOAD_GAMES');
		expect(() => readLoadConfig({ LOAD_MINUTES: 'five' })).toThrow('LOAD_MINUTES');
	});
});
