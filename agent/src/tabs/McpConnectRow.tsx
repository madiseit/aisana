import { useState } from "react";
import { t } from "@aisana/shared";
import Button from "../ui/Button";
import Disclosure from "../ui/Disclosure";

export interface McpConnectRowProps {
  configExample: string;
  defaultOpen?: boolean;
}

/**
 * T73.2 Stage A: quiet collapsible row under Settings -> Links to connect an external agent via MCP.
 * Displays explicit placeholder URL/token only; no real credentials or IPC calls.
 */
export default function McpConnectRow({ configExample, defaultOpen = false }: McpConnectRowProps) {
  const [copied, setCopied] = useState(false);

  const handleCopy = () => {
    const done = () => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    };
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(configExample).then(done, (err) => {
        console.warn("Failed to copy MCP config:", err);
      });
    }
  };

  return (
    <div className="smart-mcp-wrap">
      <Disclosure title={t("smart.mcp_title")} defaultOpen={defaultOpen} className="smart-mcp-disclosure">
        <div className="smart-mcp-body">
          <p className="smart-mcp-desc">{t("smart.mcp_desc")}</p>
          <pre className="smart-mcp-code" tabIndex={0}>
            <code>{configExample}</code>
          </pre>
          <div className="smart-mcp-actions">
            <Button variant="secondary" onClick={handleCopy}>
              {copied ? t("common.copied") : t("common.copy")}
            </Button>
          </div>
        </div>
      </Disclosure>
    </div>
  );
}
