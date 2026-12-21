import { natPricesFrom } from '../../lib/bots/lambda/nat-pricing';

const REGION = 'us-east-2';

/** The shape the Price List API returns for one product, trimmed to the fields the parser reads. */
const product = (unit: string, usd: string) =>
	JSON.stringify({
		product: { attributes: { regionCode: REGION } },
		terms: {
			OnDemand: { term: { priceDimensions: { dimension: { unit, pricePerUnit: { USD: usd } } } } },
		},
	});

describe('natPricesFrom', () => {
	it('reads the hourly and per-GB prices', () => {
		expect(
			natPricesFrom([product('Hrs', '0.0450000000'), product('GB', '0.0450000000')], REGION),
		).toEqual({ usdPerHour: 0.045, usdPerGb: 0.045 });
	});

	it('names the Region when a price is missing', () => {
		expect(() => natPricesFrom([product('Hrs', '0.045')], REGION)).toThrow(
			'The Price List API returned no NAT gateway hour or GB price for us-east-2.',
		);
	});
});
