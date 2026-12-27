import { useCallback, useEffect, useState } from "react";
import { t, type NoteEntry, type ReminderRow } from "@aisana/shared";
import { formatRepeatLabel } from "@aisana/ui";
import { call } from "../ipc";
import Banner from "../ui/Banner";
import { formatShortDate } from "../ui/formatDate";
import HubHeader from "../ui/HubHeader";
import Segmented from "../ui/Segmented";
import { Group, Row, SettingsEmpty } from "../ui/SettingsGroup";
import { formatReminderLabel, isOverdue } from "../ui/TimePickerPopover";
import { loadNotes } from "./m30Ipc";
import NotesTab from "./NotesTab";
import { ListsView, RemindersView } from "./RemindersTab";
import { loadScheduleOptions, SCHEDULES_ENABLED, type SchedulesTransport } from "./schedulesIpc";
import type { AutomationOptions } from "@aisana/shared";
import SchedulesTab, { type SchedulesTabProps } from "./SchedulesTab";

export type TasksFilter = "all" | "reminders" | "lists" | "notes" | "schedules";

export interface TasksTabProps {
  initialFilter?: TasksFilter;
  /** Hidden in production builds until T75.1 registers the §25 Rust commands. */
  schedulesEnabled?: boolean;
  schedulesProps?: Omit<SchedulesTabProps, "onError"> & { transport?: SchedulesTransport };
}

function isDueTodayOrPast(iso: string): boolean {
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return false;
  const endOfToday = new Date();
  endOfToday.setHours(23, 59, 59, 999);
  return dt.getTime() <= endOfToday.getTime();
}

function AllTasksView({
  onOpenNotes,
  onOpenReminders,
  onError,
}: {
  onOpenNotes: () => void;
  onOpenReminders: () => void;
  onError: (e: unknown) => void;
}) {
  const [reminders, setReminders] = useState<ReminderRow[]>([]);
  const [notes, setNotes] = useState<NoteEntry[]>([]);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    let live = true;
    Promise.all([
      call("reminders_get").catch((e) => {
        if (live) onError(e);
        return [] as ReminderRow[];
      }),
      loadNotes(call).catch(() => [] as NoteEntry[]),
    ]).then(([rems, noteList]) => {
      if (!live) return;
      setReminders(rems.filter((r) => !r.done));
      setNotes(noteList);
      setLoaded(true);
    });
    return () => {
      live = false;
    };
  }, [onError]);

  const todayItems = reminders.filter((r) => isDueTodayOrPast(r.at));
  const laterItems = reminders.filter((r) => !isDueTodayOrPast(r.at));

  if (loaded && todayItems.length === 0 && laterItems.length === 0 && notes.length === 0) {
    return <SettingsEmpty>{t("rem.empty")}</SettingsEmpty>;
  }

  const renderReminderLine = (r: ReminderRow) => {
    const overdue = isOverdue(r.at);
    const repeat = formatRepeatLabel(r.repeat, r.at);
    return (
      <Row
        key={r.id}
        title={
          <button type="button" className="tasks-all-row-btn" onClick={onOpenReminders}>
            <span className="tasks-all-row-title">{r.text}</span>
            <span className="tasks-all-row-meta">
              {overdue && <span className="talk-status-dot" aria-hidden="true" />}
              <span>{formatReminderLabel(r.at)}</span>
              {overdue && (
                <>
                  <span aria-hidden="true">·</span>
                  <span>{t("tasks.overdue")}</span>
                </>
              )}
              {repeat && (
                <>
                  <span aria-hidden="true">·</span>
                  <span>{repeat}</span>
                </>
              )}
            </span>
          </button>
        }
      />
    );
  };

  return (
    <div className="tasks-all-view">
      {todayItems.length > 0 && (
        <section className="tasks-group">
          <div className="tasks-group-label">{t("tasks.group_today")}</div>
          <Group>{todayItems.map(renderReminderLine)}</Group>
        </section>
      )}
      {laterItems.length > 0 && (
        <section className="tasks-group">
          <div className="tasks-group-label">{t("tasks.group_later")}</div>
          <Group>{laterItems.map(renderReminderLine)}</Group>
        </section>
      )}
      {notes.length > 0 && (
        <section className="tasks-group">
          <div className="tasks-group-label">{t("tasks.filter_notes")}</div>
          <p className="tasks-notes-subtitle">{t("m30.notes_subtitle")}</p>
          <Group>
            {notes.map((n) => (
              <Row
                key={n.id}
                title={
                  <button type="button" className="tasks-all-row-btn" onClick={onOpenNotes}>
                    <span className="tasks-all-row-title">{n.title}</span>
                    <span className="tasks-all-row-meta">{formatShortDate(n.date)}</span>
                  </button>
                }
              />
            ))}
          </Group>
        </section>
      )}
    </div>
  );
}

