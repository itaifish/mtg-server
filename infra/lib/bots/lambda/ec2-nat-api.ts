import {
	DeleteNatGatewayCommand,
	DeleteRouteCommand,
	DescribeAddressesCommand,
	EC2Client,
	NatGateway,
	paginateDescribeNatGateways,
	ReleaseAddressCommand,
} from '@aws-sdk/client-ec2';
import { IdleAddress, NatGatewayApi, ProjectNatGateway } from './nat-teardown';

const DEFAULT_ROUTE = '0.0.0.0/0';
/** EC2 error codes that mean the thing to delete is already gone. */
const ALREADY_GONE = ['InvalidRoute.NotFound', 'NatGatewayNotFound'];

export interface ProjectTag {
	readonly key: string;
	readonly value: string;
}

/** `NatGatewayApi` on the EC2 API, scoped to resources that carry the project tag. */
export class Ec2NatGatewayApi implements NatGatewayApi {
	constructor(
		private readonly client: EC2Client,
		private readonly projectTag: ProjectTag,
		private readonly allocatedAtTagKey: string,
	) {}

	async projectNatGateways(): Promise<ProjectNatGateway[]> {
		const pages = paginateDescribeNatGateways(
			{ client: this.client },
			{ Filter: [this.tagFilter()] },
		);
		const gateways: ProjectNatGateway[] = [];
		for await (const page of pages) {
			for (const gateway of page.NatGateways ?? []) {
				gateways.push(toProjectNatGateway(gateway));
			}
		}
		return gateways;
	}

	async deleteDefaultRoute(routeTableId: string): Promise<void> {
		await ignoreGone(
			this.client.send(
				new DeleteRouteCommand({ RouteTableId: routeTableId, DestinationCidrBlock: DEFAULT_ROUTE }),
			),
		);
	}

	async deleteNatGateway(natGatewayId: string): Promise<void> {
		await ignoreGone(this.client.send(new DeleteNatGatewayCommand({ NatGatewayId: natGatewayId })));
	}

	async idleAddresses(): Promise<IdleAddress[]> {
		const response = await this.client.send(
			new DescribeAddressesCommand({ Filters: [this.tagFilter()] }),
		);
		return (response.Addresses ?? [])
			.filter((address) => address.AssociationId === undefined && address.AllocationId)
			.map((address) => {
				const tag = address.Tags?.find((item) => item.Key === this.allocatedAtTagKey)?.Value;
				const allocatedAt = tag === undefined ? undefined : new Date(tag);
				return {
					allocationId: address.AllocationId as string,
					allocatedAt:
						allocatedAt === undefined || Number.isNaN(allocatedAt.getTime())
							? undefined
							: allocatedAt,
				};
			});
	}

	async releaseAddress(allocationId: string): Promise<void> {
		await this.client.send(new ReleaseAddressCommand({ AllocationId: allocationId }));
	}

	private tagFilter() {
		return { Name: `tag:${this.projectTag.key}`, Values: [this.projectTag.value] };
	}
}

function toProjectNatGateway(gateway: NatGateway): ProjectNatGateway {
	const { NatGatewayId, State, CreateTime } = gateway;
	if (NatGatewayId === undefined || State === undefined || CreateTime === undefined) {
		throw new Error(`NAT gateway ${NatGatewayId} has no id, state or create time.`);
	}
	return { id: NatGatewayId, state: State, createTime: CreateTime, deleteTime: gateway.DeleteTime };
}

async function ignoreGone(call: Promise<unknown>): Promise<void> {
	try {
		await call;
	} catch (error) {
		if (error instanceof Error && ALREADY_GONE.includes(error.name)) {
			return;
		}
		throw error;
	}
}
