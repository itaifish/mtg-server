import { EC2Client } from '@aws-sdk/client-ec2';
import { Ec2NatGatewayApi } from '../../lib/bots/lambda/ec2-nat-api';
import {
	AddressInUseError,
	IdleAddress,
	NatGatewayApi,
	ProjectNatGateway,
	reapIdleNat,
	releaseIdleAddresses,
} from '../../lib/bots/lambda/nat-teardown';

const T0 = new Date('2026-12-21T12:00:00Z');
const MINUTE_MS = 60_000;
const at = (minutes: number) => new Date(T0.getTime() + minutes * MINUTE_MS);
const ROUTE_TABLE = 'rtb-private';
const GRACE_MINUTES = 30;
const GATEWAY = 'nat-1';
const ADDRESS = 'eipalloc-1';
const OTHER_ADDRESS = 'eipalloc-2';
const IN_USE_CODE = 'InvalidIPAddress.InUse';
const PROJECT_TAG = { key: 'project', value: 'mtg-bots' };
const ALLOCATED_AT_TAG = 'mtg-bots:allocated-at';

/**
 * EC2 as it behaves while it deletes a NAT gateway: the gateway reports `deleting` and its
 * address stays associated for `deletingRuns` reaper runs, and a release of an address in
 * `refusedOnce` is refused as in use the first time.
 */
class SlowEc2 implements NatGatewayApi {
	readonly released: string[] = [];
	private refused = new Set<string>();

	constructor(
		public gateways: ProjectNatGateway[],
		private readonly owners: Record<string, string>,
		private readonly addresses: string[],
		private deletingRuns: number,
		private readonly refusedOnce: readonly string[] = [],
	) {}

	nextRun(): void {
		if (this.deletingRuns > 0) {
			this.deletingRuns -= 1;
			return;
		}
		this.gateways = this.gateways.map((item) =>
			item.state === 'deleting' ? { ...item, state: 'deleted' } : item,
		);
	}

	async projectNatGateways(): Promise<ProjectNatGateway[]> {
		return this.gateways;
	}

	async deleteDefaultRoute(): Promise<void> {}

	async deleteNatGateway(natGatewayId: string): Promise<void> {
		this.gateways = this.gateways.map((item) =>
			item.id === natGatewayId ? { ...item, state: 'deleting' } : item,
		);
	}

	async idleAddresses(): Promise<IdleAddress[]> {
		const held = new Set(
			this.gateways.filter((item) => item.state !== 'deleted').map((item) => this.owners[item.id]),
		);
		return this.addresses
			.filter((item) => !held.has(item) && !this.released.includes(item))
			.map((allocationId) => ({ allocationId, allocatedAt: at(0) }));
	}

	async releaseAddress(allocationId: string): Promise<void> {
		if (this.refusedOnce.includes(allocationId) && !this.refused.has(allocationId)) {
			this.refused.add(allocationId);
			throw new AddressInUseError(allocationId);
		}
		this.released.push(allocationId);
	}
}

const available = (): ProjectNatGateway => ({
	id: GATEWAY,
	state: 'available',
	createTime: at(0),
	deleteTime: undefined,
});

const reap = (api: NatGatewayApi) =>
	reapIdleNat(api, {
		routeTableId: ROUTE_TABLE,
		fleetAtZero: true,
		now: at(GRACE_MINUTES + 1),
		reapAfterMinutes: GRACE_MINUTES,
	});

describe('releasing the Elastic IP of a NAT gateway that EC2 is still deleting', () => {
	it('leaves the address while the gateway deletes and releases it on a later run', async () => {
		const api = new SlowEc2([available()], { [GATEWAY]: ADDRESS }, [ADDRESS], 2);

		const first = await reap(api);
		api.nextRun();
		const second = await reap(api);
		api.nextRun();
		api.nextRun();
		const third = await reap(api);

		expect(first).toEqual({ deletedNatGateways: [GATEWAY], releasedAddresses: [] });
		expect(second).toEqual({ deletedNatGateways: [], releasedAddresses: [] });
		expect(third).toEqual({ deletedNatGateways: [], releasedAddresses: [ADDRESS] });
	});

	it('skips an address EC2 refuses as in use, releases the others, and retries it', async () => {
		const api = new SlowEc2([], {}, [ADDRESS, OTHER_ADDRESS], 0, [ADDRESS]);

		const first = await releaseIdleAddresses(api, at(GRACE_MINUTES + 1), GRACE_MINUTES);
		const second = await releaseIdleAddresses(api, at(GRACE_MINUTES + 1), GRACE_MINUTES);

		expect(first).toEqual([OTHER_ADDRESS]);
		expect(second).toEqual([ADDRESS]);
	});
});

describe('Ec2NatGatewayApi.releaseAddress', () => {
	const failingWith = (name: string) =>
		new Ec2NatGatewayApi(
			{
				send: async () => {
					throw Object.assign(new Error(name), { name });
				},
			} as unknown as EC2Client,
			PROJECT_TAG,
			ALLOCATED_AT_TAG,
		);

	it('turns the in-use error code into AddressInUseError', async () => {
		await expect(failingWith(IN_USE_CODE).releaseAddress(ADDRESS)).rejects.toBeInstanceOf(
			AddressInUseError,
		);
	});

	it('passes any other error through', async () => {
		await expect(failingWith('UnauthorizedOperation').releaseAddress(ADDRESS)).rejects.toThrow(
			'UnauthorizedOperation',
		);
	});
});
