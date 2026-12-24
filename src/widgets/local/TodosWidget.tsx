import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Glyph } from "./Glyph";
import { Bar, Chip, Field, Form, Head, Tabs, TextButton, Well } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import type { Todo, Todos } from "./todos";
import { dayOf, drop, dueOf, forToday, kept, nextUp, pressing, shown, tick, todoStore, undone, write } from "./todos";
import { dateField, dayMonth, daysBetween, midnight, weekday } from "./when";

interface TodosWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  todos?: Todos;
  now?: number;
}

function dueText(todo: Todo, locale: string, now: number): string {
  const day = todo.due === null ? null : dayOf(todo.due);
  if (day === null) return "";
  const days = daysBetween(now, day);
  if (days < 0) return "Overdue";
  if (days === 0) return "Today";
  if (days === 1) return "Tomorrow";
  return days < 7 ? weekday(locale, day, "short") : dayMonth(locale, day);
}

function Editor({ was, takeKeyboard, onSave, onCancel, onRemove }: {
  was: Todo | undefined;
  takeKeyboard: () => void;
  onSave: (text: string, due: string | null) => void;
  onCancel: () => void;
  onRemove: () => void;
}) {
  const [text, setText] = useState(was?.text ?? "");
  const [due, setDue] = useState(was?.due ?? "");
  return (
    <Form
      save={was ? "Save" : "Add"}
      ready={text.trim() !== ""}
      takeKeyboard={takeKeyboard}
      onSave={() => {
        onSave(text, dayOf(due) === null ? null : due);
      }}
      onCancel={onCancel}
      onRemove={was ? onRemove : undefined}
    >
      <Field label="To do" value={text} onChange={setText} most={120} autoFocus />
      <span className="kl-fields">
        <Field type="date" label="Due, if there is a day" value={due} onChange={setDue} />
      </span>
    </Form>
  );
}

/** One to-do: its box ticks it, its words open it. */
function Row({ todo, look, locale, now, onTick, onOpen }: { todo: Todo; look: "short" | "full"; locale: string; now: number; onTick: () => void; onOpen: () => void }) {
  const done = todo.doneAt !== null;
  const due = dueOf(todo, now);
  const day = look === "full" && due !== null && !done ? dueText(todo, locale, now) : null;
  return (
    <span className="kl-todo" role="listitem" aria-label={day === null ? todo.text : `${todo.text}, ${day}`} data-done={done ? "" : undefined} data-look={look}>
      <button type="button" role="checkbox" className="kl-plain kl-box" aria-checked={done} aria-label={todo.text} onClick={onTick}>
        <Glyph name={done ? "checkbox" : "checkbox-blank"} size={16} />
      </button>
      <button type="button" className="kl-plain kl-cut kd-w-body kl-todo-text" dir="auto" title={todo.text} aria-label={`Change ${todo.text}`} onClick={onOpen}>
        {todo.text}
      </button>
      {day === null ? null : (
        <Chip icon="calendar" accent={due !== "later"}>
          {day}
        </Chip>
      )}
    </span>
  );
}

/** What the day chip beside a new to-do goes through. */
const DAYS = ["No day", "Today", "Tomorrow"] as const;

function QuickAdd({ now, takeKeyboard, onAdd }: { now: number; takeKeyboard: () => void; onAdd: (text: string, due: string | null) => void }) {
  const [text, setText] = useState("");
  const [day, setDay] = useState(0);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        onAdd(text, day === 0 ? null : dateField(midnight(now, day - 1)));
        setText("");
        setDay(0);
      }}
    >
      <Well className="kl-add">
        <Glyph name="add" size={16} />
        <input
          className="kd-w-body"
          dir="auto"
          aria-label="Add a to-do"
          placeholder="Add a to-do"
          maxLength={120}
          spellCheck={false}
          value={text}
          onFocus={takeKeyboard}
          onChange={(event) => {
            setText(event.target.value);
          }}
        />
        {text.trim() === "" ? null : (
          <button
            type="button"
            className="kd-chip kd-w-label kl-chip-button"
            data-accent={day === 1 ? "" : undefined}
            aria-label={`Due: ${DAYS[day] ?? ""}`}
            onClick={() => {
              setDay((was) => (was + 1) % DAYS.length);
            }}
          >
            <Glyph name="calendar" size={12} />
            {DAYS[day]}
          </button>
        )}
      </Well>
    </form>
  );
}

/**
 * To-dos (Figma 103:1403): S is how many are left and the next, M the next
 * three, L the list with days, progress and a quick add. What is ticked
 * leaves the list the day after.
 */
