import { defineConfig } from "vitest/config";
import base from "../../vite.config";

// The widgets' and tiles' tests, writing down each face they draw
// (scripts/readable.mjs).
export default defineConfig({
  ...base,
  test: {
    ...base.test,
    include: ["src/{library,notifications,readable,tray,widgets}/**/*.test.tsx", "src/dock/DockWidgets.test.tsx"],
    // Before the usual one, whose clean-up then runs after it.
    setupFiles: ["src/readable/states.setup.ts", "src/test/setup.ts"],
  },
});
