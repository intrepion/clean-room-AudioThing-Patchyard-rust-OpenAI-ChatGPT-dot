import {test, expect} from '@playwright/test';
test('test oscillator starts silent and can start and stop', async ({ page }) => {
  await page.goto('./');
  await expect(page.getByRole('heading', {name:'Modular rack'})).toBeVisible();
  await expect(page.locator('#status')).toHaveText('Silent');
  await page.locator('#pitch').fill('440');
  await expect(page.locator('#hz')).toHaveText('440 Hz');
  await page.getByRole('button', {name:'Enable audio'}).click();
  await expect(page.locator('#status')).toHaveText('Monitoring');
  await page.getByRole('button', {name:'Stop audio'}).click();
  await expect(page.locator('#status')).toHaveText('Silent');
});
test('module catalog is searchable and edits real rack canvas',async ({page})=>{
 await page.goto('./');
 await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('reverb');
 await page.getByRole('button',{name:'Add Stereo network reverb',exact:true}).click();
 await expect(page.locator('#summary')).toHaveText('3 modules · 2 cables');
 await expect(page.locator('.module-card').filter({hasText:'Stereo network reverb'})).toBeVisible();
 await page.getByRole('button',{name:'Remove Stereo network reverb 3'}).click();
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
});
test('module selection and pointer placement preserve rack connections',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const card=page.locator('.module-card[data-id="1"]');
 const handle=page.getByRole('button',{name:'Select Sine oscillator 1'});
 const before=await card.boundingBox();const box=await handle.boundingBox();
 await page.mouse.move(box.x+25,box.y+8);await page.mouse.down();await page.mouse.move(box.x+125,box.y+58,{steps:5});await page.mouse.up();
 const after=await card.boundingBox();
 expect(Math.round(after.x-before.x)).toBe(100);expect(Math.round(after.y-before.y)).toBe(50);
 await expect(handle).toHaveAttribute('aria-pressed','true');
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
});
test('click sockets to create and remove visible cables; reject invalid duplicate',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Gain / mute');
 await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.getByRole('button',{name:'Sine oscillator 1 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Gain / mute 3 input 1',exact:true}).click();
 await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');
 await expect(page.locator('.wires path')).toHaveCount(3);
 await page.getByRole('button',{name:'Sine oscillator 1 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Gain / mute 3 input 1',exact:true}).click();
 await expect(page.locator('#notice')).toContainText('Connection rejected');
 await expect(page.locator('.wires path')).toHaveCount(3);
 await page.locator('.wire-list summary').click();
 await page.getByRole('button',{name:'Disconnect Sine oscillator 1 output 1 → Gain / mute 3 input 1',exact:true}).click();
 await expect(page.locator('.wires path')).toHaveCount(2);
});
test('cable gain and polarity controls persist across rack re-render',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('.wire-list summary').click();
 const control=page.getByRole('slider',{name:'Cable gain Sine oscillator 1 output 1 → Stereo monitor 2 input 2',exact:true});
 await control.fill('-0.5');await expect(control).toHaveValue('-0.5');
 await expect(page.locator('.wires path[data-cable="1-0-2-1"]')).toHaveAttribute('stroke','#f09da5');
 await page.getByRole('button',{name:'Select Sine oscillator 1'}).click();
 await expect(control).toHaveValue('-0.5');
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await control.fill('0');await expect(page.locator('#status')).toHaveText('Monitoring');
 await page.getByRole('button',{name:'Stop audio'}).click();
});
test('insert a processor in a cable atomically',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('.wire-list summary').click();
 const label='Sine oscillator 1 output 1 → Stereo monitor 2 input 1';
 await page.getByRole('combobox',{name:'Insert module on '+label,exact:true}).selectOption({label:'Gain / mute'});
 await page.getByRole('button',{name:'Insert into '+label,exact:true}).click();
 await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');
 await expect(page.locator('#notice')).toContainText('Module inserted');
 await expect(page.locator('.wires path[data-cable="1-0-3-0"]')).toHaveCount(1);
 await expect(page.locator('.wires path[data-cable="3-0-2-0"]')).toHaveCount(1);
 await expect(page.locator('.wires path[data-cable="1-0-2-0"]')).toHaveCount(0);
});
test('link stereo left/right pair together or separately',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo delay');
 await page.getByRole('button',{name:'Add Stereo delay',exact:true}).click();
 await page.getByRole('button',{name:'Stereo delay 3 output 1'}).click();await page.getByRole('button',{name:'Stereo monitor 2 input 1'}).click();
 await expect(page.locator('#notice')).toHaveText('Stereo pair connected.');
 await expect(page.locator('.wires path[data-cable="3-1-2-1"]')).toHaveCount(1);
 await page.getByRole('checkbox',{name:'Link stereo pairs'}).uncheck();
 await page.getByRole('button',{name:'Add Stereo delay',exact:true}).click();
 await page.getByRole('button',{name:'Stereo delay 4 output 1'}).click();await page.getByRole('button',{name:'Stereo monitor 2 input 1'}).click();
 await expect(page.locator('.wires path[data-cable="4-0-2-0"]')).toHaveCount(1);
 await expect(page.locator('.wires path[data-cable="4-1-2-1"]')).toHaveCount(0);
});
test('zoom and pan preserve logical module coordinates and fit the patch',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const card=page.locator('.module-card[data-id="1"]');
 const before=await card.boundingBox();
 await page.getByRole('button',{name:'Zoom in',exact:true}).click();await expect(page.locator('#zoom-display')).toHaveText('125%');
 const after=await card.boundingBox();expect(after.width/before.width).toBeCloseTo(1.25,1);
 await expect(page.locator('.wires path')).toHaveCount(2);
 const viewport=page.locator('#viewport'),v=await viewport.boundingBox();
 const scrollBefore=await viewport.evaluate(e=>e.scrollLeft);
 await page.mouse.move(v.x+v.width-20,v.y+v.height-80);await page.mouse.down();await page.mouse.move(v.x+v.width-120,v.y+v.height-80,{steps:3});await page.mouse.up();
 expect(await viewport.evaluate(e=>e.scrollLeft)).toBeGreaterThanOrEqual(scrollBefore);
 await page.getByRole('button',{name:'Fit patch',exact:true}).click();
 await expect(card).toBeInViewport();await expect(page.locator('.module-card[data-id="2"]')).toBeInViewport();
 expect(await card.evaluate(e=>e.style.left)).toBe('32px');
});
test('keyboard patch manager and keyboard module movement',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const handle=page.getByRole('button',{name:'Select Sine oscillator 1'});
 await handle.focus();await page.keyboard.press('ArrowRight');await page.keyboard.press('Shift+ArrowDown');
 const card=page.locator('.module-card[data-id="1"]');
 expect(await card.evaluate(e=>[e.style.left,e.style.top])).toEqual(['42px','65px']);
 await expect(page.locator('#notice')).toContainText('moved to 42, 65');
 const search=page.getByRole('searchbox',{name:'Search modules'});await search.focus();await page.keyboard.type('Gain / mute');
 await page.getByRole('button',{name:'Add Gain / mute',exact:true}).focus();await page.keyboard.press('Enter');
 await page.getByText('Keyboard patch manager',{exact:true}).focus();await page.keyboard.press('Enter');
 const from=page.getByRole('combobox',{name:'From output',exact:true});
 const to=page.getByRole('combobox',{name:'To input',exact:true});
 await from.selectOption({label:'Sine oscillator 1 output 1'});
 await to.selectOption({label:'Gain / mute 3 input 1'});
 await page.getByRole('button',{name:'Connect sockets'}).focus();await page.keyboard.press('Enter');
 await expect(page.locator('#notice')).toHaveText('Cable connected.');
 await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');
 await expect(page.getByRole('button',{name:'Connect sockets'})).toBeFocused();
});
test('rack remains operable in a narrow mobile viewport',async({page})=>{
 await page.setViewportSize({width:360,height:800});await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 expect(await page.evaluate(()=>document.documentElement.scrollWidth)).toBeLessThanOrEqual(360);
 await page.getByRole('searchbox',{name:'Search modules'}).fill('triangle');
 await page.getByRole('button',{name:'Add Triangle oscillator'}).click();await expect(page.locator('#summary')).toHaveText('3 modules · 2 cables');
 await page.getByRole('button',{name:'Fit patch'}).click();
 expect(await page.evaluate(()=>document.documentElement.scrollWidth)).toBeLessThanOrEqual(360);
});
test('offline AudioWorklet renders exact bounded stereo and feedback at both rates',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const results=await page.evaluate(async()=>{
  const base=document.body.dataset.base;
  const {catalog,compilePatch}=await import(base+'rack-bridge.js');
  const module=await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'));
  const summary=[];
  for(const rate of [44100,48000]){
   const reference=new WebAssembly.Instance(module).exports;
   const c=catalog(reference),code=name=>c.find(m=>m.name===name).code;
   const patch={nodes:[{id:1,code:code('Sine oscillator'),hz:440},{id:2,code:code('One-sample feedback delay')},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:2,in:0,gain:.5},{from:2,out:0,to:3,in:0},{from:1,out:0,to:3,in:1}]};
   compilePatch(reference,patch,rate);reference.patch_level(.1);
   const offline=new OfflineAudioContext(2,777,rate);await offline.audioWorklet.addModule(base+'worklet.js');
   const node=new AudioWorkletNode(offline,'signalweft-voice',{numberOfInputs:0,outputChannelCount:[2],processorOptions:{module,patch,gain:.1}});
   node.connect(offline.destination);
   const rendered=await offline.startRendering(),l=rendered.getChannelData(0),r=rendered.getChannelData(1);
   let maxError=0,peak=0;
   for(let i=0;i<777;i++){maxError=Math.max(maxError,Math.abs(l[i]-reference.patch_left()),Math.abs(r[i]-reference.patch_right()));peak=Math.max(peak,Math.abs(l[i]),Math.abs(r[i]));}
   summary.push({rate,maxError,peak,length:l.length});
  }
  return summary;
 });
 for(const result of results){expect(result.length).toBe(777);expect(result.maxError).toBe(0);expect(result.peak).toBeGreaterThan(.05);expect(result.peak).toBeLessThanOrEqual(.1);}
});
test('module controls edit gain and mute, preserving them across rack redraw',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Gain / mute');
 await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 const card=page.locator('.module-card[data-id="3"]');
 const gain=card.getByRole('slider',{name:'Gain / mute gain'});
 const mute=card.getByRole('checkbox',{name:'Gain / mute mute'});
 await gain.fill('.35');await mute.check();
 await page.getByRole('button',{name:'Enable audio'}).click();
 await expect(page.locator('#status')).toHaveText('Monitoring');
 await mute.uncheck();await expect(page.locator('#status')).toHaveText('Monitoring');
 await page.getByRole('button',{name:'Stop audio'}).click();
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Low-pass filter');
 await page.getByRole('button',{name:'Add Low-pass filter',exact:true}).click();
 await expect(gain).toHaveValue('0.35');await expect(mute).not.toBeChecked();
 await expect(page.getByRole('slider',{name:'Low-pass filter cutoff'})).toHaveValue('1000');
 await page.getByRole('slider',{name:'Low-pass filter resonance'}).fill('4');
 await expect(page.getByRole('slider',{name:'Low-pass filter resonance'})).toHaveValue('4');
});
test('modulation preview updates from actual cable edits and controls',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Select Sine oscillator 1'}).click();
 await page.locator('#modulation summary').click();
 await expect(page.locator('#modulation-rows')).toContainText('220 to 220 Hz');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Constant control');
 await page.getByRole('button',{name:'Add Constant control',exact:true}).click();
 await page.getByRole('slider',{name:'Constant control value'}).fill('1');
 await page.getByRole('button',{name:'Constant control 3 output 1'}).click();
 await page.getByRole('button',{name:'Sine oscillator 1 input 1',exact:true}).click();
 await page.getByRole('button',{name:'Select Sine oscillator 1'}).click();
 await expect(page.locator('#modulation-rows')).toContainText('440 to 440 Hz');
 await page.locator('.wire-list summary').click();
 await page.getByRole('slider',{name:'Cable gain Constant control 3 output 1 → Sine oscillator 1 input 1'}).fill('-1');
 await expect(page.locator('#modulation-rows')).toContainText('110 to 110 Hz');
});
test('macro slider maps oscillator pitch and inverted gain and removes stale mappings',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Gain / mute');await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.locator('#macros > summary').click();
 const target=page.getByLabel('Target control'),from=page.getByLabel('From',{exact:true}),to=page.getByLabel('To',{exact:true});
 await target.selectOption({label:'Sine oscillator 1 Frequency'});await from.fill('220');await to.fill('440');await page.getByRole('button',{name:'Add mapping'}).click();
 await target.selectOption({label:'Gain / mute 3 Gain'});await from.fill('1');await to.fill('0');await page.getByRole('button',{name:'Add mapping'}).click();
 await page.locator('#macro-value').fill('.5');
 await expect(page.locator('#pitch')).toHaveValue('330');
 await expect(page.getByRole('slider',{name:'Gain / mute gain'})).toHaveValue('.5'.replace(/^\./,'0.'));
 await page.getByRole('button',{name:'Remove Gain / mute 3',exact:true}).click();
 await expect(page.locator('#macro-mappings li')).toHaveCount(1);
});
test('macro automation renders at exact sample positions in actual offline worklet',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const result=await page.evaluate(async()=>{
  const base=document.body.dataset.base;
  const {catalog,compilePatch}=await import(base+'rack-bridge.js');
  const {newMacros,addMapping}=await import(base+'macros.js');
  const {addPoint,compileAutomation}=await import(base+'automation.js');
  const module=await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'));
  const dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp);
  const code=name=>modules.find(m=>m.name===name).code;
  const patch={nodes:[{id:1,code:code('Constant control')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}],macros:newMacros()};
  addMapping(patch,modules,0,{id:1,parameter:4,from:0,to:1});
  addPoint(patch,{slot:0,seconds:.01,value:1});addPoint(patch,{slot:0,seconds:.03,value:0});
  const rate=48000,frames=2101;
  const ids=compilePatch(dsp,patch,rate),events=compileAutomation(patch,modules,rate);dsp.patch_level(.1);
  const offline=new OfflineAudioContext(2,frames,rate);
  await offline.audioWorklet.addModule(base+'worklet.js');
  const node=new AudioWorkletNode(offline,'signalweft-voice',{numberOfInputs:0,outputChannelCount:[2],processorOptions:{module,patch,gain:.1,automation:events}});node.connect(offline.destination);
  const rendered=await offline.startRendering(),l=rendered.getChannelData(0),r=rendered.getChannelData(1);
  let maxError=0,j=0;
  for(let i=0;i<frames;i++){
   if(j<events.length&&events[j].frame===i){for(const c of events[j++].controls)dsp.patch_control_live(ids.get(c.id),c.parameter,c.value);}
   maxError=Math.max(maxError,Math.abs(l[i]-dsp.patch_left()),Math.abs(r[i]-dsp.patch_right()));
  }
  return {maxError,pre:l[479],start:l[480],peak:l[1000],end:l[1900]};
 });
 expect(result.maxError).toBe(0);expect(result.pre).toBe(0);expect(result.start).toBeGreaterThan(0);expect(result.peak).toBeGreaterThan(.09);expect(result.end).toBe(0);
 await page.locator('#macros > summary').click();
 await page.getByLabel('Time (seconds)').fill('.05');await page.getByLabel('Macro value (0–1)').fill('.8');
 await page.getByRole('button',{name:'Add automation point'}).click();await expect(page.locator('#automation-points')).toContainText('Macro 1 at 0.05 s → 80%');
});
test('snapshot capture compares current rack and removes a named variation',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#snapshots summary').click();await page.getByLabel('Snapshot name').fill('Original');await page.getByRole('button',{name:'Capture snapshot'}).click();
 await expect(page.locator('#snapshot-list')).toContainText('Matches current patch.');
 await page.locator('#pitch').fill('440');
 await expect(page.locator('#snapshot-list')).toContainText('1 module changes');
 await page.getByLabel('Snapshot name').fill('ORIGINAL');await page.getByRole('button',{name:'Capture snapshot'}).click();await expect(page.locator('#snapshot-list li')).toHaveCount(1);
 await page.getByRole('button',{name:'Delete snapshot Original'}).click();await expect(page.locator('#snapshot-list li')).toHaveCount(0);
});
test('recall restores controls and connections while leaving monitoring silent',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#snapshots summary').click();await page.getByLabel('Snapshot name').fill('Before');await page.getByRole('button',{name:'Capture snapshot'}).click();
 await page.locator('#pitch').fill('880');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Gain / mute');await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await page.getByRole('button',{name:'Recall snapshot Before'}).click();
 await expect(page.locator('#status')).toHaveText('Silent');await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await expect(page.locator('#pitch')).toHaveValue('220');
 await expect(page.locator('#snapshot-list')).toContainText('Matches current patch.');
 await expect(page.getByRole('button',{name:'Recall snapshot Before'})).toBeFocused();
});
test('undo and redo restore controls, structural edits, and clear a divergent future',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const undo=page.getByRole('button',{name:'Undo',exact:true}),redo=page.getByRole('button',{name:'Redo',exact:true});
 await expect(undo).toBeDisabled();await page.locator('#pitch').fill('440');
 await expect(undo).toBeEnabled();await undo.click();await expect(page.locator('#pitch')).toHaveValue('220');
 await redo.click();await expect(page.locator('#pitch')).toHaveValue('440');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Gain / mute');await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await expect(page.locator('#summary')).toHaveText('3 modules · 2 cables');
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await undo.click();await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');await expect(page.locator('#status')).toHaveText('Silent');
 await redo.click();await expect(page.locator('#summary')).toHaveText('3 modules · 2 cables');
 await undo.click();await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await page.locator('#pitch').fill('660');await expect(redo).toBeDisabled();
});
test('export downloads real versioned local patch file without audio state',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#pitch').fill('440');await page.locator('#patch-file summary').click();
 await page.getByLabel('Patch name').fill('My test patch');await page.getByLabel('Tags (comma-separated)').fill('CV, utility');
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded;expect(file.suggestedFilename()).toBe('My-test-patch.signalweft.json');
 const stream=await file.createReadStream();let data='';for await(const chunk of stream)data+=chunk.toString();
 const doc=JSON.parse(data);expect(doc.schema).toBe('signalweft.patch');expect(doc.version).toBe(1);
 expect(doc.metadata).toEqual({name:'My test patch',tags:['cv','utility']});
 expect(doc.patch.nodes[0].controls[0]).toBe(440);expect(doc).not.toHaveProperty('monitor');
});
test('local patch import rejects invalid graph without changing live rack and accepts exact download',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#pitch').fill('550');await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 await page.locator('#pitch').fill('330');
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 const bad=JSON.parse(data);bad.patch.cables.push({from:1,out:0,to:1,in:0});
 await page.getByLabel('Choose patch file').setInputFiles({name:'bad.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(bad))});
 await page.getByRole('button',{name:'Import patch'}).click();
 await expect(page.locator('#file-status')).toContainText('Import rejected');await expect(page.locator('#pitch')).toHaveValue('330');await expect(page.locator('#status')).toHaveText('Monitoring');
 await page.getByLabel('Choose patch file').setInputFiles({name:'valid.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();
 await expect(page.locator('#file-status')).toContainText('Patch imported');await expect(page.locator('#pitch')).toHaveValue('550');await expect(page.locator('#status')).toHaveText('Silent');
});
test('preset library searches tags, persists across reload, and loads validated patches',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 await page.getByLabel('Patch name').fill('Utility pulse');await page.getByLabel('Tags (comma-separated)').fill('cv, bench');await page.locator('#pitch').fill('550');await page.getByRole('button',{name:'Save current as preset'}).click();
 await page.getByLabel('Patch name').fill('Filter test');await page.getByLabel('Tags (comma-separated)').fill('bench');await page.locator('#pitch').fill('330');await page.getByRole('button',{name:'Save current as preset'}).click();
 await page.getByLabel('Search presets').fill('utility');await expect(page.locator('#preset-list li')).toHaveCount(1);
 await page.reload();await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#presets summary').click();await expect(page.locator('#preset-list li')).toHaveCount(2);
 await page.getByLabel('Filter by tag').selectOption('cv');await expect(page.locator('#preset-list li')).toHaveCount(1);
 await page.getByRole('button',{name:'Load preset Utility pulse'}).click();await expect(page.locator('#pitch')).toHaveValue('550');
 await page.getByRole('button',{name:'Delete preset Utility pulse'}).click();await expect(page.locator('#preset-list')).not.toContainText('Utility pulse');
});
test('favorite and recent presets persist, compose with search, and remove stale history',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 for(const name of ['Alpha','Beta']){await page.getByLabel('Patch name').fill(name);await page.getByRole('button',{name:'Save current as preset'}).click();}
 await page.getByRole('button',{name:'Favorite preset Alpha'}).click();
 await page.getByRole('button',{name:'Load preset Alpha'}).click();await page.getByRole('button',{name:'Load preset Beta'}).click();
 await page.reload();await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#presets summary').click();
 await page.getByLabel('Show presets').selectOption('favorites');await expect(page.locator('#preset-list li')).toHaveCount(1);
 await expect(page.getByRole('button',{name:'Favorite preset Alpha'})).toHaveAttribute('aria-pressed','true');
 await page.getByLabel('Show presets').selectOption('recent');await expect(page.locator('#preset-list li').first()).toContainText('Beta');
 await page.getByRole('button',{name:'Delete preset Beta'}).click();await expect(page.locator('#preset-list li')).toHaveCount(1);
});
test('autosave restores latest and safely falls back to a valid older draft',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#patch-file summary').click();
 await page.locator('#pitch').fill('330');await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');
 await page.locator('#pitch').fill('550');await expect.poll(()=>page.evaluate(()=>JSON.parse(localStorage.getItem('signalweft.draft.v1.b')||'null')?.revision)).toBe(2);
 await page.reload();await expect(page.locator('#pitch')).toHaveValue('550');await expect(page.locator('#status')).toHaveText('Silent');
 await page.evaluate(()=>localStorage.setItem('signalweft.draft.v1.b','{truncated'));
 await page.reload();await expect(page.locator('#pitch')).toHaveValue('330');await expect(page.locator('#draft-status')).toContainText('Recovered last valid draft');
});
test('installed offline cache reloads the exact app, restores a draft, and runs muted audio without network',async({page,context})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await expect(page.locator('#offline-status')).toHaveText('Offline ready.');
 await page.locator('#pitch').fill('770');await page.locator('#patch-file summary').click();await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');
 await context.setOffline(true);
 await page.reload();await expect(page.locator('#status')).toHaveText('Silent');await expect(page.locator('#pitch')).toHaveValue('770');
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#status')).toHaveText('Silent');
 await context.setOffline(false);
});
test('share link is generated locally, previews without replacing, and imports only by explicit load',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#patch-file summary').click();await page.getByLabel('Patch name').fill('Shared test');await page.locator('#pitch').fill('880');
 await page.getByRole('button',{name:'Generate patch link'}).click();const link=await page.getByLabel('Share URL').inputValue();
 expect(new URL(link).hash).toMatch(/^#patch=/);
 await page.locator('#pitch').fill('330');await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');
 await page.goto(link);await expect(page.locator('#share-status')).toContainText('Shared patch: Shared test');
 await expect(page.locator('#pitch')).toHaveValue('330');
 await page.getByRole('button',{name:'Load shared patch'}).click();
 await expect(page.locator('#pitch')).toHaveValue('880');await expect(page.locator('#status')).toHaveText('Silent');expect(new URL(page.url()).hash).toBe('');
});
test('all six demonstration probes are local and load silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#demos summary').click();await expect(page.locator('#demo-list li')).toHaveCount(6);
 const probes=['Stereo polarity probe','Gain calibration probe','Cutoff comparison probe','CV attenuation probe','Feedback stability probe','Macro transition probe'];
 for(const name of probes){
  await page.getByRole('button',{name:'Load demo '+name}).click();
  await expect(page.locator('#patch-title')).toHaveText(name);await expect(page.locator('#status')).toHaveText('Silent');
 }
 await expect(page.locator('#automation-points li')).toHaveCount(2);
});
test('live stereo scope observes muted real worklet signal and clears when stopped',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#measure summary').click();
 await expect(page.locator('#scope-status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await expect.poll(async()=>{const t=await page.locator('#scope-status').textContent();return Number(t?.match(/L peak ([\d.]+)/)?.[1]??0);}).toBeGreaterThan(.01);
 await expect.poll(async()=>{const t=await page.locator('#scope-status').textContent();return Number(t?.match(/R peak ([\d.]+)/)?.[1]??0);}).toBeGreaterThan(.01);
 expect(await page.locator('#scope').evaluate(c=>{const a=c.getContext('2d').getImageData(0,0,c.width,c.height).data;for(let i=0;i<a.length;i+=4)if(a[i+1]>150)return true;return false;})).toBe(true);
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#scope-status')).toHaveText('Silent');
});
test('live spectrum runs shared WASM FFT on the actual stereo monitor',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#measure summary').click();await page.getByLabel('FFT spectrum (20 Hz to Nyquist, 0 to −90 dBFS)').check();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await expect.poll(async()=>{const t=await page.locator('#spectrum-status').textContent();return Number(t?.match(/L (-?[\d.]+) dBFS/)?.[1]??-180);}).toBeGreaterThan(-60);
 await expect(page.locator('#spectrum-status')).toContainText('FFT 2048');
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#spectrum-status')).toHaveText('Silent');
});
test('spectrogram rolls actual FFT frames, switches channels, and clears image on stop',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#measure summary').click();await page.getByLabel('Rolling spectrogram').check();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await expect.poll(async()=>Number((await page.locator('#spectrogram-status').textContent())?.match(/^(\d+)/)?.[1]??0)).toBeGreaterThan(3);
 const image=await page.locator('#spectrogram').evaluate(c=>{const a=c.getContext('2d').getImageData(c.width-4,0,4,c.height).data;for(let i=0;i<a.length;i+=4)if(a[i+1]>90)return true;return false;});
 expect(image).toBe(true);
 await page.getByLabel('Spectrogram channel').selectOption('1');await expect(page.locator('#spectrogram-status')).toContainText('Right');
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#spectrogram-status')).toHaveText('Silent');
 expect(await page.locator('#spectrogram').evaluate(c=>c.getContext('2d').getImageData(c.width-1,20,1,1).data[1])).toBe(27);
});
test('spectral peak readout identifies the actual isolated 220 Hz test oscillator',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#measure summary').click();
 await page.getByLabel('FFT spectrum (20 Hz to Nyquist, 0 to −90 dBFS)').check();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await expect.poll(async()=>Math.abs(Number((await page.locator('#peak-status').textContent())?.match(/L ([\d.]+) Hz/)?.[1]??0)-220)).toBeLessThan(1.5);
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#peak-status')).toHaveText('No peak');
});
test('original measurement generators are patchable with next-playback sweep settings',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Linear frequency sweep');await page.getByRole('button',{name:'Add Linear frequency sweep'}).click();
 await page.getByRole('slider',{name:'Linear frequency sweep start frequency'}).fill('100');
 await page.getByRole('slider',{name:'Linear frequency sweep end frequency'}).fill('1500');
 await page.getByRole('button',{name:'Linear frequency sweep 3 output 1'}).click();await page.getByRole('button',{name:'Stereo monitor 2 input 1'}).click();
 await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Test impulse');await page.getByRole('button',{name:'Add Test impulse'}).click();
 await expect(page.locator('#summary')).toHaveText('4 modules · 3 cables');
});
test('pre-monitor stats expose overload separately from the bounded output',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('.wire-list summary').click();
 await page.getByRole('slider',{name:'Cable gain Sine oscillator 1 output 1 → Stereo monitor 2 input 1',exact:true}).fill('2');
 await page.locator('#measure summary').click();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await expect.poll(async()=>Number((await page.locator('#meter-status').textContent())?.match(/L peak [\d.]+ RMS [\d.]+ clips (\d+)/)?.[1]??0)).toBeGreaterThan(0);
 await expect(page.locator('#meter-status')).toHaveText(/R.*clips 0/);
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#meter-status')).toHaveText('Silent');
});
test('offline worklet routes independent synthetic stereo input, never requests a real device',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const result=await page.evaluate(async()=>{
  const base=document.body.dataset.base,{catalog,compilePatch}=await import(base+'rack-bridge.js');
  const module=await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'));
  const dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
  const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
  const rate=48000,count=777,offline=new OfflineAudioContext(2,count,rate);
  await offline.audioWorklet.addModule(base+'worklet.js');
  const input=offline.createBuffer(2,count,rate),l=input.getChannelData(0),r=input.getChannelData(1);
  for(let i=0;i<count;i++){l[i]=i%2?.25:-.25;r[i]=.5;}
  const source=offline.createBufferSource();source.buffer=input;
  const node=new AudioWorkletNode(offline,'signalweft-voice',{numberOfInputs:1,channelCount:2,channelCountMode:'explicit',channelInterpretation:'discrete',outputChannelCount:[2],processorOptions:{module,patch,gain:.1}});
  source.connect(node);node.connect(offline.destination);source.start();
  const rendered=await offline.startRendering(),outL=rendered.getChannelData(0),outR=rendered.getChannelData(1);
  compilePatch(dsp,patch,rate);dsp.patch_level(.1);let maxError=0;
  for(let i=0;i<count;i++)maxError=Math.max(maxError,Math.abs(outL[i]-dsp.patch_input_frame(l[i],r[i])),Math.abs(outR[i]-dsp.patch_right()));
  return {maxError,lastL:outL[count-1],lastR:outR[count-1]};
 });
 expect(result.maxError).toBe(0);expect(result.lastL).toBeLessThan(0);expect(result.lastR).toBeGreaterThan(.03);
});
test('device permission is requested only by explicit separate button, and denial preserves monitoring',async({page})=>{
 await page.addInitScript(()=>{window.__inputCalls=0;Object.defineProperty(navigator.mediaDevices,'getUserMedia',{value:async()=>{window.__inputCalls++;throw new DOMException('Synthetic refusal','NotAllowedError');}});});
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#device-input summary').click();
 await expect(page.getByRole('button',{name:'Enable device input'})).toBeDisabled();
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo audio input');await page.getByRole('button',{name:'Add Stereo audio input'}).click();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 expect(await page.evaluate(()=>window.__inputCalls)).toBe(0);
 await page.getByRole('button',{name:'Enable device input'}).click();await expect(page.locator('#input-status')).toContainText('unavailable');
 expect(await page.evaluate(()=>window.__inputCalls)).toBe(1);await expect(page.locator('#status')).toHaveText('Monitoring');
});
test('synthetic device-input lease mutes monitor and releases the stream on stop',async({page})=>{
 await page.addInitScript(()=>{
  window.__inputCalls=0;
  Object.defineProperty(navigator.mediaDevices,'getUserMedia',{value:async()=>{
   window.__inputCalls++;
   const context=new AudioContext(),source=context.createConstantSource(),destination=context.createMediaStreamDestination();
   source.offset.value=.125;source.connect(destination);source.start();await context.resume();
   window.__synthetic={context,stream:destination.stream};return destination.stream;
  }});
 });
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#device-input summary').click();
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo audio input');await page.getByRole('button',{name:'Add Stereo audio input'}).click();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await page.getByRole('button',{name:'Enable device input'}).click();await expect(page.locator('#input-status')).toContainText('Device input active');
 await expect(page.locator('#level')).toHaveValue('0');
 expect(await page.evaluate(()=>window.__synthetic.stream.getTracks()[0].readyState)).toBe('live');
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#input-status')).toHaveText('Device input off.');
 expect(await page.evaluate(()=>window.__synthetic.stream.getTracks()[0].readyState)).toBe('ended');
 await page.evaluate(()=>window.__synthetic.context.close());
});
test('offline render downloads a genuine stereo PCM WAV while monitor remains silent',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#bounce summary').click();
 await page.getByLabel('Duration (seconds)',{exact:true}).fill('.02');const download=page.waitForEvent('download');
 await page.getByRole('button',{name:'Render WAV'}).click();const file=await download;
 expect(file.suggestedFilename()).toBe('Untitled-patch.wav');
 const stream=await file.createReadStream();const chunks=[];for await(const chunk of stream)chunks.push(chunk);const data=Buffer.concat(chunks);
 expect(data.toString('ascii',0,4)).toBe('RIFF');expect(data.readUInt32LE(24)).toBe(48000);expect(data.readUInt16LE(22)).toBe(2);expect(data.length).toBe(44+960*4);
 expect(data.subarray(44).some(x=>x!==0)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});
