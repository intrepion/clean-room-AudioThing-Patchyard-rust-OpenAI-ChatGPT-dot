import { defineConfig } from '@playwright/test';
const prefix=(process.env.SIGNALWEFT_BASE||'/').replace(/^\/+|\/+$/g,'');
const url='http://127.0.0.1:4173/'+(prefix?prefix+'/':'');
export default defineConfig({
  testDir: './browser',
  use: {baseURL:url, launchOptions:{args:['--mute-audio'], executablePath:process.env.SIGNALWEFT_CHROMIUM || undefined}},
  webServer: { command:'python3 serve-test.py', url, reuseExistingServer:false }
});
