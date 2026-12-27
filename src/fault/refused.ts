import { tellWords } from "./tell";

// A call to the core whose arguments don't fit is refused whole, and the
// page that made it seldom looks: every panel came a second late because no
// "I am drawn" arrived, and the log had no word of it (KD-480). This says it.

/** What Tauri answers: `src/error.rs` and `src/webview/mod.rs` of tauri 2. */
const ARGUMENT = /^invalid args `(\w+)` for command `(\w+)`: (.*)$/s;
const COMMAND = /^Command (\w+) (not allowed by ACL|not found)$/;
/** The rest may hold what was sent, so only a field's name is passed on. */
const FIELD = /missing (?:field `|required key )(\w+)/;

/** The log's names of parts have no underscore (`kaleo_core::fault::part`). */
const named = (command: string) => `call ${command.replaceAll("_", "-")}`;

/** Which call was refused and why, in names alone; null if `reason` is another matter. */
export function refusedCall(reason: unknown): { what: string; why: string } | null {
  if (typeof reason !== "string") return null;
  const [, argument, taker, rest = ""] = ARGUMENT.exec(reason) ?? [];
  if (argument && taker) {
    const field = FIELD.exec(rest)?.[1];
    return { what: named(taker), why: `refused for ${argument}${field ? `, missing ${field}` : ""}` };
  }
  const [, command, why] = COMMAND.exec(reason) ?? [];
  return command && why ? { what: named(command), why } : null;
}

/** Puts every refused call that the page itself doesn't answer for in the log. */
export function tellRefused(page: Pick<Window, "addEventListener">): void {
  page.addEventListener("unhandledrejection", (event) => {
    const refused = refusedCall(event.reason);
    if (refused) tellWords(refused.what, refused.why);
  });
}