test('explicit local sample attachment renders a stereo fixture and disappears on reload',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();
 await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');
 await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.getByText('Keyboard patch manager',{exact:true}).click();
 await page.locator('#manager-source').selectOption('3:0');await page.locator('#manager-dest').selectOption('2:0');
 await page.locator('#manager-connect').click();
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await page.locator('#sample-player summary').click();
 const frames=960,bytes=Buffer.alloc(44+frames*4);
 bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);
 bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);
 bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(frames*4,40);
 for(let i=0;i<frames;i++){bytes.writeInt16LE(16384,44+i*4);bytes.writeInt16LE(-8192,46+i*4);}
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'fixture.wav',mimeType:'audio/wav',buffer:bytes});
 await page.getByRole('button',{name:'Attach sample'}).click();
 await expect(page.locator('#sample-status')).toContainText('Attached fixture.wav');
 await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Enable audio'}).click();
 await expect(page.locator('#status')).toHaveText('Monitoring');
 await page.getByRole('button',{name:'Stop audio'}).click();
 await page.locator('#bounce summary').click();await page.getByLabel('Duration (seconds)',{exact:true}).fill('.04');
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Render WAV'}).click();
 const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const chunk of stream)chunks.push(chunk);
 const pcm=Buffer.concat(chunks);
 expect(pcm.readInt16LE(44+900*4)).toBeGreaterThan(1000);
 expect(pcm.readInt16LE(46+900*4)).toBeLessThan(-500);
 expect(pcm.readInt16LE(44+1000*4)).toBe(0);
 await expect(page.locator('#status')).toHaveText('Silent');
 await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');
 await page.reload();await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#sample-player summary').click();await expect(page.locator('#sample-status')).toHaveText('No sample attached.');
});
test('keyboard-accessible group duplication copies internal stereo cables, leaves originals, and is undoable',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#group summary').click();
 await page.getByLabel('Modules to duplicate').selectOption(['1','2']);
 await page.getByRole('button',{name:'Duplicate group'}).click();
 await expect(page.locator('#summary')).toHaveText('4 modules · 4 cables');
 await expect(page.locator('#group-status')).toContainText('Duplicated 2 modules');
 const relative=await page.locator('.module-card').evaluateAll(cards=>cards.map(c=>[parseInt(c.style.left),parseInt(c.style.top)]));
 expect([relative[3][0]-relative[2][0],relative[3][1]-relative[2][1]]).toEqual([relative[1][0]-relative[0][0],relative[1][1]-relative[0][1]]);
 await expect(page.locator('.wires path[data-cable="3-0-4-0"]')).toHaveCount(1);
 await expect(page.locator('.wires path[data-cable="1-0-2-0"]')).toHaveCount(1);
 await page.getByRole('button',{name:'Undo',exact:true}).click();
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
});

test('new oscillator and quality controls survive a silent patch export and import',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['Additive oscillator','Soft waveshaper','Sub oscillator','Unison oscillator','Mid/side matrix','Pink noise']){
  await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();
 }
 await page.getByRole('slider',{name:'Additive oscillator partials'}).fill('13.5');
 await page.getByRole('checkbox',{name:'Soft waveshaper oversample (auto)'}).check();
 await page.getByRole('slider',{name:'Soft waveshaper drive'}).fill('4');
 await page.getByRole('slider',{name:'Sub oscillator octaves down'}).fill('2');
 await page.getByRole('slider',{name:'Unison oscillator detune'}).fill('60');
 await page.getByRole('slider',{name:'Mid/side matrix side gain'}).fill('-1');
 await page.getByRole('button',{name:'Additive oscillator 3 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Soft waveshaper 4 input 1',exact:true}).click();
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 const doc=JSON.parse(data),nodes=doc.patch.nodes;
 expect(nodes.find(n=>n.code===61).controls[16]).toBe(13.5);
 expect(nodes.find(n=>n.code===62).controls[20]).toBe(2);
 expect(nodes.find(n=>n.code===63).controls[23]).toBe(60);
 expect(nodes.find(n=>n.code===64).controls[25]).toBe(-1);
 expect(nodes.some(n=>n.code===65)).toBe(true);
 await page.getByRole('checkbox',{name:'Soft waveshaper oversample (auto)'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'roundtrip.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();
 await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Soft waveshaper oversample (auto)'})).toBeChecked();
 await expect(page.getByRole('slider',{name:'Additive oscillator partials'})).toHaveValue('13.5');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('random modulation and envelope authoring controls roundtrip without enabling audio',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['Random trigger','Multi-segment envelope','Dual ADSR envelope','Transient detector']){
  await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();
 }
 await page.getByRole('slider',{name:'Random trigger seed'}).fill('123');
 await page.getByRole('slider',{name:'Random trigger chance'}).fill('.7');
 await page.getByRole('checkbox',{name:'Multi-segment envelope loop while gate held'}).check();
 await page.getByRole('slider',{name:'Multi-segment envelope point 1 duration'}).fill('.05');
 await page.getByRole('slider',{name:'Dual ADSR envelope b gate threshold'}).fill('.75');
 await page.getByRole('slider',{name:'Transient detector holdoff'}).fill('120');
 await page.getByRole('button',{name:'Random trigger 3 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Multi-segment envelope 4 input 1',exact:true}).click();
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 const nodes=JSON.parse(data).patch.nodes;
 expect(nodes.find(n=>n.code===68).controls[29]).toBe(123);
 expect(nodes.find(n=>n.code===69).controls[41]).toBe(1);
 expect(nodes.find(n=>n.code===70).controls[57]).toBe(.75);
 expect(nodes.find(n=>n.code===71).controls[60]).toBe(120);
 await page.getByRole('slider',{name:'Random trigger seed'}).fill('5');
 await page.getByLabel('Choose patch file').setInputFiles({name:'envelopes.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();
 await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Random trigger seed'})).toHaveValue('123');
 await expect(page.getByRole('checkbox',{name:'Multi-segment envelope loop while gate held'})).toBeChecked();
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('filter and dynamics controls export and import real rack patch while silent',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['Ladder filter','Formant filter','Multiband dynamics','Transient shaper']){
  await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();
 }
 await page.getByRole('slider',{name:'Ladder filter feedback'}).fill('2');
 await page.getByRole('slider',{name:'Formant filter profile (0 open, 1 bright, 2 narrow, 3 round, 4 deep)'}).fill('3');
 await page.getByRole('slider',{name:'Multiband dynamics low ratio'}).fill('4');
 await page.getByRole('slider',{name:'Transient shaper attack'}).fill('.6');
 await page.getByRole('button',{name:'Ladder filter 3 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Formant filter 4 input 1',exact:true}).click();
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 const nodes=JSON.parse(data).patch.nodes;
 expect(nodes.find(n=>n.code===75).controls[68]).toBe(2);
 expect(nodes.find(n=>n.code===80).controls[80]).toBe(3);
 expect(nodes.find(n=>n.code===82).controls[87]).toBe(4);
 expect(nodes.find(n=>n.code===83).controls[95]).toBe(.6);
 await page.getByRole('slider',{name:'Ladder filter feedback'}).fill('0');
 await page.getByLabel('Choose patch file').setInputFiles({name:'filters.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();
 await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Ladder filter feedback'})).toHaveValue('2');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('local impulse response attachment renders synthetic coefficients and is never persisted',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 await page.getByRole('button',{name:'Remove Sine oscillator 1',exact:true}).click();
 await search.fill('Constant control');await page.getByRole('button',{name:'Add Constant control',exact:true}).click();
 await page.getByRole('slider',{name:'Constant control value'}).fill('.5');
 await search.fill('WAV impulse convolver');await page.getByRole('button',{name:'Add WAV impulse convolver',exact:true}).click();
 await page.getByRole('button',{name:'Constant control 3 output 1',exact:true}).click();
 await page.getByRole('button',{name:'WAV impulse convolver 4 input 1',exact:true}).click();
 await page.getByRole('button',{name:'WAV impulse convolver 4 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Stereo monitor 2 input 1',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const frames=1025,bytes=Buffer.alloc(44+frames*4);
 bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);
 bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);
 bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(frames*4,40);
 bytes.writeInt16LE(8192,44);bytes.writeInt16LE(8192,44+1024*4);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'synthetic-ir.wav',mimeType:'audio/wav',buffer:bytes});
 await page.getByRole('button',{name:'Attach sample'}).click();
 await expect(page.locator('#sample-status')).toContainText('Attached synthetic-ir.wav');
 await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#bounce summary').click();await page.getByLabel('Duration (seconds)',{exact:true}).fill('.05');
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Render WAV'}).click();
 const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);
 const pcm=Buffer.concat(chunks);
 expect(pcm.readInt16LE(44+1800*4)).toBeGreaterThan(pcm.readInt16LE(44+900*4)*1.7);
 await expect(page.locator('#status')).toHaveText('Silent');
 await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');
 await page.reload();await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#sample-player summary').click();await expect(page.locator('#sample-status')).toHaveText('No sample attached.');
});

test('granular and stereo room effects roundtrip authored control settings without audio',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['Granular history','Stereo network reverb','Dispersive spring reverb','Linked stereo compressor']){
  await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();
 }
 await page.getByRole('slider',{name:'Granular history overlap (0 two, 1 four, 2 eight)'}).fill('2');
 await page.getByRole('slider',{name:'Granular history pitch'}).fill('7');
 await page.getByRole('checkbox',{name:'Granular history freeze history'}).check();
 await page.getByRole('slider',{name:'Stereo network reverb modulation depth'}).fill('2.5');
 await page.getByRole('checkbox',{name:'Stereo network reverb freeze tail'}).check();
 await page.getByRole('slider',{name:'Dispersive spring reverb dispersion'}).fill('.4');
 await page.getByRole('checkbox',{name:'Linked stereo compressor external sidechain (input 3)'}).check();
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 const nodes=JSON.parse(data).patch.nodes;
 const byId=id=>nodes.find(n=>n.id===id).controls;
 expect(byId(3)).toMatchObject({153:7,155:2,156:1});
 expect(byId(4)).toMatchObject({164:2.5,170:1});
 expect(byId(5)).toMatchObject({166:.4});
 expect(byId(6)).toMatchObject({176:1});
 await page.getByRole('checkbox',{name:'Stereo network reverb freeze tail'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'rooms.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();
 await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Stereo network reverb freeze tail'})).toBeChecked();
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('explicit graph buffer capture attaches to a sampler while silent and never persists',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['Constant control','Graph buffer recorder','WAV sample player']){
  await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();
 }
 await page.getByRole('slider',{name:'Constant control value'}).fill('.25');
 await page.getByRole('button',{name:'Constant control 3 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Graph buffer recorder 4 input 1',exact:true}).click();
 await page.getByRole('checkbox',{name:'WAV sample player loop'}).check();
 await page.getByRole('checkbox',{name:'WAV sample player reverse playback'}).check();
 await page.locator('#sample-player summary').click();
 await page.getByLabel('Capture duration (seconds)').fill('.01');
 await page.getByRole('button',{name:'Capture graph into sampler'}).click();
 await expect(page.locator('#capture-status')).toContainText('Captured and attached in session memory');
 await expect(page.locator('#sample-status')).toContainText('Graph buffer capture.wav');
 await expect(page.locator('#sample-editor')).toBeVisible();
 await expect(page.locator('#sample-edit-status')).toContainText('480 frames');
 await page.getByLabel('Trim start frame',{exact:true}).fill('10');
 await page.getByLabel('Trim end frame (exclusive)',{exact:true}).fill('100');
 await page.getByLabel('Normalize selected peak',{exact:true}).check();
 await expect(page.locator('#sample-edit-status')).toContainText('90 frames');
 await expect(page.locator('#sample-edit-status')).toContainText('Not applied');
 await expect(page.locator('#sample-status')).toContainText('Graph buffer capture.wav');
 await page.getByRole('button',{name:'Apply sample edit'}).click();
 await expect(page.locator('#sample-status')).toContainText('Edited sample.wav');
 await expect(page.locator('#sample-edit-status')).toContainText('Edited 90 frames');
 await expect(page.locator('#status')).toHaveText('Silent');
 await page.reload();await page.locator('#sample-player summary').click();
 await expect(page.locator('#sample-status')).toHaveText('No sample attached.');
});

test('pinned sample reference survives reload, rejects altered WAV, and can be forgotten',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');
 await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(52);bytes.write('RIFF');bytes.writeUInt32LE(44,4);
 bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(8,40);
 const attach=async(buffer)=>{await page.getByLabel('Choose PCM WAV').setInputFiles({name:'fixture.wav',mimeType:'audio/wav',buffer});await page.getByRole('button',{name:'Attach sample'}).click();};
 await attach(bytes);await expect(page.locator('#sample-status')).toContainText('Attached');
 await page.getByRole('button',{name:'Pin expected WAV fingerprint'}).click();
 await expect(page.locator('#asset-reference-status')).toHaveText('Pinned WAV reference verified.');
 await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');
 await page.reload();await page.locator('#sample-player summary').click();
 await expect(page.locator('#asset-reference-status')).toContainText('Expected WAV missing');
 await page.getByRole('button',{name:'Enable audio'}).click();
 await expect(page.locator('#status')).toHaveText('Audio unavailable');
 await expect(page.locator('#notice')).toContainText('Expected sample missing');

 const altered=Buffer.from(bytes);altered[44]=1;await attach(altered);
 await expect(page.locator('#sample-status')).toContainText('fingerprint mismatch');
 await attach(bytes);await expect(page.locator('#asset-reference-status')).toHaveText('Pinned WAV reference verified.');
 await page.getByRole('button',{name:'Forget selected sample reference'}).click();
 await expect(page.locator('#asset-reference-status')).toHaveText('No pinned sample reference.');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('bounded session WAV library searches, attaches multiple modules, and protects in-use media',async({page})=>{
 await page.goto('./');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['WAV sample player','Polyphonic WAV sampler']){
  await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();
 }
 await page.locator('#sample-player summary').click();
 const a=Buffer.alloc(52);a.write('RIFF');a.writeUInt32LE(44,4);a.write('WAVEfmt ',8);a.writeUInt32LE(16,16);a.writeUInt16LE(1,20);a.writeUInt16LE(2,22);a.writeUInt32LE(48000,24);a.writeUInt32LE(192000,28);a.writeUInt16LE(4,32);a.writeUInt16LE(16,34);a.write('data',36);a.writeUInt32LE(8,40);
 const b=Buffer.from(a);b.writeInt16LE(1234,44);
 await page.getByLabel('Choose library WAVs').setInputFiles([{name:'First.wav',mimeType:'audio/wav',buffer:a},{name:'Second.wav',mimeType:'audio/wav',buffer:b},{name:'Duplicate.wav',mimeType:'audio/wav',buffer:a}]);
 await page.getByRole('button',{name:'Add WAVs to library'}).click();
 await expect(page.locator('#media-library-status')).toContainText('2/64 WAVs');
 await page.getByLabel('Search session WAVs').fill('First');
 await page.getByLabel('Sample or impulse module').selectOption('3');
 await page.getByRole('button',{name:'Attach selected library WAV'}).click();
 await expect(page.locator('#sample-status')).toContainText('Attached First.wav');
 await expect(page.getByRole('button',{name:'Remove unused library WAV'})).toBeDisabled();
 await page.getByLabel('Search session WAVs').fill('Second');
 await page.getByLabel('Sample or impulse module').selectOption('4');
 await page.getByRole('button',{name:'Attach selected library WAV'}).click();
 await expect(page.locator('#media-library-status')).toContainText('2 attached');
 await expect(page.locator('#sample-status')).toContainText('Attached Second.wav');
 await page.getByRole('button',{name:'Clear attachment'}).click();
 await expect(page.locator('#media-library-status')).toContainText('1 attached');
 await page.getByRole('button',{name:'Remove unused library WAV'}).click();
 await expect(page.locator('#media-library-status')).toContainText('1/64 WAVs');
 await page.getByLabel('Sample or impulse module').selectOption('3');
 await expect(page.locator('#sample-status')).toContainText('Attached First.wav');
 await expect(page.locator('#status')).toHaveText('Silent');
 await page.reload();await page.locator('#sample-player summary').click();
 await expect(page.locator('#media-library-status')).toContainText('0/64 WAVs');
});

test('pattern bank edits undo and redo and cellular grid exports an authored seed silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['Accent pattern sequencer','Cellular grid sequencer']){
  await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();
 }
 await page.getByText('Edit pattern steps',{exact:true}).click();
 const pitch=page.getByRole('slider',{name:'Accent pattern sequencer step 1 pitch',exact:true});
 await pitch.fill('.25');
 await page.getByRole('button',{name:'Copy A to B',exact:true}).click();
 const b=page.getByRole('slider',{name:'Accent pattern sequencer b step 1 pitch',exact:true});
 await expect(b).toHaveValue('0.25');
 await page.getByRole('button',{name:'Undo',exact:true}).click();
 await page.getByText('Edit pattern steps',{exact:true}).click();
 await expect(b).toHaveValue('0');
 await page.getByRole('button',{name:'Redo',exact:true}).click();
 await page.getByText('Edit pattern steps',{exact:true}).click();
 await expect(b).toHaveValue('0.25');
 await page.getByText('Edit pattern steps',{exact:true}).click();
 await page.getByText('Edit cellular seed grid',{exact:true}).click();
 for(const row of [3,4,5])await page.getByRole('checkbox',{name:'Seed row '+row+' column 4',exact:true}).check();
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 const nodes=JSON.parse(data).patch.nodes;
 expect(nodes.find(n=>n.code===103).controls[270]).toBe(.25);
 expect(nodes.find(n=>n.code===104).controls).toMatchObject({328:8,329:8,330:8});
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('tempo timeline and typed MIDI CC learn and expression authoring roundtrip without devices',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['MIDI CC mapping','Polyphonic voice bank']){await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();}
 await page.getByText('Transport and tempo timeline',{exact:true}).click();
 await page.getByLabel('Run master transport on playback',{exact:true}).check();
 await page.getByLabel('Tempo change position (ms)',{exact:true}).fill('125');
 await page.getByLabel('New tempo (BPM)',{exact:true}).fill('140');
 await page.getByRole('button',{name:'Add tempo change',exact:true}).click();
 await expect(page.locator('#tempo-list')).toContainText('125 ms: 140 BPM');
 await page.getByText('MIDI CC assignment',{exact:true}).click();
 await page.getByLabel('Test CC channel (0–15)',{exact:true}).fill('3');
 await page.getByLabel('Test CC controller (0–119)',{exact:true}).fill('7');
 await page.getByRole('button',{name:'Learn from test CC',exact:true}).click();
 await expect(page.locator('#midi-learn-status')).toContainText('Assigned channel 3, controller 7');
 await page.getByText('MIDI expression timeline',{exact:true}).click();
 await page.getByLabel('Expression target',{exact:true}).selectOption('4');
 await page.getByLabel('Event position (ms)',{exact:true}).fill('20');
 await page.getByRole('button',{name:'Add expression event',exact:true}).click();
 await expect(page.locator('#expression-list')).toContainText('20 ms · module 4');
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 const patch=JSON.parse(data).patch;
 expect(patch.transport).toEqual({bpm:120,playing:true,changes:[{ms:125,bpm:140}]});
 expect(patch.nodes.find(n=>n.code===106).controls).toMatchObject({337:3,338:7});
 expect(patch.midi).toEqual([{id:4,ms:20,status:144,a:69,b:100,length:3}]);
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('MIDI packet preview shows authored note edges without starting audio',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['MIDI note / gate','MIDI packet output']){await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();}
 await page.getByText('Keyboard patch manager',{exact:true}).click();
 for(const port of [1,2]){
  await page.getByRole('combobox',{name:'From output',exact:true}).selectOption({label:'MIDI note / gate 3 output '+port});
  await page.getByRole('combobox',{name:'To input',exact:true}).selectOption({label:'MIDI packet output 4 input '+port});
  await page.getByRole('button',{name:'Connect sockets'}).click();
 }
 await page.getByText('MIDI expression timeline',{exact:true}).click();
 await page.getByLabel('Expression target',{exact:true}).selectOption('3');
 await page.getByLabel('Event position (ms)',{exact:true}).fill('20');
 await page.getByRole('button',{name:'Add expression event',exact:true}).click();
 await page.getByText('MIDI packet preview',{exact:true}).click();
 await page.getByRole('button',{name:'Preview MIDI packets',exact:true}).click();
 await expect(page.locator('#midi-output-list')).toContainText('160 frames · 90 45 64');
 await expect(page.locator('#midi-output-status')).toContainText('1 packets previewed');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('inline cable numeric gain, polarity, silence, and unity have atomic undo',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('.wire-list summary').click();
 const name='Sine oscillator 1 output 1 → Stereo monitor 2 input 2';
 const number=page.getByRole('spinbutton',{name:'Exact cable gain '+name,exact:true});
 const slider=page.getByRole('slider',{name:'Cable gain '+name,exact:true});
 await number.fill('0.375');await number.press('Enter');await expect(slider).toHaveValue('0.375');
 await page.getByRole('button',{name:'Invert polarity '+name,exact:true}).click();await expect(number).toHaveValue('-0.375');
 await page.getByRole('button',{name:'Silence cable '+name,exact:true}).click();await expect(number).toHaveValue('0');
 await page.getByRole('button',{name:'Unity gain '+name,exact:true}).click();await expect(number).toHaveValue('1');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(number).toHaveValue('0');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(number).toHaveValue('-0.375');
 await number.fill('3');await number.press('Enter');await expect(number).toHaveValue('-0.375');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('cable colors and signal labels remain readable, reversible, and exported',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('.wire-list summary').click();
 const name='Sine oscillator 1 output 1 → Stereo monitor 2 input 2',path=page.locator('.wires path[data-cable="1-0-2-1"]');
 await page.getByRole('combobox',{name:'Cable color '+name,exact:true}).selectOption('mint');
 const field=page.getByRole('textbox',{name:'Signal label '+name,exact:true});
 await field.fill('Pitch <CV>');await field.press('Enter');
 await expect(path).toHaveAttribute('stroke','#8ae7c3');
 await expect(page.locator('[data-cable-label="1-0-2-1"]')).toHaveText('Pitch <CV>');
 await page.getByRole('button',{name:'Invert polarity '+name,exact:true}).click();await expect(path).toHaveAttribute('stroke-dasharray','8 4');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(path).not.toHaveAttribute('stroke-dasharray','8 4');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.cables[1]).toMatchObject({color:'mint',label:'Pitch <CV>'});
});

test('group selection moves cards rigidly by pointer and keyboard and undoes in one step',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const a=page.getByRole('button',{name:'Select Sine oscillator 1',exact:true}),b=page.getByRole('button',{name:'Select Stereo monitor 2',exact:true});
 const positions=()=>page.locator('.module-card').evaluateAll(cards=>cards.map(c=>[parseInt(c.style.left),parseInt(c.style.top)]));
 const before=await positions();await a.click();await b.click({modifiers:['Control']});
 await expect(a).toHaveAttribute('aria-pressed','true');await expect(b).toHaveAttribute('aria-pressed','true');
 const box=await a.boundingBox();await page.mouse.move(box.x+box.width/2,box.y+box.height/2);await page.mouse.down();await page.mouse.move(box.x+box.width/2+40,box.y+box.height/2+20,{steps:5});await page.mouse.up();
 expect(await positions()).toEqual(before.map(([x,y])=>[x+40,y+20]));
 await page.getByRole('button',{name:'Undo',exact:true}).click();expect(await positions()).toEqual(before);
 await page.locator('#group summary').click();await page.getByLabel('Modules to duplicate').selectOption(['1','2']);
 await a.focus();await page.keyboard.press('ArrowRight');expect(await positions()).toEqual(before.map(([x,y])=>[x+10,y]));
 await page.getByRole('button',{name:'Undo',exact:true}).click();expect(await positions()).toEqual(before);
});