export function TodosWidget({ size, calendar, takeKeyboard, todos: fixed, now: fixedNow }: TodosWidgetProps) {
  const [saved, set] = useStore(todoStore, 0, fixed);
  // The one being changed, or a new one.
  const [editing, setEditing] = useState<number | "new" | null>(null);
  const [tab, setTab] = useState<"today" | "all">("today");
  // Only days matter, and which were ticked just now.
  const now = useTick(saved.length > 0 ? "minute" : null, fixedNow);
  const { locale } = calendar;
  const all = kept(saved, now);
  const today = forToday(all, now);

  const add = () => {
    setEditing("new");
  };
  if (editing !== null) {
    const was = all.find(({ id }) => id === editing);
    const close = () => {
      setEditing(null);
    };
    return (
      <div className="kl" data-size={size}>
        {size !== "L" ? null : <Head icon="checkbox" title={was ? "Change to-do" : "New to-do"} />}
        <Editor
          key={editing}
          was={was}
          takeKeyboard={takeKeyboard}
          onSave={(text, due) => {
            set((had, at) => write(had, was?.id ?? null, text, due, at));
            close();
          }}
          onCancel={close}
          onRemove={() => {
            if (was) set((had) => drop(had, was.id));
            close();
          }}
        />
      </div>
    );
  }

  const row = (todo: Todo, look: "short" | "full") => (
    <Row
      key={todo.id}
      todo={todo}
      look={look}
      locale={locale}
      now={now}
      onTick={() => {
        set((had, at) => tick(had, todo.id, at));
      }}
      onOpen={() => {
        setEditing(todo.id);
      }}
    />
  );
  const title = (text: string) => (
    <button type="button" className="kl-plain" aria-label={`${text}. Add a to-do`} onClick={add}>
      <Head icon="checkbox" title={text} />
    </button>
  );
  const left = undone(all).length;

  if (size !== "L" && all.length === 0) {
    return (
      <div className="kl" data-size={size}>
        {title("To-dos")}
        <span className="kd-w-title kl-say">Nothing to do yet</span>
        <span className="kl-foot kl-actions">
          <TextButton icon="add" onClick={add}>
            Add a to-do
          </TextButton>
        </span>
      </div>
    );
  }

  if (size === "S") {
    const due = pressing(all, now).length;
    const next = nextUp(all, now);
    return (
      <div className="kl" data-size="S">
        {title("To-dos")}
        <span className="kl-stack">
          <span className="kd-w-display-l kl-digits">{left === 0 ? "Done" : `${String(left)} left`}</span>
          <span className="kd-w-label">{left === 0 ? `${String(all.length)} ticked today` : due === 0 ? "Nothing due today" : `${String(due)} due today`}</span>
        </span>
        {next ? (
          <button
            type="button"
            className="kl-plain kl-foot kl-next kd-w-label kl-ink"
            title={next.text}
            onClick={() => {
              setEditing(next.id);
            }}
          >
            <span>{"Next: "}</span>
            <span className="kl-cut" dir="auto">
              {next.text}
            </span>
          </button>
        ) : null}
      </div>
    );
  }

  const count = (list: Todos) => `${String(list.length - undone(list).length)} of ${String(list.length)} done`;

  if (size === "M") {
    const rows = shown(today, now, 3);
    // The chip counts what is ticked: this is what is still to do.
    const more = undone(today).length - undone(rows).length;
    const later = all.length - today.length;
    return (
      <div className="kl" data-size="M">
        <span className="kl-head">
          {title("Today")}
          <Chip>{count(today)}</Chip>
        </span>
        <span className="kl-stack kl-gap-8 kl-fill" role="list">
          {rows.map((todo) => row(todo, "short"))}
          {rows.length === 0 ? <span className="kd-w-body">Nothing for today</span> : null}
        </span>
        {more + later > 0 ? (
          <span className="kd-w-caption kl-todo-more">{more > 0 ? `+${String(more)} more` : `${String(later)} for later`}</span>
        ) : null}
      </div>
    );
  }

  const list = tab === "today" ? today : all;
  return (
    <div className="kl kl-todos-l" data-size="L">
      <span className="kl-head">
        {title("To-dos")}
        <Tabs
          label="Which to-dos"
          tabs={[
            { key: "today", name: "Today" },
            { key: "all", name: "All" },
          ]}
          picked={tab}
          onPick={setTab}
        />
      </span>
      <span className="kl-stack kl-fill">
        <span className="kl-between kl-fill">
          <span className="kd-w-label">{count(list)}</span>
          <span className="kd-w-title">{`${String(undone(list).length)} left`}</span>
        </span>
        <Bar share={list.length === 0 ? 0 : 1 - undone(list).length / list.length} />
      </span>
      <span className="kl-scroll kl-todo-list" role="list">
        {list.map((todo) => row(todo, "full"))}
        {list.length === 0 ? <span className="kd-w-body kl-quiet">{all.length === 0 ? "Nothing to do yet. Add the first one below." : "Nothing for today"}</span> : null}
      </span>
      <QuickAdd
        now={now}
        takeKeyboard={takeKeyboard}
        onAdd={(text, due) => {
          set((had, at) => write(had, null, text, due, at));
        }}
      />
    </div>
  );
}
