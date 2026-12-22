// Every icon the start-up script leaves out. Code that loads later and draws
// more than that script does imports this first; the script itself must not
// (scripts/icons-used.mjs).
import { addIcons } from "./Icon";
import { MORE } from "./moreIcons";

addIcons(MORE);
