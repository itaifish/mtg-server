import {
	IdleAddress,
	NatGatewayApi,
	ProjectNatGateway,
	reapIdleNat,
	releaseIdleAddresses,
	tearDownNat,
} from '../../lib/bots/lambda/nat-teardown';

const T0 = new Date('2026-12-21T12:00:00Z');
const MINUTE_MS = 60_000;
const at = (minutes: number) => new Date(T0.getTime() + minutes * MINUTE_MS);
const ROUTE_TABLE = 'rtb-private';
const GRACE_MINUTES = 30;

class FakeNatApi implements NatGatewayApi {
	readonly calls: string[] = [];
	routed = true;

	constructor(
		public gateways: ProjectNatGateway[],
		public addresses: IdleAddress[] = [],
	) {}

	async projectNatGateways(): Promise<ProjectNatGateway[]> {
		return this.gateways;
	}

	async deleteDefaultRoute(routeTableId: string): Promise<void> {
		this.calls.push(`delete-route ${routeTableId}`);
		this.routed = false;
	}

	async deleteNatGateway(natGatewayId: string): Promise<void> {
		this.calls.push(`delete-nat ${natGatewayId}`);
		this.gateways = this.gateways.map((gateway) =>
			gateway.id === natGatewayId ? { ...gateway, state: 'deleting' } : gateway,
		);
	}

	async idleAddresses(): Promise<IdleAddress[]> {
		return this.addresses;
	}

	async releaseAddress(allocationId: string): Promise<void> {
		this.calls.push(`release ${allocationId}`);
		this.addresses = this.addresses.filter((address) => address.allocationId !== allocationId);
	}
}

const gateway = (id: string, state: string, createdMinutes: number): ProjectNatGateway => ({
	id,
	state,
	createTime: at(createdMinutes),
	deleteTime: undefined,
});

describe('tearDownNat', () => {
	it('removes the route before it deletes every live gateway, and skips deleted ones', async () => {
		const api = new FakeNatApi([
			gateway('nat-available', 'available', 0),
			gateway('nat-pending', 'pending', 0),
			gateway('nat-old', 'deleted', 0),
		]);

		const deleted = await tearDownNat(api, ROUTE_TABLE);

		expect(deleted).toEqual(['nat-available', 'nat-pending']);
		expect(api.calls).toEqual([
			`delete-route ${ROUTE_TABLE}`,
			'delete-nat nat-available',
			'delete-nat nat-pending',
		]);
		expect(api.gateways.every((item) => item.state !== 'available')).toBe(true);
	});

	it('still removes the route when no gateway is left', async () => {
		const api = new FakeNatApi([]);

		await tearDownNat(api, ROUTE_TABLE);

		expect(api.routed).toBe(false);
	});
});

describe('releaseIdleAddresses', () => {
	it('keeps an address allocated inside the grace period', async () => {
		const api = new FakeNatApi(
			[],
			[
				{ allocationId: 'eip-new', allocatedAt: at(-5) },
				{ allocationId: 'eip-old', allocatedAt: at(-GRACE_MINUTES) },
				{ allocationId: 'eip-untagged', allocatedAt: undefined },
			],
		);

		const released = await releaseIdleAddresses(api, T0, GRACE_MINUTES);

		expect(released).toEqual(['eip-old', 'eip-untagged']);
		expect(api.addresses.map((address) => address.allocationId)).toEqual(['eip-new']);
	});
});

describe('reapIdleNat', () => {
	const request = { routeTableId: ROUTE_TABLE, now: T0, reapAfterMinutes: GRACE_MINUTES };

	it('deletes a gateway past the grace period while the fleet is at 0', async () => {
		const api = new FakeNatApi([gateway('nat-1', 'available', -GRACE_MINUTES)]);

		const result = await reapIdleNat(api, { ...request, fleetAtZero: true });

		expect(result.deletedNatGateways).toEqual(['nat-1']);
		expect(api.routed).toBe(false);
	});

	it('leaves the gateway alone while a group wants hosts', async () => {
		const api = new FakeNatApi([gateway('nat-1', 'available', -2 * GRACE_MINUTES)]);

		const result = await reapIdleNat(api, { ...request, fleetAtZero: false });

		expect(result.deletedNatGateways).toEqual([]);
		expect(api.calls).toEqual([]);
	});

	it('leaves a gateway that run.py created inside the grace period', async () => {
		const api = new FakeNatApi([gateway('nat-1', 'pending', -5)]);

		const result = await reapIdleNat(api, { ...request, fleetAtZero: true });

		expect(result.deletedNatGateways).toEqual([]);
		expect(api.routed).toBe(true);
	});

	it('releases an idle address even when no gateway is live', async () => {
		const api = new FakeNatApi(
			[gateway('nat-1', 'deleted', -60)],
			[{ allocationId: 'eip-1', allocatedAt: at(-60) }],
		);

		const result = await reapIdleNat(api, { ...request, fleetAtZero: true });

		expect(result).toEqual({ deletedNatGateways: [], releasedAddresses: ['eip-1'] });
	});
});
