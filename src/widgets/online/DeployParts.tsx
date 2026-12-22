// What the two deploy widgets draw alike.
import { useCallback, useState } from "react";
import type { ReactNode } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Connected } from "./Connect";
import type { ServiceLook } from "./Connect";
import { useOnline } from "./core";
import { stageTone, stageWords, useDeploys } from "./deploys";
import type { Deploy, DeploysCore, Site } from "./deploys";
import { Choices, Head, Quiet } from "./parts";
import { missing } from "./words";

export interface DeployFaceProps<Core> {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Core;
  /** For tests and the design shots. */
  now?: number | undefined;
}

/** A deploy's stage as a dot: green, red, amber while it runs. */
export function StageDot({ deploy }: { deploy: Deploy }) {
  return <span className="kd-on-stage" data-tone={stageTone(deploy)} />;
}

/** A name and what follows it. A long name is cut, never its end. */
export function Ends({ text, end, small }: { text: string; end?: string | undefined; small?: boolean }) {
  return (
    <span className={small ? "kd-on-ends kd-w-caption" : "kd-on-ends kd-w-label"}>
      <span className="kd-on-clip">{text}</span>
      {end !== undefined && <span>{end}</span>}
    </span>
  );
}

function SiteList({ core, look, plural, picked, onPick }: {
  core: DeploysCore;
  look: ServiceLook;
  plural: string;
  picked: Site | null;
  onPick: (site: Site) => void;
}) {
  const sites = useOnline(core.sites, core.backOnline);
  if (!sites?.value) return <span className="kd-w-label kd-on-wrap">{missing(look.name, sites)}</span>;
  if (sites.value.length === 0) return <span className="kd-w-label kd-on-wrap">{`No ${plural} here yet.`}</span>;
  return (
    <Choices
      label={plural}
      items={sites.value}
      keyOf={(site) => site.id}
      nameOf={(site) => site.name}
      picked={picked?.id}
      onPick={onPick}
    />
  );
}

/**
 * A deploy widget around its deploys: the list of projects behind its
 * heading, and what it says while there is nothing to show.
 */
export function DeployFrame({
  id,
  size,
  core,
  look,
  noun,
  openAccount,
  children,
}: {
  id: number;
  size: WidgetSize;
  core: DeploysCore & { disconnect: () => void };
  look: ServiceLook;
  /** "project" at Vercel, "site" at Netlify. */
  noun: string;
  openAccount: () => void;
  children: (shown: {
    deploys: readonly Deploy[];
    reading: NonNullable<ReturnType<typeof useDeploys>["reading"]>;
    head: (chip?: ReactNode) => ReactNode;
  }) => ReactNode;
}) {
  const { site, sites, reading, change } = useDeploys(id, core, true);
  const [picking, setPicking] = useState(false);
  const done = useCallback(() => {
    setPicking(false);
  }, []);
  if (picking) {
    return (
      <Connected core={core} look={look} size={size} onDone={done}>
        <SiteList
          core={core}
          look={look}
          plural={`${noun}s`}
          picked={site}
          onPick={(next) => {
            change(() => next);
            done();
          }}
        />
      </Connected>
    );
  }
  const head = (chip?: ReactNode) => (
    <Head
      mark={look.logo(16)}
      label={site?.name ?? look.name}
      name={site ? `${look.name}, ${site.name}` : look.name}
      opens={site ? `Choose another ${noun}` : `Your ${look.name} account`}
      onOpen={() => {
        if (site) setPicking(true);
        else openAccount();
      }}
    >
      {chip}
    </Head>
  );
  const gone = reading?.health === "missing";
  if (!site || !reading?.value || gone || reading.value.length === 0) {
    return (
      <Quiet size={size} head={head()}>
        {!site
          ? sites?.value
            ? `No ${noun}s in this account yet.`
            : missing(look.name, sites)
          : gone
            ? size === "S"
              ? "Gone, or not yours to see."
              : `${site.name} is gone, or this account can't see it. Press its name to pick another.`
            : reading?.value
              ? "No deploys yet."
              : missing(look.name, reading)}
      </Quiet>
    );
  }
  return children({ deploys: reading.value, reading, head });
}

/** One deploy in a list: a press opens its page, or its logs when it has none. */
export function DeployRow({
  core,
  deploy,
  title,
  text,
  told = false,
  end,
}: {
  core: DeploysCore;
  deploy: Deploy;
  title: string;
  text: string;
  /** Whether `text` already says how it went. */
  told?: boolean;
  end?: string;
}) {
  const to = deploy.url ?? deploy.logs;
  return (
    <button
      type="button"
      className="kd-on-deploy"
      disabled={to === null}
      aria-label={[title, text, told ? null : stageWords(deploy), end].filter(Boolean).join(", ")}
      onClick={() => {
        if (to !== null) core.open(to);
      }}
    >
      <StageDot deploy={deploy} />
      <span className="kd-on-deploy-text">
        <span className="kd-w-title kd-on-clip">{title}</span>
        <span className="kd-w-caption kd-on-clip">{text}</span>
      </span>
      {end !== undefined && <span className="kd-w-label">{end}</span>}
    </button>
  );
}
