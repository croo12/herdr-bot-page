import { useState } from "react";
import type { ReactNode } from "react";
import { Check, Copy, WrapText, ChevronDown, ChevronRight } from "lucide-react";
import { useBridge } from "#shared/api/desktop/BridgeContext.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { useToast } from "#shared/ui/Toast.tsx";
import { IconButton } from "#shared/ui/index.tsx";
import {
  expandMentionsInBlocks,
  isSafeLinkHref,
  parseMarkdown,
} from "../../model/conversation/markdown.tsx";
import type { BlockNode, InlineNode } from "../../model/conversation/markdown.tsx";
import type { MentionCandidate } from "../../model/conversation/mentions.tsx";
import { MentionChip } from "./MentionChip.tsx";
import { parseRichTextBlocks } from "../../model/conversation/rich-text.tsx";
import styles from "./MarkdownView.module.css";

const HEADING_TAGS = ["h1", "h2", "h3", "h4", "h5", "h6"] as const;

export interface MarkdownViewProps {
  readonly text: string;
  /** The composer's Tiptap `richText` JSON, when the entry has one (user messages only -- see
   * entry-shapes.tsx#getRichText). When present and parseable it is rendered *instead of* markdown-parsing
   * `text` (the composer doesn't accept markdown input, so there's nothing markdown-specific to lose);
   * otherwise this falls back to `text` exactly as before. */
  readonly richText?: string | null;
  /** The chat's current members (room) or just the bot (DM) -- used to resolve `@Name` text into mention
   * chips (mentions.tsx), and to look up a richText mention's *current* name/avatar by id. */
  readonly members: readonly MentionCandidate[];
}

/** Renders a message body as safe React elements -- never `dangerouslySetInnerHTML` (see markdown.tsx's
 * module doc). Supports this subset: paragraphs, bold/italic, inline code, fenced
 * code blocks (with a "Copy code" button), ordered/unordered lists, links (external-only, `http(s)`/
 * `mailto` scheme-checked), blockquotes, and `@mention` chips -- from either plain markdown text or the
 * composer's rich-text JSON (rich-text.tsx). */
export function MarkdownView({ text, richText, members }: MarkdownViewProps) {
  const richBlocks = richText != null ? parseRichTextBlocks(richText) : null;
  const blocks = expandMentionsInBlocks(richBlocks ?? parseMarkdown(text), members);
  return (
    <div className={styles["hb-markdown"]}>
      {blocks.map((block, index) => (
        <Block key={index} block={block} />
      ))}
    </div>
  );
}

function Block({ block }: { readonly block: BlockNode }) {
  if (block.type === "paragraph") {
    return (
      <p className={styles["hb-markdown-paragraph"]}>
        <Inline nodes={block.children} />
      </p>
    );
  }
  if (block.type === "heading") {
    const HeadingTag = HEADING_TAGS[Math.min(6, Math.max(1, block.level)) - 1]!;
    return (
      <HeadingTag className={styles["hb-markdown-heading"]}>
        <Inline nodes={block.children} />
      </HeadingTag>
    );
  }
  if (block.type === "codeBlock") return <CodeBlock lang={block.lang} code={block.code} />;
  if (block.type === "rule") return <hr />;
  if (block.type === "table") {
    const [header, ...rows] = block.rows;
    return (
      <div className={styles.table}>
        <table>
          <thead>
            <tr>
              {header?.map((cell, index) => (
                <th scope="col" key={index}>
                  <Inline nodes={cell} />
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, index) => (
              <tr key={index}>
                {header?.map((_, column) => (
                  <td key={column}>
                    <Inline nodes={row[column] ?? []} />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    );
  }
  if (block.type === "list") {
    const ListTag = block.ordered ? "ol" : "ul";
    return (
      <ListTag
        start={block.ordered ? block.start : undefined}
        className={styles["hb-markdown-list"]}
      >
        {block.items.map((item, index) => (
          <li key={index}>
            {item.checked != null && <input type="checkbox" disabled checked={item.checked} />}{" "}
            {item.blocks.map((child, pos) => (
              <Block key={pos} block={child} />
            ))}
          </li>
        ))}
      </ListTag>
    );
  }
  // blockquote
  return (
    <blockquote className={styles["hb-markdown-blockquote"]}>
      {block.children.map((child, index) => (
        <Block key={index} block={child} />
      ))}
    </blockquote>
  );
}

function Inline({ nodes }: { readonly nodes: readonly InlineNode[] }) {
  return (
    <>
      {nodes.map((node, index) => (
        <InlineSpan key={index} node={node} />
      ))}
    </>
  );
}

function InlineSpan({ node }: { readonly node: InlineNode }): ReactNode {
  if (node.type === "text") return node.value;
  if (node.type === "break") return <br />;
  if (node.type === "bold")
    return (
      <strong>
        <Inline nodes={node.children} />
      </strong>
    );
  if (node.type === "italic")
    return (
      <em>
        <Inline nodes={node.children} />
      </em>
    );
  if (node.type === "code")
    return <code className={styles["hb-markdown-inline-code"]}>{node.value}</code>;
  if (node.type === "mention") return <MentionChip id={node.id} name={node.name} />;
  if (node.type === "strike")
    return (
      <del>
        <Inline nodes={node.children} />
      </del>
    );
  if (node.type === "underline")
    return (
      <u>
        <Inline nodes={node.children} />
      </u>
    );
  if (node.type === "link") return <ExternalLink href={node.href} nodes={node.children} />;
  return null;
}

function ExternalLink({
  href,
  nodes,
}: {
  readonly href: string;
  readonly nodes: readonly InlineNode[];
}) {
  const bridge = useBridge();
  if (!isSafeLinkHref(href)) return <Inline nodes={nodes} />;
  return (
    <a
      href={href}
      className={styles["hb-markdown-link"]}
      onClick={(event) => {
        event.preventDefault();
        void bridge.openExternal(href);
      }}
    >
      <Inline nodes={nodes} />
    </a>
  );
}

function CodeBlock({ lang, code }: { readonly lang: string | null; readonly code: string }) {
  const { t } = useT();
  const toast = useToast();
  const [wrapped, setWrapped] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  const [copied, setCopied] = useState(false);

  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch (error) {
      toast.show(String(error));
    }
  }

  return (
    <div className={styles["hb-markdown-codeblock"]}>
      <div className={styles["hb-markdown-codeblock-copy"]}>
        <IconButton
          size="sm"
          aria-label={t("conversation.collapseCode")}
          aria-expanded={!collapsed}
          onClick={() => setCollapsed(!collapsed)}
        >
          {collapsed ? <ChevronRight size={14} /> : <ChevronDown size={14} />}
        </IconButton>
        <span className={styles.language}>{lang ?? t("conversation.code")}</span>
        <IconButton
          size="sm"
          aria-label={t("conversation.wrapCode")}
          aria-pressed={wrapped}
          onClick={() => setWrapped(!wrapped)}
        >
          <WrapText size={14} />
        </IconButton>
        <IconButton size="sm" aria-label={t("conversation.copyCode")} onClick={() => void copy()}>
          {copied ? <Check size={14} /> : <Copy size={14} />}
        </IconButton>
      </div>
      <pre
        hidden={collapsed}
        style={wrapped ? { whiteSpace: "pre-wrap", overflowWrap: "anywhere" } : undefined}
        className={styles["hb-markdown-codeblock-pre"]}
      >
        <code data-lang={lang ?? undefined}>{code}</code>
      </pre>
    </div>
  );
}
