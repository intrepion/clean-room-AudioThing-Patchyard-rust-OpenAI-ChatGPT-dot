import { defineConfig } from '@playwright/test';
export default defineConfig({
  testDir: './browser',
  use: {baseURL:'http://127.0.0.1:4173', launchOptions:{args:['--mute-audio'], executablePath:process.env.SIGNALWEFT_CHROMIUM || undefined}},
  webServer: { command:'python3 -m http.server 4173 --bind 127.0.0.1 --directory dist', url:'http://127.0.0.1:4173', reuseExistingServer:false }
});
