import { fromMarkdown } from "mdast-util-from-markdown";
import { gfmFromMarkdown } from "mdast-util-gfm";
import { gfm } from "micromark-extension-gfm";
import type { Definition, PhrasingContent, RootContent } from "mdast";
import { parseMentions } from "./mentions.tsx";
import type { MentionCandidate } from "./mentions.tsx";

export type InlineNode =
  | { type: "text" | "code"; value: string }
  | { type: "break" }
  | { type: "bold" | "italic" | "strike" | "underline"; children: readonly InlineNode[] }
  | { type: "link"; href: string; children: readonly InlineNode[] }
  | { type: "mention"; id: string | null; name: string };

export type BlockNode =
  | { type: "paragraph"; children: readonly InlineNode[] }
  | { type: "heading"; level: number; children: readonly InlineNode[] }
  | { type: "codeBlock"; lang: string | null; code: string }
  | {
      type: "list";
      ordered: boolean;
      start?: number;
      items: readonly { checked?: boolean; blocks: readonly BlockNode[] }[];
    }
  | { type: "table"; rows: readonly (readonly (readonly InlineNode[])[])[] }
  | { type: "rule" }
  | { type: "blockquote"; children: readonly BlockNode[] };

/** Keep markup as data. In particular, HTML emitted by a bot remains literal text. */
export function parseMarkdown(source: string): BlockNode[] {
  const root = fromMarkdown(source, { extensions: [gfm()], mdastExtensions: [gfmFromMarkdown()] });
  const definitions = new Map<string, Definition>();
  function collect(node: RootContent) {
    if (node.type === "definition" && !definitions.has(node.identifier))
      definitions.set(node.identifier, node);
    if ("children" in node) node.children.forEach(collect);
  }
  root.children.forEach(collect);
  function literal(node: RootContent) {
    return source.slice(node.position?.start.offset, node.position?.end.offset);
  }
  function inline(node: PhrasingContent): InlineNode[] {
    switch (node.type) {
      case "text":
        return node.value
          .split(/\r?\n/)
          .flatMap((value, index): InlineNode[] =>
            index ? [{ type: "break" }, { type: "text", value }] : [{ type: "text", value }],
          );
      case "break":
        return [{ type: "break" }];
      case "inlineCode":
        return [{ type: "code", value: node.value }];
      case "emphasis":
      case "strong":
      case "delete":
        return [
          {
            type: node.type === "strong" ? "bold" : node.type === "emphasis" ? "italic" : "strike",
            children: node.children.flatMap(inline),
          },
        ];
      case "link":
        return [{ type: "link", href: node.url, children: node.children.flatMap(inline) }];
      case "linkReference": {
        const definition = definitions.get(node.identifier);
        if (definition)
          return [{ type: "link", href: definition.url, children: node.children.flatMap(inline) }];
        break;
      }
    }
    return [{ type: "text", value: literal(node) }];
  }
  function block(node: RootContent): BlockNode[] {
    switch (node.type) {
      case "paragraph":
        return [{ type: "paragraph", children: node.children.flatMap(inline) }];
      case "heading":
        return [{ type: "heading", level: node.depth, children: node.children.flatMap(inline) }];
      case "code":
        return [{ type: "codeBlock", lang: node.lang ?? null, code: node.value }];
      case "thematicBreak":
        return [{ type: "rule" }];
      case "blockquote":
        return [{ type: "blockquote", children: node.children.flatMap(block) }];
      case "list":
        return [
          {
            type: "list",
            ordered: !!node.ordered,
            start: node.start ?? undefined,
            items: node.children.map((item) => ({
              checked: item.checked ?? undefined,
              blocks: item.children.flatMap(block),
            })),
          },
        ];
      case "table":
        return [
          {
            type: "table",
            rows: node.children.map((row) =>
              row.children.map((cell) => cell.children.flatMap(inline)),
            ),
          },
        ];
      case "definition":
        return [];
      default:
        return [{ type: "paragraph", children: [{ type: "text", value: literal(node) }] }];
    }
  }
  return root.children.flatMap(block);
}

export function expandMentions(
  nodes: readonly InlineNode[],
  members: readonly MentionCandidate[],
): InlineNode[] {
  return nodes.flatMap((node): InlineNode[] => {
    if (node.type === "text") return parseMentions(node.value, members);
    if ("children" in node) return [{ ...node, children: expandMentions(node.children, members) }];
    return [node];
  });
}

export function expandMentionsInBlocks(
  blocks: readonly BlockNode[],
  members: readonly MentionCandidate[],
): BlockNode[] {
  return blocks.map((node): BlockNode => {
    switch (node.type) {
      case "paragraph":
      case "heading":
        return { ...node, children: expandMentions(node.children, members) };
      case "list":
        return {
          ...node,
          items: node.items.map((item) => ({
            ...item,
            blocks: expandMentionsInBlocks(item.blocks, members),
          })),
        };
      case "table":
        return {
          ...node,
          rows: node.rows.map((row) => row.map((cell) => expandMentions(cell, members))),
        };
      case "blockquote":
        return { ...node, children: expandMentionsInBlocks(node.children, members) };
      default:
        return node;
    }
  });
}

export function isSafeLinkHref(href: string): boolean {
  return /^(https?:|mailto:)/i.test(href.trim());
}
