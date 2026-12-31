import {test, expect} from '@playwright/test';
test('test oscillator starts silent and can start and stop', async ({ page }) => {
  await page.goto('/');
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
 await page.goto('/');
 await expect(page.locator('#status')).toHaveText('Silent');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('reverb');
 await page.getByRole('button',{name:'Add Stereo network reverb',exact:true}).click();
 await expect(page.locator('#summary')).toHaveText('3 modules · 2 cables');
 await expect(page.locator('.module-card').filter({hasText:'Stereo network reverb'})).toBeVisible();
 await page.getByRole('button',{name:'Remove Stereo network reverb 3'}).click();
 await expect(page.locator('#summary')).toHaveText('2 modules · 2 cables');
});
test('module selection and pointer placement preserve rack connections',async({page})=>{
 await page.goto('/');await expect(page.locator('#status')).toHaveText('Silent');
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
 await page.goto('/');await expect(page.locator('#status')).toHaveText('Silent');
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
