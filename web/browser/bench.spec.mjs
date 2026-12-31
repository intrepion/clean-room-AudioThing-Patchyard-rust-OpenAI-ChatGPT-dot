import {test, expect} from '@playwright/test';
test('test oscillator starts silent and can start and stop', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', {name:'Signal bench'})).toBeVisible();
  await expect(page.locator('#status')).toHaveText('Silent');
  await page.locator('#pitch').fill('440');
  await expect(page.locator('#hz')).toHaveText('440 Hz');
  await page.getByRole('button', {name:'Enable audio'}).click();
  await expect(page.locator('#status')).toHaveText('Monitoring');
  await page.getByRole('button', {name:'Stop audio'}).click();
  await expect(page.locator('#status')).toHaveText('Silent');
});
