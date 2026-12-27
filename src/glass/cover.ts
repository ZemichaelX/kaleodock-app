/** A place, in px. */
export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** What is drawn there, and how round its corners are. */
export interface Cover extends Box {
  radius: number;
}
