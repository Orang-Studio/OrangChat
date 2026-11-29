import type { ReactNode } from "react";
import { emojiSpans } from "@orangchat/shared";

export function highlightEmoji(
  content: string,
  known: (name: string) => boolean,
): ReactNode[] {
  const nodes: ReactNode[] = [];
  let last = 0;
  for (const span of emojiSpans(content, known)) {
    if (span.start > last) nodes.push(content.slice(last, span.start));
    nodes.push(
      <span key={span.start} className="text-primary">
        {content.slice(span.start, span.end)}
      </span>,
    );
    last = span.end;
  }
  nodes.push(`${content.slice(last)}\n`);
  return nodes;
}