test('collapsed subrack retains boundary sockets and restores authored cards',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});await search.fill('Gain / mute');await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.locator('#group summary').click();await page.getByLabel('Modules to duplicate').selectOption(['1','3']);
 await page.getByLabel('Subrack name',{exact:true}).fill('Voice chain');
 await page.getByRole('button',{name:'Create collapsed subrack'}).click();
 await expect(page.locator('[data-group="Voice chain"]')).toBeVisible();
 await expect(page.locator('.module-card[data-id="1"]')).toHaveCount(0);
 await expect(page.locator('[data-group="Voice chain"] [data-port="out-1-0"]')).toHaveCount(1);
 await expect(page.locator('.wires path[data-cable="1-0-2-0"]')).toHaveCount(1);
 await expect(page.locator('#summary')).toHaveText('3 modules · 2 cables');
 await page.getByRole('button',{name:'Expand rack card Voice chain'}).click();
 await expect(page.locator('.module-card[data-id="1"]')).toBeVisible();
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('[data-group="Voice chain"]')).toBeVisible();
 await page.getByRole('button',{name:'Dissolve subrack Voice chain'}).click();await expect(page.locator('.module-card[data-id="3"]')).toBeVisible();
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('validated subgraph clipboard previews text and pastes without disturbing the original',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#group summary').click();await page.getByLabel('Modules to duplicate').selectOption(['1','2']);
 await page.getByRole('button',{name:'Copy selected group to text',exact:true}).click();
 const field=page.getByLabel('Subgraph clipboard text');const valid=await field.inputValue();
 expect(JSON.parse(valid).schema).toBe('signalweft.subgraph');
 const bad=JSON.parse(valid);bad.fragment.cables[0].to=99;
 await field.fill(JSON.stringify(bad));await page.getByRole('button',{name:'Paste validated group',exact:true}).click();
 await expect(page.locator('#group-status')).toContainText('Invalid cable');await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await field.fill(valid);await page.getByRole('button',{name:'Paste validated group',exact:true}).click();
 await expect(page.locator('#group-status')).toContainText('Pasted 2 modules');await expect(page.locator('#summary')).toHaveText('4 modules · 4 cables');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
});

test('processor bypass is reversible and remove-and-reconnect restores the dry topology',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('.wire-list summary').click();
 const label='Sine oscillator 1 output 1 → Stereo monitor 2 input 1';
 await page.getByRole('combobox',{name:'Insert module on '+label,exact:true}).selectOption({label:'Gain / mute'});
 await page.getByRole('button',{name:'Insert into '+label,exact:true}).click();await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');
 const bypass=page.getByRole('button',{name:'Bypass Gain / mute 3',exact:true});
 await bypass.click();await expect(bypass).toHaveAttribute('aria-pressed','true');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(bypass).toHaveAttribute('aria-pressed','false');
 await page.getByRole('button',{name:'Remove and reconnect Gain / mute 3',exact:true}).click();
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await expect(page.locator('.wires path[data-cable="1-0-2-0"]')).toHaveCount(1);
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');
});

test('opt-in graph crossfade keeps one audio context and prepares a new graph before committing',async({page})=>{
 await page.addInitScript(()=>{
  window.graphRampCalls=[];window.graphContexts=0;
  const original=AudioParam.prototype.linearRampToValueAtTime;
  AudioParam.prototype.linearRampToValueAtTime=function(v,t){window.graphRampCalls.push([v,t]);return original.call(this,v,t);};
  const Native=window.AudioContext;
  window.AudioContext=class extends Native{constructor(...args){super(...args);window.graphContexts++;}};
 });
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('.wire-list summary').click();
 const label='Sine oscillator 1 output 1 → Stereo monitor 2 input 1';
 await page.getByRole('combobox',{name:'Insert module on '+label,exact:true}).selectOption({label:'Gain / mute'});
 await page.getByRole('button',{name:'Insert into '+label,exact:true}).click();await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');
 await page.getByLabel('Crossfade supported graph edits',{exact:true}).check();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await page.getByRole('button',{name:'Bypass Gain / mute 3',exact:true}).click();
 await expect(page.getByRole('button',{name:'Bypass Gain / mute 3',exact:true})).toHaveAttribute('aria-pressed','true');
 await expect(page.locator('#status')).toHaveText('Monitoring');await expect(page.locator('#graph-swap-status')).toContainText('Graph crossfaded (20 ms)');
 const trace=await page.evaluate(()=>({contexts:window.graphContexts,ramps:window.graphRampCalls}));
 expect(trace.contexts).toBe(1);expect(trace.ramps.at(-2)[0]).toBe(0);expect(trace.ramps.at(-1)[0]).toBe(1);expect(trace.ramps.at(-2)[1]).toBe(trace.ramps.at(-1)[1]);
 const search=page.getByRole('searchbox',{name:'Search modules'});await search.fill('Stereo audio input');await page.getByRole('button',{name:'Add Stereo audio input',exact:true}).click();
 await expect(page.locator('#notice')).toContainText('Stop audio first');await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');await expect(page.locator('#status')).toHaveText('Monitoring');
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#status')).toHaveText('Silent');
});

test('preset search filters authored control values and module-specific parameters',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 await page.getByLabel('Patch name').fill('Plain');await page.getByRole('button',{name:'Save current as preset'}).click();
 const search=page.getByRole('searchbox',{name:'Search modules'});await search.fill('Gain / mute');await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.getByRole('slider',{name:'Gain / mute gain',exact:true}).fill('0.5');
 await page.getByLabel('Patch name').fill('Controlled');await page.getByRole('button',{name:'Save current as preset'}).click();
 await page.getByLabel('Preset module',{exact:true}).selectOption({label:'Gain / mute'});
 await page.getByLabel('Authored parameter',{exact:true}).selectOption({label:'Gain'});
 await expect(page.locator('#preset-list li')).toHaveCount(1);await expect(page.locator('#preset-list')).toContainText('Controlled');
 await page.getByLabel('Search presets').fill('0.5');await expect(page.locator('#preset-list li')).toHaveCount(1);
});

test('portable preset library transfers tags and favorites after local storage reset',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 await page.getByLabel('Patch name').fill('Portable');await page.getByLabel('Tags (comma-separated)').fill('transfer, cv');
 await page.getByRole('button',{name:'Save current as preset'}).click();await page.getByRole('button',{name:'Favorite preset Portable'}).click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export preset library',exact:true}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 await page.evaluate(()=>localStorage.removeItem('signalweft.presets.v1'));await page.reload();await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#presets summary').click();
 await expect(page.locator('#preset-list li')).toHaveCount(0);
 await page.getByLabel('Choose preset library file').setInputFiles({name:'library.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Review preset library import',exact:true}).click();await page.getByRole('button',{name:'Apply reviewed library import',exact:true}).click();
 await expect(page.locator('#preset-status')).toContainText('Library imported');
 await page.getByLabel('Show presets').selectOption('favorites');await expect(page.locator('#preset-list')).toContainText('Portable');await expect(page.locator('#preset-list')).toContainText('transfer');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('snapshot blend applies continuous midpoint and undo without starting sound',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#snapshots summary').click();
 await page.getByLabel('Snapshot name').fill('Low');await page.getByRole('button',{name:'Capture snapshot'}).click();
 await page.locator('#pitch').fill('440');await page.getByLabel('Snapshot name').fill('High');await page.getByRole('button',{name:'Capture snapshot'}).click();
 await page.getByLabel('From snapshot',{exact:true}).selectOption({label:'Low'});await page.getByLabel('To snapshot',{exact:true}).selectOption({label:'High'});
 await page.locator('#snapshot-blend').fill('50');await page.getByRole('button',{name:'Apply snapshot blend'}).click();
 await expect(page.locator('#pitch')).toHaveValue('330');await expect(page.locator('#snapshot-status')).toContainText('Applied 50% blend');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#pitch')).toHaveValue('440');await expect(page.locator('#status')).toHaveText('Silent');
});

test('macro response curve and inversion are authored together and drive the live control value',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#macros > summary').click();
 await page.getByLabel('Target control',{exact:true}).selectOption({label:'Sine oscillator 1 Frequency'});
 await page.getByLabel('From',{exact:true}).fill('220');await page.getByLabel('To',{exact:true}).fill('440');
 await page.getByLabel('Response curve',{exact:true}).selectOption('ease-in');await page.getByLabel('Invert macro direction',{exact:true}).check();
 await page.getByRole('button',{name:'Add mapping',exact:true}).click();
 await page.locator('#macro-value').fill('.25');await expect(page.locator('#pitch')).toHaveValue('344');
 await expect(page.locator('#macro-mappings')).toContainText('ease-in · inverted');
});

test('macro ownership feedback prevents duplicate assignment and makes transfer explicit and reversible',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#macros > summary').click();
 const target=page.getByLabel('Target control',{exact:true}),slot=page.getByLabel('Macro',{exact:true}),add=page.getByRole('button',{name:'Add mapping',exact:true});
 await target.selectOption({label:'Sine oscillator 1 Frequency'});await add.click();
 await slot.selectOption('1');await expect(page.locator('#macro-owner')).toContainText('Owned by Macro 1');await expect(add).toBeDisabled();
 await page.getByRole('button',{name:'Transfer existing mapping',exact:true}).click();
 await expect(page.locator('#macro-mappings li')).toHaveCount(1);await expect(page.locator('#macro-status')).toContainText('Transferred mapping from Macro 1 to Macro 2');
 await expect(page.locator('#macro-owner')).toContainText('Already owned by this macro');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#macro-owner')).toContainText('Owned by Macro 1');
});

test('automation lanes select, edit, move, delete, and reverse points by stable identity',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#macros > summary').click();
 await page.getByLabel('Time (seconds)',{exact:true}).fill('0.25');await page.getByLabel('Macro value (0–1)',{exact:true}).fill('0.5');await page.getByRole('button',{name:'Add automation point',exact:true}).click();
 const marker=page.getByRole('button',{name:'Select automation Macro 1 at 0.25 s',exact:true});await marker.click();await expect(marker).toHaveAttribute('aria-pressed','true');
 await page.getByLabel('Point lane',{exact:true}).selectOption('2');await page.getByLabel('Point position (s)',{exact:true}).fill('0.75');await page.getByLabel('Point value (0–1)',{exact:true}).fill('0.2');
 await page.getByRole('button',{name:'Apply selected point',exact:true}).click();await expect(page.locator('#automation-points')).toContainText('Macro 3 at 0.75 s → 20%');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#automation-points')).toContainText('Macro 1 at 0.25 s → 50%');
 await marker.click();await page.getByRole('button',{name:'Delete selected point',exact:true}).click();await expect(page.locator('#automation-points li')).toHaveCount(0);
});

test('keyboard rack navigation, select-all, and automation point nudging retain focus and undo',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const a=page.getByRole('button',{name:'Select Sine oscillator 1',exact:true}),b=page.getByRole('button',{name:'Select Stereo monitor 2',exact:true});
 await a.focus();await page.keyboard.press('Alt+ArrowRight');await expect(b).toBeFocused();
 await page.keyboard.press('Control+a');await expect(a).toHaveAttribute('aria-pressed','true');await expect(b).toHaveAttribute('aria-pressed','true');
 await page.keyboard.press('ArrowDown');expect(await page.locator('.module-card').evaluateAll(cards=>cards.map(c=>parseInt(c.style.top)))).toEqual([74,74]);
 await page.keyboard.press('Escape');await expect(a).toHaveAttribute('aria-pressed','false');
 await page.locator('#macros > summary').click();await page.getByLabel('Time (seconds)',{exact:true}).fill('0.25');await page.getByRole('button',{name:'Add automation point',exact:true}).click();
 await page.getByRole('button',{name:'Select automation Macro 1 at 0.25 s',exact:true}).focus();await page.keyboard.press('ArrowRight');await expect(page.getByRole('button',{name:'Select automation Macro 1 at 0.35 s',exact:true})).toBeFocused();
 await page.keyboard.press('Shift+ArrowLeft');await page.keyboard.press('ArrowUp');await expect(page.locator('#automation-points')).toContainText('Macro 1 at 0.34 s → 55%');
 await page.keyboard.press('Delete');await expect(page.locator('#automation-points li')).toHaveCount(0);await expect(page.getByLabel('Time (seconds)',{exact:true})).toBeFocused();
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#automation-points')).toContainText('Macro 1 at 0.34 s → 55%');
});

test('explicit bundle export and import restores verified session WAV without starting audio',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});await search.fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(44+32*4);bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(32*4,40);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'private-fixture.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#sample-status')).toContainText('Attached private-fixture.wav');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs',exact:true}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).media).toHaveLength(1);expect(data).not.toContain('private-fixture');
 await page.reload();await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#patch-file summary').click();
 await page.getByLabel('Choose patch bundle',{exact:true}).setInputFiles({name:'bundle.json',mimeType:'application/json',buffer:Buffer.from(data)});await page.getByRole('button',{name:'Restore bundle',exact:true}).click();
 await expect(page.locator('#bundle-status')).toContainText('1 verified WAVs');await page.locator('#sample-player summary').click();await expect(page.locator('#sample-status')).toContainText('Attached Bundled WAV');await expect(page.locator('#status')).toHaveText('Silent');
});

test('muted worklet reports aggregate processor blocks and frame sizes without audio logging',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#measure summary').click();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#status')).toHaveText('Monitoring');
 await expect(page.locator('#processor-status')).toContainText(/\d+ rendered frames · [1-9]\d* blocks · \d+–\d+ frames\/block/);
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#processor-status')).toHaveText('Silent');
});

test('graph resource budget shows logical capacities in a silent authored graph',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#measure summary').click();
 await expect(page.locator('#graph-budget-status')).toContainText('2/256 nodes');
 await expect(page.locator('#graph-budget-status')).toContainText('2/1024 cables');await expect(page.locator('#graph-budget-status')).toContainText('0.00/32 MiB');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo delay');await page.getByRole('button',{name:'Add Stereo delay',exact:true}).click();
 await expect(page.locator('#graph-budget-status')).toContainText('3/256 nodes');await expect(page.locator('#graph-budget-status')).not.toContainText('0.00/32 MiB');
});

test('offline render receipt is an explicit deterministic local download tied to WAV hash',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#bounce summary').click();
 await page.getByLabel('Duration (seconds)',{exact:true}).fill('.02');await page.getByLabel('Prepare reproducibility receipt',{exact:true}).check();
 const audioDownload=page.waitForEvent('download');await page.getByRole('button',{name:'Render WAV',exact:true}).click();const wav=await audioDownload,stream=await wav.createReadStream(),parts=[];for await(const p of stream)parts.push(p);
 const data=Buffer.concat(parts);
 await expect(page.locator('#bounce-status')).toContainText('Reproducibility receipt is ready');
 const receiptDownload=page.waitForEvent('download');await page.getByRole('button',{name:'Download render receipt'}).click();const f=await receiptDownload,s=await f.createReadStream();let raw='';for await(const p of s)raw+=p.toString();
 const receipt=JSON.parse(raw),{createHash}=await import('node:crypto');expect(receipt.wavSha256).toBe(createHash('sha256').update(data).digest('hex'));expect(receipt.settings.frames).toBe(960);expect(receipt.engineSha256).toMatch(/^[a-f0-9]{64}$/);
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('waveform analysis estimates the original 220 Hz test oscillator and clears on stop',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#measure summary').click();
 await page.getByLabel('Waveform statistics and frequency counter',{exact:true}).check();await page.getByRole('button',{name:'Enable audio'}).click();
 await expect(page.locator('#waveform-status')).toContainText(/21[89]\.\d+ Hz|220\.\d+ Hz|221\.\d+ Hz/);
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#waveform-status')).toHaveText('Silent');
});

test('spectrum window selector and peak hold change measurement without changing playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#measure summary').click();
 await page.getByLabel('FFT spectrum (20 Hz to Nyquist, 0 to −90 dBFS)',{exact:true}).check();
 await page.getByLabel('Spectral window',{exact:true}).selectOption('3');await page.getByLabel('Hold spectral peaks',{exact:true}).check();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#held-peak-status')).toContainText('Held L');
 await page.getByLabel('Spectral window',{exact:true}).selectOption('1');await expect(page.locator('#held-peak-status')).toContainText('Held L');
 await page.getByLabel('Hold spectral peaks',{exact:true}).uncheck();await expect(page.locator('#held-peak-status')).toHaveText('Peak hold off');
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#held-peak-status')).toHaveText('Silent');
});

test('stereo correlation is opt-in, aligned for the default stereo pair, and cleared on stop',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#measure summary').click();
 await expect(page.locator('#correlation-panel')).toBeHidden();
 await page.getByLabel('Stereo phase correlation',{exact:true}).check();await page.getByRole('button',{name:'Enable audio'}).click();
 await expect(page.locator('#correlation-status')).toHaveText('+1.000');
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#correlation-status')).toHaveText('Silent');await expect(page.locator('#correlation-value')).toBeHidden();
});

test('meter history is explicit, retains bounded aggregate windows, and resets with clip counts or stop',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#measure summary').click();
 await expect(page.locator('#meter-history-panel')).toBeHidden();
 await page.getByLabel('Retain recent meter windows',{exact:true}).check();await page.getByRole('button',{name:'Enable audio'}).click();
 await expect(page.locator('#meter-history-status')).toContainText(/[1-9]\d*\/60 windows · \d+ clipped windows/);
 await page.getByRole('button',{name:'Reset clip counts',exact:true}).click();
 await expect(page.locator('#meter-history-status')).toContainText(/History cleared|1\/60 windows/);
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#meter-history-status')).toHaveText('Silent');
});

test('calibration tone module stays disabled until authored and yields inverted stereo measurement',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo calibration probe');await page.getByRole('button',{name:'Add Stereo calibration probe',exact:true}).click();
 await page.getByRole('button',{name:'Remove Sine oscillator 1',exact:true}).click();
 const toggle=page.getByRole('checkbox',{name:'Stereo calibration probe enable calibration tone',exact:true});
 await expect(toggle).not.toBeChecked();
 await page.getByRole('button',{name:'Stereo calibration probe 3 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Stereo monitor 2 input 1',exact:true}).click();
 await page.locator('#measure summary').click();await page.getByLabel('Stereo phase correlation',{exact:true}).check();
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#correlation-status')).toContainText('Unavailable');
 await page.getByRole('button',{name:'Stop audio'}).click();await toggle.check();
 await page.getByRole('slider',{name:'Stereo calibration probe channel mode (0 l, 1 r, 2 aligned, 3 inverted)',exact:true}).fill('3');
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#correlation-status')).toHaveText('-1.000');
 await expect(page.locator('#meter-status')).toContainText('peak 0.100');
 await page.getByRole('button',{name:'Stop audio'}).click();
});

test('portable transfer review works offline and refuses a locally edited patch before explicit apply',async({page,context})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await expect(page.locator('#offline-status')).toHaveText('Offline ready.');
 await page.locator('#patch-file summary').click();
 const documentJson=await page.evaluate(async()=>{const base=document.body.dataset.base;const {catalog}=await import(base+'rack-bridge.js');const {encodePatch}=await import(base+'patch-file.js');const d=new WebAssembly.Instance(await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'))).exports;const modules=catalog(d);return encodePatch({next:2,nodes:[{id:1,code:modules.find(m=>m.name==='Sine oscillator').code,x:32,y:64,hz:880}],cables:[],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},{name:'Remote synthetic rack',tags:[]});});
 const file={name:'transfer.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({schema:'signalweft.patch-transfer',version:1,sourceId:'client-a',sourceRevision:'5',documentJson}))};
 await context.setOffline(true);
 await page.getByLabel('Portable patch transfer',{exact:true}).setInputFiles(file);await page.getByRole('button',{name:'Review transfer',exact:true}).click();
 await expect(page.locator('#transfer-status')).toContainText('Current patch unchanged');
 await page.locator('#pitch').fill('330');await page.getByRole('button',{name:'Apply reviewed transfer',exact:true}).click();
 await expect(page.locator('#transfer-status')).toContainText('Apply rejected');await expect(page.locator('#pitch')).toHaveValue('330');
 await page.getByRole('button',{name:'Review transfer',exact:true}).click();await expect(page.locator('#transfer-status')).toContainText('Current patch unchanged');
 await page.getByRole('button',{name:'Apply reviewed transfer',exact:true}).click();await expect(page.locator('#transfer-status')).toContainText('applied locally');
 await expect(page.locator('#pitch')).toHaveValue('880');await expect(page.locator('#status')).toHaveText('Silent');
 await context.setOffline(false);
});

test('two offline client tabs preserve newer shared draft and do not silently merge stale edits',async({page,context})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#patch-file summary').click();
 await page.locator('#pitch').fill('330');await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');
 const peer=await context.newPage();await peer.goto(page.url());await expect(peer.locator('#pitch')).toHaveValue('330');await peer.locator('#patch-file summary').click();
 await peer.locator('#pitch').fill('550');await expect(peer.locator('#draft-status')).toHaveText('Draft saved locally.');
 await expect(page.locator('#draft-status')).toContainText('Autosave paused');
 await page.locator('#pitch').fill('770');await expect(page.locator('#pitch')).toHaveValue('770');
 await expect.poll(()=>peer.evaluate(()=>['signalweft.draft.v1.a','signalweft.draft.v1.b'].map(k=>JSON.parse(localStorage.getItem(k)||'null')).filter(Boolean).sort((a,b)=>b.revision-a.revision)[0].file)).toContain('"0": 550');
 await peer.close();
});

test('stereo expander controls roundtrip without opening audio',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Linked stereo expander');
 await page.getByRole('button',{name:'Add Linked stereo expander',exact:true}).click();
 await page.getByRole('slider',{name:'Linked stereo expander threshold'}).fill('-24');
 await page.getByRole('slider',{name:'Linked stereo expander soft knee'}).fill('12');
 await page.getByRole('checkbox',{name:'Linked stereo expander external sidechain (input 3)'}).check();
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 const node=JSON.parse(data).patch.nodes.find(n=>n.code===109);
 expect(node.controls).toMatchObject({354:-24,356:12,360:1});
 await page.getByRole('slider',{name:'Linked stereo expander threshold'}).fill('-10');
 await page.getByLabel('Choose patch file').setInputFiles({name:'expander.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();
 await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Linked stereo expander threshold'})).toHaveValue('-24');
 await expect(page.getByRole('checkbox',{name:'Linked stereo expander external sidechain (input 3)'})).toBeChecked();
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('de-esser displays linked attenuation in muted playback and clears it on stop',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 const search=page.getByRole('searchbox',{name:'Search modules'});
 for(const name of ['Stereo calibration probe','Linked stereo de-esser']){await search.fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();}
 await page.getByRole('button',{name:'Remove Sine oscillator 1',exact:true}).click();
 await page.getByRole('checkbox',{name:'Stereo calibration probe enable calibration tone',exact:true}).check();
 await page.getByRole('slider',{name:'Stereo calibration probe calibration frequency',exact:true}).fill('6000');
 await page.getByRole('slider',{name:'Stereo calibration probe calibration peak level',exact:true}).fill('.5');
 await page.getByRole('slider',{name:'Linked stereo de-esser crossover frequency',exact:true}).fill('2000');
 await page.getByRole('button',{name:'Stereo calibration probe 3 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Linked stereo de-esser 4 input 1',exact:true}).click();
 await page.getByRole('button',{name:'Linked stereo de-esser 4 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Stereo monitor 2 input 1',exact:true}).click();
 await page.locator('#measure summary').click();
 await page.getByRole('button',{name:'Enable audio'}).click();
 await expect.poll(async()=>Number((await page.locator('#deesser-status').textContent())?.match(/#4 ([\d.]+) dB/)?.[1]??0)).toBeGreaterThan(5);
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#deesser-status')).toHaveText('Silent');
});

test('dynamic EQ signed depth and independent envelope settings survive patch roundtrip',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Linked stereo dynamic EQ');
 await page.getByRole('button',{name:'Add Linked stereo dynamic EQ',exact:true}).click();
 await page.getByRole('slider',{name:'Linked stereo dynamic EQ maximum band change'}).fill('9');
 await page.getByRole('slider',{name:'Linked stereo dynamic EQ attack'}).fill('.03');
 await page.getByRole('slider',{name:'Linked stereo dynamic EQ release'}).fill('.24');
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===111).controls).toMatchObject({371:9,372:.03,373:.24});
 await page.getByRole('slider',{name:'Linked stereo dynamic EQ maximum band change'}).fill('-8');
 await page.getByLabel('Choose patch file').setInputFiles({name:'dynamic-eq.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();
 await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Linked stereo dynamic EQ maximum band change'})).toHaveValue('9');
 await expect(page.getByRole('slider',{name:'Linked stereo dynamic EQ release'})).toHaveValue('0.24');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('allpass diffusion restores stage count and signed coefficient without audio',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo allpass diffusion');
 await page.getByRole('button',{name:'Add Stereo allpass diffusion',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo allpass diffusion stages'}).fill('3');
 await page.getByRole('slider',{name:'Stereo allpass diffusion allpass coefficient'}).fill('-.4');
 await page.getByRole('slider',{name:'Stereo allpass diffusion delay scale'}).fill('1.5');
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===112).controls).toMatchObject({374:1.5,375:-.4,376:3});
 await page.getByRole('slider',{name:'Stereo allpass diffusion stages'}).fill('1');
 await page.getByLabel('Choose patch file').setInputFiles({name:'diffusion.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();
 await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo allpass diffusion stages'})).toHaveValue('3');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('plucked string settings roundtrip without an audio gate or device',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Plucked string resonator');
 await page.getByRole('button',{name:'Add Plucked string resonator',exact:true}).click();
 await page.getByRole('slider',{name:'Plucked string resonator decay T60'}).fill('2.5');
 await page.getByRole('slider',{name:'Plucked string resonator loop damping'}).fill('.3');
 await page.getByRole('slider',{name:'Plucked string resonator noise seed'}).fill('42');
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===113).controls).toMatchObject({379:2.5,380:.3,382:42});
 await page.getByRole('slider',{name:'Plucked string resonator noise seed'}).fill('1');
 await page.getByLabel('Choose patch file').setInputFiles({name:'string.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Plucked string resonator noise seed'})).toHaveValue('42');await expect(page.locator('#status')).toHaveText('Silent');
});

test('driven waveguide polarity and pressure controls roundtrip without playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Driven waveguide resonator');
 await page.getByRole('button',{name:'Add Driven waveguide resonator',exact:true}).click();
 await page.getByRole('slider',{name:'Driven waveguide resonator loop reflection'}).fill('.8');
 await page.getByRole('slider',{name:'Driven waveguide resonator pressure amount'}).fill('.7');
 await page.getByRole('checkbox',{name:'Driven waveguide resonator reed-like polarity'}).check();
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===114).controls).toMatchObject({384:.8,387:.7,388:1});
 await page.getByRole('checkbox',{name:'Driven waveguide resonator reed-like polarity'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'waveguide.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Driven waveguide resonator reed-like polarity'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('modal percussion retains separately authored ratio, decay, and level controls',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Inharmonic modal percussion');
 await page.getByRole('button',{name:'Add Inharmonic modal percussion',exact:true}).click();
 await page.getByRole('slider',{name:'Inharmonic modal percussion mode 2 ratio'}).fill('1.73');
 await page.getByRole('slider',{name:'Inharmonic modal percussion mode 3 T60'}).fill('.44');
 await page.getByRole('slider',{name:'Inharmonic modal percussion mode 4 level'}).fill('.3');
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===115).controls).toMatchObject({391:1.73,396:.44,401:.3});
 await page.getByRole('slider',{name:'Inharmonic modal percussion mode 2 ratio'}).fill('2');
 await page.getByLabel('Choose patch file').setInputFiles({name:'modal.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Inharmonic modal percussion mode 2 ratio'})).toHaveValue('1.73');await expect(page.locator('#status')).toHaveText('Silent');
});

test('harmonic exciter level matching and wet mix survive a silent patch roundtrip',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo harmonic exciter');
 await page.getByRole('button',{name:'Add Stereo harmonic exciter',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo harmonic exciter even harmonic blend'}).fill('.6');
 await page.getByRole('slider',{name:'Stereo harmonic exciter wet mix'}).fill('.4');
 await page.getByRole('checkbox',{name:'Stereo harmonic exciter match wet level'}).uncheck();
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===116).controls).toMatchObject({406:.6,407:0,408:.4});
 await page.getByRole('checkbox',{name:'Stereo harmonic exciter match wet level'}).check();
 await page.getByLabel('Choose patch file').setInputFiles({name:'exciter.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Stereo harmonic exciter match wet level'})).not.toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('bit reducer optional seeded dither and error feedback roundtrip without playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Sample / bit reducer');
 await page.getByRole('button',{name:'Add Sample / bit reducer',exact:true}).click();
 await page.getByRole('checkbox',{name:'Sample / bit reducer enable triangular dither'}).check();
 await page.getByRole('slider',{name:'Sample / bit reducer dither seed'}).fill('42');
 await page.getByRole('slider',{name:'Sample / bit reducer error feedback'}).fill('.8');
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.id===3).controls).toMatchObject({412:1,413:42,414:.8});
 await page.getByRole('checkbox',{name:'Sample / bit reducer enable triangular dither'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'crusher.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Sample / bit reducer enable triangular dither'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('subharmonic divider controls survive patch roundtrip with no audio',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Subharmonic crossing divider');
 await page.getByRole('button',{name:'Add Subharmonic crossing divider',exact:true}).click();
 await page.getByRole('slider',{name:'Subharmonic crossing divider division'}).fill('5');
 await page.getByRole('slider',{name:'Subharmonic crossing divider silence timeout'}).fill('.3');
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===117).controls).toMatchObject({415:5,417:.3});
 await page.getByRole('slider',{name:'Subharmonic crossing divider division'}).fill('2');
 await page.getByLabel('Choose patch file').setInputFiles({name:'divider.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Subharmonic crossing divider division'})).toHaveValue('5');await expect(page.locator('#status')).toHaveText('Silent');
});

