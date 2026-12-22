import { useState } from "react";

/**
 * A reading, and a way to show what the user has just asked for in its
 * place: a press shows at once, and the next reading says what came of it.
 */
export function useAsked<T extends object>(reading: T | null): [T | null, (asked: T) => void] {
  const [asked, setAsked] = useState<{ value: T; over: T | null } | null>(null);
  return [
    asked !== null && asked.over === reading ? asked.value : reading,
    (value) => {
      setAsked({ value, over: reading });
    },
  ];
}
