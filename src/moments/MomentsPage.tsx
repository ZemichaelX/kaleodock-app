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
      {/* The heading of the card in Figma (476:30609) is the page's own here, as on every Settings page. */}
      <PageHead
        title="Smart moments"
        text="Small things Kaleo Dock does for you. Each one tells you in a notification, never on the Island, and has its own switch."
      />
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
