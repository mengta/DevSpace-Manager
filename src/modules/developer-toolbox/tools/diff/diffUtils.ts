/** Line-based text diff (LCS). Pure functions, local computation. */

export type DiffOp = "equal" | "add" | "remove";

export interface DiffLine {
  op: DiffOp;
  text: string;
  /** 1-based line number in the left (old) input, when applicable. */
  left?: number;
  /** 1-based line number in the right (new) input, when applicable. */
  right?: number;
}

export interface DiffResult {
  lines: DiffLine[];
  added: number;
  removed: number;
}

/** Compute a line diff between two texts using LCS DP. Empty text = 0 lines. */
export function diffLines(left: string, right: string): DiffResult {
  const a = left === "" ? [] : left.split("\n");
  const b = right === "" ? [] : right.split("\n");
  const n = a.length;
  const m = b.length;

  // LCS length table.
  const dp: number[][] = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }

  const lines: DiffLine[] = [];
  let added = 0;
  let removed = 0;
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) {
      lines.push({ op: "equal", text: a[i], left: i + 1, right: j + 1 });
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      lines.push({ op: "remove", text: a[i], left: i + 1 });
      removed++;
      i++;
    } else {
      lines.push({ op: "add", text: b[j], right: j + 1 });
      added++;
      j++;
    }
  }
  while (i < n) {
    lines.push({ op: "remove", text: a[i], left: i + 1 });
    removed++;
    i++;
  }
  while (j < m) {
    lines.push({ op: "add", text: b[j], right: j + 1 });
    added++;
    j++;
  }
  return { lines, added, removed };
}