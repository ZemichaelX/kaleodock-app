import { Component, useEffect } from "react";
import type { ReactNode } from "react";
import { tellFault } from "./tell";

interface Props {
  /** What this is, for the log: "cpu widget S". */
  what: string;
  /** Tried again when this changes: a new reading may well be drawn. Keep it the same object otherwise. */
  again?: unknown;
  /** What stands there instead. `times`: how often it failed since it last changed. */
  instead: (retry: () => void, times: number) => ReactNode;
  children: ReactNode;
}

interface State {
  failed: boolean;
  times: number;
  again: unknown;
}

/**
 * Keeps a fault in one part from taking the rest of its page along: without
 * one of these around it, React empties the whole window. The log says which
 * part it was and why.
 */
export class Guard extends Component<Props, State> {
  override state: State = { failed: false, times: 0, again: this.props.again };

  static getDerivedStateFromProps({ again }: Props, state: State): Partial<State> | null {
    return Object.is(again, state.again) ? null : { failed: false, times: 0, again };
  }

  static getDerivedStateFromError(): Partial<State> {
    return { failed: true };
  }

  override componentDidCatch(error: unknown) {
    this.setState(({ times }) => ({ times: times + 1 }));
    tellFault(this.props.what, error);
  }

  readonly retry = () => {
    this.setState({ failed: false });
  };

  override render() {
    return this.state.failed ? this.props.instead(this.retry, this.state.times) : this.props.children;
  }
}

const LONGEST_WAIT = 60_000;

/** Tries again by itself: after a second, then after ever longer, up to a minute. */
export function Later({ retry, times }: { retry: () => void; times: number }) {
  useEffect(() => {
    if (times === 0) return undefined;
    const timer = window.setTimeout(retry, Math.min(LONGEST_WAIT, 1000 * 2 ** (times - 1)));
    return () => {
      window.clearTimeout(timer);
    };
  }, [retry, times]);
  return null;
}

/** Around a whole window, so that it is never empty for good. */
export function PageGuard({ what, children }: { what: string; children: ReactNode }) {
  return (
    <Guard what={what} instead={(retry, times) => <Later retry={retry} times={times} />}>
      {children}
    </Guard>
  );
}
