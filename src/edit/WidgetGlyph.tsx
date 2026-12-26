import "../design/allIcons";
import "../widgets/online/icons";
import type { ReactNode } from "react";
import type { WidgetKind } from "../ipc/bindings";
import { Glyph } from "../widgets/local/Glyph";
import { GithubLogo, NetlifyLogo, VercelLogo } from "../widgets/online/logos";
import { GLYPHS } from "./glyphs";
import type { Mark } from "./glyphs";

const LOGOS: Record<Mark, ReactNode> = {
  github: <GithubLogo size={20} />,
  vercel: <VercelLogo size={20} />,
  netlify: <NetlifyLogo size={20} />,
};

/** The glyph a widget's dock tile has, at 20 px. */
export function WidgetGlyph({ kind }: { kind: WidgetKind }) {
  const glyph = GLYPHS[kind] ?? "more-horizontal";
  return typeof glyph === "string" ? <Glyph name={glyph} size={20} /> : LOGOS[glyph.mark];
}
