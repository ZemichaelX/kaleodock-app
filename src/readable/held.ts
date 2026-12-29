// The pointer over a thing, a press on it and the keyboard on it: no script
// can put a page in those states, so every rule for them in the app's styles
// also answers to an attribute here, which one can set.

/** What a rule asks, and the word for it in `data-is`. */
const ASKS: readonly (readonly [RegExp, string])[] = [
  [/:hover\b/g, "hover"],
  [/:focus-within\b/g, "within"],
  [/:focus(?:-visible)?\b(?!-)/g, "focus"],
  [/:active\b/g, "press"],
];

const told = (selector: string) => ASKS.reduce((css, [asks, is]) => css.replaceAll(asks, `[data-is~="${is}"]`), selector);

/** A selector list, cut at its own commas. */
const list = (selector: string) => selector.split(/,(?![^(]*\))/).map((one) => one.trim());

/** What wears the state in a selector: everything up to the end of the part that asks for it. */
function wearers(selector: string, state: string): string[] {
  const mark = `[data-is~="${state}"]`;
  return list(selector).flatMap((one) => {
    const at = one.indexOf(mark);
    if (at < 0 || (one.slice(0, at).match(/\(/g)?.length ?? 0) > (one.slice(0, at).match(/\)/g)?.length ?? 0)) return [];
    const rest = /^(?:[^\s>+~(]|\([^)]*\))*/.exec(one.slice(at + mark.length))?.[0] ?? "";
    return [(one.slice(0, at) + rest).replace(/::[\w-]+$/, "").replace(/(^|[\s>+~])$/, "$1*")];
  });
}

/** The states a pointer and a keyboard give, each with the selectors of what has a look of its own in it. */
export function heldStates(): ReadonlyMap<string, string> {
  const found = new Map<string, Set<string>>([["hover", new Set()], ["focus", new Set()], ["press", new Set()]]);
  const through = (rules: CSSRuleList) => {
    for (const rule of rules) {
      if (rule instanceof CSSStyleRule) {
        const now = told(rule.selectorText);
        if (now !== rule.selectorText) {
          rule.selectorText = `${rule.selectorText}, ${now}`;
          for (const [state, those] of found) for (const one of wearers(now, state)) those.add(one);
        }
      }
      if ("cssRules" in rule) through(rule.cssRules as CSSRuleList);
    }
  };
  for (const sheet of document.styleSheets) through(sheet.cssRules);
  return new Map([...found].map(([state, those]) => [state, [...those].join(", ")]));
}

/** Puts `element` in `state`, and says how to take it out again. */
export function hold(element: Element, state: string, surface: Element): () => void {
  // The pointer over a thing is over all that holds it, and so is a press.
  const around: Element[] = [];
  for (let at = element.parentElement; at && at !== surface.parentElement; at = at.parentElement) around.push(at);
  const set = (one: Element, is: string) => {
    one.setAttribute("data-is", is);
  };
  set(element, state === "press" ? "hover press" : state === "focus" ? "focus within" : state);
  for (const one of around) set(one, state === "press" ? "hover press" : state === "focus" ? "within" : state);
  // Ours, where the page itself says it.
  const own = state === "focus" ? null : `data-${state}`;
  if (own && !element.hasAttribute(own)) element.setAttribute(own, "");
  else if (own) around.unshift(element);
  return () => {
    for (const one of [element, ...around]) one.removeAttribute("data-is");
    if (own && !around.includes(element)) element.removeAttribute(own);
  };
}
