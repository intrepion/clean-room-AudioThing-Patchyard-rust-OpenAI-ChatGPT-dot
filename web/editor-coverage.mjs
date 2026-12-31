// Per-component coverage regression checks for portable editor data operations.
import {spawnSync} from 'node:child_process';
for(const file of ['src/lib/rack.mjs','public/patch-file.js','public/history.js','public/snapshots.js']){
 const result=spawnSync(process.execPath,['--test','--experimental-test-coverage','--test-coverage-include='+file,'--test-coverage-lines=100','--test-coverage-branches=90','tests/dsp.test.mjs'],{stdio:'inherit'});
 if(result.status!==0)process.exit(result.status??1);
}
