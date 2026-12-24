import { defineConfig } from "vitest/config";
import base from "../../vite.config";

// The tests of all that is drawn, writing down each face they draw
// (scripts/readable.mjs).
export default defineConfig({
  ...base,
  test: {
    ...base.test,
    include: ["src/{clock,control,dock,flyout,island,language,library,license,menu,moments,notifications,preview,privacy,readable,scenes,search,settings,shelf,switcher,tray,wallpapers,widgets}/**/*.test.tsx"],
    // Its last look comes before the usual one's clean-up, and before a
    // test's own.
    setupFiles: ["src/readable/states.setup.ts", "src/test/setup.ts"],
    // Writing each face down takes longer than the test itself, and Chrome may
    // measure beside it. How fast a test is, the usual run says.
    testTimeout: 60_000,
    sequence: { hooks: "list" },
  },
});
