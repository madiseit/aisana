import { useEffect, useState } from "react";
import { t } from "@aisana/shared";
import { call } from "../ipc";
import Banner from "../ui/Banner";
import Button from "../ui/Button";

/** T77.6: a file of the user could not be read and was kept as `.broken`; said once, with the folder a click away. */
export default function FilesNotice() {
  const [files, setFiles] = useState<string[]>([]);

  useEffect(() => {
    // Also when the window comes back: a file may fail while it was away.
    const look = () => {
      call("take_file_notices").then(
        (more) => {
          if (Array.isArray(more) && more.length > 0) setFiles((had) => [...new Set([...had, ...more])]);
        },
        () => {},
      );
    };
    look();
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, []);

  if (files.length === 0) return null;
  const what = files.map((file) => t(`files.kind.${file.replace(/\.json$/, "")}` as Parameters<typeof t>[0])).join(", ");
  return (
    <Banner kind="warning">
      <span>{t("files.unread", { what })}</span>
      <span className="row">
        <Button onClick={() => void call("open_config_dir")}>{t("m30.notes_open_folder")}</Button>
        <Button onClick={() => setFiles([])}>{t("common.close")}</Button>
      </span>
    </Banner>
  );
}
