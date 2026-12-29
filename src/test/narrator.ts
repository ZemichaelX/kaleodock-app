// What Windows' accessibility tree calls a row made of several texts: they
// are put together as they come, so "Windows Explorer" and "131 MB" side by
// side read as "Windows Explorer131 MB" unless something stands between.

/** The elements that take their name from what is in them. Not table rows: Narrator reads their cells one by one. */
const NAMED = [
  "li",
  "td",
  "th",
  "button",
  "a[href]",
  ...["listitem", "cell", "gridcell", "option", "tab", "button", "link"].map((role) => `[role="${role}"]`),
].join(",");

interface Part {
  text: string;
  /** The text's element, or null for a label. */
  parent: Element | null;
}

function parts(element: Element): Part[] {
  const found: Part[] = [];
  for (const node of element.childNodes) {
    if (node.nodeType === Node.TEXT_NODE) {
      const text = node.textContent ?? "";
      const last = found.at(-1);
      // React writes `{count} min` as two texts of one element: one text to the eye.
      if (last?.parent === element) last.text += text;
      else if (text) found.push({ text, parent: element });
    } else if (node instanceof Element && node.getAttribute("aria-hidden") !== "true") {
      const label = node.getAttribute("aria-label");
      if (label) found.push({ text: label, parent: null });
      else found.push(...parts(node));
    }
  }
  return found;
}

/** Every place under `root` where two texts of one row run together, as Narrator would read them. */
export function runTogether(root: ParentNode): string[] {
  const found: string[] = [];
  for (const element of root.querySelectorAll(NAMED)) {
    if (element.getAttribute("aria-label") || element.getAttribute("aria-labelledby") || element.closest('[aria-hidden="true"]')) continue;
    const said = parts(element);
    said.forEach((part, at) => {
      const before = said[at - 1];
      if (before && /[^\s,.:;(/-]$/u.test(before.text) && /^[\p{L}\p{N}]/u.test(part.text)) found.push(`${before.text}${part.text}`);
    });
  }
  return found;
}
