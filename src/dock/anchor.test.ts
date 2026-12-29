import { expect, it } from "vitest";
import { standIn } from "./anchor";

it("a tile without room stands where the +3 tile is, and any other where it is", () => {
  document.body.innerHTML = '<div><div class="dock-w" id="a"></div><div class="dock-w" id="b" data-dropped=""></div><button class="dock-w dock-more" id="more"></button></div><div id="alone" data-dropped=""></div>';
  const at = (id: string) => {
    const tile = document.getElementById(id);
    return tile && standIn(tile).id;
  };
  expect([at("a"), at("b"), at("alone")]).toEqual(["a", "more", "alone"]);
  document.body.innerHTML = "";
});
