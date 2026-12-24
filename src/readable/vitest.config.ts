import { defineConfig } from "vitest/config";
import base from "../../vite.config";

// The widgets', tiles' and popups' tests, writing down each face they draw
// (scripts/readable.mjs).
export default defineConfig({
  ...base,
  test: {
    ...base.test,
    include: ["src/{clock,control,flyout,language,library,menu,notifications,preview,readable,search,settings,shelf,tray,widgets}/**/*.test.tsx", "src/dock/DockWidgets.test.tsx"],
    // Its last look comes before the usual one's clean-up, and before a
    // test's own.
    setupFiles: ["src/readable/states.setup.ts", "src/test/setup.ts"],
    sequence: { hooks: "list" },
  },
});
