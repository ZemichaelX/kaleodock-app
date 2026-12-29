import { afterEach, describe, expect, it, vi } from "vitest";
import { focusPast, off, takeFocus } from "./focus";

afterEach(() => {
  document.body.replaceChildren();
});

function page(html: string) {
  document.body.innerHTML = html;
  return (id: string) => {
    const one = document.getElementById(id);
    if (!one) throw new Error(id);
    return one;
  };
}

describe("the keyboard's focus", () => {
  it("a button that is off keeps it and takes no press", () => {
    const press = vi.fn();
    expect(off(true, press)).toEqual({ "aria-disabled": true, onClick: undefined });
    expect(off(false, press)).toEqual({ "aria-disabled": undefined, onClick: press });
  });

  it("is given only when nothing has it", () => {
    const at = page('<button id="a"></button><button id="b"></button>');
    takeFocus(at("a"));
    expect(document.activeElement).toBe(at("a"));
    takeFocus(at("b"));
    expect(document.activeElement).toBe(at("a"));
    takeFocus(null);
    expect(document.activeElement).toBe(at("a"));
  });

  it("goes past a part that is about to go", () => {
    const at = page(
      '<button id="before"></button><div id="part"><button id="in"></button></div><button disabled></button><button id="after"></button>',
    );
    focusPast(at("part"));
    expect(document.activeElement).toBe(at("after"));
  });

  it("goes to the one before when nothing follows", () => {
    const at = page('<button id="before"></button><div id="part"><button id="in"></button></div>');
    focusPast(at("part"));
    expect(document.activeElement).toBe(at("before"));
  });

  it("goes to the chosen one of a set of radios", () => {
    const at = page(
      '<div id="part"></div><input type="radio" name="scene" id="one"><input type="radio" name="scene" id="two" checked>',
    );
    focusPast(at("part"));
    expect(document.activeElement).toBe(at("two"));
  });
});
