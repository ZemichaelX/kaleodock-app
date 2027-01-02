import { useEffect, useState } from "react";
import { Icon } from "../../design/Icon";
import { apart } from "../apart";
import { Editor, Start } from "./FeedParts";
import type { FeedProps } from "./FeedParts";
import { MOST_LINKS, NOTHING_SAVED, isSaved, linkOf, long, minutesOf } from "./feeds";
import type { Link } from "./feeds";
import { useKept } from "./keep";
import { Chip, Head } from "./parts";

/** How long an article that was opened can be put back with one press. */
const BACK_MS = 20_000;

/**
 * Read later (Figma 331:36765): links the user pastes in, oldest first. An
 * article that is opened leaves the list. The list stays on this PC; each
 * page is read once, for its title and its length.
 */
export function ReadLaterWidget({ id, size, core, takeKeyboard }: FeedProps) {
  const [{ links }, change] = useKept(id, isSaved, NOTHING_SAVED);
  const [editing, setEditing] = useState(false);
  const [opened, setOpened] = useState<{ link: Link; place: number } | null>(null);
  useEffect(() => {
    if (!opened) return undefined;
    const timer = window.setTimeout(() => {
      setOpened(null);
    }, BACK_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [opened]);

  // Those saved while offline: their pages are asked once more, now and
  // when Windows is back on the network.
  const bare = links
    .filter((link) => link.bare)
    .map((link) => link.url)
    .join("\n");
  useEffect(() => {
    if (bare === "") return undefined;
    let live = true;
    const ask = () => {
      for (const url of bare.split("\n")) {
        void core
          .page(url)
          .catch(() => null)
          .then((page) => {
            if (!live || page?.title == null) return;
            const known = { ...linkOf(page), url };
            change((now) => ({ links: now.links.map((link) => (link.url === url ? known : link)) }));
          });
      }
    };
    const online = () => {
      ask();
    };
    ask();
    window.addEventListener("online", online);
    return () => {
      live = false;
      window.removeEventListener("online", online);
    };
  }, [bare, core, change]);

  const edit = () => {
    setEditing(true);
  };
  if (editing) {
    return (
      <Editor
        size={size}
        head={<span className="kd-w-label">{size === "S" ? "Links" : "Your links"}</span>}
        field="Address of an article"
        items={links.map(({ url, title, minutes }) => ({
          key: url,
          title,
          address: url,
          note: minutes === null ? null : long(minutes),
        }))}
        add={async (address) => {
          if (links.length >= MOST_LINKS) return { wrong: `${String(MOST_LINKS)} is the most. Remove one first.` };
          const page = await core.page(address).catch(() => null);
          if (!page) return { wrong: "That is not a web address." };
          if (links.some((link) => link.url === page.url)) return { wrong: "That one is saved already." };
          const link = linkOf(page);
          change((now) => ({ links: [...now.links, link] }));
          return { added: link.title };
        }}
        remove={(url) => {
          change((now) => ({ links: now.links.filter((link) => link.url !== url) }));
        }}
        onDone={() => {
          setEditing(false);
        }}
        takeKeyboard={takeKeyboard}
      />
    );
  }

  const putBack = opened && (
    <button
      type="button"
      className="kd-on-again kd-w-caption"
      onClick={() => {
        // Added by hand again in the meantime, or put back on another card: once is enough (KD-680).
        change((now) => ({
          links: now.links.some((link) => link.url === opened.link.url) ? now.links : now.links.toSpliced(opened.place, 0, opened.link),
        }));
        setOpened(null);
      }}
    >
      {size === "S" ? "Put it back" : "Opened. Put it back"}
    </button>
  );
  const [next, ...others] = links;
  if (!next && !opened) {
    return (
      <Start
        size={size}
        icon="bookmark"
        head="Read later"
        title="Save an article"
        words={[
          "Keep articles for a quiet hour.",
          "Copy an article's address in your browser and paste it here. The list stays on this PC.",
        ]}
        button="Add a link"
        onStart={edit}
      />
    );
  }
  const open = (link: Link) => () => {
    core.open(link.url);
    setOpened({ link, place: links.indexOf(link) });
    change((now) => ({ links: now.links.filter(({ url }) => url !== link.url) }));
  };
  const saved = `${String(links.length)} saved`;
  const head = (
    <Head
      mark={<Icon name="bookmark" size={16} />}
      label="Read later"
      opens="Add a link, or change the list"
      onOpen={edit}
    >
      {size !== "S" && <Chip>{saved}</Chip>}
    </Head>
  );
  const byline = ({ site, minutes }: Link) => (minutes === null ? apart(site) : `${apart(site)}, ${long(minutes)} read`);
  const all = minutesOf(links);
  if (size === "S") {
    return (
      <div className="kd-on" data-size={size}>
        {head}
        <span className="kd-on-beside kd-on-base">
          <span className="kd-w-display-l">{links.length}</span>
          <span className="kd-w-title kd-on-quiet">saved</span>
        </span>
        <span className="kd-w-caption kd-on-quiet kd-on-last">
          {all === null ? "Kept on this PC" : `About ${long(all)} of reading`}
        </span>
      </div>
    );
  }
  if (size === "M") {
    const rest = minutesOf(others);
    const more =
      others.length === 0
        ? "Nothing after it"
        : `${String(others.length)} more${rest === null ? "" : `, about ${long(rest)}`}`;
    return (
      <div className="kd-on" data-size={size}>
        {head}
        {next ? (
          <div className="kd-on-up-next">
            <span className="kd-on-up-next-text">
              <span className="kd-w-caption kd-on-quiet">Up next</span>
              <span className="kd-w-title kd-on-clip" dir="auto" title={next.title}>
                {next.title}
              </span>
              <span className="kd-w-caption kd-on-quiet kd-on-clip">
                {byline(next)}
              </span>
            </span>
            <button type="button" className="kd-wbtn kd-w-title" data-primary="" onClick={open(next)}>
              Read
            </button>
          </div>
        ) : (
          <span className="kd-w-label kd-on-wrap">That was the last one.</span>
        )}
        <span className="kd-on-foot kd-on-last">
          {putBack ?? <span className="kd-w-caption kd-on-quiet">{more}</span>}
        </span>
      </div>
    );
  }
  return (
    <div className="kd-on" data-size={size}>
      {head}
      {next ? (
        <div className="kd-on-stories" data-size={size} data-plain="">
          {links.map((link) => (
            <button
              key={link.url}
              type="button"
              className="kd-on-story"
              title={link.title}
              aria-label={`${link.title}. ${byline(link)}`}
              onClick={open(link)}
            >
              <span className="kd-on-row-text">
                <span className="kd-w-label kd-on-clip kd-on-ink" dir="auto">{link.title}</span>
                <span className="kd-w-caption kd-on-clip">{link.site}</span>
              </span>
              {link.minutes !== null && <span className="kd-w-label">{long(link.minutes)}</span>}
            </button>
          ))}
        </div>
      ) : (
        <span className="kd-w-label kd-on-wrap">That was the last one.</span>
      )}
      <div className="kd-on-foot kd-on-last">
        {putBack ?? (
          <span className="kd-w-caption kd-on-quiet">
            {all === null ? "Kept on this PC" : `About ${long(all)} in all`}
          </span>
        )}
        {next && (
          <button type="button" className="kd-wbtn kd-w-title" data-primary="" onClick={open(next)}>
            Open next
          </button>
        )}
      </div>
    </div>
  );
}
