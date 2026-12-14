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

  it("is null off any opener, and for a name it doesn't know", () => {
    const root = tree('<button class="app"></button><button data-opener="nonsense"></button>');
    expect(openerOf(root.querySelector(".app"))).toBeNull();
    expect(openerOf(root.querySelector("[data-opener]"))).toBeNull();
    expect(openerOf(null)).toBeNull();
  });
});
