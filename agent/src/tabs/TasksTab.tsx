import { useEffect, useState } from "react";
import { t } from "@aisana/shared";
import PhIcon from "../ui/PhIcon";
import Segmented from "../ui/Segmented";
import NotesTab from "./NotesTab";
import RemindersTab from "./RemindersTab";

export type TasksFilter = "all" | "notes" | "reminders";

export interface TasksTabProps {
  initialFilter?: TasksFilter;
}

/** T71.3 / T71.3a (D-61): "Tasks" hub — title above filter tabs: All / Notes / Reminders. */
export default function TasksTab({ initialFilter = "all" }: TasksTabProps) {
  const [filter, setFilter] = useState<TasksFilter>(initialFilter);

  useEffect(() => {
    setFilter(initialFilter);
  }, [initialFilter]);

  return (
    <div className="hub-container">
      <div className="hub-head">
        <div className="hub-title-row">
          <PhIcon name="check-square" size={24} className="settings-page-header-icon" />
          <h1 className="settings-page-title">{t("nav.tasks")}</h1>
        </div>
        <div className="hub-bar">
          <Segmented
            aria-label={t("nav.tasks")}
            value={filter}
            options={[
              { value: "all", label: t("tasks.filter_all") },
              { value: "notes", label: t("tasks.filter_notes") },
              { value: "reminders", label: t("tasks.filter_reminders") },
            ]}
            onChange={(val) => setFilter(val as TasksFilter)}
          />
        </div>
      </div>
      <div className="hub-body tasks-combined">
        {(filter === "all" || filter === "reminders") && <RemindersTab />}
        {(filter === "all" || filter === "notes") && <NotesTab />}
      </div>
    </div>
  );
}
