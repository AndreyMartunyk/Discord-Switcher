import { defineConfig, loadEnv } from 'vite';

// https://vitejs.dev/config
export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), '');
  return {
    define: {
      __DISCORD_CLIENT_ID__: JSON.stringify(env.DISCORD_CLIENT_ID ?? ''),
      __DISCORD_CLIENT_SECRET__: JSON.stringify(env.DISCORD_CLIENT_SECRET ?? ''),
    },
  };
});
