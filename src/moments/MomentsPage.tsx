import { useEffect, useState } from "react";
import { PageHead } from "../settings/controls";
import { tauriMomentsCore, type MomentsCore } from "./core";
import {
  DEFAULT_SWITCHES,
  SmartMoments,
  type MomentSwitches,
} from "./SmartMoments";

/**
 * Settings > Smart moments: the card, with the switches as the core keeps
 * them. It reads them when it opens and saves each change at once. Until
 * they are read the card shows every moment off, which is how they start,
 * and takes no change, so a click cannot write over what is saved.
 */
export function MomentsPage({
  moments = tauriMomentsCore,
}: {
  moments?: MomentsCore;
}) {
  const [switches, setSwitches] = useState<MomentSwitches>(DEFAULT_SWITCHES);
  const [calendar, setCalendar] = useState(false);
  const [hour12, setHour12] = useState(false);
  const [read, setRead] = useState(false);

  useEffect(() => {
    let here = true;
    void moments
      .read()
      .then((view) => {
        if (!here) return;
        setSwitches(view.switches);
        setCalendar(view.calendar);
        setHour12(view.hour12 ?? false);
        setRead(true);
      })
      .catch(() => undefined);
    return () => {
      here = false;
    };
  }, [moments]);

  return (
    <>
      {/* The page's own heading, as every Settings page has; the card below is Figma's (476:30609). */}
      <PageHead title="Smart moments" text="What Kaleo Dock does on its own." />
      <SmartMoments
        value={switches}
        calendar={calendar}
        hour12={hour12}
        onChange={(next) => {
          if (!read) return;
          setSwitches(next);
          moments.save(next);
        }}
      />
    </>
  );
}

/** The page as the Settings sidebar mounts it: with the app's own core. */
export function SmartMomentsPage() {
  return <MomentsPage />;
}
