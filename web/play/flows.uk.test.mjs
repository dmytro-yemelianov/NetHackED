// node --test web/play/flows.uk.test.mjs  (needs web/pkg: scripts/build-web.sh)
import { runFlows } from './flows.mjs';
await runFlows('uk');
