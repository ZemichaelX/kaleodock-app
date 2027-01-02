import { describe, expect, it } from "vitest";
import { openerOf } from "./opener";

function tree(html: string): HTMLElement {
  const root = document.createElement("div");
  root.innerHTML = html;
  return root;
}

describe("openerOf", () => {
  it("names the tile or chevron a press landed on, from anything inside it", () => {
    const root = tree('<button data-opener="overflow"><span class="glyph"></span></button><div data-opener="sound"><button class="mute"></button></div>');
    expect(openerOf(root.querySelector(".glyph"))).toBe("overflow");
    expect(openerOf(root.querySelector(".mute"))).toBe("sound");
  });

  it("knows every opener the dock draws (KD-676: a second click on +3 opened its menu again)", () => {
    for (const name of ["search", "moreApps", "moreWidgets", "start"]) {
      const root = tree(`<button data-opener="${name}"></button>`);
      expect(openerOf(root.querySelector("button"))).toBe(name);
    }
    expect(openerOf(tree('<button data-opener="toString"></button>').querySelector("button"))).toBeNull();
  });

  it("is null off any opener, and for a name it doesn't know", () => {
    const root = tree('<button class="app"></button><button data-opener="nonsense"></button>');
    expect(openerOf(root.querySelector(".app"))).toBeNull();
    expect(openerOf(root.querySelector("[data-opener]"))).toBeNull();
    expect(openerOf(null)).toBeNull();
  });
});
