import * as cdk from 'aws-cdk-lib';
import * as autoscaling from 'aws-cdk-lib/aws-autoscaling';
import * as ec2 from 'aws-cdk-lib/aws-ec2';
import * as iam from 'aws-cdk-lib/aws-iam';
import { Construct } from 'constructs';
import { FleetRole, FleetSpec, TAG_KEYS } from './experiment1-config';

const ROOT_DEVICE = '/dev/xvda';
const ALL_ON_DEMAND_PERCENT = 100;
const ALL_SPOT_PERCENT = 0;

export interface SpotFleetProps {
	readonly role: FleetRole;
	readonly spec: FleetSpec;
	readonly vpc: ec2.IVpc;
	readonly subnets: ec2.SubnetSelection;
	readonly securityGroup: ec2.ISecurityGroup;
	readonly instanceRole: iam.IRole;
	readonly machineImage: ec2.IMachineImage;
	readonly userData: ec2.UserData;
	/**
	 * How the group buys instances after a deploy. `run.py` puts the GPU group on Spot when a
	 * training step starts and moves it to On-Demand while it has no instance and Spot cannot
	 * fill it. A deploy changes the setting only when this value changes, and a changed setting
	 * makes EC2 Auto Scaling replace a running instance, so deploy with the groups at 0.
	 */
	readonly onDemand: boolean;
}

/**
 * One Auto Scaling group with minimum 0 and no desired count. `run.py` sets the desired count,
 * and a deploy leaves it as it is.
 */
export class SpotFleet extends Construct {
	public readonly group: autoscaling.AutoScalingGroup;

	constructor(scope: Construct, id: string, props: SpotFleetProps) {
		super(scope, id);
		const { spec } = props;

		const launchTemplate = new ec2.LaunchTemplate(this, 'LaunchTemplate', {
			machineImage: props.machineImage,
			userData: props.userData,
			role: props.instanceRole,
			securityGroup: props.securityGroup,
			requireImdsv2: true,
			blockDevices: [
				{
					deviceName: ROOT_DEVICE,
					volume: ec2.BlockDeviceVolume.ebs(spec.rootVolumeGb, {
						volumeType: ec2.EbsDeviceVolumeType.GP3,
						encrypted: true,
						deleteOnTermination: true,
					}),
				},
			],
		});

		this.group = new autoscaling.AutoScalingGroup(this, 'Group', {
			autoScalingGroupName: spec.asgName,
			vpc: props.vpc,
			vpcSubnets: props.subnets,
			minCapacity: 0,
			maxCapacity: spec.maxCapacity,
			mixedInstancesPolicy: {
				launchTemplate,
				launchTemplateOverrides: spec.instanceTypes.map((instanceType) => ({
					instanceType: new ec2.InstanceType(instanceType),
				})),
				instancesDistribution: {
					onDemandBaseCapacity: 0,
					onDemandPercentageAboveBaseCapacity: props.onDemand
						? ALL_ON_DEMAND_PERCENT
						: ALL_SPOT_PERCENT,
					onDemandAllocationStrategy: autoscaling.OnDemandAllocationStrategy.PRIORITIZED,
					spotAllocationStrategy: autoscaling.SpotAllocationStrategy.PRICE_CAPACITY_OPTIMIZED,
				},
			},
		});
		cdk.Tags.of(this.group).add(TAG_KEYS.role, props.role);
	}
}
