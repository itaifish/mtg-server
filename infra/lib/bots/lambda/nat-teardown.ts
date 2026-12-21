/** States in which a NAT gateway bills its hours and can carry traffic. */
export const LIVE_NAT_STATES: readonly string[] = ['pending', 'available'];

const MS_PER_MINUTE = 60_000;

export interface ProjectNatGateway {
	readonly id: string;
	readonly state: string;
	readonly createTime: Date;
	/** Set once EC2 has started to delete the gateway. */
	readonly deleteTime: Date | undefined;
}

/** A project Elastic IP that no NAT gateway or instance holds. */
export interface IdleAddress {
	readonly allocationId: string;
	/** From the allocation tag `run.py` adds. An address without the tag counts as old. */
	readonly allocatedAt: Date | undefined;
}

/** EC2 refused to release an Elastic IP because something still holds it. */
export class AddressInUseError extends Error {
	constructor(allocationId: string) {
		super(`Elastic IP ${allocationId} is still in use.`);
		this.name = 'AddressInUseError';
	}
}

/** The EC2 calls that find and remove the run NAT gateway. */
export interface NatGatewayApi {
	/** Every project NAT gateway EC2 still lists, deleted ones included. */
	projectNatGateways(): Promise<ProjectNatGateway[]>;
	/** Removes the `0.0.0.0/0` route. A route table without one is not an error. */
	deleteDefaultRoute(routeTableId: string): Promise<void>;
	deleteNatGateway(natGatewayId: string): Promise<void>;
	idleAddresses(): Promise<IdleAddress[]>;
	/** Rejects with `AddressInUseError` while EC2 still counts the address as associated. */
	releaseAddress(allocationId: string): Promise<void>;
}

export interface ReapRequest {
	readonly routeTableId: string;
	/** True when every project Auto Scaling group has a desired count of 0. */
	readonly fleetAtZero: boolean;
	readonly now: Date;
	readonly reapAfterMinutes: number;
}

export interface ReapResult {
	readonly deletedNatGateways: readonly string[];
	readonly releasedAddresses: readonly string[];
}

/**
 * Removes the private subnet's default route and starts the deletion of every live project NAT
 * gateway. EC2 takes about a minute to delete one. Its Elastic IP stays attached until then, so
 * the reaper releases the address on a later run.
 */
export async function tearDownNat(api: NatGatewayApi, routeTableId: string): Promise<string[]> {
	await api.deleteDefaultRoute(routeTableId);
	const live = (await api.projectNatGateways()).filter(isLive);
	for (const gateway of live) {
		await api.deleteNatGateway(gateway.id);
	}
	return live.map((gateway) => gateway.id);
}

/**
 * Releases every idle project Elastic IP allocated at least `minutes` ago. EC2 can list an
 * address as free a little before it lets go of it. An address that EC2 refuses as in use is
 * skipped, and a later run releases it.
 */
export async function releaseIdleAddresses(
	api: NatGatewayApi,
	now: Date,
	minutes: number,
): Promise<string[]> {
	const idle = (await api.idleAddresses()).filter(
		(address) => address.allocatedAt === undefined || olderThan(address.allocatedAt, now, minutes),
	);
	const released: string[] = [];
	for (const address of idle) {
		try {
			await api.releaseAddress(address.allocationId);
		} catch (error) {
			if (error instanceof AddressInUseError) {
				continue;
			}
			throw error;
		}
		released.push(address.allocationId);
	}
	return released;
}

/**
 * Tears the NAT gateway down when no group wants hosts and every live gateway is older than the
 * grace period. The grace period covers the minutes between `run.py` creating the gateway and
 * scaling the groups up.
 */
export async function reapIdleNat(api: NatGatewayApi, request: ReapRequest): Promise<ReapResult> {
	const { routeTableId, fleetAtZero, now, reapAfterMinutes } = request;
	const live = (await api.projectNatGateways()).filter(isLive);
	const stale =
		fleetAtZero &&
		live.length > 0 &&
		live.every((gateway) => olderThan(gateway.createTime, now, reapAfterMinutes));
	const deletedNatGateways = stale ? await tearDownNat(api, routeTableId) : [];
	const releasedAddresses = await releaseIdleAddresses(api, now, reapAfterMinutes);
	return { deletedNatGateways, releasedAddresses };
}

function isLive(gateway: ProjectNatGateway): boolean {
	return LIVE_NAT_STATES.includes(gateway.state);
}

function olderThan(time: Date, now: Date, minutes: number): boolean {
	return now.getTime() - time.getTime() >= minutes * MS_PER_MINUTE;
}
