import * as cdk from 'aws-cdk-lib';
import type { StageName } from './infra-stack';

/** How long a stage keeps its data and what happens to it when the stack goes away. */
export interface StageDurability {
	/** RDS automated backups, which also bound how far back a point-in-time restore reaches. */
	readonly backupRetentionDays: number;
	/** RDS refuses to delete the instance, so a stack delete or replacement fails instead. */
	readonly databaseDeletionProtection: boolean;
	/** What CloudFormation does with the database when it deletes or replaces it. */
	readonly databaseRemovalPolicy: cdk.RemovalPolicy;
	/** Keeps the automated backups after the instance is deleted, until their retention runs out. */
	readonly keepAutomatedBackupsAfterDelete: boolean;
	/** The card image bucket keeps every version of an object, so an overwrite or delete can be undone. */
	readonly cardImagesVersioned: boolean;
	/** Whether a stack delete empties and deletes the card image bucket, or leaves it in the account. */
	readonly cardImagesRemovalPolicy: cdk.RemovalPolicy;
}

const TEST_BACKUP_RETENTION_DAYS = 1;
const BETA_BACKUP_RETENTION_DAYS = 7;
const PROD_LIKE_BACKUP_RETENTION_DAYS = 14;

const DEV_DURABILITY = {
	databaseDeletionProtection: false,
	databaseRemovalPolicy: cdk.RemovalPolicy.SNAPSHOT,
	keepAutomatedBackupsAfterDelete: false,
	cardImagesVersioned: false,
	cardImagesRemovalPolicy: cdk.RemovalPolicy.DESTROY,
} as const;

const PROD_LIKE_DURABILITY = {
	backupRetentionDays: PROD_LIKE_BACKUP_RETENTION_DAYS,
	databaseDeletionProtection: true,
	databaseRemovalPolicy: cdk.RemovalPolicy.SNAPSHOT,
	keepAutomatedBackupsAfterDelete: true,
	cardImagesVersioned: true,
	cardImagesRemovalPolicy: cdk.RemovalPolicy.RETAIN,
} as const;

export const STAGE_DURABILITY = {
	test: { ...DEV_DURABILITY, backupRetentionDays: TEST_BACKUP_RETENTION_DAYS },
	beta: { ...DEV_DURABILITY, backupRetentionDays: BETA_BACKUP_RETENTION_DAYS },
	gamma: PROD_LIKE_DURABILITY,
	prod: PROD_LIKE_DURABILITY,
	// The scratch database is a copy of a snapshot that still exists, so deleting it loses nothing.
	scratch: {
		...DEV_DURABILITY,
		backupRetentionDays: TEST_BACKUP_RETENTION_DAYS,
		databaseRemovalPolicy: cdk.RemovalPolicy.DESTROY,
	},
} as const satisfies Record<StageName, StageDurability>;