/** T75.4: the tab is shown once the lists of this PC are read; the editor offers only what a step may name. */
function SchedulesView({ onError }: { onError: (e: unknown) => void }) {
  const [options, setOptions] = useState<AutomationOptions | null>(null);
  useEffect(() => {
    let gone = false;
    loadScheduleOptions()
      .then((o) => !gone && setOptions(o))
      .catch((e) => {
        if (gone) return;
        onError(e);
        setOptions({ apps: [], modes: [], audio: [], calendar: false });
      });
    return () => {
      gone = true;
    };
  }, [onError]);
  if (!options) return null;
  return (
    <SchedulesTab
      onError={onError}
      initialApps={options.apps}
      initialModes={options.modes}
      initialAudioDevices={options.audio}
      initialCalendarConnected={options.calendar}
    />
  );
}

/** T71.3 / T71.3a / T71.4c (D-61, §14): "Tasks" hub — one header, one row of borderless tabs, unified "All" list. */
export default function TasksTab({
  initialFilter = "all",
  schedulesEnabled = SCHEDULES_ENABLED,
  schedulesProps,
}: TasksTabProps) {
  const safeInitial = initialFilter === "schedules" && !schedulesEnabled ? "all" : initialFilter;
  const [filter, setFilter] = useState<TasksFilter>(safeInitial);
  const [error, setError] = useState<string | null>(null);
  const onError = useCallback((e: unknown) => setError(String(e)), []);

  useEffect(() => {
    setFilter(initialFilter === "schedules" && !schedulesEnabled ? "all" : initialFilter);
  }, [initialFilter, schedulesEnabled]);

  const tabOptions = [
    { value: "all", label: t("tasks.filter_all") },
    { value: "reminders", label: t("tasks.filter_reminders") },
    { value: "lists", label: t("rem.tab_lists") },
    { value: "notes", label: t("tasks.filter_notes") },
    ...(schedulesEnabled ? [{ value: "schedules", label: t("sched.tab") }] : []),
  ];

  return (
    <div className="hub-container">
      <HubHeader title={t("nav.tasks")}>
        <Segmented
          aria-label={t("nav.tasks")}
          value={filter}
          options={tabOptions}
          onChange={(val) => {
            setError(null);
            setFilter(val as TasksFilter);
          }}
        />
      </HubHeader>
      <div className="hub-body">
        <div className="page-container tasks-body-inner">
          {error && <Banner kind="error">{error}</Banner>}
          {filter === "all" && (
            <AllTasksView
              onOpenNotes={() => setFilter("notes")}
              onOpenReminders={() => setFilter("reminders")}
              onError={onError}
            />
          )}
          {filter === "reminders" && <RemindersView onError={onError} />}
          {filter === "lists" && <ListsView onError={onError} />}
          {filter === "schedules" && schedulesEnabled && (
            schedulesProps ? <SchedulesTab onError={onError} {...schedulesProps} /> : <SchedulesView onError={onError} />
          )}
        </div>
        {filter === "notes" && <NotesTab embedded />}
      </div>
    </div>
  );
}
