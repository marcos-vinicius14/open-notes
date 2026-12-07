import * as stylex from "@stylexjs/stylex";
import { tokens } from "../styles/tokens.stylex";

interface OpenNotesMarkProps {
  size?: number;
}

const styles = stylex.create({
  svg: {
    display: "inline-block",
    flexShrink: 0,
  },
  page: {
    fill: tokens.accent,
  },
  fold: {
    fill: tokens.sun,
  },
  lines: {
    fill: tokens.leaf,
  },
});

/** Minimal geometric open-note mark (page, folded corner, and note lines) using active theme tokens. */
export function OpenNotesMark({ size = 24 }: OpenNotesMarkProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      aria-hidden="true"
      {...stylex.props(styles.svg)}
    >
      {/* Note page */}
      <path
        d="M7 4.5C7 3.67 7.67 3 8.5 3H19L25 9V27.5C25 28.33 24.33 29 23.5 29H8.5C7.67 29 7 28.33 7 27.5V4.5Z"
        {...stylex.props(styles.page)}
      />
      {/* Folded corner */}
      <path
        d="M19 3L25 9H20.5C19.67 9 19 8.33 19 7.5V3Z"
        {...stylex.props(styles.fold)}
      />
      {/* Subtle note lines */}
      <rect
        x="10.5"
        y="13.5"
        width="11"
        height="2.2"
        rx="1.1"
        {...stylex.props(styles.lines)}
      />
      <rect
        x="10.5"
        y="18.2"
        width="8.5"
        height="2.2"
        rx="1.1"
        {...stylex.props(styles.lines)}
      />
      <rect
        x="10.5"
        y="22.9"
        width="6"
        height="2.2"
        rx="1.1"
        {...stylex.props(styles.lines)}
      />
    </svg>
  );
}