test('quadrature oscillator stores phase and amplitude controls without playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Quadrature oscillator');
 await page.getByRole('button',{name:'Add Quadrature oscillator',exact:true}).click();
 await page.getByRole('slider',{name:'Quadrature oscillator reset phase'}).fill('.25');
 await page.getByRole('slider',{name:'Quadrature oscillator amplitude'}).fill('.6');
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===118).controls).toMatchObject({420:.25,421:.6});
 await page.getByRole('slider',{name:'Quadrature oscillator reset phase'}).fill('0');
 await page.getByLabel('Choose patch file').setInputFiles({name:'quadrature.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Quadrature oscillator reset phase'})).toHaveValue('0.25');await expect(page.locator('#status')).toHaveText('Silent');
});

test('FM signed offset and independent reset phase survive patch roundtrip',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Frequency modulation oscillator');
 await page.getByRole('button',{name:'Add Frequency modulation oscillator',exact:true}).click();
 await page.getByRole('slider',{name:'Frequency modulation oscillator signed Hz offset'}).fill('-1000');
 await page.getByRole('slider',{name:'Frequency modulation oscillator reset phase'}).fill('.25');
 await page.locator('#patch-file summary').click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===59).controls).toMatchObject({422:-1000,21:.25});
 await page.getByRole('slider',{name:'Frequency modulation oscillator signed Hz offset'}).fill('0');
 await page.getByLabel('Choose patch file').setInputFiles({name:'fm-offset.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Frequency modulation oscillator signed Hz offset'})).toHaveValue('-1000');await expect(page.locator('#status')).toHaveText('Silent');
});

test('wavetable frame bank import validates cycle count and restores through the private bundle',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Wavetable oscillator');
 await page.getByRole('button',{name:'Add Wavetable oscillator',exact:true}).click();
 await page.locator('#sample-player summary').click();
 await expect(page.locator('#sample-status')).toContainText('512-frame PCM WAV cycles');
 const wav=frames=>{const bytes=Buffer.alloc(44+frames*2);bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(1,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(96000,28);bytes.writeUInt16LE(2,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(frames*2,40);for(let i=0;i<frames;i++)bytes.writeInt16LE(Math.round(16384*Math.sin(2*Math.PI*(i%512)/512)),44+i*2);return bytes;};
 const attach=async(frames)=>{await page.getByLabel('Choose PCM WAV').setInputFiles({name:'local-cycle.wav',mimeType:'audio/wav',buffer:wav(frames)});await page.getByRole('button',{name:'Attach sample'}).click();};
 await attach(513);await expect(page.locator('#sample-status')).toContainText('Invalid or oversized');
 await attach(1024);await expect(page.locator('#sample-status')).toContainText('Attached local-cycle.wav');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs',exact:true}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).media).toHaveLength(1);expect(data).not.toContain('local-cycle');
 await page.reload();await expect(page.locator('#status')).toHaveText('Silent');await page.locator('#patch-file summary').click();
 await page.getByLabel('Choose patch bundle',{exact:true}).setInputFiles({name:'wavetable-bundle.json',mimeType:'application/json',buffer:Buffer.from(data)});await page.getByRole('button',{name:'Restore bundle',exact:true}).click();
 await expect(page.locator('#bundle-status')).toContainText('1 verified WAVs');await page.locator('#sample-player summary').click();await expect(page.locator('#sample-status')).toContainText('Attached Bundled WAV');await expect(page.locator('#status')).toHaveText('Silent');
});

test('continuous waveform morph authored shape and phase roundtrip without playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Continuous waveform morph');
 await page.getByRole('button',{name:'Add Continuous waveform morph',exact:true}).click();
 await page.getByRole('slider',{name:'Continuous waveform morph shape (0 sine, 1 triangle, 2 saw, 3 pulse)'}).fill('1.75');
 await page.getByRole('slider',{name:'Continuous waveform morph reset phase'}).fill('.25');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===119).controls).toMatchObject({424:1.75,426:.25});
 await page.getByRole('slider',{name:'Continuous waveform morph shape (0 sine, 1 triangle, 2 saw, 3 pulse)'}).fill('0');
 await page.getByLabel('Choose patch file').setInputFiles({name:'morph.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Continuous waveform morph shape (0 sine, 1 triangle, 2 saw, 3 pulse)'})).toHaveValue('1.75');await expect(page.locator('#status')).toHaveText('Silent');
});

test('ducking stereo delay authors independent times and external sidechain without playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Ducking stereo delay');
 await page.getByRole('button',{name:'Add Ducking stereo delay',exact:true}).click();
 await page.getByRole('slider',{name:'Ducking stereo delay left delay'}).fill('180');
 await page.getByRole('slider',{name:'Ducking stereo delay right delay'}).fill('270');
 await page.getByRole('checkbox',{name:'Ducking stereo delay external sidechain (input 3)'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===120).controls).toMatchObject({428:180,429:270,437:1});
 await page.getByRole('checkbox',{name:'Ducking stereo delay external sidechain (input 3)'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'duck-delay.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Ducking stereo delay external sidechain (input 3)'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('cross-feedback freeze delay roundtrips diffusion and frozen tail state without playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Cross-feedback freeze delay');
 await page.getByRole('button',{name:'Add Cross-feedback freeze delay',exact:true}).click();
 await page.getByRole('slider',{name:'Cross-feedback freeze delay cross rotation'}).fill('.8');
 await page.getByRole('slider',{name:'Cross-feedback freeze delay diffusion coefficient'}).fill('-.4');
 await page.getByRole('checkbox',{name:'Cross-feedback freeze delay freeze tail'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===121).controls).toMatchObject({441:.8,443:-.4,445:1});
 await page.getByRole('checkbox',{name:'Cross-feedback freeze delay freeze tail'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'cross-delay.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Cross-feedback freeze delay freeze tail'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo chorus phase spread and signed feedback roundtrip without playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo chorus ensemble');
 await page.getByRole('button',{name:'Add Stereo chorus ensemble',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo chorus ensemble phase spread'}).fill('.25');
 await page.getByRole('slider',{name:'Stereo chorus ensemble feedback'}).fill('-.4');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===122).controls).toMatchObject({449:.25,450:-.4});
 await page.getByRole('slider',{name:'Stereo chorus ensemble phase spread'}).fill('0');
 await page.getByLabel('Choose patch file').setInputFiles({name:'chorus.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo chorus ensemble phase spread'})).toHaveValue('0.25');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo tremolo autopan tempo and modulation shape survive silent patch roundtrip',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo tremolo / autopan');
 await page.getByRole('button',{name:'Add Stereo tremolo / autopan',exact:true}).click();
 await page.getByRole('checkbox',{name:'Stereo tremolo / autopan equal-power autopan'}).check();
 await page.getByRole('slider',{name:'Stereo tremolo / autopan tempo division (0 free, 1 quarter, 2 half, 3 one, 4 two, 5 four cycles/beat)'}).fill('3');
 await page.getByRole('slider',{name:'Stereo tremolo / autopan shape (0 sine, 1 triangle, 2 pulse)'}).fill('1');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===123).controls).toMatchObject({452:1,455:1,456:3});
 await page.getByRole('checkbox',{name:'Stereo tremolo / autopan equal-power autopan'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'tremolo.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Stereo tremolo / autopan equal-power autopan'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('tuned comb signed feedforward and feedback survive silent patch roundtrip',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Tuned comb filter');
 await page.getByRole('button',{name:'Add Tuned comb filter',exact:true}).click();
 await page.getByRole('slider',{name:'Tuned comb filter feedforward'}).fill('.7');
 await page.getByRole('slider',{name:'Tuned comb filter feedback'}).fill('-.3');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===124).controls).toMatchObject({459:.7,460:-.3});
 await page.getByRole('slider',{name:'Tuned comb filter feedback'}).fill('0');
 await page.getByLabel('Choose patch file').setInputFiles({name:'comb.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Tuned comb filter feedback'})).toHaveValue('-0.3');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo phaser center frequency, phase spread, and signed feedback roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo four-stage phaser');
 await page.getByRole('button',{name:'Add Stereo four-stage phaser',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo four-stage phaser center frequency'}).fill('1600');
 await page.getByRole('slider',{name:'Stereo four-stage phaser phase spread'}).fill('.25');
 await page.getByRole('slider',{name:'Stereo four-stage phaser feedback'}).fill('-.4');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===125).controls).toMatchObject({464:1600,466:.25,467:-.4});
 await page.getByRole('slider',{name:'Stereo four-stage phaser feedback'}).fill('0');
 await page.getByLabel('Choose patch file').setInputFiles({name:'phaser.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo four-stage phaser feedback'})).toHaveValue('-0.4');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo variable-slope filter response and slope roundtrip without playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo variable-slope filter');
 await page.getByRole('button',{name:'Add Stereo variable-slope filter',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo variable-slope filter response (0 low-pass, 1 high-pass)'}).fill('.4');
 await page.getByRole('slider',{name:'Stereo variable-slope filter slope (0 12 dB, 1 24 dB)'}).fill('1');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===126).controls).toMatchObject({471:.4,472:1});
 await page.getByRole('slider',{name:'Stereo variable-slope filter slope (0 12 dB, 1 24 dB)'}).fill('0');
 await page.getByLabel('Choose patch file').setInputFiles({name:'filter.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo variable-slope filter slope (0 12 dB, 1 24 dB)'})).toHaveValue('1');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo tilt EQ signed shelf difference roundtrips without playback',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo tilt equalizer');
 await page.getByRole('button',{name:'Add Stereo tilt equalizer',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo tilt equalizer pivot frequency'}).fill('1500');
 await page.getByRole('slider',{name:'Stereo tilt equalizer shelf difference'}).fill('-12');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===127).controls).toMatchObject({474:1500,475:-12});
 await page.getByRole('slider',{name:'Stereo tilt equalizer shelf difference'}).fill('0');
 await page.getByLabel('Choose patch file').setInputFiles({name:'tilt.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo tilt equalizer shelf difference'})).toHaveValue('-12');await expect(page.locator('#status')).toHaveText('Silent');
});

test('linked stereo transient shaper attack sustain and sidechain roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Linked stereo transient shaper');
 await page.getByRole('button',{name:'Add Linked stereo transient shaper',exact:true}).click();
 await page.getByRole('slider',{name:'Linked stereo transient shaper attack emphasis'}).fill('.8');
 await page.getByRole('slider',{name:'Linked stereo transient shaper sustain emphasis'}).fill('-.6');
 await page.getByRole('checkbox',{name:'Linked stereo transient shaper external sidechain (input 3)'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===128).controls).toMatchObject({477:.8,478:-.6,482:1});
 await page.getByRole('checkbox',{name:'Linked stereo transient shaper external sidechain (input 3)'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'transient.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Linked stereo transient shaper external sidechain (input 3)'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('linked stereo RMS gate threshold hold and sidechain settings roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Linked stereo RMS gate');
 await page.getByRole('button',{name:'Add Linked stereo RMS gate',exact:true}).click();
 await page.getByRole('slider',{name:'Linked stereo RMS gate open threshold'}).fill('-24');
 await page.getByRole('slider',{name:'Linked stereo RMS gate hold'}).fill('75');
 await page.getByRole('checkbox',{name:'Linked stereo RMS gate external sidechain (input 3)'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===129).controls).toMatchObject({483:-24,487:75,490:1});
 await page.getByRole('checkbox',{name:'Linked stereo RMS gate external sidechain (input 3)'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'rms-gate.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Linked stereo RMS gate external sidechain (input 3)'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('hysteretic window comparator entry and exit margin settings roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Hysteretic window comparator');
 await page.getByRole('button',{name:'Add Hysteretic window comparator',exact:true}).click();
 await page.getByRole('slider',{name:'Hysteretic window comparator center'}).fill('-.25');
 await page.getByRole('slider',{name:'Hysteretic window comparator entry half width'}).fill('.25');
 await page.getByRole('slider',{name:'Hysteretic window comparator exit margin'}).fill('.5');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===130).controls).toMatchObject({491:-.25,492:.25,493:.5});
 await page.getByRole('slider',{name:'Hysteretic window comparator exit margin'}).fill('1');
 await page.getByLabel('Choose patch file').setInputFiles({name:'window-comparator.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Hysteretic window comparator exit margin'})).toHaveValue('0.5');await expect(page.locator('#status')).toHaveText('Silent');
});

test('asymmetric curve slew distinct times and mode survive patch roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Asymmetric curve slew');
 await page.getByRole('button',{name:'Add Asymmetric curve slew',exact:true}).click();
 await page.getByRole('slider',{name:'Asymmetric curve slew rise time'}).fill('.3');
 await page.getByRole('slider',{name:'Asymmetric curve slew fall time'}).fill('.7');
 await page.getByRole('checkbox',{name:'Asymmetric curve slew exponential response'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===131).controls).toMatchObject({494:.3,495:.7,496:1});
 await page.getByRole('checkbox',{name:'Asymmetric curve slew exponential response'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'curve-slew.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Asymmetric curve slew exponential response'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo A/B crossfader blend and law roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo A/B crossfader');
 await page.getByRole('button',{name:'Add Stereo A/B crossfader',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo A/B crossfader a/b blend'}).fill('.7');
 await page.getByRole('slider',{name:'Stereo A/B crossfader law (0 linear, 1 equal power)'}).fill('.4');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===132).controls).toMatchObject({497:.7,498:.4});
 await page.getByRole('slider',{name:'Stereo A/B crossfader a/b blend'}).fill('1');
 await page.getByLabel('Choose patch file').setInputFiles({name:'stereo-crossfade.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo A/B crossfader a/b blend'})).toHaveValue('0.7');await expect(page.locator('#status')).toHaveText('Silent');
});

test('dual sample and hold shared trigger and initial A/B values roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Dual sample and hold');
 await page.getByRole('button',{name:'Add Dual sample and hold',exact:true}).click();
 await page.getByRole('checkbox',{name:'Dual sample and hold shared trigger (input 3)'}).check();
 await page.getByRole('slider',{name:'Dual sample and hold initial a'}).fill('.75');
 await page.getByRole('slider',{name:'Dual sample and hold initial b'}).fill('-.25');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===133).controls).toMatchObject({499:1,500:.75,501:-.25});
 await page.getByRole('checkbox',{name:'Dual sample and hold shared trigger (input 3)'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'dual-hold.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Dual sample and hold shared trigger (input 3)'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('clocked random scale step integer seed mask and span roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Clocked random scale step');
 await page.getByRole('button',{name:'Add Clocked random scale step',exact:true}).click();
 await page.getByRole('slider',{name:'Clocked random scale step seed'}).fill('77');
 await page.getByRole('slider',{name:'Clocked random scale step semitone bitmask'}).fill('145');
 await page.getByRole('slider',{name:'Clocked random scale step octaves'}).fill('2');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===134).controls).toMatchObject({502:77,503:145,505:2});
 await page.getByRole('slider',{name:'Clocked random scale step seed'}).fill('12');
 await page.getByLabel('Choose patch file').setInputFiles({name:'random-step.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Clocked random scale step seed'})).toHaveValue('77');await expect(page.locator('#status')).toHaveText('Silent');
});

test('clock multiplier integer factor and missing clock timeout roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Clock multiplier');
 await page.getByRole('button',{name:'Add Clock multiplier',exact:true}).click();
 await page.getByRole('slider',{name:'Clock multiplier pulses per period'}).fill('3');
 await page.getByRole('slider',{name:'Clock multiplier missing clock timeout'}).fill('4');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===135).controls).toMatchObject({506:3,507:4});
 await page.getByRole('slider',{name:'Clock multiplier pulses per period'}).fill('7');
 await page.getByLabel('Choose patch file').setInputFiles({name:'clock-multiplier.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Clock multiplier pulses per period'})).toHaveValue('3');await expect(page.locator('#status')).toHaveText('Silent');
});

test('hysteretic bipolar logic operation and threshold roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Hysteretic bipolar logic');
 await page.getByRole('button',{name:'Add Hysteretic bipolar logic',exact:true}).click();
 await page.getByRole('slider',{name:'Hysteretic bipolar logic operation (0 AND, 1 OR, 2 XOR, 3 NAND)'}).fill('2');
 await page.getByRole('slider',{name:'Hysteretic bipolar logic threshold'}).fill('.25');
 await page.getByRole('slider',{name:'Hysteretic bipolar logic hysteresis half width'}).fill('.5');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===136).controls).toMatchObject({508:2,509:.25,510:.5});
 await page.getByRole('slider',{name:'Hysteretic bipolar logic threshold'}).fill('1');
 await page.getByLabel('Choose patch file').setInputFiles({name:'bipolar-logic.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Hysteretic bipolar logic threshold'})).toHaveValue('0.25');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo peak RMS follower independent time and signal source roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo peak and RMS follower');
 await page.getByRole('button',{name:'Add Stereo peak and RMS follower',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo peak and RMS follower peak attack'}).fill('10');
 await page.getByRole('slider',{name:'Stereo peak and RMS follower RMS envelope'}).fill('40');
 await page.getByRole('slider',{name:'Stereo peak and RMS follower source (0 linked, 1 left, 2 right, 3 mid)'}).fill('3');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===137).controls).toMatchObject({511:10,513:40,514:3});
 await page.getByRole('slider',{name:'Stereo peak and RMS follower peak attack'}).fill('30');
 await page.getByLabel('Choose patch file').setInputFiles({name:'stereo-follower.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo peak and RMS follower peak attack'})).toHaveValue('10');await expect(page.locator('#status')).toHaveText('Silent');
});

test('triggered pulse burst count spacing and restart mode roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Triggered pulse burst');
 await page.getByRole('button',{name:'Add Triggered pulse burst',exact:true}).click();
 await page.getByRole('slider',{name:'Triggered pulse burst pulse count'}).fill('7');
 await page.getByRole('slider',{name:'Triggered pulse burst pulse spacing'}).fill('15');
 await page.getByRole('checkbox',{name:'Triggered pulse burst restart on trigger'}).uncheck();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===138).controls).toMatchObject({515:7,516:15,517:0});
 await page.getByRole('checkbox',{name:'Triggered pulse burst restart on trigger'}).check();
 await page.getByLabel('Choose patch file').setInputFiles({name:'pulse-burst.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Triggered pulse burst restart on trigger'})).not.toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('queued trigger delay prepare-only delay roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Queued trigger delay');
 await page.getByRole('button',{name:'Add Queued trigger delay',exact:true}).click();
 await page.getByRole('slider',{name:'Queued trigger delay delay time'}).fill('250');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===139).controls).toMatchObject({518:250});
 await page.getByRole('slider',{name:'Queued trigger delay delay time'}).fill('500');
 await page.getByLabel('Choose patch file').setInputFiles({name:'queued-delay.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Queued trigger delay delay time'})).toHaveValue('250');await expect(page.locator('#status')).toHaveText('Silent');
});

test('pulse width period timeout and duty output mode roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Pulse width and period');
 await page.getByRole('button',{name:'Add Pulse width and period',exact:true}).click();
 await page.getByRole('slider',{name:'Pulse width and period missing pulse timeout'}).fill('.5');
 await page.getByRole('checkbox',{name:'Pulse width and period duty fraction instead of width'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===140).controls).toMatchObject({519:.5,520:1});
 await page.getByRole('checkbox',{name:'Pulse width and period duty fraction instead of width'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'pulse-measurement.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Pulse width and period duty fraction instead of width'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('CV addressed selector hysteresis and transition smoothing roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('CV-addressed signal selector');
 await page.getByRole('button',{name:'Add CV-addressed signal selector',exact:true}).click();
 await page.getByRole('slider',{name:'CV-addressed signal selector address hysteresis'}).fill('.05');
 await page.getByRole('checkbox',{name:'CV-addressed signal selector smooth transitions'}).uncheck();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===141).controls).toMatchObject({521:.05,522:0});
 await page.getByRole('checkbox',{name:'CV-addressed signal selector smooth transitions'}).check();
 await page.getByLabel('Choose patch file').setInputFiles({name:'cv-selector.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'CV-addressed signal selector smooth transitions'})).not.toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('clocked sequential switch direction and initial lane roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Clocked sequential switch');
 await page.getByRole('button',{name:'Add Clocked sequential switch',exact:true}).click();
 await page.getByRole('checkbox',{name:'Clocked sequential switch reverse direction'}).check();
 await page.getByRole('checkbox',{name:'Clocked sequential switch smooth transitions'}).uncheck();
 await page.getByRole('slider',{name:'Clocked sequential switch initial lane (0 A, 1 B, 2 C)'}).fill('2');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===142).controls).toMatchObject({523:1,524:0,525:2});
 await page.getByRole('checkbox',{name:'Clocked sequential switch reverse direction'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'sequential-switch.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Clocked sequential switch reverse direction'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('attack hold release envelope curve gate and retrigger roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Attack hold release envelope');
 await page.getByRole('button',{name:'Add Attack hold release envelope',exact:true}).click();
 await page.getByRole('slider',{name:'Attack hold release envelope curvature'}).fill('2');
 await page.getByRole('checkbox',{name:'Attack hold release envelope hold while gate high'}).uncheck();
 await page.getByRole('slider',{name:'Attack hold release envelope retrigger (0 reset, 1 continue, 2 ignore)'}).fill('1');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===143).controls).toMatchObject({529:2,530:0,531:1});
 await page.getByRole('checkbox',{name:'Attack hold release envelope hold while gate high'}).check();
 await page.getByLabel('Choose patch file').setInputFiles({name:'ahr.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Attack hold release envelope hold while gate high'})).not.toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('bounded random walk seed amount and slew roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Bounded random walk');
 await page.getByRole('button',{name:'Add Bounded random walk',exact:true}).click();
 await page.getByRole('slider',{name:'Bounded random walk seed'}).fill('42');
 await page.getByRole('slider',{name:'Bounded random walk step amount'}).fill('.5');
 await page.getByRole('slider',{name:'Bounded random walk slew time'}).fill('.2');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===144).controls).toMatchObject({533:.5,534:.2,535:42});
 await page.getByRole('slider',{name:'Bounded random walk seed'}).fill('7');
 await page.getByLabel('Choose patch file').setInputFiles({name:'random-walk.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Bounded random walk seed'})).toHaveValue('42');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo precedence signed delay mix and mono anchor roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo precedence microdelay');
 await page.getByRole('button',{name:'Add Stereo precedence microdelay',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo precedence microdelay signed channel delay'}).fill('-10');
 await page.getByRole('slider',{name:'Stereo precedence microdelay wet mix'}).fill('.7');
 await page.getByRole('slider',{name:'Stereo precedence microdelay original mono anchor'}).fill('.3');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===145).controls).toMatchObject({536:-10,537:.7,538:.3});
 await page.getByRole('slider',{name:'Stereo precedence microdelay signed channel delay'}).fill('20');
 await page.getByLabel('Choose patch file').setInputFiles({name:'precedence.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo precedence microdelay signed channel delay'})).toHaveValue('-10');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo comb flanger sweep feedback and external mode roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo comb flanger');
 await page.getByRole('button',{name:'Add Stereo comb flanger',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo comb flanger feedback'}).fill('-.6');
 await page.getByRole('slider',{name:'Stereo comb flanger relative sweep depth'}).fill('.7');
 await page.getByRole('checkbox',{name:'Stereo comb flanger external bipolar sweep (input 3)'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===146).controls).toMatchObject({541:.7,543:-.6,545:1});
 await page.getByRole('checkbox',{name:'Stereo comb flanger external bipolar sweep (input 3)'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'stereo-flanger.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Stereo comb flanger external bipolar sweep (input 3)'})).toBeChecked();
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo band notch morph resonance and response roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo band-pass notch morph');
 await page.getByRole('button',{name:'Add Stereo band-pass notch morph',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo band-pass notch morph resonance Q'}).fill('2.5');
 await page.getByRole('slider',{name:'Stereo band-pass notch morph response (0 band-pass, 1 notch)'}).fill('.6');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===147).controls).toMatchObject({547:2.5,548:.6});
 await page.getByRole('slider',{name:'Stereo band-pass notch morph resonance Q'}).fill('1');
 await page.getByLabel('Choose patch file').setInputFiles({name:'band-notch.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo band-pass notch morph resonance Q'})).toHaveValue('2.5');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo parametric peaking EQ gain and resonance roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo parametric peaking EQ');
 await page.getByRole('button',{name:'Add Stereo parametric peaking EQ',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo parametric peaking EQ peak gain'}).fill('-10');
 await page.getByRole('slider',{name:'Stereo parametric peaking EQ peak Q'}).fill('2.5');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===148).controls).toMatchObject({551:2.5,552:-10});
 await page.getByRole('slider',{name:'Stereo parametric peaking EQ peak gain'}).fill('1');
 await page.getByLabel('Choose patch file').setInputFiles({name:'peak-eq.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo parametric peaking EQ peak gain'})).toHaveValue('-10');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo dual shelf EQ independent frequency and signed gain roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo dual shelf EQ');
 await page.getByRole('button',{name:'Add Stereo dual shelf EQ',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo dual shelf EQ low shelf gain'}).fill('6');
 await page.getByRole('slider',{name:'Stereo dual shelf EQ high shelf gain'}).fill('-4');
 await page.getByRole('slider',{name:'Stereo dual shelf EQ high shelf frequency'}).fill('3000');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===149).controls).toMatchObject({555:3000,556:6,557:-4});
 await page.getByRole('slider',{name:'Stereo dual shelf EQ low shelf gain'}).fill('1');
 await page.getByLabel('Choose patch file').setInputFiles({name:'dual-shelf.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo dual shelf EQ low shelf gain'})).toHaveValue('6');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo oversampled waveshaper bias curve and quality roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo oversampled waveshaper');
 await page.getByRole('button',{name:'Add Stereo oversampled waveshaper',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo oversampled waveshaper input bias'}).fill('.3');
 await page.getByRole('slider',{name:'Stereo oversampled waveshaper curve (0 soft, 1 rational, 2 cubic, 3 arctan, 4 fold)'}).fill('4');
 await page.getByRole('checkbox',{name:'Stereo oversampled waveshaper oversampling (auto)'}).uncheck();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===150).controls).toMatchObject({561:.3,562:4,563:0});
 await page.getByRole('checkbox',{name:'Stereo oversampled waveshaper oversampling (auto)'}).check();
 await page.getByLabel('Choose patch file').setInputFiles({name:'stereo-waveshaper.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Stereo oversampled waveshaper oversampling (auto)'})).not.toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo mid-side DC removal mode and independent cutoff roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo mid-side DC removal');
 await page.getByRole('button',{name:'Add Stereo mid-side DC removal',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo mid-side DC removal path A cutoff (left or mid)'}).fill('5');
 await page.getByRole('slider',{name:'Stereo mid-side DC removal path B cutoff (right or side)'}).fill('20');
 await page.getByRole('slider',{name:'Stereo mid-side DC removal mode (0 L/R, 1 M/S, 2 mid only, 3 side only)'}).fill('1');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===151).controls).toMatchObject({564:5,565:20,566:1});
 await page.getByRole('slider',{name:'Stereo mid-side DC removal path A cutoff (left or mid)'}).fill('15');
 await page.getByLabel('Choose patch file').setInputFiles({name:'stereo-dc.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Stereo mid-side DC removal path A cutoff (left or mid)'})).toHaveValue('5');await expect(page.locator('#status')).toHaveText('Silent');
});

test('frequency-selective stereo width crossover and independent width roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Frequency-selective stereo width');
 await page.getByRole('button',{name:'Add Frequency-selective stereo width',exact:true}).click();
 await page.getByRole('slider',{name:'Frequency-selective stereo width low width'}).fill('.2');
 await page.getByRole('slider',{name:'Frequency-selective stereo width high width'}).fill('1.5');
 await page.getByRole('slider',{name:'Frequency-selective stereo width side crossover'}).fill('300');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===152).controls).toMatchObject({568:300,569:.2,570:1.5});
 await page.getByRole('slider',{name:'Frequency-selective stereo width low width'}).fill('1');
 await page.getByLabel('Choose patch file').setInputFiles({name:'width.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('slider',{name:'Frequency-selective stereo width low width'})).toHaveValue('0.2');await expect(page.locator('#status')).toHaveText('Silent');
});

