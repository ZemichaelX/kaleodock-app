import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";

// PowerShell hands an array to a function as it is, and [array]::Reverse turns
// that very one round. A script that keeps `$back` for Shift+F6 and presses it
// twice presses F6 before Shift the second time.
it("a script that lets go of its keys in reverse leaves the caller's own as they were", () => {
  const folder = join("scripts", "ci");
  const scripts = readdirSync(folder).filter((file) => file.endsWith(".ps1"));
  const turned = scripts.flatMap((file) => {
    const text = readFileSync(join(folder, file), "utf8");
    const functions = [
      ...text.matchAll(/^function ([\w-]+)\(([^\n]*)\) \{\r?\n([\s\S]*?)^\}/gm),
    ];
    return functions.flatMap(([, name = "", takes = "", body = ""]) =>
      [...body.matchAll(/\[array\]::Reverse\((\$\w+)\)/gi)]
        .filter(([, array = ""]) => takes.includes(array))
        .map(() => `${file}: ${name}`),
    );
  });
  expect(scripts.length).toBeGreaterThan(5);
  expect(turned).toEqual([]);
});
