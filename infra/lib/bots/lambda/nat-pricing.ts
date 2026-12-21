import { GetProductsCommand, PricingClient } from '@aws-sdk/client-pricing';
import { NatPrices } from './nat-spend';

/** The Price List API serves us-east-1, among few Regions, and prices every Region from there. */
const PRICING_REGION = 'us-east-1';

const NAT_PRODUCT = {
	serviceCode: 'AmazonEC2',
	productFamily: 'NAT Gateway',
	/** A zonal NAT gateway. The regional NAT gateway lists its prices under other operations. */
	operation: 'NatGateway',
} as const satisfies Record<string, string>;

const UNITS = {
	hours: 'Hrs',
	gigabytes: 'GB',
} as const satisfies Record<string, string>;

const TERM_MATCH = 'TERM_MATCH';

const pricing = new PricingClient({ region: PRICING_REGION });

/** The NAT gateway hourly and per-GB prices in `region`, from the Price List API. */
export async function fetchNatPrices(region: string): Promise<NatPrices> {
	const response = await pricing.send(
		new GetProductsCommand({
			ServiceCode: NAT_PRODUCT.serviceCode,
			Filters: [
				{ Type: TERM_MATCH, Field: 'productFamily', Value: NAT_PRODUCT.productFamily },
				{ Type: TERM_MATCH, Field: 'regionCode', Value: region },
				{ Type: TERM_MATCH, Field: 'operation', Value: NAT_PRODUCT.operation },
			],
		}),
	);
	return natPricesFrom(response.PriceList ?? [], region);
}

interface PriceDimension {
	readonly unit?: string;
	readonly pricePerUnit?: { readonly USD?: string };
}

interface PriceListProduct {
	readonly terms?: {
		readonly OnDemand?: Record<
			string,
			{ readonly priceDimensions?: Record<string, PriceDimension> }
		>;
	};
}

/** Reads the hourly and per-GB on-demand prices out of Price List API product documents. */
export function natPricesFrom(priceList: readonly string[], region: string): NatPrices {
	const byUnit = new Map<string, number>();
	for (const document of priceList) {
		const product = JSON.parse(document) as PriceListProduct;
		for (const term of Object.values(product.terms?.OnDemand ?? {})) {
			for (const dimension of Object.values(term.priceDimensions ?? {})) {
				const price = Number(dimension.pricePerUnit?.USD);
				if (dimension.unit !== undefined && Number.isFinite(price)) {
					byUnit.set(dimension.unit, price);
				}
			}
		}
	}
	const usdPerHour = byUnit.get(UNITS.hours);
	const usdPerGb = byUnit.get(UNITS.gigabytes);
	if (usdPerHour === undefined || usdPerGb === undefined) {
		throw new Error(`The Price List API returned no NAT gateway hour or GB price for ${region}.`);
	}
	return { usdPerHour, usdPerGb };
}