test('linked stereo automatic gain RMS target boost and sidechain roundtrip silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Linked stereo automatic gain');
 await page.getByRole('button',{name:'Add Linked stereo automatic gain',exact:true}).click();
 await page.getByRole('slider',{name:'Linked stereo automatic gain target RMS'}).fill('-24');
 await page.getByRole('slider',{name:'Linked stereo automatic gain maximum boost'}).fill('8');
 await page.getByRole('checkbox',{name:'Linked stereo automatic gain external sidechain (input 3)'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.find(n=>n.code===153).controls).toMatchObject({572:-24,573:8,579:1});
 await page.getByRole('checkbox',{name:'Linked stereo automatic gain external sidechain (input 3)'}).uncheck();
 await page.getByLabel('Choose patch file').setInputFiles({name:'stereo-agc.json',mimeType:'application/json',buffer:Buffer.from(data)});
 await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await expect(page.getByRole('checkbox',{name:'Linked stereo automatic gain external sidechain (input 3)'})).toBeChecked();await expect(page.locator('#status')).toHaveText('Silent');
});

test('local 24-bit PCM attachment accepts exact integer source without monitoring',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();
 await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const frames=3,bytes=Buffer.alloc(44+frames*3+1);bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(1,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(144000,28);bytes.writeUInt16LE(3,32);bytes.writeUInt16LE(24,34);bytes.write('data',36);bytes.writeUInt32LE(frames*3,40);
 for(const [i,v] of [-8388608,1,8388607].entries())bytes.writeIntLE(v,44+i*3,3);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-24.wav',mimeType:'audio/wav',buffer:bytes});
 await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#sample-status')).toContainText('Attached numeric-24.wav');await expect(page.locator('#status')).toHaveText('Silent');
 await expect(page.getByLabel('Trim end frame (exclusive)')).toHaveValue('3');
 await page.getByRole('button',{name:'Clear attachment'}).click();await expect(page.locator('#sample-status')).toContainText('No sample attached');
});

test('local 32-bit integer PCM WAV attaches without changing monitoring',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const frames=3,bytes=Buffer.alloc(44+frames*8);bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(384000,28);bytes.writeUInt16LE(8,32);bytes.writeUInt16LE(32,34);bytes.write('data',36);bytes.writeUInt32LE(frames*8,40);
 [-2147483648,2147483647,-1,1,-1073741824,1073741824].forEach((n,i)=>bytes.writeInt32LE(n,44+i*4));
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-32.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();
 await expect(page.locator('#sample-status')).toContainText('Attached numeric-32.wav');await expect(page.getByLabel('Trim end frame (exclusive)')).toHaveValue('3');await expect(page.locator('#status')).toHaveText('Silent');
});

test('local unsigned 8-bit PCM WAV attaches and previews without monitoring',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(50);bytes.write('RIFF');bytes.writeUInt32LE(42,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(1,22);bytes.writeUInt32LE(8000,24);bytes.writeUInt32LE(8000,28);bytes.writeUInt16LE(1,32);bytes.writeUInt16LE(8,34);bytes.write('data',36);bytes.writeUInt32LE(5,40);Buffer.from([0,127,128,129,255]).copy(bytes,44);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-8.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();
 await expect(page.locator('#sample-status')).toContainText('Attached numeric-8.wav');await expect(page.getByLabel('Trim end frame (exclusive)')).toHaveValue('5');await expect(page.locator('#status')).toHaveText('Silent');
});

test('local normalized float32 WAV attaches while nonfinite source is rejected silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(60);bytes.write('RIFF');bytes.writeUInt32LE(52,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(3,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(384000,28);bytes.writeUInt16LE(8,32);bytes.writeUInt16LE(32,34);bytes.write('data',36);bytes.writeUInt32LE(16,40);
 [-1,1,.25,-.125].forEach((n,i)=>bytes.writeFloatLE(n,44+i*4));
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-float.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#sample-status')).toContainText('Attached numeric-float.wav');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Clear attachment'}).click();const bad=Buffer.from(bytes);bad.writeFloatLE(NaN,48);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'malformed-float.wav',mimeType:'audio/wav',buffer:bad});await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#sample-status')).toContainText('Invalid');await expect(page.locator('#status')).toHaveText('Silent');
});

test('local extensible PCM WAV attaches without starting monitoring',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(76);bytes.write('RIFF');bytes.writeUInt32LE(68,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(40,16);bytes.writeUInt16LE(0xfffe,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(384000,28);bytes.writeUInt16LE(8,32);bytes.writeUInt16LE(32,34);bytes.writeUInt16LE(22,36);bytes.writeUInt16LE(32,38);bytes.writeUInt32LE(3,40);bytes.writeUInt16LE(1,44);Buffer.from([0,0,0,0,16,0,128,0,0,170,0,56,155,113]).copy(bytes,46);bytes.write('data',60);bytes.writeUInt32LE(8,64);bytes.writeInt32LE(1073741824,68);bytes.writeInt32LE(-1073741824,72);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-extensible.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();
 await expect(page.locator('#sample-status')).toContainText('Attached numeric-extensible.wav');await expect(page.getByLabel('Trim end frame (exclusive)')).toHaveValue('1');await expect(page.locator('#status')).toHaveText('Silent');
});

test('AIFF local conversion explicit download attach and verified bundle restore',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const source=Buffer.alloc(64);source.write('FORM');source.writeUInt32BE(56,4);source.write('AIFFCOMM',8);source.writeUInt32BE(18,16);source.writeUInt16BE(1,20);source.writeUInt32BE(3,22);source.writeUInt16BE(24,26);source.writeUInt16BE(0x400e,28);source.writeBigUInt64BE(0xac44000000000000n,30);source.write('SSND',38);source.writeUInt32BE(17,42);Buffer.from([128,0,0,0,0,1,127,255,255]).copy(source,54);
 await page.getByLabel('Choose AIFF source').setInputFiles({name:'private-numeric.aiff',mimeType:'audio/aiff',buffer:source});
 await page.getByRole('button',{name:'Convert AIFF to WAV'}).click();await expect(page.locator('#aiff-status')).toContainText('Converted 3 frames at 44100 Hz');
 await expect(page.locator('#sample-status')).toContainText('No sample attached');await expect(page.locator('#status')).toHaveText('Silent');
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download converted WAV'}).click();
 const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const chunk of stream)chunks.push(chunk);
 const wav=Buffer.concat(chunks);expect(wav.readUInt16LE(34)).toBe(24);expect([...wav.subarray(44)]).toEqual([0,0,128,1,0,0,255,255,127,0]);
 await page.getByRole('button',{name:'Attach converted WAV'}).click();await expect(page.locator('#aiff-status')).toContainText('Converted WAV attached locally');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#patch-file summary').click();const bundleDownload=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();
 const bundleFile=await bundleDownload,bundleStream=await bundleFile.createReadStream(),bundleChunks=[];for await(const c of bundleStream)bundleChunks.push(c);const bundle=Buffer.concat(bundleChunks),doc=JSON.parse(bundle.toString());
 expect(Buffer.from(doc.media[0].wav,'base64')).toEqual(wav);expect(bundle.toString()).not.toContain('private-numeric');
 await expect(page.locator('#aiff-fingerprints')).toContainText(doc.media[0].sha256);
 await page.reload();await page.locator('#patch-file summary').click();await page.getByLabel('Choose patch bundle').setInputFiles({name:'private-conversion.json',mimeType:'application/json',buffer:bundle});
 await page.getByRole('button',{name:'Restore bundle'}).click();await expect(page.locator('#bundle-status')).toContainText('1 verified WAV');await expect(page.locator('#status')).toHaveText('Silent');
});

test('sample frame fades preview and apply an explicit local copy silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(68);bytes.write('RIFF');bytes.writeUInt32LE(60,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(24,40);for(let i=0;i<6;i++){bytes.writeInt16LE(16384,44+i*4);bytes.writeInt16LE(-8192,46+i*4);}
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-fade.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#sample-status')).toContainText('Attached numeric-fade.wav');
 await page.getByLabel('Fade in (frames)').fill('3');await page.getByLabel('Fade out (frames)').fill('3');await expect(page.locator('#sample-edit-status')).toContainText('Not applied');
 await page.getByRole('button',{name:'Apply sample edit'}).click();await expect(page.locator('#sample-status')).toContainText('Attached Edited sample.wav');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const chunk of stream)chunks.push(chunk);
 const wav=Buffer.from(JSON.parse(Buffer.concat(chunks).toString()).media[0].wav,'base64');expect([0,1,2,3,4,5].map(i=>wav.readInt16LE(44+i*4))).toEqual([0,8192,16384,16384,8192,0]);expect(bytes.readInt16LE(44)).toBe(16384);
});

test('sample reversal preview and explicit apply preserves original without monitoring',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(60);bytes.write('RIFF');bytes.writeUInt32LE(52,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(16,40);[4096,8192,16384,24576].forEach((x,i)=>{bytes.writeInt16LE(x,44+i*4);bytes.writeInt16LE(-x,46+i*4);});
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-reverse.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();
 await page.getByLabel('Reverse selected range').check();await expect(page.locator('#sample-edit-status')).toContainText('Not applied');
 await page.getByRole('button',{name:'Apply sample edit'}).click();await expect(page.locator('#sample-status')).toContainText('Attached Edited sample.wav');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();
 const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const wav=Buffer.from(JSON.parse(Buffer.concat(chunks).toString()).media[0].wav,'base64');
 expect([0,1,2,3].map(i=>wav.readInt16LE(44+i*4))).toEqual([24576,16384,8192,4096]);expect(bytes.readInt16LE(44)).toBe(4096);
});

test('sample channel operation averages stereo into explicit local mono copy without monitoring',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(48);bytes.write('RIFF');bytes.writeUInt32LE(40,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(4,40);bytes.writeInt16LE(8192,44);bytes.writeInt16LE(-4096,46);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-channels.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await page.getByLabel('Channel processing').selectOption('4');
 await expect(page.locator('#sample-edit-status')).toContainText('peak 0.063');await page.getByRole('button',{name:'Apply sample edit'}).click();await expect(page.locator('#sample-status')).toContainText('Attached Edited sample.wav');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const wav=Buffer.from(JSON.parse(Buffer.concat(chunks).toString()).media[0].wav,'base64');
 expect(wav.readInt16LE(44)).toBe(2048);expect(wav.readInt16LE(46)).toBe(2048);expect(bytes.readInt16LE(44)).toBe(8192);await expect(page.locator('#status')).toHaveText('Silent');
});

test('sample DC correction reports channel offsets and applies only a local copy',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(52);bytes.write('RIFF');bytes.writeUInt32LE(44,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(8,40);[8192,-16384,24576,0].forEach((n,i)=>bytes.writeInt16LE(n,44+2*i));
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-dc.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#sample-edit-status')).toContainText('source DC L 0.500, R -0.250');
 await page.getByLabel('Remove measured DC offset').check();await expect(page.locator('#sample-edit-status')).toContainText('peak 0.250');await page.getByRole('button',{name:'Apply sample edit'}).click();await expect(page.locator('#sample-status')).toContainText('Attached Edited sample.wav');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const wav=Buffer.from(JSON.parse(Buffer.concat(chunks).toString()).media[0].wav,'base64');
 expect([0,1,2,3].map(i=>wav.readInt16LE(44+2*i))).toEqual([-8192,-8192,8192,8192]);expect(bytes.readInt16LE(44)).toBe(8192);await expect(page.locator('#status')).toHaveText('Silent');
});

test('sample seam overlap previews shortened copy before explicit local attachment',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(68);bytes.write('RIFF');bytes.writeUInt32LE(60,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(24,40);[0,8192,16384,24576,16384,8192].forEach((n,i)=>{bytes.writeInt16LE(n,44+4*i);bytes.writeInt16LE(-n,46+4*i);});
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-seam.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();
 await page.getByLabel('Loop seam overlap frames (shortens copy)').fill('2');await expect(page.locator('#sample-edit-status')).toContainText('4 frames at 48000 Hz');await page.getByRole('button',{name:'Apply sample edit'}).click();await expect(page.locator('#sample-edit-status')).toContainText('Edited 4 frames');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const wav=Buffer.from(JSON.parse(Buffer.concat(chunks).toString()).media[0].wav,'base64');expect(wav.length).toBe(60);expect([0,1,2,3].map(i=>wav.readInt16LE(44+4*i))).toEqual([16384,24576,16384,8192]);await expect(page.locator('#status')).toHaveText('Silent');
});

test('sample rate conversion previews new frame count and exports explicit local copy',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(60);bytes.write('RIFF');bytes.writeUInt32LE(52,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(16,40);[0,16384,8192,16384].forEach((n,i)=>{bytes.writeInt16LE(n,44+4*i);bytes.writeInt16LE(-n,46+4*i);});
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-resample.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await page.getByLabel('Output sample rate (Hz)').fill('24000');await expect(page.locator('#sample-edit-status')).toContainText('2 frames at 24000 Hz');await page.getByRole('button',{name:'Apply sample edit'}).click();await expect(page.locator('#sample-edit-status')).toContainText('Edited 2 frames');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const wav=Buffer.from(JSON.parse(Buffer.concat(chunks).toString()).media[0].wav,'base64');expect(wav.readUInt32LE(24)).toBe(24000);expect(wav.readInt16LE(44)).toBe(8192);expect(wav.readInt16LE(48)).toBe(12288);expect(bytes.readUInt32LE(24)).toBe(48000);await expect(page.locator('#status')).toHaveText('Silent');
});

