import { useCallback, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { GlyphButton } from "./local/parts";
import { Keeps } from "./local/saved";
import type { Unsaved } from "./local/saved";

/**
 * A widget's face, and over its foot the one line it says when something in
 * it isn't on the disk yet. The core tries again by itself, and the line
 * goes when it is saved. Closed, it doesn't come back for the same trouble.
 */
export function NotSaved({ id, unsaved, children }: { id: number; unsaved: Unsaved | null; children: ReactNode }) {
  // What several widgets share (the notes, the to-dos) has no widget's number.
  const [keys, setKeys] = useState<readonly string[]>([]);
  const keeps = useCallback((key: string) => {
    setKeys((was) => [...was, key]);
    return () => {
      setKeys((was) => was.filter((_, at) => at !== was.indexOf(key)));
    };
  }, []);
  const own = `.${String(id)}`;
  const mine = useMemo(() => unsaved?.keys.some((key) => key.endsWith(own) || keys.includes(key)) ?? false, [unsaved, own, keys]);
  const [closed, setClosed] = useState(false);
  if (closed && !mine) setClosed(false);
  return (
    <Keeps value={keeps}>
      {children}
      {mine && !closed ? (
        <div className="kd-unsaved">
          <span className="kd-w-caption" role="status">
            Not saved yet. {unsaved?.full ? "The disk is full." : <span data-rest="">Kaleo keeps trying.</span>}
          </span>
          <GlyphButton
            icon="close"
            label="Close"
            onClick={() => {
              setClosed(true);
            }}
          />
        </div>
      ) : null}
    </Keeps>
  );
}
