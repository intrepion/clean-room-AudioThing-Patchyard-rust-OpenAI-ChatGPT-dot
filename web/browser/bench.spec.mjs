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