test('both sample modules retain optional cubic mode in silent patch export',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 for(const kind of ['WAV sample player','Polyphonic WAV sampler']){
  await page.getByRole('searchbox',{name:'Search modules'}).fill(kind);
  await page.getByRole('button',{name:'Add '+kind,exact:true}).click();
  await page.getByRole('checkbox',{name:kind+' cubic interpolation'}).check();
 }
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 const nodes=JSON.parse(data).patch.nodes;expect(nodes.some(n=>n.controls?.[580]===1)).toBe(true);expect(nodes.some(n=>n.controls?.[581]===1)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('one-shot WAV sample playback pitch is authored and exported silently',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 const pitch=page.getByRole('slider',{name:'WAV sample player playback pitch'});await pitch.fill('-12.5');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();
 const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[582]===-12.5)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('sample ping-pong loop toggle persists with authored loop mode silently',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.getByRole('checkbox',{name:'WAV sample player loop',exact:true}).check();await page.getByRole('checkbox',{name:'WAV sample player ping-pong loop'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[194]===1&&n.controls?.[583]===1)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('sample falling gate release mode and time roundtrip silently',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
 await page.getByRole('checkbox',{name:'WAV sample player release on falling gate'}).check();await page.getByRole('slider',{name:'WAV sample player gate release'}).fill('250');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[584]===1&&n.controls?.[585]===250)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('voltage-controlled WAV scrub attaches local source and authors position without monitoring',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('Voltage-controlled WAV scrub');await page.getByRole('button',{name:'Add Voltage-controlled WAV scrub',exact:true}).click();await page.getByRole('slider',{name:'Voltage-controlled WAV scrub position (+ input 1 cv)'}).fill('.5');
 await page.locator('#sample-player summary').click();const bytes=Buffer.alloc(48);bytes.write('RIFF');bytes.writeUInt32LE(40,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(4,40);bytes.writeInt16LE(8192,44);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-scrub.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#sample-status')).toContainText('Attached numeric-scrub.wav');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();const bundle=JSON.parse(data);expect(bundle.media).toHaveLength(1);await expect(page.locator('#status')).toHaveText('Silent');
});

test('polyphonic sample voice envelopes author independent attack and end fade',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Polyphonic WAV sampler');await page.getByRole('button',{name:'Add Polyphonic WAV sampler',exact:true}).click();
 await page.getByRole('slider',{name:'Polyphonic WAV sampler voice attack'}).fill('250');await page.getByRole('slider',{name:'Polyphonic WAV sampler voice end fade'}).fill('500');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[592]===250&&n.controls?.[593]===500)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('polyphonic sample fourth velocity port and response curve are editable',async({page})=>{
 await page.goto('./');for(const kind of ['Constant control','Polyphonic WAV sampler']){await page.getByRole('searchbox',{name:'Search modules'}).fill(kind);await page.getByRole('button',{name:'Add '+kind,exact:true}).click();}
 await page.getByRole('button',{name:'Constant control 3 output 1',exact:true}).click();await page.getByRole('button',{name:'Polyphonic WAV sampler 4 input 4',exact:true}).click();
 await page.getByRole('slider',{name:'Polyphonic WAV sampler velocity curve (input 4)'}).fill('2');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();const patch=JSON.parse(data).patch;
 expect(patch.nodes.some(n=>n.controls?.[594]===2)).toBe(true);expect(patch.cables.some(c=>c.from===3&&c.to===4&&c.in===3)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('poly sample center pan and stereo spread are authored independently',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Polyphonic WAV sampler');await page.getByRole('button',{name:'Add Polyphonic WAV sampler',exact:true}).click();
 await page.getByRole('slider',{name:'Polyphonic WAV sampler voice center pan'}).fill('-.25');await page.getByRole('slider',{name:'Polyphonic WAV sampler voice stereo spread'}).fill('.8');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[595]===-.25&&n.controls?.[596]===.8)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('granular WAV cloud attaches a local numeric fixture and authors seed without monitoring',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('Granular WAV cloud');await page.getByRole('button',{name:'Add Granular WAV cloud',exact:true}).click();await page.getByRole('slider',{name:'Granular WAV cloud variation seed'}).fill('42');
 await page.locator('#sample-player summary').click();const bytes=Buffer.alloc(48);bytes.write('RIFF');bytes.writeUInt32LE(40,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(4,40);bytes.writeInt16LE(8192,44);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-grain.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#sample-status')).toContainText('Attached numeric-grain.wav');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).media).toHaveLength(1);await expect(page.locator('#status')).toHaveText('Silent');
});

test('sample PCM24 edited copy preserves original precision through private bundle export',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(50);bytes.write('RIFF');bytes.writeUInt32LE(42,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(288000,28);bytes.writeUInt16LE(6,32);bytes.writeUInt16LE(24,34);bytes.write('data',36);bytes.writeUInt32LE(6,40);bytes.writeIntLE(1,44,3);bytes.writeIntLE(-1,47,3);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-precision.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await page.getByLabel('Edited WAV encoding').selectOption('24');await page.getByRole('button',{name:'Apply sample edit'}).click();await expect(page.locator('#sample-status')).toContainText('Attached Edited sample.wav');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const wav=Buffer.from(JSON.parse(Buffer.concat(chunks).toString()).media[0].wav,'base64');expect(wav).toEqual(bytes);await expect(page.locator('#status')).toHaveText('Silent');
});

test('sample float32 edited copy retains precise values and canonical fact count',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(52);bytes.write('RIFF');bytes.writeUInt32LE(44,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(3,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(384000,28);bytes.writeUInt16LE(8,32);bytes.writeUInt16LE(32,34);bytes.write('data',36);bytes.writeUInt32LE(8,40);bytes.writeFloatLE(1e-8,44);bytes.writeFloatLE(-1e-8,48);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-float-copy.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await page.getByLabel('Edited WAV encoding').selectOption('32');await page.getByRole('button',{name:'Apply sample edit'}).click();await expect(page.locator('#sample-status')).toContainText('Attached Edited sample.wav');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const wav=Buffer.from(JSON.parse(Buffer.concat(chunks).toString()).media[0].wav,'base64');expect(wav.readUInt16LE(20)).toBe(3);expect(wav.readUInt32LE(46)).toBe(1);expect(wav.readFloatLE(58)).toBe(bytes.readFloatLE(44));expect(wav.readFloatLE(62)).toBe(bytes.readFloatLE(48));await expect(page.locator('#status')).toHaveText('Silent');
});

test('edited AIFF download does not replace the attached WAV or start monitoring',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(48);bytes.write('RIFF');bytes.writeUInt32LE(40,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(4,40);bytes.writeInt16LE(8192,44);bytes.writeInt16LE(-8192,46);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-aiff-export.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download edited AIFF'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const aiff=Buffer.concat(chunks);expect(aiff.subarray(0,4).toString()).toBe('FORM');expect(aiff.readInt16BE(54)).toBe(8192);expect(aiff.readInt16BE(56)).toBe(-8192);await expect(page.locator('#sample-status')).toContainText('Attached numeric-aiff-export.wav');await expect(page.locator('#status')).toHaveText('Silent');
});

test('source region markers select exact range and restore from local portable file',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(60);bytes.write('RIFF');bytes.writeUInt32LE(52,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(16,40);bytes.writeInt16LE(8192,44);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-marker.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();
 await page.getByLabel('Trim start frame').fill('1');await page.getByLabel('Trim end frame (exclusive)').fill('3');await page.getByLabel('Region label').fill('Middle');await page.getByRole('button',{name:'Save selected region marker'}).click();
 await expect(page.locator('#sample-marker-status')).toContainText('1 source marker');const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download marker file'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const doc=Buffer.concat(chunks);
 expect(JSON.parse(doc.toString()).markers).toEqual([{label:'Middle',start:1,end:3}]);expect(doc.toString()).not.toContain('numeric-marker.wav');
 await page.getByRole('button',{name:'Clear source markers'}).click();await expect(page.locator('#sample-marker-status')).toContainText('0 source markers');
 await page.getByLabel('Choose marker file').setInputFiles({name:'source-markers.json',mimeType:'application/json',buffer:doc});await page.getByRole('button',{name:'Restore source markers'}).click();await expect(page.locator('#sample-marker-status')).toContainText('1 source marker');
 await page.getByLabel('Trim start frame').fill('0');await page.getByRole('button',{name:'Select marker Middle'}).click();await expect(page.getByLabel('Trim start frame')).toHaveValue('1');await expect(page.getByLabel('Trim end frame (exclusive)')).toHaveValue('3');await expect(page.locator('#status')).toHaveText('Silent');
});

test('transient suggestions select numerical source regions without creating markers',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(44+256*4);bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(256*4,40);
 for(const [start,end,x] of [[40,64,16384],[130,160,24576]])for(let i=start;i<end;i++){bytes.writeInt16LE(x,44+i*4);bytes.writeInt16LE(-x,46+i*4);}
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-onset.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await page.getByLabel('Analysis window (frames)').fill('32');await page.getByLabel('Minimum RMS rise').fill('.2');await page.getByLabel('Minimum onset gap (frames)').fill('1');await page.getByRole('button',{name:'Suggest onsets'}).click();await expect(page.locator('#sample-onset-status')).toContainText('2 suggested onsets');await expect(page.locator('#sample-marker-status')).toContainText('0 source markers');await page.getByRole('button',{name:'Select onset 40'}).click();await expect(page.getByLabel('Trim start frame')).toHaveValue('40');await expect(page.getByLabel('Trim end frame (exclusive)')).toHaveValue('130');await expect(page.locator('#status')).toHaveText('Silent');
});

test('source waveform keyboard zoom and frame cursor select trim boundaries',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(44+256*4);bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(256*4,40);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-navigator.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#source-view-status')).toContainText('0–256');
 const canvas=page.locator('#sample-source-waveform');await canvas.focus();await canvas.press('ArrowRight');await canvas.press('ArrowRight');await page.getByRole('button',{name:'Zoom source in'}).click();await expect(page.locator('#source-view-status')).toContainText('0–128');
 await page.getByRole('button',{name:'Set trim start from cursor'}).click();await expect(page.getByLabel('Trim start frame')).toHaveValue('2');
 await canvas.focus();await canvas.press('ArrowRight');await page.getByRole('button',{name:'Set trim end after cursor'}).click();await expect(page.getByLabel('Trim end frame (exclusive)')).toHaveValue('4');await expect(page.locator('#status')).toHaveText('Silent');
});

test('offline slice audition renders only on request and never starts audio automatically',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(48);bytes.write('RIFF');bytes.writeUInt32LE(40,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(4,40);bytes.writeInt16LE(16384,44);bytes.writeInt16LE(-16384,46);
 await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-audition.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample'}).click();await expect(page.locator('#sample-audition-status')).toHaveText('No audition rendered.');await page.getByLabel('Audition output level (0–0.2)').fill('.2');await page.getByRole('button',{name:'Render slice audition'}).click();await expect(page.locator('#sample-audition-status')).toContainText('Audition rendered');
 expect(await page.locator('#sample-audition-player').evaluate(a=>({paused:a.paused,autoplay:a.autoplay}))).toEqual({paused:true,autoplay:false});
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download audition WAV'}).click();const file=await downloaded,stream=await file.createReadStream(),chunks=[];for await(const c of stream)chunks.push(c);const wav=Buffer.concat(chunks);expect(wav.readInt16LE(44)).toBe(3277);expect(wav.readInt16LE(46)).toBe(-3277);
 await expect(page.locator('#sample-status')).toContainText('Attached numeric-audition.wav');await expect(page.locator('#status')).toHaveText('Silent');await page.getByRole('button',{name:'Clear audition'}).click();await expect(page.locator('#sample-audition-status')).toHaveText('No audition rendered.');
});

test('sample workflow exact edited PCM24 bundle and independent source marker restore',async({page})=>{
 await page.goto('./');await page.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await page.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample player');await page.getByRole('button',{name:'Add WAV sample player',exact:true}).click();await page.locator('#sample-player summary').click();
 const bytes=Buffer.alloc(76);bytes.write('RIFF');bytes.writeUInt32LE(68,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(2,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(192000,28);bytes.writeUInt16LE(4,32);bytes.writeUInt16LE(16,34);bytes.write('data',36);bytes.writeUInt32LE(32,40);
 for(let i=0;i<8;i++)bytes.writeInt16LE(i*4096,44+i*4);
 const attach=async()=>{await page.getByLabel('Choose PCM WAV').setInputFiles({name:'numeric-workflow.wav',mimeType:'audio/wav',buffer:bytes});await page.getByRole('button',{name:'Attach sample',exact:true}).click();await expect(page.locator('#sample-status')).toContainText('Attached numeric-workflow.wav');};
 const download=async(name)=>{const event=page.waitForEvent('download');await page.getByRole('button',{name,exact:true}).click();const file=await event,stream=await file.createReadStream(),parts=[];for await(const p of stream)parts.push(p);return Buffer.concat(parts);};
 await attach();await page.getByLabel('Trim start frame').fill('2');await page.getByLabel('Trim end frame (exclusive)').fill('6');await page.getByLabel('Region label').fill('Middle');await page.getByRole('button',{name:'Save selected region marker'}).click();
 const markers=await download('Download marker file');await page.getByLabel('Reverse selected range').check();await page.getByLabel('Channel processing').selectOption('4');await page.getByLabel('Output sample rate (Hz)').fill('24000');await page.getByLabel('Edited WAV encoding').selectOption('24');await page.getByRole('button',{name:'Apply sample edit'}).click();await expect(page.locator('#sample-status')).toContainText('Attached Edited sample.wav');
 for(const kind of ['Voltage-controlled WAV scrub','Granular WAV cloud']){
  await page.getByRole('searchbox',{name:'Search modules'}).fill(kind);await page.getByRole('button',{name:'Add '+kind,exact:true}).click();
 }
 await page.getByLabel('Sample or impulse module').selectOption({label:'Voltage-controlled WAV scrub 4'});await attach();
 await page.getByLabel('Sample or impulse module').selectOption({label:'Granular WAV cloud 5'});await attach();
 await page.locator('#patch-file summary').click();const bundle=await download('Export patch and attached WAVs');const media=JSON.parse(bundle.toString()).media;
 expect(media).toHaveLength(3);const edited=Buffer.from(media.find(x=>x.id===3).wav,'base64');expect(edited.readUInt16LE(34)).toBe(24);expect(edited.readUInt32LE(24)).toBe(24000);expect(edited.readIntLE(44,3)).toBe(2359296);expect(edited.readIntLE(47,3)).toBe(2359296);expect(edited.readIntLE(50,3)).toBe(1310720);
 for(const id of [4,5])expect(Buffer.from(media.find(x=>x.id===id).wav,'base64')).toEqual(bytes);
 await page.reload();await page.locator('#patch-file summary').click();await page.getByLabel('Choose patch bundle').setInputFiles({name:'workflow-private.json',mimeType:'application/json',buffer:bundle});await page.getByRole('button',{name:'Restore bundle'}).click();await expect(page.locator('#bundle-status')).toContainText('3 verified WAVs');
 await page.locator('#sample-player summary').click();await page.getByLabel('Sample or impulse module').selectOption({label:'WAV sample player 3'});await page.getByLabel('Choose marker file').setInputFiles({name:'workflow-markers.json',mimeType:'application/json',buffer:markers});await page.getByRole('button',{name:'Restore source markers'}).click();await expect(page.locator('#sample-marker-status')).toContainText('mismatch');
 await page.getByLabel('Sample or impulse module').selectOption({label:'Voltage-controlled WAV scrub 4'});await page.getByLabel('Choose marker file').setInputFiles({name:'workflow-markers.json',mimeType:'application/json',buffer:markers});await page.getByRole('button',{name:'Restore source markers'}).click();await expect(page.locator('#sample-marker-status')).toContainText('1 source marker');await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo spectral band range reject mode and wet mix roundtrip silently',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo spectral band');await page.getByRole('button',{name:'Add Stereo spectral band',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo spectral band band low edge'}).fill('500');await page.getByRole('slider',{name:'Stereo spectral band band high edge'}).fill('1100');await page.getByRole('checkbox',{name:'Stereo spectral band reject band'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();
 expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[604]===500&&n.controls?.[605]===1100&&n.controls?.[607]===1)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo spectral gate independent threshold floor and smoothing author silently',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo spectral gate');await page.getByRole('button',{name:'Add Stereo spectral gate',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo spectral gate bin threshold'}).fill('-30');await page.getByRole('slider',{name:'Stereo spectral gate gain floor'}).fill('-40');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[609]===-30&&n.controls?.[610]===-40)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo spectral magnitude morph authors blend and B phase independently without monitoring',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo spectral magnitude morph');await page.getByRole('button',{name:'Add Stereo spectral magnitude morph',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo spectral magnitude morph magnitude morph a to b'}).fill('.75');await page.getByRole('checkbox',{name:'Stereo spectral magnitude morph use b phase reference'}).check();
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[614]===.75&&n.controls?.[615]===1)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo envelope vocoder authors band range and count without monitoring',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo envelope vocoder');await page.getByRole('button',{name:'Add Stereo envelope vocoder',exact:true}).click();await page.getByRole('checkbox',{name:'Stereo envelope vocoder use 16 bands'}).check();await page.getByRole('slider',{name:'Stereo envelope vocoder lowest band'}).fill('500');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[617]===1&&n.controls?.[618]===500)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('selective spectral hold authors range and release without monitoring',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo selective spectral hold');await page.getByRole('button',{name:'Add Stereo selective spectral hold',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo selective spectral hold hold low edge'}).fill('500');await page.getByRole('slider',{name:'Stereo selective spectral hold hold high edge'}).fill('1000');await page.getByRole('slider',{name:'Stereo selective spectral hold hold release'}).fill('150');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[624]===500&&n.controls?.[625]===1000&&n.controls?.[626]===150)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo spectral bin shift authors signed integer displacement silently',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo spectral bin shift');await page.getByRole('button',{name:'Add Stereo spectral bin shift',exact:true}).click();await page.getByRole('slider',{name:'Stereo spectral bin shift shift (fft bins)'}).fill('-5');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[628]===-5)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('spectral delay authors independent band hop counts and feedback silently',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Stereo three-band spectral delay');await page.getByRole('button',{name:'Add Stereo three-band spectral delay',exact:true}).click();
 await page.getByRole('slider',{name:'Stereo three-band spectral delay low delay (hops)'}).fill('2');await page.getByRole('slider',{name:'Stereo three-band spectral delay high delay (hops)'}).fill('8');await page.getByRole('slider',{name:'Stereo three-band spectral delay mid feedback'}).fill('-.25');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[632]===2&&n.controls?.[634]===8&&n.controls?.[636]===-.25)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('spectral flux detector authors threshold holdoff and two control outputs silently',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Spectral flux detector');await page.getByRole('button',{name:'Add Spectral flux detector',exact:true}).click();
 await page.getByRole('slider',{name:'Spectral flux detector rise threshold'}).fill('.15');await page.getByRole('slider',{name:'Spectral flux detector retrigger holdoff'}).fill('100');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[639]===.15&&n.controls?.[640]===100)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('spectral fixed latency is declared and explicit frame alignment is editable silently',async({page})=>{
 await page.goto('./');for(const kind of ['Stereo spectral band','Stereo latency alignment']){await page.getByRole('searchbox',{name:'Search modules'}).fill(kind);await page.getByRole('button',{name:'Add '+kind,exact:true}).click();}
 await expect(page.getByText('Fixed processing latency: 1024 frames',{exact:true})).toBeVisible();await page.getByRole('slider',{name:'Stereo latency alignment alignment delay (frames)'}).fill('1024');
 await page.locator('#patch-file summary').click();const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const file=await downloaded,stream=await file.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[641]===1024)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('stereo phase scope shows bounded current monitor vectors and clears when stopped',async({page})=>{
 await page.goto('./');await page.locator('#measure summary').click();await expect(page.locator('#phase-scope')).toBeHidden();
 await page.getByLabel('Stereo phase correlation',{exact:true}).check();await expect(page.locator('#phase-status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#phase-status')).toHaveText('256 current-window vectors');await expect(page.locator('#correlation-status')).toHaveText('+1.000');
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#phase-status')).toHaveText('Silent');await page.getByLabel('Stereo phase correlation',{exact:true}).uncheck();await expect(page.locator('#phase-scope')).toBeHidden();
});

test('frequency band cursors inspect selected bins and clear without persisting spectra',async({page})=>{
 await page.goto('./');await page.locator('#measure summary').click();await page.getByLabel('FFT spectrum (20 Hz to Nyquist, 0 to −90 dBFS)',{exact:true}).check();
 await expect(page.locator('#band-panel')).toBeHidden();await page.getByLabel('Inspect frequency band',{exact:true}).check();await page.getByLabel('Band lower frequency (Hz)',{exact:true}).fill('100');await page.getByLabel('Band upper frequency (Hz)',{exact:true}).fill('300');
 await page.getByRole('button',{name:'Enable audio'}).click();await expect(page.locator('#band-status')).toContainText(/Bins \d+–\d+.*2\d\d\.\d Hz/);
 await page.getByLabel('Band upper frequency (Hz)',{exact:true}).fill('50');await expect(page.locator('#band-status')).toHaveText('Invalid band or no FFT bins in range');
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(page.locator('#band-status')).toHaveText('Silent');
});

test('explicit spectrum band report download contains aggregate readings only and expires on stop',async({page})=>{
 await page.goto('./');await page.locator('#measure summary').click();await page.getByLabel('FFT spectrum (20 Hz to Nyquist, 0 to −90 dBFS)',{exact:true}).check();await page.getByLabel('Inspect frequency band',{exact:true}).check();
 const button=page.getByRole('button',{name:'Download aggregate band report'});await expect(button).toBeDisabled();await page.getByRole('button',{name:'Enable audio'}).click();await expect(button).toBeEnabled();
 const pending=page.waitForEvent('download');await button.click();const d=await pending,stream=await d.createReadStream();let text='';for await(const chunk of stream)text+=chunk.toString();const r=JSON.parse(text);
 expect(r.schema).toBe('signalweft-spectrum-band-v1');expect(r.channels).toHaveLength(2);expect(Object.keys(r.channels[0])).toEqual(['peakBin','peakHz','peakAmplitude','sumSquaredAmplitude']);expect(Object.keys(r)).toEqual(['schema','window','source','sampleRate','fftSize','lowHz','highHz','binHz','firstBin','lastBin','channels']);expect(r.channels[0].peakAmplitude).toBeGreaterThan(0);
 await page.getByRole('button',{name:'Stop audio'}).click();await expect(button).toBeDisabled();
});

test('spectral processing chain preserves exact offline WAV and receipt after offline re-import',async({page,context})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await expect(page.locator('#offline-status')).toHaveText('Offline ready.');
 const data=await page.evaluate(async()=>{
  const base=document.body.dataset.base,{catalog}=await import(base+'rack-bridge.js'),{encodePatch}=await import(base+'patch-file.js'),dsp=new WebAssembly.Instance(await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'))).exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
  const nodes=[
   {id:1,code:code('Sine oscillator'),x:32,y:64,hz:220},
   {id:2,code:code('Stereo spectral band'),x:280,y:64,controls:{604:100,605:500,606:50,607:0,608:1}},
   {id:3,code:code('Stereo spectral gate'),x:528,y:64,controls:{609:-90,610:-90,611:0,612:0,613:1}},
   {id:4,code:code('Stereo latency alignment'),x:776,y:64,controls:{641:1024}},
   {id:5,code:code('Stereo monitor'),x:1024,y:64}
  ],cables=[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1}];
  for(let i=2;i<5;i++)for(let c=0;c<2;c++)cables.push({from:i,out:c,to:i+1,in:c});
  return encodePatch({next:6,nodes,cables,macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},{name:'Spectral numeric chain',tags:['synthetic','verification']});
 });
 const load=async()=>{
  await page.locator('#patch-file summary').click();
  await page.getByLabel('Choose patch file').setInputFiles({name:'chain.signalweft.json',mimeType:'application/json',buffer:Buffer.from(data)});
  await page.getByRole('button',{name:'Import patch',exact:true}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');await expect(page.locator('#summary')).toHaveText('5 modules · 8 cables');await expect(page.locator('#status')).toHaveText('Silent');
 };
 const download=async(name)=>{const pending=page.waitForEvent('download');await page.getByRole('button',{name,exact:true}).click();const d=await pending,stream=await d.createReadStream(),parts=[];for await(const c of stream)parts.push(c);return Buffer.concat(parts);};
 const render=async()=>{
  await page.locator('#bounce summary').click();await page.getByLabel('Duration (seconds)',{exact:true}).fill('.25');await page.getByLabel('Prepare reproducibility receipt',{exact:true}).check();
  const wav=await download('Render WAV');await expect(page.locator('#bounce-status')).toContainText('Reproducibility receipt is ready');const receipt=JSON.parse((await download('Download render receipt')).toString());return {wav,receipt};
 };
 await load();const first=await render(),{createHash}=await import('node:crypto');
 expect(first.receipt.wavSha256).toBe(createHash('sha256').update(first.wav).digest('hex'));expect(first.receipt.settings.frames).toBe(12000);expect(first.receipt.media).toEqual([]);
 expect(first.wav.subarray(44,44+1024*4).every(v=>v===0)).toBe(true);
 let nonzero=0,peak=0,stereoEqual=true;for(let i=44;i+3<first.wav.length;i+=4){const l=first.wav.readInt16LE(i),r=first.wav.readInt16LE(i+2);stereoEqual&&=l===r;peak=Math.max(peak,Math.abs(l));if(l!==0)nonzero++;}expect(stereoEqual).toBe(true);expect(peak).toBeLessThanOrEqual(6554);expect(nonzero).toBeGreaterThan(3000);
 await context.setOffline(true);await page.reload();await expect(page.locator('#status')).toHaveText('Silent');await load();const second=await render();
 expect(second.wav).toEqual(first.wav);expect(second.receipt).toEqual(first.receipt);await expect(page.locator('#status')).toHaveText('Silent');await context.setOffline(false);
});

test('plucked string differential pickup settings roundtrip without enabling monitoring',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Plucked string resonator');await page.getByRole('button',{name:'Add Plucked string resonator',exact:true}).click();
 await page.getByRole('slider',{name:'Plucked string resonator pickup position'}).fill('.3');await page.getByRole('slider',{name:'Plucked string resonator differential pickup amount'}).fill('.75');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const f=await pending,stream=await f.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[642]===.3&&n.controls?.[643]===.75)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('plucked string excitation smoothing is a bounded restart-only authoring control',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Plucked string resonator');await page.getByRole('button',{name:'Add Plucked string resonator',exact:true}).click();await page.getByRole('slider',{name:'Plucked string resonator excitation smoothing'}).fill('.75');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const d=await pending,stream=await d.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[644]===.75)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('modal percussion velocity is an optional fourth authorable input',async({page})=>{
 await page.goto('./');for(const kind of ['Constant control','Inharmonic modal percussion']){await page.getByRole('searchbox',{name:'Search modules'}).fill(kind);await page.getByRole('button',{name:'Add '+kind,exact:true}).click();}
 await page.getByRole('button',{name:'Constant control 3 output 1',exact:true}).click();await page.getByRole('button',{name:'Inharmonic modal percussion 4 input 4',exact:true}).click();await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const d=await pending,stream=await d.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.cables.some(c=>c.from===3&&c.to===4&&c.in===3)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('driven waveguide pressure smoothing authors a bounded independent time constant',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Driven waveguide resonator');await page.getByRole('button',{name:'Add Driven waveguide resonator',exact:true}).click();await page.getByRole('slider',{name:'Driven waveguide resonator pressure smoothing'}).fill('25');await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const d=await pending,stream=await d.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[645]===25)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('coupled string resonators expose independent tuning and bounded coupling',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Coupled string resonators');await page.getByRole('button',{name:'Add Coupled string resonators',exact:true}).click();await page.getByRole('slider',{name:'Coupled string resonators right resonance'}).fill('440');await page.getByRole('slider',{name:'Coupled string resonators sympathetic coupling'}).fill('.4');await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const d=await pending,stream=await d.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[647]===440&&n.controls?.[649]===.4)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('coupled string cross coupling inversion roundtrips as an explicit binary flag',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Coupled string resonators');await page.getByRole('button',{name:'Add Coupled string resonators',exact:true}).click();await page.getByRole('checkbox',{name:'Coupled string resonators invert cross coupling'}).check();await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const d=await pending,stream=await d.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[651]===1)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('coupled strings right decay ratio and damping bias are separate controls',async({page})=>{
 await page.goto('./');await page.getByRole('searchbox',{name:'Search modules'}).fill('Coupled string resonators');await page.getByRole('button',{name:'Add Coupled string resonators',exact:true}).click();await page.getByRole('slider',{name:'Coupled string resonators right decay ratio'}).fill('2');await page.getByRole('slider',{name:'Coupled string resonators right damping bias'}).fill('-.25');await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch'}).click();const d=await pending,stream=await d.createReadStream();let data='';for await(const c of stream)data+=c.toString();expect(JSON.parse(data).patch.nodes.some(n=>n.controls?.[652]===2&&n.controls?.[653]===-.25)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('lookahead processors show their declared rate-specific buffering',async({page})=>{
 await page.goto('./');for(const kind of ['Lookahead limiter','Multiband lookahead limiter']){await page.getByRole('searchbox',{name:'Search modules'}).fill(kind);await page.getByRole('button',{name:'Add '+kind,exact:true}).click();}
 await expect(page.getByText('Declared lookahead: 240 frames at 48 kHz',{exact:true})).toBeVisible();await expect(page.getByText('Declared lookahead: 480 frames at 48 kHz',{exact:true})).toBeVisible();await expect(page.locator('#status')).toHaveText('Silent');
});

test('declared buffering inspector reports mixed known paths at the chosen reference rate',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();
 const data=await page.evaluate(async()=>{const base=document.body.dataset.base,{catalog}=await import(base+'rack-bridge.js'),{encodePatch}=await import(base+'patch-file.js'),dsp=new WebAssembly.Instance(await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'))).exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 return encodePatch({next:4,nodes:[{id:1,code:code('Sine oscillator'),x:32,y:64,hz:220},{id:2,code:code('Stereo spectral band'),x:280,y:64},{id:3,code:code('Stereo monitor'),x:528,y:64}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:1,out:0,to:3,in:1}],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},{name:'Numeric latency graph',tags:[]});});
 await page.getByLabel('Choose patch file').setInputFiles({name:'latency.json',mimeType:'application/json',buffer:Buffer.from(data)});await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 await page.locator('#measure summary').click();await page.getByLabel('Buffering reference rate').selectOption('96000');await page.getByRole('button',{name:'Inspect declared buffering'}).click();await expect(page.locator('#latency-status')).toContainText('0–1024 frames (spread 1024 frames)');await expect(page.locator('#latency-status')).toContainText('96000 Hz');await expect(page.locator('#status')).toHaveText('Silent');
});

test('manual latency alignment suggestions name the earlier cable without modifying it',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();
 const data=await page.evaluate(async()=>{const base=document.body.dataset.base,{catalog}=await import(base+'rack-bridge.js'),{encodePatch}=await import(base+'patch-file.js'),dsp=new WebAssembly.Instance(await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'))).exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 return encodePatch({next:4,nodes:[{id:1,code:code('Sine oscillator'),x:32,y:64,hz:220},{id:2,code:code('Stereo spectral band'),x:280,y:64},{id:3,code:code('Stereo monitor'),x:528,y:64}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:1,out:0,to:3,in:1}],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},{name:'Numeric routing graph',tags:[]});});
 await page.getByLabel('Choose patch file').setInputFiles({name:'routing.json',mimeType:'application/json',buffer:Buffer.from(data)});await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toHaveText('Patch imported. Audio remains silent.');await page.locator('#measure summary').click();await page.getByRole('button',{name:'Inspect declared buffering'}).click();
 await expect(page.getByRole('list',{name:'Manual alignment suggestions'})).toContainText('Sine oscillator 1 output 1 → Stereo monitor 3 input 2: add 1024 declared frames');await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');await expect(page.locator('#status')).toHaveText('Silent');
});

test('an explicit manual alignment insertion is undoable and produces the inspected equal buffering',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();
 const data=await page.evaluate(async()=>{const base=document.body.dataset.base,{catalog}=await import(base+'rack-bridge.js'),{encodePatch}=await import(base+'patch-file.js'),dsp=new WebAssembly.Instance(await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'))).exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 return encodePatch({next:4,nodes:[{id:1,code:code('Sine oscillator'),x:32,y:64,hz:220},{id:2,code:code('Stereo spectral band'),x:280,y:64},{id:3,code:code('Stereo monitor'),x:528,y:64}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:1,out:0,to:3,in:1,label:'dry',gain:-.5,color:'rose'}],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},{name:'Numeric alignment graph',tags:[]});});
 await page.getByLabel('Choose patch file').setInputFiles({name:'manual-alignment.json',mimeType:'application/json',buffer:Buffer.from(data)});await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toHaveText('Patch imported. Audio remains silent.');await page.locator('#measure summary').click();await page.getByRole('button',{name:'Inspect declared buffering'}).click();
 const insert=page.getByRole('button',{name:'Insert 1024-frame alignment for Sine oscillator 1 output 1 → Stereo monitor 3 input 2',exact:true});await expect(insert).toBeVisible();await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');await insert.click();await expect(page.locator('#summary')).toHaveText('4 modules · 4 cables');
 await page.getByRole('button',{name:'Inspect declared buffering'}).click();await expect(page.locator('#latency-status')).toContainText('1024–1024 frames (spread 0 frames)');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#summary')).toHaveText('3 modules · 3 cables');await page.getByRole('button',{name:'Inspect declared buffering'}).click();await expect(page.locator('#latency-status')).toContainText('0–1024 frames (spread 1024 frames)');
});

test('one explicit stereo alignment action preserves both routes and can be undone together',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();
 const data=await page.evaluate(async()=>{const base=document.body.dataset.base,{catalog}=await import(base+'rack-bridge.js'),{encodePatch}=await import(base+'patch-file.js'),dsp=new WebAssembly.Instance(await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'))).exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const cables=[];for(let c=0;c<2;c++)cables.push({from:1,out:c,to:2,in:c},{from:2,out:c,to:3,in:c},{from:1,out:c,to:3,in:c});
 return encodePatch({next:4,nodes:[{id:1,code:code('Stereo audio input'),x:32,y:64},{id:2,code:code('Stereo spectral band'),x:280,y:64},{id:3,code:code('Stereo monitor'),x:528,y:64}],cables,macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},{name:'Numeric stereo alignment graph',tags:[]});});
 await page.getByLabel('Choose patch file').setInputFiles({name:'stereo-alignment.json',mimeType:'application/json',buffer:Buffer.from(data)});await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toHaveText('Patch imported. Audio remains silent.');await page.locator('#measure summary').click();await page.getByRole('button',{name:'Inspect declared buffering'}).click();
 const apply=page.getByRole('button',{name:'Insert stereo 1024-frame alignment for Stereo audio input 1 → Stereo monitor 3',exact:true});await expect(apply).toBeVisible();await apply.click();await expect(page.locator('#summary')).toHaveText('4 modules · 8 cables');
 await page.getByRole('button',{name:'Inspect declared buffering'}).click();await expect(page.locator('#latency-status')).toContainText('1024–1024 frames (spread 0 frames)');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#summary')).toHaveText('3 modules · 6 cables');await expect(page.locator('#status')).toHaveText('Silent');
});

test('compare reference rates identifies mismatched fixed-frame alignment without changing the patch',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();
 const data=await page.evaluate(async()=>{const base=document.body.dataset.base,{catalog}=await import(base+'rack-bridge.js'),{encodePatch}=await import(base+'patch-file.js'),dsp=new WebAssembly.Instance(await WebAssembly.compileStreaming(fetch(base+'generated/dsp.wasm'))).exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 return encodePatch({next:5,nodes:[{id:1,code:code('Sine oscillator'),x:32,y:64,hz:220},{id:2,code:code('Lookahead limiter'),x:280,y:64},{id:3,code:code('Stereo latency alignment'),x:280,y:384,controls:{641:240}},{id:4,code:code('Stereo monitor'),x:528,y:64}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:3,in:0},{from:2,out:0,to:4,in:0},{from:3,out:0,to:4,in:1}],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},{name:'Rate-specific numeric alignment',tags:[]});});
 await page.getByLabel('Choose patch file').setInputFiles({name:'rate-alignment.json',mimeType:'application/json',buffer:Buffer.from(data)});await page.getByRole('button',{name:'Import patch'}).click();await expect(page.locator('#file-status')).toHaveText('Patch imported. Audio remains silent.');await page.locator('#measure summary').click();await page.getByRole('button',{name:'Compare declared rates'}).click();
 const list=page.getByRole('list',{name:'Declared buffering by reference rate'});await expect(list).toContainText('44100 Hz · Monitor 4: 221–240 frames (spread 19 frames)');await expect(list).toContainText('48000 Hz · Monitor 4: 240–240 frames (spread 0 frames)');await expect(list).toContainText('96000 Hz · Monitor 4: 240–480 frames (spread 240 frames)');await expect(page.locator('#summary')).toHaveText('4 modules · 4 cables');await expect(page.locator('#status')).toHaveText('Silent');
});

test('explicit buffering comparison export contains only reference-rate integer ranges and expires after edit',async({page})=>{
 await page.goto('./');await page.locator('#measure summary').click();const download=page.getByRole('button',{name:'Download buffering comparison'});await expect(download).toBeDisabled();await page.getByRole('button',{name:'Compare declared rates'}).click();await expect(download).toBeEnabled();
 const pending=page.waitForEvent('download');await download.click();const f=await pending,stream=await f.createReadStream();let text='';for await(const c of stream)text+=c.toString();const report=JSON.parse(text);
 expect(report.schema).toBe('signalweft.declared-buffering-v1');expect(report.reports.map(x=>x.rate)).toEqual([44100,48000,96000]);expect(report.reports[0].monitors).toEqual([{id:2,state:'known',earliest:0,latest:0,spread:0}]);
 await page.locator('#pitch').fill('440');await expect(download).toBeDisabled();await expect(page.locator('#status')).toHaveText('Silent');
});

test('named directed selection commands preserve routing and keyboard focus',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#group summary').click();
 const list=page.getByLabel('Modules to duplicate'),up=page.getByRole('button',{name:'Select upstream',exact:true}),down=page.getByRole('button',{name:'Select downstream',exact:true});
 await expect(up).toBeDisabled();await list.selectOption(['1']);
 await up.focus();await page.keyboard.press('Enter');await expect(up).toBeFocused();await expect(page.locator('#group-selection-count')).toHaveText('1 selected');
 await down.focus();await page.keyboard.press('Enter');await expect(down).toBeFocused();await expect(page.locator('#group-selection-count')).toHaveText('2 selected');
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');await expect(page.getByRole('button',{name:'Undo',exact:true})).toBeDisabled();
 await page.getByRole('button',{name:'Clear selection',exact:true}).click();await expect(down).toBeDisabled();await expect(page.locator('#status')).toHaveText('Silent');
});

test('module type selection explicitly replaces or extends authored identities',async({page})=>{
 await page.goto('./');const search=page.getByRole('searchbox',{name:'Search modules'});
 await search.fill('Gain / mute');for(let i=0;i<2;i++)await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.locator('#group summary').click();const list=page.getByLabel('Modules to duplicate');
 await list.selectOption(['1']);await page.getByLabel('Module type to select').selectOption({label:'Gain / mute'});
 await page.getByRole('button',{name:'Select matching type'}).click();await expect(page.locator('#group-selection-count')).toHaveText('2 selected');
 await expect(list).toHaveValues(['3','4']);await page.getByLabel('Add to selection',{exact:true}).check();
 await page.getByLabel('Module type to select').selectOption({label:'Sine oscillator'});await page.getByRole('button',{name:'Select matching type'}).click();
 await expect(list).toHaveValues(['1','3','4']);await expect(page.locator('#summary')).toHaveText('4 modules · 2 cables');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('group anchor alignment is one layout undo without changing signal routing',async({page})=>{
 await page.goto('./');await page.locator('#group summary').click();
 const list=page.getByLabel('Modules to duplicate');await list.selectOption(['1','2']);
 const positions=()=>page.locator('.module-card[data-id]').evaluateAll(cards=>cards.map(c=>[c.style.left,c.style.top]));
 const before=await positions();await page.getByLabel('Align selected module anchors').selectOption('x:low');
 await page.getByRole('button',{name:'Align selection'}).click();expect((await positions()).map(p=>p[0])).toEqual([before[0][0],before[0][0]]);
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await page.getByRole('button',{name:'Undo',exact:true}).click();expect(await positions()).toEqual(before);await expect(page.locator('#status')).toHaveText('Silent');
});

test('group anchor distribution preserves endpoints and undoes in one action',async({page})=>{
 await page.goto('./');const search=page.getByRole('searchbox',{name:'Search modules'});await search.fill('Gain / mute');await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 const third=page.getByRole('button',{name:'Select Gain / mute 3',exact:true});await third.focus();await page.keyboard.press('ArrowRight');
 await page.locator('#group summary').click();await page.getByLabel('Modules to duplicate').selectOption(['1','2','3']);
 const positions=()=>page.locator('.module-card[data-id]').evaluateAll(cards=>cards.map(c=>[parseInt(c.style.left),parseInt(c.style.top)]));const before=await positions();
 await page.getByRole('button',{name:'Distribute selection'}).click();const after=await positions(),lo=Math.min(...before.map(p=>p[0])),hi=Math.max(...before.map(p=>p[0]));
 expect(after.map(p=>p[0])).toEqual([lo,Math.round((lo+hi)/2),hi]);expect(after.map(p=>p[1])).toEqual(before.map(p=>p[1]));await expect(page.locator('#summary')).toHaveText('3 modules · 2 cables');
 await page.getByRole('button',{name:'Undo',exact:true}).click();expect(await positions()).toEqual(before);await expect(page.locator('#status')).toHaveText('Silent');
});

test('optional snap movement affects keyboard group translation with fine override',async({page})=>{
 await page.goto('./');await page.locator('#group summary').click();await page.getByLabel('Modules to duplicate').selectOption(['1','2']);
 const positions=()=>page.locator('.module-card[data-id]').evaluateAll(cards=>cards.map(c=>parseInt(c.style.left)));
 const before=await positions(),handle=page.getByRole('button',{name:'Select Sine oscillator 1',exact:true});
 const toggle=page.getByLabel('Snap movement (20 px)',{exact:true});await expect(toggle).not.toBeChecked();await toggle.check();
 await handle.focus();await page.keyboard.press('ArrowRight');expect(await positions()).toEqual(before.map(x=>x+20));
 await page.keyboard.press('Shift+ArrowRight');expect(await positions()).toEqual(before.map(x=>x+21));
 await page.getByRole('button',{name:'Undo',exact:true}).click();expect(await positions()).toEqual(before.map(x=>x+20));
 await page.getByRole('button',{name:'Undo',exact:true}).click();expect(await positions()).toEqual(before);
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('signal flow layout preview is explicit and refuses stale selection before applying',async({page})=>{
 await page.goto('./');await page.locator('#group summary').click();
 const list=page.getByLabel('Modules to duplicate');await list.selectOption(['1','2']);
 const positions=()=>page.locator('.module-card[data-id]').evaluateAll(cards=>cards.map(c=>[c.style.left,c.style.top]));
 const before=await positions(),preview=page.getByRole('button',{name:'Preview signal-flow layout',exact:true});
 const apply=page.getByRole('button',{name:'Apply layout',exact:true}),cancel=page.getByRole('button',{name:'Cancel layout',exact:true});
 await preview.click();await expect(page.getByRole('region',{name:'Signal-flow layout preview'})).toBeVisible();expect(await positions()).toEqual(before);
 await cancel.click();await expect(apply).not.toBeVisible();expect(await positions()).toEqual(before);
 await preview.click();await list.selectOption(['1']);await apply.click();await expect(page.locator('#group-status')).toContainText('Preview again');expect(await positions()).toEqual(before);
 await list.selectOption(['1','2']);await preview.click();await apply.click();await expect(page.locator('#group-status')).toContainText('Applied 2');await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await page.getByRole('button',{name:'Undo',exact:true}).click();expect(await positions()).toEqual(before);await expect(page.locator('#status')).toHaveText('Silent');
});

test('focus selected card at zoom and reveal collapsed subrack only on explicit request',async({page})=>{
 await page.goto('./');await page.locator('#group summary').click();
 const list=page.getByLabel('Modules to duplicate');await list.selectOption(['1','2']);
 await page.getByLabel('Subrack name',{exact:true}).fill('Focused chain');await page.getByRole('button',{name:'Create collapsed subrack'}).click();
 await page.getByRole('button',{name:'Zoom in',exact:true}).click();
 await list.selectOption(['1']);await page.getByRole('button',{name:'Focus selected module',exact:true}).click();
 await expect(page.locator('#canvas').getByRole('button',{name:'Select subrack Focused chain',exact:true})).toBeFocused();
 await expect(page.locator('.module-card[data-id="1"]')).toHaveCount(0);
 await page.getByRole('button',{name:'Expand selected subrack and focus module',exact:true}).click();
 await expect(page.getByRole('button',{name:'Select Sine oscillator 1',exact:true})).toBeFocused();
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('rack overview pans viewport by named buttons and pointer without editing graph',async({page})=>{
 await page.setViewportSize({width:1000,height:800});await page.goto('./');
 await page.locator('#rack-minimap-panel summary').click();
 await page.getByRole('button',{name:'Zoom in',exact:true}).click();await page.getByRole('button',{name:'Zoom in',exact:true}).click();
 const viewport=page.locator('#viewport'),pan=page.getByRole('group',{name:'Pan rack viewport'});await viewport.evaluate(v=>v.scrollLeft=0);
 await pan.getByRole('button',{name:'Right',exact:true}).click();await expect.poll(()=>viewport.evaluate(v=>v.scrollLeft)).toBeGreaterThan(0);
 await page.locator('#rack-minimap').click({position:{x:5,y:60}});await expect.poll(()=>viewport.evaluate(v=>v.scrollLeft)).toBe(0);
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');await expect(page.locator('#status')).toHaveText('Silent');await expect(page.getByRole('button',{name:'Undo',exact:true})).toBeDisabled();
});

test('cable search keeps exact endpoint identity when disconnecting a filtered row',async({page})=>{
 await page.goto('./');await page.locator('.wire-list summary').click();
 const search=page.getByRole('searchbox',{name:'Search patch cables'}),left='Sine oscillator 1 output 1 → Stereo monitor 2 input 1',right='Sine oscillator 1 output 1 → Stereo monitor 2 input 2';
 await page.getByRole('textbox',{name:'Signal label '+right,exact:true}).fill('Blue pulse');await page.getByRole('textbox',{name:'Signal label '+right,exact:true}).press('Enter');
 await search.fill('blue pulse');await expect(page.locator('#cables li')).toHaveCount(1);await expect(page.locator('#cables li')).toHaveAttribute('data-cable-key','1:0:2:1');
 await page.getByRole('button',{name:'Disconnect '+right,exact:true}).click();await expect(page.locator('#cables li')).toHaveCount(0);
 await search.fill('');await expect(page.getByRole('slider',{name:'Cable gain '+left,exact:true})).toBeVisible();await expect(page.locator('#summary')).toHaveText('2 modules · 1 cables');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#cables li')).toHaveCount(2);await expect(page.locator('#status')).toHaveText('Silent');
});

test('cable selection survives search and named endpoint focus is nonmutating',async({page})=>{
 await page.goto('./');await page.locator('.wire-list summary').click();
 const left='Sine oscillator 1 output 1 → Stereo monitor 2 input 1',right='Sine oscillator 1 output 1 → Stereo monitor 2 input 2';
 const pick=page.getByRole('checkbox',{name:'Select cable '+right,exact:true}),search=page.getByRole('searchbox',{name:'Search patch cables'});
 await pick.check();await expect(page.locator('#cable-selected-count')).toHaveText('1 selected');
 await search.fill('no matching cable');await expect(pick).toHaveCount(0);await expect(page.locator('#cable-selected-count')).toHaveText('1 selected');
 await search.fill('');await expect(pick).toBeChecked();
 await page.getByRole('button',{name:'Focus source of '+left,exact:true}).click();await expect(page.getByRole('button',{name:'Select Sine oscillator 1',exact:true})).toBeFocused();
 await search.fill('');await expect(pick).toBeChecked();await page.getByRole('button',{name:'Focus destination of '+right,exact:true}).click();
 await expect(page.getByRole('button',{name:'Select Stereo monitor 2',exact:true})).toBeFocused();
 await page.getByRole('button',{name:'Clear cable selection',exact:true}).click();await expect(pick).not.toBeChecked();
 await expect(page.getByRole('button',{name:'Undo',exact:true})).toBeDisabled();await expect(page.locator('#status')).toHaveText('Silent');
});

test('bulk cable appearance changes selected identities only and undoes atomically',async({page})=>{
 await page.goto('./');await page.locator('.wire-list summary').click();
 const left='Sine oscillator 1 output 1 → Stereo monitor 2 input 1',right='Sine oscillator 1 output 1 → Stereo monitor 2 input 2';
 await page.getByRole('checkbox',{name:'Select cable '+right,exact:true}).check();await page.getByLabel('Set label',{exact:true}).check();await page.getByLabel('Selected cable label').fill('Right only');
 await page.getByLabel('Set color',{exact:true}).check();await page.getByLabel('Selected cable color').selectOption('mint');await page.getByRole('button',{name:'Apply selected appearance'}).click();
 await expect(page.getByRole('textbox',{name:'Signal label '+right,exact:true})).toHaveValue('Right only');await expect(page.getByRole('textbox',{name:'Signal label '+left,exact:true})).toHaveValue('');
 await expect(page.getByRole('combobox',{name:'Cable color '+right,exact:true})).toHaveValue('mint');await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.getByRole('textbox',{name:'Signal label '+right,exact:true})).toHaveValue('');await expect(page.getByRole('combobox',{name:'Cable color '+right,exact:true})).toHaveValue('auto');await expect(page.locator('#status')).toHaveText('Silent');
});

test('bulk signed cable gain rejects out of range without partial edits and supports undo',async({page})=>{
 await page.goto('./');await page.locator('.wire-list summary').click();const left='Sine oscillator 1 output 1 → Stereo monitor 2 input 1',right='Sine oscillator 1 output 1 → Stereo monitor 2 input 2';
 const gainL=page.getByRole('spinbutton',{name:'Exact cable gain '+left,exact:true}),gainR=page.getByRole('spinbutton',{name:'Exact cable gain '+right,exact:true});
 await gainR.fill('1.5');await gainR.press('Enter');await page.getByRole('checkbox',{name:'Select cable '+right,exact:true}).check();await page.getByRole('checkbox',{name:'Select cable '+left,exact:true}).check();
 await page.getByLabel('Signed gain multiplier').fill('2');await page.getByRole('button',{name:'Scale selected gains'}).click();await expect(page.locator('#bulk-gain-status')).toContainText('rejected');await expect(gainL).toHaveValue('1');await expect(gainR).toHaveValue('1.5');
 await page.getByRole('button',{name:'Invert selected polarity'}).click();await expect(gainL).toHaveValue('-1');await expect(gainR).toHaveValue('-1.5');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(gainL).toHaveValue('1');await expect(gainR).toHaveValue('1.5');await expect(page.locator('#status')).toHaveText('Silent');
});

test('bulk cable disconnection requires explicit review and rejects a stale selection',async({page})=>{
 await page.goto('./');await page.locator('.wire-list summary').click();const left='Sine oscillator 1 output 1 → Stereo monitor 2 input 1',right='Sine oscillator 1 output 1 → Stereo monitor 2 input 2';
 const a=page.getByRole('checkbox',{name:'Select cable '+left,exact:true}),b=page.getByRole('checkbox',{name:'Select cable '+right,exact:true}),preview=page.getByRole('button',{name:'Preview selected disconnections'}),apply=page.getByRole('button',{name:'Disconnect reviewed cables'});
 await a.check();await preview.click();await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await b.check();await apply.click();await expect(page.locator('#bulk-cable-status')).toContainText('Review again');await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await preview.click();await page.getByRole('button',{name:'Cancel disconnections'}).click();await expect(apply).not.toBeVisible();
 await preview.click();await apply.click();await expect(page.locator('#summary')).toHaveText('2 modules · 0 cables');await expect(page.locator('#cable-selected-count')).toHaveText('0 selected');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');await expect(page.locator('#status')).toHaveText('Silent');
});

test('preset rename changes only local entry and retains favorite',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();await page.getByLabel('Patch name',{exact:true}).fill('Alpha');await page.getByRole('button',{name:'Save current as preset',exact:true}).click();
 await page.getByRole('button',{name:'Favorite preset Alpha',exact:true}).click();await page.getByLabel('New name for Alpha',{exact:true}).fill('Renamed');
 await page.getByRole('button',{name:'Rename preset Alpha',exact:true}).click();await expect(page.getByRole('button',{name:'Favorite preset Renamed',exact:true})).toHaveAttribute('aria-pressed','true');await expect(page.getByLabel('Patch name',{exact:true})).toHaveValue('Alpha');
 await expect(page.getByRole('button',{name:'Load preset Renamed',exact:true})).toBeVisible();await expect(page.locator('#status')).toHaveText('Silent');
});

test('preset replacement reviews changes and does not overwrite from a stale tab',async({page,context})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();await page.getByLabel('Patch name',{exact:true}).fill('Alpha');await page.getByRole('button',{name:'Save current as preset'}).click();
 const second=await context.newPage();await second.goto(page.url());await second.locator('#presets summary').click();
 await page.getByLabel('Search modules').fill('Gain / mute');await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.getByRole('button',{name:'Preview replacement of Alpha',exact:true}).click();await expect(page.locator('#preset-replace-message')).toContainText('2 → 3 modules');
 await second.getByRole('button',{name:'Favorite preset Alpha',exact:true}).click();
 await page.getByRole('button',{name:'Replace reviewed preset',exact:true}).click();await expect(page.locator('#preset-status')).toContainText('another tab');
 await page.reload();await page.locator('#presets summary').click();await expect(page.getByRole('button',{name:'Favorite preset Alpha',exact:true})).toHaveAttribute('aria-pressed','true');await page.getByRole('button',{name:'Load preset Alpha',exact:true}).click();
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');await expect(page.locator('#status')).toHaveText('Silent');await second.close();
});

test('preset tag edits immediately update local tag filters',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 await page.getByLabel('Patch name',{exact:true}).fill('Alpha');await page.getByLabel('Tags (comma-separated)',{exact:true}).fill('old');await page.getByRole('button',{name:'Save current as preset'}).click();
 await page.getByLabel('Tags for Alpha',{exact:true}).fill('CV, modulation, cv');await page.getByRole('button',{name:'Update tags for Alpha',exact:true}).click();
 await page.getByLabel('Filter by tag',{exact:true}).selectOption('cv');await expect(page.locator('#preset-list li')).toHaveCount(1);
 await expect(page.getByLabel('Tags for Alpha',{exact:true})).toHaveValue('cv, modulation');
 await expect(page.getByLabel('Tags (comma-separated)',{exact:true})).toHaveValue('old');await expect(page.locator('#status')).toHaveText('Silent');
});

test('preset duplication creates a separate unfavorited local entry',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 await page.getByLabel('Patch name',{exact:true}).fill('Original');await page.getByRole('button',{name:'Save current as preset'}).click();await page.getByRole('button',{name:'Favorite preset Original',exact:true}).click();
 await page.getByLabel('Duplicate name for Original',{exact:true}).fill('Copy');await page.getByRole('button',{name:'Duplicate preset Original',exact:true}).click();
 await expect(page.locator('#preset-list li')).toHaveCount(2);await expect(page.getByRole('button',{name:'Favorite preset Copy',exact:true})).toHaveAttribute('aria-pressed','false');await expect(page.getByRole('button',{name:'Favorite preset Original',exact:true})).toHaveAttribute('aria-pressed','true');
 await expect(page.getByLabel('Patch name',{exact:true})).toHaveValue('Original');await expect(page.locator('#status')).toHaveText('Silent');
});

test('preset comparison describes authored differences without loading or playing either',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 await page.getByLabel('Patch name',{exact:true}).fill('Base');await page.getByRole('button',{name:'Save current as preset'}).click();
 await page.getByLabel('Search modules').fill('Gain / mute');await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.getByLabel('Patch name',{exact:true}).fill('Expanded');await page.getByRole('button',{name:'Save current as preset'}).click();
 await page.getByLabel('First preset',{exact:true}).selectOption('Base');await page.getByLabel('Second preset',{exact:true}).selectOption('Expanded');await page.getByRole('button',{name:'Compare presets',exact:true}).click();
 await expect(page.locator('#preset-compare-rows')).toContainText('nodes added: 1 (3)');await expect(page.locator('#preset-compare-status')).toContainText('Authored ID comparison only');
 await expect(page.locator('#summary')).toHaveText('3 modules · 2 cables');await expect(page.getByLabel('Patch name',{exact:true})).toHaveValue('Expanded');await expect(page.locator('#status')).toHaveText('Silent');
});

test('selected preset export retains chosen entries across search and excludes unrelated entries',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 for(const name of ['Alpha','Beta']){await page.getByLabel('Patch name',{exact:true}).fill(name);await page.getByRole('button',{name:'Save current as preset'}).click();}
 await page.getByRole('checkbox',{name:'Select preset for export Alpha',exact:true}).check();await page.getByLabel('Search presets').fill('Beta');await expect(page.locator('#preset-selected-count')).toHaveText('1 selected');
 const downloaded=page.waitForEvent('download');await page.getByRole('button',{name:'Export selected presets',exact:true}).click();
 const file=await downloaded,stream=await file.createReadStream();let raw='';for await(const chunk of stream)raw+=chunk.toString();const doc=JSON.parse(raw);
 expect(doc.entries.map(e=>JSON.parse(e.file).metadata.name)).toEqual(['Alpha']);await expect(page.locator('#status')).toHaveText('Silent');
});

test('preset import preview can cancel safely before the reviewed write',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();await page.getByLabel('Patch name',{exact:true}).fill('Alpha');await page.getByRole('button',{name:'Save current as preset'}).click();
 const download=page.waitForEvent('download');await page.getByRole('button',{name:'Export preset library',exact:true}).click();const file=await download,stream=await file.createReadStream();let raw='';for await(const c of stream)raw+=c.toString();
 await page.getByRole('button',{name:'Delete preset Alpha',exact:true}).click();await expect(page.locator('#preset-list li')).toHaveCount(0);
 await page.getByLabel('Choose preset library file').setInputFiles({name:'library.json',mimeType:'application/json',buffer:Buffer.from(raw)});
 await page.getByRole('button',{name:'Review preset library import',exact:true}).click();await expect(page.locator('#preset-import-rows')).toContainText('Alpha — new');await expect(page.locator('#preset-list li')).toHaveCount(0);
 await page.getByRole('button',{name:'Cancel library import',exact:true}).click();await expect(page.locator('#preset-list li')).toHaveCount(0);
 await page.getByRole('button',{name:'Review preset library import',exact:true}).click();await page.getByRole('button',{name:'Apply reviewed library import',exact:true}).click();await expect(page.locator('#preset-list li')).toHaveCount(1);await expect(page.locator('#status')).toHaveText('Silent');
});

test('preset name conflict requires explicit rename before import',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();await page.getByLabel('Patch name',{exact:true}).fill('Alpha');await page.getByLabel('Tags (comma-separated)',{exact:true}).fill('original');await page.getByRole('button',{name:'Save current as preset'}).click();
 const download=page.waitForEvent('download');await page.getByRole('button',{name:'Export preset library',exact:true}).click();const file=await download,stream=await file.createReadStream();let raw='';for await(const chunk of stream)raw+=chunk.toString();const bundle=JSON.parse(raw),patch=JSON.parse(bundle.entries[0].file);patch.metadata.tags=['incoming'];bundle.entries[0].file=JSON.stringify(patch);
 await page.getByLabel('Choose preset library file').setInputFiles({name:'conflict.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(bundle))});
 await page.getByRole('button',{name:'Review preset library import',exact:true}).click();await expect(page.locator('#preset-import-rows')).toContainText('Alpha — conflict');
 const apply=page.getByRole('button',{name:'Apply reviewed library import',exact:true});await expect(apply).toBeDisabled();
 await page.getByLabel('Conflict choice for Alpha',{exact:true}).selectOption('rename');await page.getByLabel('Incoming replacement name for Alpha',{exact:true}).fill('Imported Alpha');await page.getByRole('button',{name:'Validate conflict choices'}).click();await expect(apply).toBeEnabled();await expect(page.locator('#preset-list li')).toHaveCount(1);
 await apply.click();await expect(page.locator('#preset-list li')).toHaveCount(2);await expect(page.getByLabel('Tags for Alpha',{exact:true})).toHaveValue('original');await expect(page.getByLabel('Tags for Imported Alpha',{exact:true})).toHaveValue('incoming');
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('previous preset library recovery restores an exact previous local revision',async({page})=>{
 await page.goto('./');await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 for(const name of ['One','Two']){await page.getByLabel('Patch name',{exact:true}).fill(name);await page.getByRole('button',{name:'Save current as preset'}).click();}
 await page.getByRole('button',{name:'Review previous library',exact:true}).click();await expect(page.locator('#preset-recovery-status')).toContainText('1 presets');await expect(page.locator('#preset-list li')).toHaveCount(2);
 await page.getByRole('button',{name:'Restore reviewed previous library',exact:true}).click();await expect(page.locator('#preset-list li')).toHaveCount(1);await expect(page.getByRole('button',{name:'Load preset One',exact:true})).toBeVisible();await expect(page.getByLabel('Patch name',{exact:true})).toHaveValue('Two');await expect(page.locator('#status')).toHaveText('Silent');
});

test('macro overview groups all slots and focuses named target without modifying patch',async({page})=>{
 await page.goto('./');await page.locator('#macros > summary').click();
 const target=page.locator('#macro-target');await target.selectOption({label:'Sine oscillator 1 Frequency'});await page.locator('#macro-from').fill('220');await page.locator('#macro-to').fill('440');await page.getByRole('button',{name:'Add mapping',exact:true}).click();
 await page.locator('#macro-overview summary').click();await expect(page.locator('#macro-overview-rows')).toContainText('Sine oscillator 1 Frequency');
 await page.getByRole('button',{name:'Select mapping Sine oscillator 1 Frequency',exact:true}).click();await expect(target).toBeFocused();
 await page.getByRole('button',{name:'Focus mapping target Sine oscillator 1 Frequency',exact:true}).click();await expect(page.getByRole('button',{name:'Select Sine oscillator 1',exact:true})).toBeFocused();await expect(page.locator('#status')).toHaveText('Silent');
});

test('pasting internal macro assignments requires explicit preserve or omit policy',async({page})=>{
 await page.goto('./');await page.locator('#macros > summary').click();await page.locator('#macro-target').selectOption({label:'Sine oscillator 1 Frequency'});await page.locator('#macro-from').fill('220');await page.locator('#macro-to').fill('440');await page.getByRole('button',{name:'Add mapping',exact:true}).click();
 await page.locator('#group summary').click();await page.getByLabel('Modules to duplicate').selectOption(['1']);await page.getByLabel('Include internal macro assignments in clipboard').check();await page.getByRole('button',{name:'Copy selected group to text',exact:true}).click();
 await page.getByRole('button',{name:'Paste validated group',exact:true}).click();await expect(page.locator('#group-status')).toContainText('Choose whether');await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 await page.getByLabel('Pasted macro assignments',{exact:true}).selectOption('preserve');await page.getByRole('button',{name:'Paste validated group',exact:true}).click();await expect(page.locator('#group-status')).toContainText('Preserved assignments');
 await expect(page.locator('#macro-mappings')).toContainText('Sine oscillator 3 Frequency');await expect(page.locator('#macro-mappings')).toContainText('Sine oscillator 1 Frequency');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#macro-mappings')).not.toContainText('Sine oscillator 3 Frequency');await expect(page.locator('#status')).toHaveText('Silent');
});

test('macro range edit is validated and one undo restores prior mapping',async({page})=>{
 await page.goto('./');await page.locator('#macros > summary').click();await page.locator('#macro-target').selectOption({label:'Sine oscillator 1 Frequency'});
 await page.locator('#macro-from').fill('220');await page.locator('#macro-to').fill('440');await page.getByRole('button',{name:'Add mapping',exact:true}).click();
 await page.locator('#macro-overview summary').click();await page.getByRole('button',{name:'Select mapping Sine oscillator 1 Frequency',exact:true}).click();
 await page.locator('#macro-to').fill('3000');await page.getByRole('button',{name:'Update mapping',exact:true}).click();await expect(page.locator('#macro-status')).toContainText('rejected');await expect(page.locator('#macro-mappings')).toContainText('220 → 440');
 await page.locator('#macro-to').fill('880');await page.getByRole('button',{name:'Update mapping',exact:true}).click();await expect(page.locator('#macro-mappings')).toContainText('220 → 880');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#macro-mappings')).toContainText('220 → 440');await expect(page.locator('#status')).toHaveText('Silent');
});

test('automation multi-point time transform preserves values and supports one undo',async({page})=>{
 await page.goto('./');await page.locator('#macros > summary').click();
 for(const t of ['1','2']){await page.getByLabel('Time (seconds)',{exact:true}).fill(t);await page.getByRole('button',{name:'Add automation point',exact:true}).click();}
 await page.getByRole('checkbox',{name:'Include point Macro 1 at 1 s',exact:true}).check();await page.getByRole('checkbox',{name:'Include point Macro 1 at 2 s',exact:true}).check();
 await page.getByLabel('Time scale',{exact:true}).fill('2');await page.getByLabel('Time offset (seconds)',{exact:true}).fill('0.5');await page.getByRole('button',{name:'Transform selected points',exact:true}).click();
 await expect(page.locator('#automation-points')).toContainText('Macro 1 at 1.5 s → 50%');await expect(page.locator('#automation-points')).toContainText('Macro 1 at 3.5 s → 50%');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#automation-points')).toContainText('Macro 1 at 1 s → 50%');await expect(page.locator('#automation-points')).toContainText('Macro 1 at 2 s → 50%');await expect(page.locator('#status')).toHaveText('Silent');
});

test('automation region duplicate retains original points and rejects occupied destination',async({page})=>{
 await page.goto('./');await page.locator('#macros > summary').click();for(const t of ['1','2']){await page.getByLabel('Time (seconds)',{exact:true}).fill(t);await page.getByRole('button',{name:'Add automation point',exact:true}).click();}
 await page.getByRole('checkbox',{name:'Include point Macro 1 at 1 s',exact:true}).check();await page.getByRole('checkbox',{name:'Include point Macro 1 at 2 s',exact:true}).check();
 await page.getByLabel('Time offset (seconds)',{exact:true}).fill('1');await page.getByRole('button',{name:'Duplicate selected at offset'}).click();await expect(page.locator('#automation-status')).toContainText('rejected');await expect(page.locator('#automation-points li')).toHaveCount(2);
 await page.getByLabel('Time offset (seconds)',{exact:true}).fill('3');await page.getByRole('button',{name:'Duplicate selected at offset'}).click();await expect(page.locator('#automation-points li')).toHaveCount(4);await expect(page.locator('#automation-points')).toContainText('Macro 1 at 4 s → 50%');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#automation-points li')).toHaveCount(2);await expect(page.locator('#status')).toHaveText('Silent');
});

test('integrated editor workflow preserves fresh macro ownership, automation and preset offline',async({page,context})=>{
 await page.goto('./');await expect(page.locator('#offline-status')).toHaveText('Offline ready.');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByLabel('Search modules').fill('Gain / mute');await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.getByRole('button',{name:'Sine oscillator 1 output 1',exact:true}).click();await page.getByRole('button',{name:'Gain / mute 3 input 1',exact:true}).click();
 await page.locator('#macros > summary').click();
 for(const [label,from,to] of [['Sine oscillator 1 Frequency','220','440'],['Gain / mute 3 Gain','0','1']]){
  await page.locator('#macro-target').selectOption({label});await page.locator('#macro-from').fill(from);await page.locator('#macro-to').fill(to);await page.getByRole('button',{name:'Add mapping',exact:true}).click();
 }
 for(const time of ['1','2']){await page.getByLabel('Time (seconds)',{exact:true}).fill(time);await page.getByRole('button',{name:'Add automation point',exact:true}).click();}
 await page.getByRole('checkbox',{name:'Include point Macro 1 at 1 s',exact:true}).check();await page.getByRole('checkbox',{name:'Include point Macro 1 at 2 s',exact:true}).check();
 await page.getByLabel('Time scale',{exact:true}).fill('2');await page.getByLabel('Time offset (seconds)',{exact:true}).fill('.5');await page.getByRole('button',{name:'Transform selected points',exact:true}).click();
 await page.getByLabel('Time offset (seconds)',{exact:true}).fill('4');await page.getByRole('button',{name:'Duplicate selected at offset',exact:true}).click();await expect(page.locator('#automation-points li')).toHaveCount(4);
 await page.locator('#group summary').click();await page.getByLabel('Modules to duplicate').selectOption(['1','3']);await page.getByLabel('Include internal macro assignments in clipboard').check();await page.getByRole('button',{name:'Copy selected group to text',exact:true}).click();await page.getByLabel('Pasted macro assignments',{exact:true}).selectOption('preserve');await page.getByRole('button',{name:'Paste validated group',exact:true}).click();
 await expect(page.locator('#summary')).toHaveText('5 modules · 4 cables');await expect(page.locator('#macro-mappings')).toContainText('Sine oscillator 4 Frequency');await expect(page.locator('#macro-mappings')).toContainText('Gain / mute 5 Gain');
 await page.getByRole('button',{name:'Preview signal-flow layout',exact:true}).click();await page.getByRole('button',{name:'Apply layout',exact:true}).click();await expect(page.locator('#summary')).toHaveText('5 modules · 4 cables');
 await page.locator('#patch-file summary').click();await page.getByLabel('Patch name',{exact:true}).fill('Editor acceptance');await page.locator('#presets summary').click();await page.getByRole('button',{name:'Save current as preset'}).click();
 const download=async(name)=>{const pending=page.waitForEvent('download');await page.getByRole('button',{name,exact:true}).click();const file=await pending,stream=await file.createReadStream(),parts=[];for await(const chunk of stream)parts.push(chunk);return Buffer.concat(parts);};
 const before=JSON.parse((await download('Download patch')).toString());expect(before.patch.macros[0].mappings.map(m=>m.id).sort((a,b)=>a-b)).toEqual([1,3,4,5]);expect(before.patch.automation.map(p=>p.seconds)).toEqual([1.5,3.5,5.5,7.5]);
 await page.getByLabel('New name for Editor acceptance',{exact:true}).fill('Recovered editor');await page.getByRole('button',{name:'Rename preset Editor acceptance',exact:true}).click();
 await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');
 await context.setOffline(true);await page.reload();await expect(page.locator('#status')).toHaveText('Silent');await expect(page.locator('#summary')).toHaveText('5 modules · 4 cables');await page.locator('#presets summary').click();await page.getByRole('button',{name:'Load preset Recovered editor',exact:true}).click();await page.locator('#patch-file summary').click();
 const after=JSON.parse((await download('Download patch')).toString());expect(after.patch).toEqual(before.patch);expect(after.metadata.name).toBe('Recovered editor');await expect(page.locator('#status')).toHaveText('Silent');await context.setOffline(false);
});

test('pattern direction controls are independent and roundtrip without playback',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Accent pattern sequencer');await page.getByRole('button',{name:'Add Accent pattern sequencer',exact:true}).click();await page.locator('.module-card[data-id="3"] details summary').click();
 await page.getByRole('slider',{name:'Accent pattern sequencer a direction (0 forward, 1 reverse, 2 ping-pong, 3 shuffle)',exact:true}).fill('2');await page.getByRole('slider',{name:'Accent pattern sequencer b direction (0 forward, 1 reverse, 2 ping-pong, 3 shuffle)',exact:true}).fill('1');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const d=await pending,stream=await d.createReadStream();let raw='';for await(const c of stream)raw+=c.toString();
 const doc=JSON.parse(raw);expect(doc.patch.nodes.some(n=>n.controls?.[700]===2&&n.controls?.[701]===1)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('pattern rest mask authors independent bank rests without modifying accent values',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Accent pattern sequencer');await page.getByRole('button',{name:'Add Accent pattern sequencer',exact:true}).click();await page.locator('.module-card[data-id="3"] details summary').click();
 await page.getByRole('slider',{name:'Accent pattern sequencer a rest mask (8 steps)',exact:true}).fill('2');
 await page.getByRole('slider',{name:'Accent pattern sequencer b rest mask (8 steps)',exact:true}).fill('128');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const d=await pending,stream=await d.createReadStream();let raw='';for await(const c of stream)raw+=c.toString();
 expect(JSON.parse(raw).patch.nodes.some(n=>n.controls?.[702]===2&&n.controls?.[703]===128)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('per-step positive gate delay is authorable without playback',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Accent pattern sequencer');await page.getByRole('button',{name:'Add Accent pattern sequencer',exact:true}).click();await page.locator('.module-card[data-id="3"] details summary').click();
 await page.getByRole('slider',{name:'Accent pattern sequencer a step 1 gate delay',exact:true}).fill('0.025');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const d=await pending,stream=await d.createReadStream();let raw='';for await(const c of stream)raw+=c.toString();
 expect(JSON.parse(raw).patch.nodes.some(n=>n.controls?.[704]===.025)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('clock ratio and swing settings are explicit local controls while silent',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Clock divide / multiply');await page.getByRole('button',{name:'Add Clock divide / multiply',exact:true}).click();
 await page.getByRole('slider',{name:'Clock divide / multiply clock numerator',exact:true}).fill('2');await page.getByRole('slider',{name:'Clock divide / multiply swing first interval (permille)',exact:true}).fill('625');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await (await pending).createReadStream();let raw='';for await(const c of stream)raw+=c.toString();
 expect(JSON.parse(raw).patch.nodes.some(n=>n.controls?.[720]===2&&n.controls?.[722]===625)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('clock subdivision offset is authorable without enabling the monitor',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Clock divide / multiply');await page.getByRole('button',{name:'Add Clock divide / multiply',exact:true}).click();
 await page.getByRole('slider',{name:'Clock divide / multiply subdivision phase offset (permille)',exact:true}).fill('250');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await (await pending).createReadStream();let raw='';for await(const c of stream)raw+=c.toString();
 expect(JSON.parse(raw).patch.nodes.some(n=>n.controls?.[723]===250)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('transport bar counter exposes independent nonstereo control outputs and meter control',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Transport bar counter');await page.getByRole('button',{name:'Add Transport bar counter',exact:true}).click();
 await page.getByRole('slider',{name:'Transport bar counter beats per bar',exact:true}).fill('3');
 await expect(page.getByRole('button',{name:'Transport bar counter 3 output 1',exact:true})).toBeVisible();await expect(page.getByRole('button',{name:'Transport bar counter 3 output 2',exact:true})).toBeVisible();await expect(page.locator('#status')).toHaveText('Silent');
});

test('Euclidean gate authors bounded count and rotation without starting audio',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Euclidean gate sequencer');await page.getByRole('button',{name:'Add Euclidean gate sequencer',exact:true}).click();
 await page.getByRole('slider',{name:'Euclidean gate sequencer steps',exact:true}).fill('8');await page.getByRole('slider',{name:'Euclidean gate sequencer pulses (clamped to steps)',exact:true}).fill('3');await page.getByRole('slider',{name:'Euclidean gate sequencer rotation',exact:true}).fill('2');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await (await pending).createReadStream();let raw='';for await(const c of stream)raw+=c.toString();expect(JSON.parse(raw).patch.nodes.some(n=>n.controls?.[725]===8&&n.controls?.[726]===3&&n.controls?.[727]===2)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('Euclidean grid preview updates count and rotated cells without audible preview',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Euclidean gate sequencer');await page.getByRole('button',{name:'Add Euclidean gate sequencer',exact:true}).click();const grid=page.getByLabel('Euclidean grid 3',{exact:true});
 await page.getByRole('slider',{name:'Euclidean gate sequencer steps',exact:true}).fill('8');await page.getByRole('slider',{name:'Euclidean gate sequencer pulses (clamped to steps)',exact:true}).fill('3');await expect(grid).toContainText('3 of 8 active');
 const before=await grid.textContent();await page.getByRole('slider',{name:'Euclidean gate sequencer rotation',exact:true}).fill('1');await expect(grid).not.toHaveText(before);
 await page.getByRole('slider',{name:'Euclidean gate sequencer pulses (clamped to steps)',exact:true}).fill('64');await expect(grid).toContainText('8 of 8 active');await expect(page.locator('#status')).toHaveText('Silent');
});

test('Euclidean accent count is a subset of active gates with separate output',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Euclidean gate sequencer');await page.getByRole('button',{name:'Add Euclidean gate sequencer',exact:true}).click();
 await page.getByRole('slider',{name:'Euclidean gate sequencer pulses (clamped to steps)',exact:true}).fill('5');await page.getByRole('slider',{name:'Euclidean gate sequencer accents (clamped to active pulses)',exact:true}).fill('2');
 await expect(page.getByLabel('Euclidean grid 3',{exact:true})).toContainText('2 accented');await expect(page.getByRole('button',{name:'Euclidean gate sequencer 3 output 2',exact:true})).toBeVisible();await expect(page.locator('#status')).toHaveText('Silent');
});

test('rack interactions and patch import wait until the engine is ready',async({page})=>{
 let release;const resumed=new Promise(resolve=>{release=resolve;});
 await page.route('**/generated/dsp.wasm',async route=>{await resumed;await route.continue();});
 try{
  await page.goto('./',{waitUntil:'commit'});
  await expect(page.locator('#rack-main')).toHaveAttribute('inert','');
  await expect(page.locator('#engine-loading')).toHaveText('Preparing the audio engine…');
  await expect(page.locator('#patch-import-submit')).toBeDisabled();
 }finally{release();}
 await expect(page.locator('#status')).toHaveText('Silent');
 await expect(page.locator('#rack-main')).not.toHaveAttribute('inert','');
 await expect(page.locator('#engine-loading')).toBeHidden();
 await page.locator('#patch-file summary').click();
 await expect(page.getByRole('button',{name:'Import patch',exact:true})).toBeEnabled();
 await page.locator('#measure summary').click();
 await page.getByLabel('FFT spectrum (20 Hz to Nyquist, 0 to −90 dBFS)',{exact:true}).check();
 await expect(page.getByLabel('Inspect frequency band',{exact:true})).toBeVisible();
});

test('mono note priority is an explicit restart-only authored setting',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('MIDI note / gate');await page.getByRole('button',{name:'Add MIDI note / gate',exact:true}).click();
 await page.getByRole('slider',{name:'MIDI note / gate note priority (0 last, 1 low, 2 high)',exact:true}).fill('2');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await (await pending).createReadStream();let raw='';for await(const c of stream)raw+=c.toString();expect(JSON.parse(raw).patch.nodes.some(n=>n.controls?.[731]===2)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('polyphonic allocation policy, steal flag and voice limit are explicit local settings',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('Polyphonic voice bank');await page.getByRole('button',{name:'Add Polyphonic voice bank',exact:true}).click();
 await page.getByRole('slider',{name:'Polyphonic voice bank steal policy (0 released first, 1 oldest, 2 quietest)',exact:true}).fill('2');await page.getByRole('slider',{name:'Polyphonic voice bank allow voice stealing',exact:true}).fill('1');await page.getByRole('slider',{name:'Polyphonic voice bank voice limit',exact:true}).fill('4');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await (await pending).createReadStream();let raw='';for await(const c of stream)raw+=c.toString();expect(JSON.parse(raw).patch.nodes.some(n=>n.controls?.[732]===2&&n.controls?.[733]===1&&n.controls?.[734]===4)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('mono legato glide is bounded local authoring and defaults silent',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('MIDI note / gate');await page.getByRole('button',{name:'Add MIDI note / gate',exact:true}).click();await page.getByRole('slider',{name:'MIDI note / gate legato glide seconds',exact:true}).fill('0.125');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await (await pending).createReadStream();let raw='';for await(const c of stream)raw+=c.toString();expect(JSON.parse(raw).patch.nodes.some(n=>n.controls?.[735]===.125)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('local tuning preview is numeric and silent, with no stale valid table',async({page})=>{
 await page.goto('./');await page.locator('#scale-preview summary').click();await page.getByLabel('Scala scale text').fill('Fixture\n2\n700.0\n2');await page.getByRole('button',{name:'Preview scale',exact:true}).click();
 await expect(page.locator('#scale-status')).toHaveText('2 degrees per period; numerical preview only.');await expect(page.locator('#scale-rows tr')).toHaveCount(128);await expect(page.locator('#scale-rows tr').nth(69)).toHaveText('690.000000');await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByLabel('Scala scale text').fill('Invalid');await expect(page.locator('#scale-rows tr')).toHaveCount(0);await page.getByRole('button',{name:'Preview scale',exact:true}).click();await expect(page.locator('#scale-status')).toHaveText('Invalid or unsupported scale text.');
});

test('authored scale applies while stopped, is portable, and undo restores prior state',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('MIDI note / gate');await page.getByRole('button',{name:'Add MIDI note / gate',exact:true}).click();
 await page.locator('#scale-preview summary').click();await page.getByLabel('Scala scale text').fill('Fixture\n2\n700.0\n2');await page.getByRole('button',{name:'Apply authored scale (stopped)',exact:true}).click();await expect(page.locator('#tuning-status')).toHaveText('Authored scale applied locally.');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await(await pending).createReadStream();let text='';for await(const c of stream)text+=c.toString();expect(JSON.parse(text).patch.nodes.some(n=>n.tuning==='Fixture\n2\n700.0\n2')).toBe(true);
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#scale-target option')).not.toContainText('authored scale');await expect(page.locator('#status')).toHaveText('Silent');
});

test('tuning reference note and frequency are explicit authored controls and silent by default',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('MIDI note / gate');await page.getByRole('button',{name:'Add MIDI note / gate',exact:true}).click();
 await page.getByRole('slider',{name:'MIDI note / gate reference midi note',exact:true}).fill('60');await page.getByRole('slider',{name:'MIDI note / gate reference frequency',exact:true}).fill('330');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await(await pending).createReadStream();let text='';for await(const c of stream)text+=c.toString();expect(JSON.parse(text).patch.nodes.some(n=>n.controls?.[736]===60&&n.controls?.[737]===330)).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('keyboard map numerical preview marks unmapped notes and exports explicit selected map',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('MIDI note / gate');await page.getByRole('button',{name:'Add MIDI note / gate',exact:true}).click();await page.locator('#scale-preview summary').click();
 await page.getByLabel('Scala scale text').fill('Fixture\n2\n700.0\n2');await page.getByLabel('Keyboard map (degree indices or x, optional)').fill('0 x 1');await page.getByRole('button',{name:'Preview scale',exact:true}).click();await expect(page.locator('#scale-rows tr').nth(70)).toContainText('Unmapped');await page.getByRole('button',{name:'Apply authored scale (stopped)',exact:true}).click();await expect(page.locator('#tuning-status')).toHaveText('Authored scale applied locally.');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await(await pending).createReadStream();let text='';for await(const c of stream)text+=c.toString();expect(JSON.parse(text).patch.nodes.some(n=>n.keyMap==='0 x 1')).toBe(true);await expect(page.locator('#status')).toHaveText('Silent');
});

test('standalone scale file review restores only preview fields and stays silent',async({page})=>{
 await page.goto('./');await page.locator('#scale-preview summary').click();await page.getByLabel('Scala scale text').fill('Fixture\n2\n700.0\n2');await page.getByLabel('Keyboard map (degree indices or x, optional)').fill('0 x 1');
 const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download scale specification',exact:true}).click();const stream=await(await pending).createReadStream();let text='';for await(const c of stream)text+=c.toString();await page.getByLabel('Scala scale text').fill('changed');
 await page.getByLabel('Choose scale file').setInputFiles({name:'scale.json',mimeType:'application/json',buffer:Buffer.from(text)});await page.getByRole('button',{name:'Review local scale file',exact:true}).click();await expect(page.getByLabel('Scala scale text')).toHaveValue('Fixture\n2\n700.0\n2');await expect(page.locator('#scale-rows tr').nth(70)).toContainText('Unmapped');await expect(page.locator('#status')).toHaveText('Silent');
});

test('local MIDI review reports controller packet lanes without making a patch or playing',async({page})=>{
 await page.goto('./');await page.locator('#midi-file-panel summary').click();
 const bytes=Buffer.from([77,84,104,100,0,0,0,6,0,0,0,1,1,224,77,84,114,107,0,0,0,12,0,0xb2,7,40,0x81,0,7,0,0,0xff,0x2f,0]);
 const before=await page.locator('#summary').textContent();await page.getByLabel('Choose MIDI file').setInputFiles({name:'numeric.mid',mimeType:'audio/midi',buffer:bytes});
 await page.getByRole('button',{name:'Review MIDI file',exact:true}).click();await expect(page.locator('#midi-file-status')).toContainText('2 supported packets');await expect(page.getByRole('list',{name:'MIDI file lanes'})).toContainText('Track 1 · channel 3 · 2 packets');await expect(page.locator('#summary')).toHaveText(before);await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByLabel('Choose MIDI file').setInputFiles({name:'invalid.mid',mimeType:'audio/midi',buffer:Buffer.from([0])});await expect(page.locator('#midi-file-lanes li')).toHaveCount(0);
});

test('one reviewed local MIDI lane imports atomically to its explicit target and can be undone',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('MIDI CC mapping');await page.getByRole('button',{name:'Add MIDI CC mapping',exact:true}).click();
 await page.locator('#midi-file-panel summary').click();const bytes=Buffer.from([77,84,104,100,0,0,0,6,0,0,0,1,1,224,77,84,114,107,0,0,0,12,0,0xb2,7,40,0x81,0,7,0,0,0xff,0x2f,0]);
 await page.getByLabel('Choose MIDI file').setInputFiles({name:'numeric.mid',mimeType:'audio/midi',buffer:bytes});await page.getByRole('button',{name:'Review MIDI file',exact:true}).click();await expect(page.locator('#midi-file-status')).toContainText('2 supported packets');
 await page.getByRole('button',{name:'Prepare selected lane',exact:true}).click();await expect(page.locator('#midi-lane-status')).toContainText('2 packets ready');await page.getByRole('button',{name:'Apply reviewed MIDI lane',exact:true}).click();await expect(page.locator('#midi-lane-status')).toContainText('Reviewed lane imported');
 await page.locator('#patch-file summary').click();const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download patch',exact:true}).click();const stream=await(await pending).createReadStream();let text='';for await(const c of stream)text+=c.toString();const events=JSON.parse(text).patch.midi;expect(events).toHaveLength(2);expect(events[1].time).toEqual({numerator:64000000,ppq:480});
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.locator('#expression-list li')).toHaveCount(0);await expect(page.locator('#status')).toHaveText('Silent');
});

test('download selected authored numeric MIDI events as a local standard file',async({page})=>{
 await page.goto('./');await page.getByLabel('Search modules').fill('MIDI CC mapping');await page.getByRole('button',{name:'Add MIDI CC mapping',exact:true}).click();
 await page.locator('#midi-file-panel summary').click();const bytes=Buffer.from([77,84,104,100,0,0,0,6,0,0,0,1,1,224,77,84,114,107,0,0,0,12,0,0xb2,7,40,0x81,0,7,0,0,0xff,0x2f,0]);
 await page.getByLabel('Choose MIDI file').setInputFiles({name:'numeric.mid',mimeType:'audio/midi',buffer:bytes});await page.getByRole('button',{name:'Review MIDI file',exact:true}).click();await expect(page.locator('#midi-file-status')).toContainText('2 supported packets');await page.getByRole('button',{name:'Prepare selected lane',exact:true}).click();await page.getByRole('button',{name:'Apply reviewed MIDI lane',exact:true}).click();
 const pending=page.waitForEvent('download');await page.getByRole('button',{name:'Download target MIDI',exact:true}).click();const stream=await(await pending).createReadStream(),parts=[];for await(const c of stream)parts.push(c);const output=Buffer.concat(parts);expect(output.subarray(0,4).toString()).toBe('MThd');expect(output.readUInt16BE(12)).toBe(30000);await expect(page.locator('#status')).toHaveText('Silent');
});

test('integrated local tuning and exact MIDI timeline survive offline reopen without replaying the file',async({page,context})=>{
 await page.goto('./');await expect(page.locator('#offline-status')).toHaveText('Offline ready.');await expect(page.locator('#status')).toHaveText('Silent');
 for(const name of ['MIDI note / gate','MIDI CC mapping']){await page.getByLabel('Search modules').fill(name);await page.getByRole('button',{name:'Add '+name,exact:true}).click();}
 await page.locator('#scale-preview summary').click();await page.getByLabel('Scala scale text').fill('Numeric fixture\n3\n200.0\n700.0\n2');await page.getByLabel('Keyboard map (degree indices or x, optional)').fill('0 x 2');await page.getByLabel('Preview reference Hz',{exact:true}).fill('330');await page.getByRole('button',{name:'Apply authored scale (stopped)',exact:true}).click();await expect(page.locator('#tuning-status')).toContainText('Authored scale applied');
 await page.locator('#midi-file-panel summary').click();await page.getByLabel('Import target module').selectOption('4');
 const bytes=Buffer.from([77,84,104,100,0,0,0,6,0,0,0,1,1,224,77,84,114,107,0,0,0,12,0,0xb2,7,40,0x81,0,7,0,0,0xff,0x2f,0]);
 await page.getByLabel('Choose MIDI file').setInputFiles({name:'numeric.mid',mimeType:'audio/midi',buffer:bytes});await page.getByRole('button',{name:'Review MIDI file',exact:true}).click();await expect(page.locator('#midi-file-status')).toContainText('2 supported packets');
 await page.getByRole('button',{name:'Prepare selected lane',exact:true}).click();await expect(page.locator('#midi-lane-status')).toContainText('2 packets ready');await page.getByRole('button',{name:'Apply reviewed MIDI lane',exact:true}).click();
 await page.locator('#patch-file summary').click();await page.getByLabel('Patch name',{exact:true}).fill('Exact numeric timeline');await page.locator('#presets summary').click();await page.getByRole('button',{name:'Save current as preset'}).click();
 const download=async(name)=>{const pending=page.waitForEvent('download');await page.getByRole('button',{name,exact:true}).click();const stream=await(await pending).createReadStream(),parts=[];for await(const c of stream)parts.push(c);return Buffer.concat(parts);};
 const before=JSON.parse((await download('Download patch')).toString()),oldMidi=await download('Download target MIDI');
 expect(before.patch.nodes.find(n=>n.id===3).keyMap).toBe('0 x 2');expect(before.patch.nodes.find(n=>n.id===3).controls[737]).toBe(330);expect(before.patch.midi.map(e=>e.id)).toEqual([4,4]);expect(before.patch.midi[1].time).toEqual({numerator:64000000,ppq:480});
 await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');await context.setOffline(true);await page.reload();
 await expect(page.locator('#status')).toHaveText('Silent');await expect(page.locator('#summary')).toHaveText('4 modules · 2 cables');await page.locator('#presets summary').click();await page.getByRole('button',{name:'Load preset Exact numeric timeline',exact:true}).click();
 await page.locator('#patch-file summary').click();expect(JSON.parse((await download('Download patch')).toString()).patch).toEqual(before.patch);
 await page.locator('#midi-file-panel summary').click();await expect(page.locator('#midi-file-status')).toHaveText('No MIDI file reviewed.');await page.getByLabel('Import target module').selectOption('4');expect(await download('Download target MIDI')).toEqual(oldMidi);await expect(page.locator('#status')).toHaveText('Silent');await context.setOffline(false);
});

test('release accessibility: named keyboard controls and narrow reduced-motion workspace remain silent',async({browser,baseURL})=>{
 for(const width of [360,1280]){
  const context=await browser.newContext({baseURL,viewport:{width,height:740},reducedMotion:'reduce',hasTouch:width===360});
  try{
   const page=await context.newPage();await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
   const monitor=page.getByRole('slider',{name:/Monitor/}).first(),enable=page.getByRole('button',{name:'Enable audio',exact:true});
   await monitor.focus();await page.keyboard.press('Tab');await expect(enable).toBeFocused();
   const style=await enable.evaluate(el=>{const s=getComputedStyle(el);return {outline:s.outlineStyle,width:parseFloat(s.outlineWidth),background:s.backgroundColor,color:s.color};});
   expect(style.outline).not.toBe('none');expect(style.width).toBeGreaterThanOrEqual(2);
   const rgb=s=>s.match(/[\d.]+/g).slice(0,3).map(Number);
   const luminance=s=>rgb(s).map(x=>x/255).map(x=>x<=.04045?x/12.92:Math.pow((x+.055)/1.055,2.4)).reduce((sum,x,i)=>sum+x*[.2126,.7152,.0722][i],0);
   const fg=luminance(style.color),bg=luminance(style.background);expect((Math.max(fg,bg)+.05)/(Math.min(fg,bg)+.05)).toBeGreaterThanOrEqual(4.5);
   expect(await page.evaluate(()=>matchMedia('(prefers-reduced-motion: reduce)').matches)).toBe(true);
   await page.getByRole('searchbox',{name:'Search modules'}).fill('Gain / mute');
   await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
   await expect(page.locator('#summary')).toHaveText('3 modules · 2 cables');
   const bounds=await page.evaluate(()=>({page:document.documentElement.scrollWidth,viewport:innerWidth}));
   expect(bounds.page).toBeLessThanOrEqual(bounds.viewport+2);
   await expect(page.locator('#status')).toHaveText('Silent');await expect(enable).toHaveText('Enable audio');
  }finally{await context.close();}
 }
});

test('quota-blocked autosave and unsupported file versions preserve the last valid draft',async({page})=>{
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');
 await page.locator('#patch-file summary').click();
 await page.locator('#pitch').fill('330');await expect(page.locator('#draft-status')).toHaveText('Draft saved locally.');
 await page.locator('#pitch').fill('550');
 await expect.poll(()=>page.evaluate(()=>JSON.parse(localStorage.getItem('signalweft.draft.v1.b')||'null')?.revision)).toBe(2);
 const saved=await page.evaluate(()=>['a','b'].map(s=>localStorage.getItem('signalweft.draft.v1.'+s)));
 await page.evaluate(()=>{const original=Storage.prototype.setItem;Storage.prototype.setItem=function(key,value){if(key.startsWith('signalweft.draft.v1.'))throw new DOMException('Synthetic quota refusal','QuotaExceededError');return original.call(this,key,value);};});
 await page.locator('#pitch').fill('660');await expect(page.locator('#draft-status')).toContainText('Autosave unavailable');
 expect(await page.evaluate(()=>['a','b'].map(s=>localStorage.getItem('signalweft.draft.v1.'+s)))).toEqual(saved);
 const invalid=JSON.parse(JSON.parse(saved[1]).file);invalid.version=99;
 await page.getByLabel('Choose patch file').setInputFiles({name:'unsupported.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(invalid))});
 await page.getByRole('button',{name:'Import patch',exact:true}).click();
 await expect(page.locator('#file-status')).toContainText('Import rejected');await expect(page.locator('#pitch')).toHaveValue('660');
 await expect(page.locator('#status')).toHaveText('Silent');
 await page.reload();await expect(page.locator('#pitch')).toHaveValue('550');
 expect(await page.evaluate(()=>['a','b'].map(s=>localStorage.getItem('signalweft.draft.v1.'+s)))).toEqual(saved);
 await expect(page.locator('#status')).toHaveText('Silent');
});

test('diagnostic rack authoring undo export and offline render receipt roundtrip',async({page,context})=>{
 const {readFile}=await import('node:fs/promises'),{createHash}=await import('node:crypto');
 const fixture=await readFile(new URL('../../fixtures/diagnostics/stereo-polarity.signalweft.json',import.meta.url));
 await page.goto('./');await expect(page.locator('#status')).toHaveText('Silent');await expect(page.locator('#offline-status')).toHaveText('Offline ready.');
 const importPatch=async bytes=>{
  await page.locator('#patch-file summary').click();
  await page.getByLabel('Choose patch file').setInputFiles({name:'numeric.json',mimeType:'application/json',buffer:bytes});
  await page.getByRole('button',{name:'Import patch',exact:true}).click();await expect(page.locator('#file-status')).toContainText('Patch imported');
 };
 const download=async name=>{const pending=page.waitForEvent('download');await page.getByRole('button',{name,exact:true}).click();const stream=await(await pending).createReadStream(),parts=[];for await(const c of stream)parts.push(c);return Buffer.concat(parts);};
 await importPatch(fixture);await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
 const before=JSON.parse((await download('Download patch')).toString());
 const control=page.locator('[data-control="3:4"]');await expect(control).toHaveValue('0.5');await control.focus();await page.keyboard.press('ArrowRight');await expect(control).toHaveValue('0.51');
 await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(control).toHaveValue('0.5');
 const restored=await download('Download patch');expect(JSON.parse(restored.toString()).patch).toEqual(before.patch);
 const render=async()=>{
  await page.locator('#bounce summary').click();await page.getByLabel('Duration (seconds)',{exact:true}).fill('.02');await page.getByLabel('Prepare reproducibility receipt',{exact:true}).check();
  const wave=await download('Render WAV');await expect(page.locator('#bounce-status')).toContainText('Reproducibility receipt is ready');
  const receipt=JSON.parse((await download('Download render receipt')).toString());
  expect(receipt.wavSha256).toBe(createHash('sha256').update(wave).digest('hex'));expect(receipt.settings.frames).toBe(960);expect(receipt.media).toEqual([]);
  await expect(page.locator('#status')).toHaveText('Silent');return {wave,receipt};
 };
 const first=await render();await context.setOffline(true);await page.reload();await expect(page.locator('#status')).toHaveText('Silent');
 await importPatch(restored);const second=await render();expect(second.wave).toEqual(first.wave);expect(second.receipt).toEqual(first.receipt);
 await context.setOffline(false);
});

test('same-origin sibling service worker cache and separate draft survive Signalweft activation',async({page,context,baseURL})=>{
 const sibling=new URL('/__signalweft_sibling_test__/index.html',baseURL).href;
 await page.goto(sibling);
 await page.evaluate(async()=>{
  localStorage.setItem('sibling-test.draft.v1','original synthetic sibling draft');
  await navigator.serviceWorker.register('sw.js');await navigator.serviceWorker.ready;
 });
 await page.waitForFunction(()=>navigator.serviceWorker.controller!==null);
 await page.goto(baseURL);await expect(page.locator('#status')).toHaveText('Silent');await expect(page.locator('#offline-status')).toHaveText('Offline ready.');
 await page.locator('#pitch').fill('330');await expect.poll(()=>page.evaluate(()=>localStorage.getItem('signalweft.draft.v1.a'))).not.toBeNull();
 const cacheNames=await page.evaluate(()=>caches.keys());expect(cacheNames).toContain('sibling-test-cache-v1');expect(cacheNames.some(k=>k.startsWith('signalweft:'))).toBe(true);
 expect(await page.evaluate(()=>localStorage.getItem('sibling-test.draft.v1'))).toBe('original synthetic sibling draft');
 await context.setOffline(true);await page.goto(sibling);await expect(page.locator('p')).toHaveText('Sibling fixture');
 expect(await page.evaluate(()=>localStorage.getItem('sibling-test.draft.v1'))).toBe('original synthetic sibling draft');
 await page.goto(baseURL);await expect(page.locator('#pitch')).toHaveValue('330');await expect(page.locator('#status')).toHaveText('Silent');
 expect(await page.evaluate(()=>caches.keys())).toContain('sibling-test-cache-v1');await context.setOffline(false);
});
