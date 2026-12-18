#!/usr/bin/env node
import 'source-map-support/register';
import * as cdk from 'aws-cdk-lib';
import { EXPERIMENT1_ENV, EXPERIMENT1_STACK_NAME } from '../lib/bots/experiment1-config';
import { experiment1ContextFrom } from '../lib/bots/experiment1-context';
import { Experiment1Stack } from '../lib/bots/experiment1-stack';

// A separate app from bin/infra.ts, so the mtg-server pipeline never synthesizes or deploys it.
const app = new cdk.App();

new Experiment1Stack(app, EXPERIMENT1_STACK_NAME, {
	...experiment1ContextFrom(app.node),
	env: EXPERIMENT1_ENV,
});
