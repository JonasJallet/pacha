// Lance tous les tests du noyau partagé, sur l'un ou l'autre moteur JavaScript :
//   gjs -m tests/core/run.js [filtre]
//   node tests/core/run.js [filtre]
import {runFolder} from './harness.js';

await runFolder(import.meta.url);
