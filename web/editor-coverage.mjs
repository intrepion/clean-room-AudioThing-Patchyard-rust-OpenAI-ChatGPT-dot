// Per-component coverage regression checks for editor and portable data operations.
// Branch floors are measured baselines for each component, not shared averages.
import {spawnSync} from 'node:child_process';
const gates=[
 ["public/midi-timing.js",100],["public/smf-preview.js",90],
 ["public/scale-file.js",100],
 ["public/euclidean-preview.js",100],
 ['public/preset-compare.js',100],
 ['public/cable-table.js',100],
 ['public/rack-minimap.js',100],
 ['public/rack-layout.js',100],
 ['public/rack-selection.js',100],
 ['public/spectral-inspection.js',100],
 ['src/lib/rack.mjs',90],['public/patch-file.js',90],['public/history.js',90],['public/snapshots.js',90],
 ['public/automation.js',82],['public/graph-swap.js',100],['public/macros.js',93],
 ['public/patch-bundle.js',82],['public/preset-library.js',86],
 ['public/draft.js',94],['public/transfer-review.js',96],['public/strict-json.js',94,97],['public/sample-markers.js',96],['public/sample-navigator.js',100],['public/sample-audition.js',100],
];
for(const [file,branch,line=100] of gates){
 const result=spawnSync(process.execPath,['--test','--experimental-test-coverage','--test-coverage-include='+file,'--test-coverage-lines='+line,'--test-coverage-branches='+branch,'tests/dsp.test.mjs'],{stdio:'inherit'});
 if(result.status!==0)process.exit(result.status??1);
}
