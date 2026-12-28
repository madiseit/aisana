import { useCallback, useEffect, useMemo, useState } from "react";
import { t, tn, type ActionsFile, type LayoutFile, type ValidationIssue } from "@aisana/shared";
import { call, navigate } from "../ipc";
import { setPendingAction } from "../editor/pendingAction";
import Banner from "../ui/Banner";
import Button from "../ui/Button";
import PhIcon from "../ui/PhIcon";
import SearchField from "../ui/SearchField";
import { makeActionId } from "../editor/addButton";
import { describeAction } from "../editor/describeAction";
import ActionForm, { emptyDraft, fromDraft, toDraft, type Draft } from "./actionForm";
import { PageHeader } from "../ui/SettingsGroup";
import ShowCard from "./ShowCard";

const NEW = "";

export default function ActionsTab() {
  const [file, setFile] = useState<ActionsFile | null>(null);
  const [layout, setLayout] = useState<LayoutFile | null>(null);
  const [selected, setSelected] = useState<string>(NEW);
  const [draft, setDraft] = useState<Draft>(emptyDraft());
  const [savedSnapshot, setSavedSnapshot] = useState<string>(() => JSON.stringify(emptyDraft()));
  const [issues, setIssues] = useState<ValidationIssue[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  const [savedActionId, setSavedActionId] = useState<string | null>(null);
  const [testResult, setTestResult] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [query, setQuery] = useState("");
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    setFile(await call("get_actions"));
    setLayout(await call("get_layout"));
  }, []);

  useEffect(() => {
    reload().catch((e) => setError(String(e)));
  }, [reload]);

  const list = useMemo(() => Object.entries(file?.actions ?? {}).sort(([, a], [, b]) => a.name.localeCompare(b.name)), [file]);
  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return list;
    return list.filter(([, a]) => a.name.toLowerCase().includes(q) || describeAction(a).toLowerCase().includes(q));
  }, [list, query]);
  const isNew = selected === NEW;

  function select(id: string) {
    setSelected(id);
    setIssues([]);
    setMessage(null);
    setTestResult(null);
    setConfirmDelete(false);
    const action = file?.actions[id];
    const nextDraft = action ? toDraft(id, action) : emptyDraft();
    setDraft(nextDraft);
    setSavedSnapshot(JSON.stringify(nextDraft));
  }

  /** Ids of layout buttons that run this action, by a tap or by one of their gestures. */
  const usedBy = (id: string): string[] =>
    (layout?.pages ?? []).flatMap((p) => p.items.filter((i) => i.kind === "button" && [i.actionId, i.doubleActionId, i.holdActionId].includes(id)).map((i) => i.id));

  async function save() {
    if (!file) return;
    setMessage(null);
    setTestResult(null);
    if (draft.name.trim() === "") return setIssues([{ path: "/name", message: t("actions.need_name") }]);
    // The ID is never typed: a new action gets one made from its name.
    const id = isNew ? makeActionId(draft.name, file.actions) : selected;
    const built = fromDraft(draft);
    if ("error" in built) return setIssues([{ path: "/keys", message: built.error }]);

    const next: ActionsFile = { ...file, actions: { ...file.actions, [id]: built.action } };
    const result = await call("save_actions", { actions: next });
    if (result.ok) {
      setIssues([]);
      setMessage(t("common.saved"));
      setSavedActionId(id);
      await reload();
      setSelected(id);
      const nextDraft = toDraft(id, built.action);
      setDraft(nextDraft);
      setSavedSnapshot(JSON.stringify(nextDraft));
    } else {
      setIssues(result.issues);
    }
  }

  async function test() {
    setTestResult(t("actions.running"));
    const result = await call("test_action", { actionId: selected });
    setTestResult(result.ok ? t("common.ok") : (result.error ?? t("actions.failed")));
  }

  async function remove() {
    if (!file || isNew) return;
    const { [selected]: _gone, ...rest } = file.actions;
    const result = await call("save_actions", { actions: { ...file, actions: rest } });
    if (result.ok) {
      setConfirmDelete(false);
      setSelected(NEW);
      setDraft(emptyDraft());
      await reload();
    } else {
      setIssues(result.issues);
    }
  }

  if (error) return <Banner kind="error">{error}</Banner>;
  if (!file) return <p>{t("common.loading")}</p>;

  const isDirty = JSON.stringify(draft) !== savedSnapshot;
  const users = isNew ? [] : usedBy(selected);
  return (
    <div className="page-container">
      <PageHeader icon="lightning" title={t("more.actions")} />
      <ShowCard onSaved={() => void reload().catch((e) => setError(String(e)))} />
      <div className="split">
        <div id="actions-list" className="list-pane">
          <SearchField
            className="actions-search"
            value={query}
            onChange={setQuery}
            placeholder={t("sidebar.search")}
            ariaLabel={t("sidebar.search")}
            clearLabel={t("library.clear")}
          />
          <Button id="actions-new" onClick={() => select(NEW)}>
            {`+ ${t("actions.new")}`}
          </Button>
          <ul className="plain-list">
            {filtered.map(([id, a]) => {
              const sub = describeAction(a);
              const showSub = Boolean(sub && sub.trim().toLowerCase() !== a.name.trim().toLowerCase());
              return (
                <li key={id}>
                  <button
                    type="button"
                    className={id === selected ? "list-item active" : "list-item"}
                    onClick={() => select(id)}
                    title={showSub ? `${a.name} — ${sub}` : a.name}
                  >
                    <strong className="actions-row-name">{a.name}</strong>
                    {showSub && <span className="muted actions-row-sub" title={sub}>{sub}</span>}
                  </button>
                </li>
              );
            })}
          </ul>
        </div>

        <div className="form-pane">
          <h3 style={{ margin: "0 0 12px", fontSize: 18, fontWeight: 600 }}>{isNew ? t("actions.new") : draft.name || t("actions.action")}</h3>
          <ActionForm draft={draft} isNew={isNew} onChange={setDraft} />

          {issues.length > 0 && (
            <Banner kind="error">
              <ul>
                {issues.map((i, n) => (
                  <li key={n}>{i.message}</li>
                ))}
              </ul>
            </Banner>
          )}
          {message && (
            <Banner kind="success">
              <span>{message}</span>
              {savedActionId && (
                <Button
                  variant="primary"
                  onClick={() => {
                    setPendingAction(savedActionId);
                    void navigate("deck");
                  }}
                >
                  {t("actions.place_on_empty")}
                </Button>
              )}
            </Banner>
          )}

          <div className="row" style={{ marginTop: 12 }}>
            <Button variant={isDirty ? "primary" : "secondary"} onClick={() => void save()}>
              {t("common.save")}
            </Button>
            <Button disabled={isNew} onClick={() => void test()}>
              {t("actions.test")}
            </Button>
            <Button variant="danger" disabled={isNew} onClick={() => setConfirmDelete(true)}>
              {t("common.delete")}
            </Button>
            {testResult && <span className={testResult === t("common.ok") ? "ok-text" : "warn-text"}>{testResult}</span>}
          </div>

          {confirmDelete && (
            <Banner kind="warning">
              <span>
                {t("actions.delete_confirm", { name: draft.name || t("actions.this_action") })}
                {users.length > 0 ? ` ${tn("actions.used_by", users.length)}` : ""}
              </span>
              <span className="row">
                <Button variant="danger" onClick={() => void remove()}>
                  {t("common.delete")}
                </Button>
                <Button onClick={() => setConfirmDelete(false)}>{t("common.cancel")}</Button>
              </span>
            </Banner>
          )}
        </div>
      </div>
    </div>
  );
}
