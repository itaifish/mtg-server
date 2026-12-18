import { renderTemplate } from '../../lib/bots/render-template';

describe('renderTemplate', () => {
	it('fills every placeholder', () => {
		expect(renderTemplate('s3://@@BUCKET@@:@@PORT@@', { BUCKET: 'b', PORT: 1 }, 'f.sh')).toBe(
			's3://b:1',
		);
	});

	it('throws on a placeholder with no value', () => {
		expect(() => renderTemplate('@@BUCKET@@ @@REGION@@', { BUCKET: 'b' }, 'f.sh')).toThrow(
			'f.sh uses @@REGION@@, which has no value.',
		);
	});
});
