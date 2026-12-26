// The shape that covers a desktop icon's name behind a widget's text (KD-462,
// styles/legible.css `data-backed`). It is made from what the widget draws:
// lines that stand near each other share one, and what lies beside them stays
// clear. One per tone, as a filter can't see the element it is put on.

/** How far the shape reaches past the letters, in px. */
const REACH = 7;
/**
 * Lines closer than twice this share a shape. The filter's room round the
 * widget, 20%, is 33 px at the smallest and has to hold both.
 */
const NEAR = 18;
/** How round its corners are: a blur this wide, cut off again at its middle. */
const ROUND = 5;

const filter = (tone: "light" | "dark") => `
  <filter id="kd-cover-${tone}" data-tone="${tone}" x="-20%" y="-20%" width="140%" height="140%" color-interpolation-filters="sRGB">
    <feMorphology in="SourceAlpha" operator="dilate" radius="${String(REACH + NEAR)}" />
    <feMorphology operator="erode" radius="${String(NEAR)}" />
    <feGaussianBlur stdDeviation="${String(ROUND)}" />
    <feComponentTransfer><feFuncA type="linear" slope="6" intercept="-2.2" /></feComponentTransfer>
    <feGaussianBlur stdDeviation="1" result="shape" />
    <feFlood style="flood-color: var(--kd-cover)" />
    <feComposite in2="shape" operator="in" />
    <feMerge><feMergeNode /><feMergeNode in="SourceGraphic" /></feMerge>
  </filter>`;

/** Puts the shapes into the page, once. */
export function addCovers(page: Document = document): void {
  if (page.getElementById("kd-covers")) return;
  const holder = page.createElement("div");
  holder.id = "kd-covers";
  holder.setAttribute("aria-hidden", "true");
  holder.style.cssText = "position: absolute; width: 0; height: 0; overflow: hidden";
  holder.innerHTML = `<svg width="0" height="0">${filter("light")}${filter("dark")}</svg>`;
  page.body.append(holder);
}
